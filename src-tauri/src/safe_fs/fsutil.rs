//! Consultas ao sistema de arquivos que não seguem links.

use super::errors::io_issue;
use crate::models::{FsIssue, IssueKind};
use std::ffi::{CString, OsString};
use std::fs;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub(crate) fn current_uid() -> u32 {
    // Pergunta ao kernel: um `id` no PATH poderia mentir.
    // SAFETY: getuid não falha nem toca em memória.
    unsafe { libc::getuid() }
}

pub(crate) fn is_gone(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Dá para criar e apagar coisas nesta pasta? Pergunta ao sistema em vez de olhar as
/// permissões, que num disco NTFS ou de rede não dizem tudo.
pub(crate) fn is_writable_dir(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: o caminho termina em NUL.
    unsafe { libc::access(path.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
}

pub(crate) fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink())
}

/// É a raiz de uma montagem? Ao contrário de comparar dispositivos, também
/// reconhece um bind mount do mesmo disco. Exige Linux 5.8: sem como saber,
/// responde que sim, e a pasta fica intocada.
fn is_mount_root(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return true;
    };
    let mut stx: libc::statx = unsafe { std::mem::zeroed() };
    let flags = libc::AT_SYMLINK_NOFOLLOW | libc::AT_NO_AUTOMOUNT;
    let status = unsafe {
        libc::statx(
            libc::AT_FDCWD,
            path.as_ptr(),
            flags,
            libc::STATX_TYPE,
            &mut stx,
        )
    };
    if status != 0 {
        return io::Error::last_os_error().kind() != io::ErrorKind::NotFound;
    }
    let mount_root = libc::STATX_ATTR_MOUNT_ROOT as u64;
    stx.stx_attributes_mask & mount_root == 0 || stx.stx_attributes & mount_root != 0
}

/// `path` está fora do sistema de arquivos `device`, ou há algo montado nele?
pub(crate) fn is_mounted(path: &Path, meta: &fs::Metadata, device: u64) -> bool {
    meta.dev() != device || is_mount_root(path)
}

/// Motivo para não entrar numa pasta. Quem mede e quem apaga perguntam aqui, para
/// a tela não prometer o que a limpeza vai recusar.
pub(crate) fn dir_refusal(path: &Path) -> Option<IssueKind> {
    // Sem como ler o próprio item, quem for abri-lo relata o erro.
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.is_symlink() {
        return Some(IssueKind::Symlink);
    }
    let parent = path.parent().and_then(|parent| fs::metadata(parent).ok());
    let device = parent.map_or(meta.dev(), |parent| parent.dev());
    is_mounted(path, &meta, device).then_some(IssueKind::OtherDevice)
}

/// O espaço do disco em que uma pasta está.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DiskSpace {
    /// Livre para quem não é administrador.
    pub(crate) available: u64,
    blocks: u64,
    kind: libc::__fsword_t,
    /// Uma cópia dentro dele divide os blocos com a origem.
    pub(crate) clones: bool,
}

impl DiskSpace {
    /// `None` se o disco não diz, como alguns de rede.
    pub(crate) fn of(dir: &Path) -> Option<Self> {
        const BTRFS: libc::__fsword_t = 0x9123_683E;
        const XFS: libc::__fsword_t = 0x5846_5342;
        const BCACHEFS: libc::__fsword_t = 0xCA45_1A4E;
        let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
        // SAFETY: zero é um valor válido para os dois tipos, e o caminho termina em NUL.
        let (space, kind) = unsafe {
            let mut space: libc::statvfs = std::mem::zeroed();
            let mut kind: libc::statfs = std::mem::zeroed();
            if libc::statvfs(path.as_ptr(), &mut space) != 0
                || libc::statfs(path.as_ptr(), &mut kind) != 0
            {
                return None;
            }
            (space, kind.f_type)
        };
        (space.f_blocks > 0).then(|| Self {
            available: space.f_bavail.saturating_mul(space.f_frsize),
            blocks: space.f_blocks,
            kind,
            clones: [BTRFS, XFS, BCACHEFS].contains(&kind),
        })
    }

    /// Igual em todas as montagens de um mesmo disco.
    pub(crate) fn id(&self) -> (libc::__fsword_t, u64) {
        (self.kind, self.blocks)
    }
}

/// Uma pasta já aberta no disco em que `path` vai ficar. A pasta dele pode aceitar
/// arquivos novos e não se deixar ler: aí serve uma acima dela, no mesmo disco.
pub(crate) fn open_disk_of(path: &Path) -> io::Result<fs::File> {
    let parent = path.parent().unwrap_or(path);
    let refused = match fs::File::open(parent) {
        Ok(dir) => return Ok(dir),
        Err(e) => e,
    };
    let device = fs::metadata(parent)?.dev();
    fs::canonicalize(parent)?
        .ancestors()
        .filter_map(|dir| fs::File::open(dir).ok())
        .find(|dir| dir.metadata().is_ok_and(|meta| meta.dev() == device))
        .ok_or(refused)
}

/// Espera o disco de `file` gravar tudo o que já foi escrito nele. Um erro de gravação
/// só aparece aqui se `file` foi aberto antes dela.
pub(crate) fn flush_disk(file: &fs::File) -> io::Result<()> {
    // SAFETY: o descritor fica aberto durante a chamada.
    if unsafe { libc::syncfs(file.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// O que o arquivo ocupa; um arquivo esparso ocupa menos que o tamanho.
pub(crate) fn disk_size(meta: &fs::Metadata) -> u64 {
    meta.len().min(meta.blocks().saturating_mul(512))
}

/// Quanto se libera ao apagar este arquivo: com outros hardlinks, nada.
pub(crate) fn freed_size(meta: &fs::Metadata) -> u64 {
    if meta.is_file() && meta.nlink() == 1 {
        disk_size(meta)
    } else {
        0
    }
}

/// O que há na pasta; o que não puder ser listado vai para `issues`.
pub(crate) fn dir_entries(dir: &Path, issues: &mut Vec<FsIssue>) -> Vec<(OsString, PathBuf)> {
    let mut found = Vec::new();
    match fs::read_dir(dir) {
        Ok(rd) => {
            for item in rd {
                match item {
                    Ok(item) => found.push((item.file_name(), item.path())),
                    Err(e) => issues.push(io_issue(dir, &e)),
                }
            }
        }
        Err(e) => issues.push(io_issue(dir, &e)),
    }
    found
}

/// Abre uma pasta recusando link simbólico.
pub(crate) fn open_dir_nofollow(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

/// Caminho que passa pelo descritor aberto: trocar a pasta por um link no meio
/// da exclusão não desvia o que é apagado.
pub(crate) fn fd_path(handle: &fs::File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", handle.as_raw_fd()))
}

/// Dá ao dono acesso a uma pasta somente leitura que ele pediu para apagar.
pub(crate) fn unlock_dir(path: &Path, meta: &fs::Metadata) {
    let mode = meta.permissions().mode();
    if meta.uid() != current_uid() || mode & 0o700 == 0o700 {
        return;
    }
    // O_PATH abre mesmo sem permissão de leitura, e não segue links.
    let handle = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path);
    if let Ok(handle) = handle {
        let writable = fs::Permissions::from_mode(mode | 0o700);
        // Se falhar, a exclusão relata o erro de permissão.
        let _ = fs::set_permissions(fd_path(&handle), writable);
    }
}
