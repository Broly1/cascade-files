//! A Lixeira: caminhos, e as regras de esvaziar, excluir e restaurar.

use super::delete::{Deleted, ReadOnly, remove, remove_shown_as};
use super::errors::{drop_missing, io_issue, path_issue};
use super::fsutil::{
    current_uid, dir_entries, dir_refusal, fd_path, is_gone, is_symlink, is_writable_dir,
    open_dir_nofollow,
};
use super::mounts::{self, Network, WaitedDisks};
use crate::fs_ops::read_dir_entries;
use crate::models::{FileEntry, FsIssue, IssueKind};
use crate::paths::data_home;
use crate::user_error::UserError;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// Quem manda um arquivo para a Lixeira grava o `.trashinfo` antes de movê-lo. Até
/// esta idade, um `.trashinfo` sem arquivo pode ser de um item que está chegando.
const ARRIVING: Duration = Duration::from_secs(3600);

/// Um pedido por vez: dois juntos disputariam os mesmos arquivos.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static RUNNING: Mutex<()> = Mutex::new(());
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
pub(crate) struct Trash {
    base: PathBuf,
    /// A raiz do disco, se não é a Lixeira da pasta pessoal.
    disk: Option<PathBuf>,
    /// (dispositivo, inode) de `base`, para reconhecer a mesma Lixeira em dois lugares.
    id: Option<(u64, u64)>,
}

/// Uma Lixeira e o que há nela.
#[derive(Clone)]
pub(crate) struct Listed {
    pub(crate) trash: Trash,
    pub(crate) entries: Result<Vec<FileEntry>, String>,
}

impl Listed {
    pub(crate) fn read(trash: Trash) -> Self {
        let dir = trash.files();
        let entries = if dir.exists() {
            read_dir_entries(&dir, true)
        } else {
            Ok(Vec::new())
        };
        Self { trash, entries }
    }

    /// A da pasta pessoal, sempre a primeira, e as dos discos que respondem agora.
    pub(crate) fn all() -> Vec<Self> {
        Self::gather(|remote| network().ready(remote, look))
    }

    fn gather(ask: impl Fn(&[PathBuf]) -> Vec<(PathBuf, Vec<Self>)>) -> Vec<Self> {
        let mounted = mounts::mounted();
        let disks = Trash::with_disks(Trash::current(), &mounted.local);
        let mut all: Vec<Self> = disks.into_iter().map(Self::read).collect();
        all.extend(
            ask(&mounted.remote)
                .into_iter()
                .flat_map(|(_, listed)| listed),
        );
        let mut seen = HashSet::new();
        all.retain(|listed| listed.trash.is_new(&mut seen));
        all
    }
}

/// Tudo o que se lê de um disco de rede, feito de uma vez.
fn look(disk: &Path) -> Vec<Listed> {
    let trashes = on_disk(disk, current_uid()).into_iter();
    trashes.map(Listed::read).collect()
}

fn network() -> &'static Arc<Network<Vec<Listed>>> {
    static NETWORK: LazyLock<Arc<Network<Vec<Listed>>>> = LazyLock::new(Arc::default);
    &NETWORK
}

/// Espera os discos de rede que ficaram de fora da lista.
pub(crate) fn wait_missing() -> WaitedDisks {
    network().wait_missing(&mounts::mounted().remote, look)
}

/// As Lixeiras dos discos que respondem, e os discos que não respondem. As de rede são as
/// que a pergunta achou: procurá-las de novo aqui poderia prender quem chama.
pub(crate) fn elsewhere() -> (Vec<Trash>, Vec<PathBuf>) {
    let mounted = mounts::mounted();
    let (answers, silent) = network().sort_out(&mounted.remote, look);
    let local = mounted.local.iter();
    let local = local.flat_map(|disk| on_disk(disk, current_uid()));
    let remote = answers.into_iter().flatten().map(|listed| listed.trash);
    (local.chain(remote).collect(), silent)
}

/// Uma pasta de verdade, e não um link, em que podemos mexer.
fn is_own_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir()) && is_writable_dir(path)
}

/// As Lixeiras de um disco, pelas regras do freedesktop.org, com os mesmos cuidados do
/// Dolphin: um disco de outra pessoa pode trazer links para pastas nossas.
pub(crate) fn on_disk(disk: &Path, uid: u32) -> Vec<Trash> {
    let shared = disk.join(".Trash");
    // A pasta comum a todos só vale com o "sticky bit", que impede um de apagar o do outro.
    let sticky = fs::symlink_metadata(&shared)
        .is_ok_and(|meta| meta.is_dir() && meta.permissions().mode() & libc::S_ISVTX != 0);
    let shared = sticky.then(|| shared.join(uid.to_string()));
    let own = disk.join(format!(".Trash-{uid}"));
    shared
        .into_iter()
        .chain([own])
        .filter(|base| {
            is_own_dir(base) && is_own_dir(&base.join("files")) && is_own_dir(&base.join("info"))
        })
        .map(|base| Trash {
            id: fs::metadata(&base)
                .ok()
                .map(|meta| (meta.dev(), meta.ino())),
            base,
            disk: Some(disk.to_path_buf()),
        })
        .collect()
}

impl Trash {
    pub(crate) fn new(base: PathBuf) -> Self {
        let id = fs::metadata(&base).ok();
        Self {
            id: id.map(|meta| (meta.dev(), meta.ino())),
            base,
            disk: None,
        }
    }

    pub(crate) fn current() -> Self {
        Self::new(data_home().join("Trash"))
    }

    /// `home` e as Lixeiras de `disks`, cada uma uma vez: o mesmo disco pode estar
    /// montado em dois lugares.
    pub(crate) fn with_disks(home: Self, disks: &[PathBuf]) -> Vec<Self> {
        let others = disks.iter().flat_map(|disk| on_disk(disk, current_uid()));
        Self::once(home, others)
    }

    /// `home` e `others`, cada uma uma vez.
    pub(crate) fn once(home: Self, others: impl IntoIterator<Item = Self>) -> Vec<Self> {
        let mut seen = HashSet::new();
        let mut all = vec![home];
        all.extend(others);
        all.retain(|trash| trash.is_new(&mut seen));
        all
    }

    /// A da pasta pessoal pode ainda não existir; a de um disco, não.
    fn is_new(&self, seen: &mut HashSet<(u64, u64)>) -> bool {
        self.id.map_or(self.disk.is_none(), |id| seen.insert(id))
    }

    /// As mesmas de `Listed::all`, para agir nelas.
    pub(crate) fn all() -> Vec<Self> {
        let all = Listed::gather(|remote| network().patient(remote, look)).into_iter();
        all.map(|listed| listed.trash).collect()
    }

    /// De onde veio o item cujo `.trashinfo` diz `path`. Num disco, o caminho parte da
    /// raiz dele e não pode sair dali: quem o escreveu pode ter sido outra pessoa.
    pub(crate) fn origin(&self, path: &Path, home: &Path) -> Option<PathBuf> {
        let Some(disk) = &self.disk else {
            return Some(home.join(path));
        };
        let origin = disk.join(path);
        let climbs = origin.components().any(|part| part == Component::ParentDir);
        // Uma pasta do disco pode ser um link para fora dele.
        let place = origin
            .ancestors()
            .skip(1)
            .find_map(|p| fs::canonicalize(p).ok())?;
        let inside = origin.starts_with(disk) && place.starts_with(fs::canonicalize(disk).ok()?);
        (inside && !climbs).then_some(origin)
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
