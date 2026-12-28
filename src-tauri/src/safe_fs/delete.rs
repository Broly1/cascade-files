//! Exclusão item a item, sem seguir links nem atravessar montagens.

use super::errors::{io_issue, path_issue};
use super::fsutil::{dir_refusal, freed_size, is_mounted, open_dir_nofollow, unlock_dir};
use super::walk::{Visitor, walk};
use crate::models::{FsIssue, IssueKind};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// O que uma exclusão fez.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Deleted {
    /// Bytes devolvidos ao disco.
    pub(crate) freed: u64,
    /// Quantos arquivos e pastas saíram; vazios não liberam bytes, mas contam.
    pub(crate) removed: u64,
    pub(crate) issues: Vec<FsIssue>,
}

impl Deleted {
    pub(crate) fn refused(issue: FsIssue) -> Self {
        Self {
            issues: vec![issue],
            ..Self::default()
        }
    }

    pub(crate) fn absorb(&mut self, other: Self) {
        self.freed = self.freed.saturating_add(other.freed);
        self.removed = self.removed.saturating_add(other.removed);
        self.issues.extend(other.issues);
    }
}

/// O que fazer com uma pasta somente leitura do próprio usuário.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadOnly {
    /// Fica, e é relatada. Num cache, alguém a protegeu de limpezas automáticas.
    Keep,
    /// É destravada. Na Lixeira, a pessoa já mandou apagar aquele item.
    Unlock,
}

/// Um arquivo como estava num dado momento: (dispositivo, inode, tamanho, mtime).
pub(crate) type Stamp = (u64, u64, u64, i64, i64);

pub(crate) fn stamp(meta: &fs::Metadata) -> Stamp {
    (
        meta.dev(),
        meta.ino(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec(),
    )
}

struct Deletion<'a> {
    done: Deleted,
    read_only: ReadOnly,
    /// Se presente, só saem os arquivos que continuam iguais a um destes.
    only: Option<&'a HashSet<Stamp>>,
    /// O que fica de qualquer jeito, com tudo o que houver dentro.
    kept: Option<&'a HashSet<PathBuf>>,
}

/// `path` é um dos itens de `kept`, ou está dentro de um deles?
pub(crate) fn is_kept(path: &Path, kept: &HashSet<PathBuf>) -> bool {
    !kept.is_empty() && path.ancestors().any(|path| kept.contains(path))
}

impl Deletion<'_> {
    /// O item fica, e isso é relatado?
    fn spares(&mut self, shown: &Path) -> bool {
        let spared = self.kept.is_some_and(|kept| is_kept(shown, kept));
        if spared {
            let issue = path_issue(IssueKind::Busy, shown);
            self.done.issues.push(issue);
        }
        spared
    }
}

impl Visitor for Deletion<'_> {
    fn issues(&mut self) -> &mut Vec<FsIssue> {
        &mut self.done.issues
    }

    fn file(&mut self, path: &Path, shown: &Path, meta: &fs::Metadata) {
        if self.spares(shown) {
            return;
        }
        if self.only.is_some_and(|only| !only.contains(&stamp(meta))) {
            let issue = path_issue(IssueKind::Busy, shown);
            self.done.issues.push(issue);
            return;
        }
        match fs::remove_file(path) {
            Ok(()) => {
                self.done.removed += 1;
                // Com outros hardlinks, o conteúdo continua ocupando o disco.
                self.done.freed = self.done.freed.saturating_add(freed_size(meta));
            }
            // Um arquivo montado sobre este: o sistema já o protege.
            Err(e)
                if e.raw_os_error() == Some(libc::EBUSY) && is_mounted(path, meta, meta.dev()) =>
            {
                let issue = path_issue(IssueKind::OtherDevice, shown);
                self.done.issues.push(issue);
            }
            Err(e) => self.done.issues.push(io_issue(shown, &e)),
        }
    }

    fn before_open(&mut self, path: &Path, shown: &Path, meta: &fs::Metadata) {
        let kept = self.kept.is_some_and(|kept| is_kept(shown, kept));
        if self.read_only == ReadOnly::Unlock && !kept {
            unlock_dir(path, meta);
        }
    }

    fn unopened(&mut self, path: &Path, shown: &Path, error: &io::Error) {
        if self.spares(shown) {
            return;
        }
        // Pasta vazia sem permissão de leitura ainda pode ser removida.
        match fs::remove_dir(path) {
            Ok(()) => self.done.removed += 1,
            Err(_) => self.done.issues.push(io_issue(shown, error)),
        }
    }

    fn leave(&mut self, path: &Path, shown: &Path, issues_before: usize) {
        if self.spares(shown) {
            return;
        }
        match fs::remove_dir(path) {
            Ok(()) => self.done.removed += 1,
            // "Pasta não vazia" é só consequência de uma falha já relatada.
            Err(e)
                if e.raw_os_error() == Some(libc::ENOTEMPTY)
                    && self.done.issues.len() > issues_before => {}
            Err(e) => self.done.issues.push(io_issue(shown, &e)),
        }
    }
}

/// Esvazia a pasta, que continua existindo.
pub(crate) fn clear(dir: &Path, read_only: ReadOnly) -> Deleted {
    if let Some(kind) = dir_refusal(dir) {
        return Deleted::refused(path_issue(kind, dir));
    }
    let opened = open_dir_nofollow(dir).and_then(|handle| {
        let device = handle.metadata()?.dev();
        Ok((handle, device))
    });
    match opened {
        Ok((handle, device)) => clear_open(handle, dir, device, read_only),
        Err(e) => Deleted::refused(io_issue(dir, &e)),
    }
}

/// Apaga o que há dentro da pasta aberta, sem sair do sistema de arquivos `device`.
pub(super) fn clear_open(
    handle: fs::File,
    shown: &Path,
    device: u64,
    read_only: ReadOnly,
) -> Deleted {
    let mut deletion = Deletion {
        done: Deleted::default(),
        read_only,
        only: None,
        kept: None,
    };
    walk(handle, shown, device, &mut deletion);
    deletion.done
}

/// Apaga um arquivo, link ou pasta. De um link, sai só o próprio link.
pub(crate) fn remove(path: &Path, read_only: ReadOnly) -> Deleted {
    remove_shown_as(path, path, read_only)
}

/// Como `remove`, com o caminho que aparece nas mensagens dado à parte.
pub(super) fn remove_shown_as(path: &Path, shown: &Path, read_only: ReadOnly) -> Deleted {
    let deletion = Deletion {
        done: Deleted::default(),
        read_only,
        only: None,
        kept: None,
    };
    run(path, shown, deletion)
}

/// Apaga o que já foi copiado. O que surgiu ou mudou depois fica, com as pastas
/// que o contêm, e é relatado, assim como o que está em `kept`.
pub(crate) fn remove_copied(
    path: &Path,
    copied: &HashSet<Stamp>,
    kept: &HashSet<PathBuf>,
) -> Deleted {
    let deletion = Deletion {
        done: Deleted::default(),
        read_only: ReadOnly::Unlock,
        only: Some(copied),
        kept: Some(kept),
    };
    run(path, path, deletion)
}

fn run(path: &Path, shown: &Path, mut deletion: Deletion<'_>) -> Deleted {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) => return Deleted::refused(io_issue(shown, &e)),
    };
    if !meta.is_dir() {
        deletion.file(path, shown, &meta);
        return deletion.done;
    }
    if let Some(kind) = dir_refusal(path) {
        return Deleted::refused(path_issue(kind, shown));
    }
    deletion.before_open(path, shown, &meta);
    match open_dir_nofollow(path) {
        Ok(handle) => {
            walk(handle, shown, meta.dev(), &mut deletion);
            deletion.leave(path, shown, 0);
        }
        Err(e) => deletion.unopened(path, shown, &e),
    }
    deletion.done
}
