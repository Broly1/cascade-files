//! A Lixeira: caminhos, e as regras de esvaziar, excluir e restaurar.

use super::delete::{Deleted, ReadOnly, remove, remove_shown_as};
use super::errors::{drop_missing, io_issue, path_issue};
use super::fsutil::{dir_entries, dir_refusal, fd_path, is_gone, is_symlink, open_dir_nofollow};
use crate::models::{FsIssue, IssueKind};
use crate::paths::data_home;
use crate::user_error::UserError;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// Quem manda um arquivo para a Lixeira grava o `.trashinfo` antes de movê-lo. Até
/// esta idade, um `.trashinfo` sem arquivo pode ser de um item que está chegando.
const ARRIVING: Duration = Duration::from_secs(3600);

/// Um pedido por vez: dois juntos disputariam os mesmos arquivos.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static RUNNING: Mutex<()> = Mutex::new(());
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) struct Trash {
    base: PathBuf,
}

impl Trash {
    pub(crate) fn new(base: PathBuf) -> Self {
        Self { base }
    }

    pub(crate) fn current() -> Self {
        Self::new(data_home().join("Trash"))
    }

    pub(crate) fn files(&self) -> PathBuf {
        self.base.join("files")
    }

    fn info(&self) -> PathBuf {
        self.base.join("info")
    }

    /// O `.trashinfo` de um item, que permite restaurá-lo.
    pub(crate) fn info_of(&self, name: &OsStr) -> PathBuf {
        let mut file = name.to_os_string();
        file.push(".trashinfo");
        self.info().join(file)
    }

    /// Motivo para não apagar nada: se ela, files/ ou info/ for um link, apagar ali
    /// atingiria outra pasta. Vale também para medir.
    pub(crate) fn refusal(&self) -> Option<FsIssue> {
        if is_symlink(&self.base) {
            return Some(path_issue(IssueKind::LinkedTrash, &self.base));
        }
        [self.files(), self.info()].iter().find_map(|dir| {
            let kind = match dir_refusal(dir)? {
                IssueKind::Symlink => IssueKind::LinkedTrash,
                kind => kind,
            };
            Some(path_issue(kind, dir))
        })
    }

    /// `path` é um item da Lixeira, e não algo dentro de um item ou fora dela?
    pub(crate) fn contains(&self, path: &Path) -> bool {
        let parent = path.parent().and_then(|dir| fs::canonicalize(dir).ok());
        let files = fs::canonicalize(self.files()).ok();
        parent.is_some() && parent == files && path.file_name().is_some()
    }

    /// O nome real de um item. Um nome que não é UTF-8 chega da interface com "�"
    /// no lugar dos bytes; se ele servir a mais de um item, nenhum é escolhido.
    pub(crate) fn find(&self, sent: &OsStr) -> Result<OsString, FsIssue> {
        let text = sent.to_string_lossy();
        if !text.contains('\u{FFFD}') {
            return Ok(sent.to_os_string());
        }
        let mut same = dir_entries(&self.files(), &mut Vec::new())
            .into_iter()
            .filter(|(name, _)| name.to_string_lossy() == text);
        match (same.next(), same.next()) {
            (Some(_), Some(_)) => {
                let path = self.files().join(sent);
                Err(path_issue(IssueKind::AmbiguousName, &path))
            }
            (Some((name, _)), None) => Ok(name),
            _ => Ok(sent.to_os_string()),
        }
    }

    /// Apaga tudo o que está na Lixeira agora.
    pub(crate) fn empty(&self) -> Deleted {
        let _running = one_at_a_time();
        if let Some(issue) = self.refusal() {
            return Deleted::refused(issue);
        }
        let mut issues = Vec::new();
        let names: Vec<OsString> = dir_entries(&self.files(), &mut issues)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let mut done = self.delete_unlocked(&names);
        done.issues.extend(issues);
        done.absorb(self.remove_orphans(SystemTime::now()));
        drop_missing(&mut done.issues);
        done
    }

    /// Exclui só os itens `names`; já não existir é o que se queria.
    pub(crate) fn delete(&self, names: &[OsString]) -> Deleted {
        let _running = one_at_a_time();
        if let Some(issue) = self.refusal() {
            return Deleted::refused(issue);
        }
        let mut done = self.delete_unlocked(names);
        drop_missing(&mut done.issues);
        done
    }

    fn delete_unlocked(&self, names: &[OsString]) -> Deleted {
        let mut done = Deleted::default();
        // Pelo descritor aberto, trocar files/ por um link no meio não desvia nada.
        let handle = match open_dir_nofollow(&self.files()) {
            Ok(handle) => handle,
            Err(e) => return Deleted::refused(io_issue(&self.files(), &e)),
        };
        for name in names {
            let path = fd_path(&handle).join(name);
            let shown = self.files().join(name);
            done.absorb(remove_shown_as(&path, &shown, ReadOnly::Unlock));
            // O .trashinfo só sai depois do arquivo: até lá, ainda dá para restaurar.
            if is_gone(&path) {
                done.absorb(remove(&self.info_of(name), ReadOnly::Unlock));
            }
        }
        done
    }

    /// Apaga os `.trashinfo` que já não têm arquivo.
    fn remove_orphans(&self, now: SystemTime) -> Deleted {
        let mut done = Deleted::default();
        for (_, path) in dir_entries(&self.info(), &mut done.issues) {
            // Só o que é mesmo um .trashinfo; o resto não é nosso para apagar.
            if path.extension() != Some(OsStr::new("trashinfo")) || !path.is_file() {
                continue;
            }
            let orphan = path
                .file_stem()
                .is_none_or(|name| is_gone(&self.files().join(name)));
            let settled = fs::symlink_metadata(&path)
                .and_then(|meta| meta.modified())
                .is_ok_and(|time| now.duration_since(time).unwrap_or_default() > ARRIVING);
            if orphan && settled {
                done.absorb(remove(&path, ReadOnly::Unlock));
            }
        }
        done
    }

    /// Devolve um item: `move_back` recebe o arquivo e o conteúdo do `.trashinfo`.
    /// Uma Lixeira que é um link também restaura: só sai o item pedido, e é o
    /// caminho para esvaziá-la sem apagar nada.
    pub(crate) fn restore<T>(
        &self,
        name: &OsStr,
        move_back: impl FnOnce(&Path, &str) -> Result<T, String>,
    ) -> Result<T, String> {
        let _running = one_at_a_time();
        let info = self.info_of(name);
        let content = fs::read(&info).map_err(|_| UserError::NoRestoreInfo)?;
        let restored = move_back(&self.files().join(name), &String::from_utf8_lossy(&content))?;
        let _ = fs::remove_file(&info);
        Ok(restored)
    }
}
