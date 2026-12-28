//! Percurso do interior de uma pasta, o mesmo para medir e para apagar. Se a pasta
//! em si pode ser aberta é decidido antes, por `fsutil::dir_refusal`.

use super::errors::{io_issue, path_issue};
use super::fsutil::{fd_path, is_mounted, open_dir_nofollow};
use crate::models::{FsIssue, IssueKind};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// O que fazer em cada passo. `path` passa por um descritor aberto e serve para
/// agir; `shown` é o caminho real e serve só para as mensagens.
pub(crate) trait Visitor {
    fn issues(&mut self) -> &mut Vec<FsIssue>;

    /// Um arquivo, link, socket ou fifo.
    fn file(&mut self, path: &Path, shown: &Path, meta: &fs::Metadata);

    /// Uma subpasta em que se vai entrar, antes de abri-la.
    fn before_open(&mut self, _path: &Path, _shown: &Path, _meta: &fs::Metadata) {}

    /// Uma subpasta que não pôde ser aberta.
    fn unopened(&mut self, _path: &Path, shown: &Path, error: &io::Error) {
        self.issues().push(io_issue(shown, error));
    }

    /// Uma subpasta já percorrida. `issues_before` é quantas falhas havia ao entrar.
    fn leave(&mut self, _path: &Path, _shown: &Path, _issues_before: usize) {}
}

/// Uma pasta aberta durante a descida.
struct Level {
    name: OsString,
    /// (dispositivo, inode), para conferir a volta por "..".
    identity: (u64, u64),
    pending: Vec<OsString>,
    issues_before: usize,
}

fn level(
    handle: &fs::File,
    name: OsString,
    shown: &Path,
    visitor: &mut impl Visitor,
) -> io::Result<Level> {
    let meta = handle.metadata()?;
    let issues_before = visitor.issues().len();
    let mut pending = Vec::new();
    for item in fs::read_dir(fd_path(handle))? {
        match item {
            Ok(item) => pending.push(item.file_name()),
            Err(e) => visitor.issues().push(io_issue(shown, &e)),
        }
    }
    Ok(Level {
        name,
        identity: (meta.dev(), meta.ino()),
        pending,
        issues_before,
    })
}

/// Trata uma entrada; se for uma subpasta em que se pode entrar, abre-a.
fn visit(
    path: &Path,
    name: OsString,
    shown: &Path,
    device: u64,
    visitor: &mut impl Visitor,
) -> Option<(fs::File, Level)> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) => {
            visitor.issues().push(io_issue(shown, &e));
            return None;
        }
    };
    if !meta.is_dir() {
        visitor.file(path, shown, &meta);
        return None;
    }
    if is_mounted(path, &meta, device) {
        let issue = path_issue(IssueKind::OtherDevice, shown);
        visitor.issues().push(issue);
        return None;
    }
    visitor.before_open(path, shown, &meta);
    let opened = open_dir_nofollow(path).and_then(|handle| {
        // Sem permissão de busca não haveria como voltar por "..".
        fs::metadata(fd_path(&handle).join(".."))?;
        let next = level(&handle, name, shown, visitor)?;
        Ok((handle, next))
    });
    opened
        .inspect_err(|e| visitor.unopened(path, shown, e))
        .ok()
}

fn descend(
    mut current: fs::File,
    shown: &mut PathBuf,
    device: u64,
    visitor: &mut impl Visitor,
) -> io::Result<()> {
    let mut stack = vec![level(&current, OsString::new(), shown, visitor)?];
    while let Some(top) = stack.last_mut() {
        if let Some(name) = top.pending.pop() {
            shown.push(&name);
            let path = fd_path(&current).join(&name);
            match visit(&path, name, shown, device, visitor) {
                Some((child, next)) => {
                    current = child;
                    stack.push(next);
                }
                None => {
                    shown.pop();
                }
            }
            continue;
        }
        let done = stack.pop().expect("a pilha tem o topo");
        let Some(parent) = stack.last() else { break };
        let above = open_dir_nofollow(&fd_path(&current).join(".."))?;
        let meta = above.metadata()?;
        if (meta.dev(), meta.ino()) != parent.identity {
            return Err(io::Error::other("directory moved while it was being read"));
        }
        visitor.leave(&fd_path(&above).join(&done.name), shown, done.issues_before);
        shown.pop();
        current = above;
    }
    Ok(())
}

/// Percorre a pasta aberta sem recursão e com um descritor por vez, então nem a
/// profundidade nem o tamanho do caminho têm limite. Não segue links nem sai do
/// sistema de arquivos `device`.
pub(crate) fn walk(root: fs::File, shown: &Path, device: u64, visitor: &mut impl Visitor) {
    let mut shown = shown.to_path_buf();
    if let Err(e) = descend(root, &mut shown, device, visitor) {
        visitor.issues().push(io_issue(&shown, &e));
    }
}
