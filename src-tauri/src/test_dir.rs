//! Pasta temporária dos testes, apagada mesmo quando o teste falha.

use crate::safe_fs::delete::{ReadOnly, remove};
use std::fs;
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub(crate) struct TestDir(PathBuf);

impl TestDir {
    pub(crate) fn new(name: &str) -> Self {
        Self::inside(&std::env::temp_dir(), name)
    }

    pub(crate) fn inside(parent: &Path, name: &str) -> Self {
        let dir = parent.join(format!("cascade-{name}-{}", std::process::id()));
        let _ = remove(&dir, ReadOnly::Unlock);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Deref for TestDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = remove(&self.0, ReadOnly::Unlock);
    }
}

/// Cria o arquivo, com as pastas que faltarem.
pub(crate) fn write(path: impl AsRef<Path>, size: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![1u8; size]).unwrap();
}

pub(crate) fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

pub(crate) fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}
