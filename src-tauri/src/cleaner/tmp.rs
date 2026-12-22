//! Arquivos antigos do usuário em /tmp.

use crate::models::FsIssue;
use crate::paths::resolve;
use crate::safe_fs::delete::Deleted;
use crate::safe_fs::errors::io_issue;
use crate::safe_fs::fsutil::{dir_entries, freed_size};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Arquivos ocultos, travas e PIDs pertencem a programas em execução (o
/// servidor gráfico guarda /tmp/.X0-lock), por mais antigos que sejam.
fn is_session_file(name: &OsStr) -> bool {
    let name = name.as_bytes();
    name.starts_with(b".") || name.ends_with(b".lock") || name.ends_with(b".pid")
}

/// (dispositivo, inode) do que os programas usam agora em `dir`. O sistema não deixa
/// ver os de outros usuários nem os que se protegem (`ssh-agent` é um), e sempre há
/// algum assim: por isso a categoria vem desmarcada e a confirmação avisa.
fn files_in_use(dir: &Path) -> HashSet<(u64, u64)> {
    let dir = resolve(dir);
    let identity = |path: &Path| fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    let mut found = HashSet::new();
    for process in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let process = process.path();
        let handles = fs::read_dir(process.join("fd")).into_iter().flatten();
        found.extend(handles.flatten().filter_map(|h| identity(&h.path())));
        // Um arquivo mapeado em memória segue em uso com o descritor já fechado.
        // O caminho é o último campo da linha, e o único que tem "/".
        let maps = fs::read(process.join("maps")).unwrap_or_default();
        let mapped = maps.split(|&byte| byte == b'\n').filter_map(|line| {
            let start = line.iter().position(|&byte| byte == b'/')?;
            Some(Path::new(OsStr::from_bytes(&line[start..])))
        });
        found.extend(mapped.filter(|p| p.starts_with(&dir)).filter_map(identity));
    }
    found
}

/// Arquivos do usuário em `dir` parados há mais de 24 horas. A análise e a
/// limpeza usam esta mesma regra.
pub(super) fn old_user_tmp_files(
    dir: &Path,
    my_uid: u32,
    now: SystemTime,
) -> (Vec<(PathBuf, fs::Metadata)>, Vec<FsIssue>) {
    let mut errors = Vec::new();
    let mut files = Vec::new();
    let cutoff = Duration::from_secs(24 * 3600);
    let in_use = files_in_use(dir);
    for (name, path) in dir_entries(dir, &mut errors) {
        let sym = match fs::symlink_metadata(&path) {
            Ok(sym) => sym,
            Err(e) => {
                errors.push(io_issue(&path, &e));
                continue;
            }
        };
        let open = in_use.contains(&(sym.dev(), sym.ino()));
        if !sym.is_file() || sym.uid() != my_uid || is_session_file(&name) || open {
            continue;
        }
        match sym.modified() {
            Ok(modified) => {
                // `tar` e `cp -p` preservam o mtime; o ctime diz quando chegou.
                let seconds = sym.ctime().max(0) as u64;
                let changed = UNIX_EPOCH + Duration::new(seconds, sym.ctime_nsec() as u32);
                if now
                    .duration_since(modified.max(changed))
                    .unwrap_or_default()
                    >= cutoff
                {
                    files.push((path, sym));
                }
            }
            Err(e) => errors.push(io_issue(&path, &e)),
        }
    }
    (files, errors)
}

/// O arquivo é o mesmo que foi analisado, sem alteração desde então?
pub(super) fn unchanged(listed: &fs::Metadata, now: &fs::Metadata) -> bool {
    let state = |meta: &fs::Metadata| {
        let modified = (meta.mtime(), meta.mtime_nsec());
        (meta.dev(), meta.ino(), modified, meta.len())
    };
    state(listed) == state(now)
}

pub(super) fn clear_old_user_tmp(dir: &Path, uid: u32, now: SystemTime) -> Deleted {
    let (files, issues) = old_user_tmp_files(dir, uid, now);
    let mut done = Deleted {
        issues,
        ..Deleted::default()
    };
    for (path, listed) in files {
        // Outro programa pode ter posto um arquivo novo com o mesmo nome.
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !unchanged(&listed, &meta) {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => {
                done.removed += 1;
                done.freed = done.freed.saturating_add(freed_size(&meta));
            }
            Err(e) => done.issues.push(io_issue(&path, &e)),
        }
    }
    done
}
