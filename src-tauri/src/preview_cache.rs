//! Pasta das prévias geradas pelo Cascade. São cópias de arquivos que podem ser
//! privados; a Limpeza as apaga em "Miniaturas e prévias".

use crate::paths::{APP_FOLDER, cache_home};
use crate::safe_fs::fsutil::{current_uid, dir_entries, fd_path, open_dir_nofollow};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Como começam os nomes das prévias. Nada além delas é apagado.
const PREFIXES: [&str; 4] = ["pdf_", "vid_", "psd_", "thumb_"];

fn is_preview(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| PREFIXES.iter().any(|prefix| name.starts_with(prefix)))
}

/// A pasta das prévias, só do dono; se não puder ser assim, não há prévia.
pub(crate) fn preview_cache_dir() -> Result<PathBuf, String> {
    let app = cache_home().join(APP_FOLDER);
    let dir = app.join("previews");
    private_dir(&app)
        .and_then(|()| private_dir(&dir))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Cria a pasta, ou confere a que existe: precisa ser nossa e não ser um link.
fn private_dir(dir: &Path) -> io::Result<()> {
    let created = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir);
    let handle = open_dir_nofollow(dir).map_err(|e| created.err().unwrap_or(e))?;
    let meta = handle.metadata()?;
    if meta.uid() != current_uid() {
        return Err(io::Error::from_raw_os_error(libc::EPERM));
    }
    // A pasta pode já existir, com permissões mais abertas.
    if meta.permissions().mode() & 0o777 != 0o700 {
        handle.set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Até a versão 0.3.0 as prévias ficavam em /tmp, legíveis por outros usuários.
pub(crate) fn remove_old_preview_cache() {
    remove_own_previews(Path::new("/tmp/cascade-preview-cache"));
}

/// Apaga só as nossas prévias. A pasta pode ser de outro usuário, que a criou antes:
/// tudo passa pelo descritor aberto, então trocá-la por um link não desvia nada.
fn remove_own_previews(old: &Path) {
    let Ok(handle) = open_dir_nofollow(old) else {
        return;
    };
    for (name, path) in dir_entries(&fd_path(&handle), &mut Vec::new()) {
        let mine = fs::symlink_metadata(&path)
            .is_ok_and(|meta| meta.is_file() && meta.uid() == current_uid());
        if mine && is_preview(&name) {
            let _ = fs::remove_file(&path);
        }
    }
    // Só sai se for nossa e tiver ficado vazia.
    let _ = fs::remove_dir(old);
}

/// Mantém as `keep` prévias mais recentes.
pub(crate) fn prune_cache(dir: &Path, keep: usize) {
    let mut files: Vec<(SystemTime, PathBuf)> = dir_entries(dir, &mut Vec::new())
        .into_iter()
        .filter(|(name, _)| is_preview(name))
        .filter_map(|(_, path)| {
            let modified = fs::symlink_metadata(&path).ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect();
    files.sort();
    let extra = files.len().saturating_sub(keep);
    for (_, path) in files.iter().take(extra) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::{TestDir, chmod, mode_of, write};
    use std::os::unix::fs::symlink;

    #[test]
    fn previews_are_private() {
        let d = TestDir::new("private");
        let dir = d.join("app/previews");
        private_dir(&dir).unwrap();
        assert_eq!((mode_of(&d.join("app")), mode_of(&dir)), (0o700, 0o700));
        chmod(&dir, 0o755);
        private_dir(&dir).unwrap();
        assert_eq!(mode_of(&dir), 0o700);
    }

    #[test]
    fn a_linked_or_foreign_preview_folder_is_refused() {
        let d = TestDir::new("private-link");
        write(d.join("documents/thesis"), 4);
        chmod(&d.join("documents"), 0o755);
        symlink(d.join("documents"), d.join("previews")).unwrap();
        assert!(private_dir(&d.join("previews")).is_err());
        assert_eq!(mode_of(&d.join("documents")), 0o755);
        // De outro usuário: "/" é do root. Rodando como root, a premissa não vale.
        if current_uid() != 0 {
            assert!(private_dir(Path::new("/")).is_err());
        }
    }

    #[test]
    fn pruning_touches_only_previews() {
        let d = TestDir::new("prune");
        for name in [
            "thumb_1.png",
            "pdf_2.png",
            "vid_3.jpg",
            "psd_4.png",
            "notes.txt",
        ] {
            write(d.join(name), 1);
        }
        prune_cache(&d, 1);
        assert!(d.join("notes.txt").exists());
        assert_eq!(fs::read_dir(&*d).unwrap().count(), 2);
    }

    #[test]
    fn only_our_old_previews_are_removed() {
        let d = TestDir::new("old-previews");
        let old = d.join("old");
        write(d.join("documents/thumb_thesis.png"), 4);
        write(old.join("thumb_1.png"), 4);
        write(old.join("notes.txt"), 4);
        symlink(d.join("documents/thumb_thesis.png"), old.join("vid_2.jpg")).unwrap();
        remove_own_previews(&old);
        assert!(!old.join("thumb_1.png").exists() && old.join("notes.txt").exists());

        fs::remove_file(old.join("notes.txt")).unwrap();
        fs::remove_file(old.join("vid_2.jpg")).unwrap();
        remove_own_previews(&old);
        assert!(!old.exists());

        symlink(d.join("documents"), &old).unwrap();
        remove_own_previews(&old);
        assert!(d.join("documents/thumb_thesis.png").exists());
    }
}
