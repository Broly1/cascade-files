//! Quanto há para limpar.

use super::category::Category;
use crate::models::{FsIssue, IssueKind};
use crate::safe_fs::errors::{drop_missing, io_issue, path_issue};
use crate::safe_fs::fsutil::{
    dir_entries, dir_refusal, disk_size, freed_size, is_gone, is_mounted, open_dir_nofollow,
};
use crate::safe_fs::walk::{Visitor, walk};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Tamanho mostrado na tela.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Size {
    pub(super) bytes: u64,
    pub(super) items: u64,
}

/// Um arquivo com vários hardlinks.
#[derive(Clone, Copy)]
struct Linked {
    /// Quantos dos nomes dele estão na soma.
    seen: u64,
    names: u64,
    bytes: u64,
}

/// Soma de arquivos que serão apagados juntos.
#[derive(Default)]
pub(super) struct Total {
    own: Size,
    links: HashMap<(u64, u64), Linked>,
}

impl Total {
    pub(super) fn add(&mut self, meta: &fs::Metadata) {
        self.own.items = self.own.items.saturating_add(1);
        if meta.is_file() && meta.nlink() > 1 {
            let linked = Linked {
                seen: 1,
                names: meta.nlink(),
                bytes: disk_size(meta),
            };
            self.link((meta.dev(), meta.ino()), linked);
        } else if meta.is_file() {
            self.own.bytes = self.own.bytes.saturating_add(disk_size(meta));
        }
    }

    fn link(&mut self, identity: (u64, u64), linked: Linked) {
        self.links
            .entry(identity)
            .and_modify(|known| known.seen += linked.seen)
            .or_insert(linked);
    }

    /// Junta outra soma, de algo que será apagado na mesma limpeza.
    pub(super) fn absorb(&mut self, other: &Self) {
        self.own.items = self.own.items.saturating_add(other.own.items);
        self.own.bytes = self.own.bytes.saturating_add(other.own.bytes);
        for (identity, linked) in &other.links {
            self.link(*identity, *linked);
        }
    }

    /// Só libera espaço se todos os nomes do arquivo estiverem na soma.
    pub(super) fn size(&self) -> Size {
        let whole = self.links.values().filter(|link| link.seen >= link.names);
        Size {
            bytes: whole.fold(self.own.bytes, |sum, link| sum.saturating_add(link.bytes)),
            items: self.own.items,
        }
    }
}

/// Uma medição em andamento.
#[derive(Default)]
struct Measurement {
    total: Total,
    issues: Vec<FsIssue>,
    /// Conta só os arquivos com esta extensão.
    only: Option<&'static str>,
}

impl Visitor for Measurement {
    fn issues(&mut self) -> &mut Vec<FsIssue> {
        &mut self.issues
    }

    fn file(&mut self, path: &Path, shown: &Path, meta: &fs::Metadata) {
        let wanted = self
            .only
            .is_none_or(|only| shown.extension() == Some(OsStr::new(only)));
        // Um arquivo montado sobre outro não é apagado, então não conta.
        let mounted = meta.is_file() && is_mounted(path, meta, meta.dev());
        if wanted && !mounted {
            self.total.add(meta);
        }
    }
}

fn measure_only(root: &Path, only: Option<&'static str>, issues: &mut Vec<FsIssue>) -> Total {
    if let Some(kind) = dir_refusal(root) {
        issues.push(path_issue(kind, root));
        return Total::default();
    }
    let mut measurement = Measurement {
        only,
        ..Measurement::default()
    };
    let opened = open_dir_nofollow(root).and_then(|handle| {
        let device = handle.metadata()?.dev();
        Ok((handle, device))
    });
    match opened {
        Ok((handle, device)) => walk(handle, root, device, &mut measurement),
        Err(e) => measurement.issues.push(io_issue(root, &e)),
    }
    drop_missing(&mut measurement.issues);
    issues.append(&mut measurement.issues);
    measurement.total
}

/// Soma o que apagar o conteúdo da pasta liberaria, sem seguir links.
pub(super) fn measure_dir(root: &Path, issues: &mut Vec<FsIssue>) -> Total {
    measure_only(root, None, issues)
}

/// Soma o que apagar a entrada liberaria. De um link, sai só o próprio link.
pub(super) fn measure_entry(path: &Path, issues: &mut Vec<FsIssue>) -> Total {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => measure_dir(path, issues),
        Ok(meta) => {
            let mut measurement = Measurement::default();
            measurement.file(path, path, &meta);
            measurement.total
        }
        Err(e) => {
            issues.push(io_issue(path, &e));
            drop_missing(issues);
            Total::default()
        }
    }
}

/// Soma os arquivos soltos na pasta, com a extensão `only` se houver uma.
fn measure_loose(dir: &Path, only: Option<&str>, issues: &mut Vec<FsIssue>) -> Size {
    let mut size = Size::default();
    for (_, path) in dir_entries(dir, issues) {
        let wanted = only.is_none_or(|only| path.extension() == Some(OsStr::new(only)));
        match fs::symlink_metadata(&path) {
            Ok(meta) if wanted && meta.is_file() => {
                size.bytes = size.bytes.saturating_add(freed_size(&meta));
                size.items += 1;
            }
            Ok(_) => {}
            Err(e) => issues.push(io_issue(&path, &e)),
        }
    }
    size
}

/// Mede o cache de pacotes ou os logs. O que só o administrador lê é avisado.
pub(super) fn measure_system(category: Category, dirs: &[PathBuf]) -> (Size, Vec<FsIssue>) {
    let mut issues = Vec::new();
    let mut size = Size::default();
    for dir in dirs.iter().filter(|dir| !is_gone(dir)) {
        let found = match category {
            // APT e Pacman guardam os pacotes soltos na própria pasta.
            Category::Apt => measure_loose(dir, Some("deb"), &mut issues),
            Category::Pacman => measure_loose(dir, None, &mut issues),
            // Os índices dos repositórios, ao lado dos pacotes, não são apagados.
            Category::Dnf => measure_only(dir, Some("rpm"), &mut issues).size(),
            Category::Logs => measure_dir(dir, &mut issues).size(),
            Category::Trash
            | Category::Thumbnails
            | Category::UserCache
            | Category::Flatpak
            | Category::UserTmp
            | Category::FolderIcons => Size::default(),
        };
        size.bytes = size.bytes.saturating_add(found.bytes);
        size.items = size.items.saturating_add(found.items);
    }
    drop_missing(&mut issues);
    for issue in &mut issues {
        if issue.kind == IssueKind::Permission {
            issue.kind = IssueKind::NeedsRoot;
        }
    }
    (size, issues)
}
