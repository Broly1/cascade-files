//! Categorias divididas em partes: miniaturas, ~/.cache e Flatpak.

use super::category::Category;
use super::measure::{Total, measure_dir, measure_entry};
use super::{Dirs, Scanned};
use crate::models::{CleanerPart, FsIssue, IssueKind};
use crate::paths::{APP_FOLDER, covers, looks_like_cache, resolve};
use crate::safe_fs::delete::{Deleted, ReadOnly, clear, remove};
use crate::safe_fs::errors::{drop_missing, issue, path_issue};
use crate::safe_fs::fsutil::{dir_entries, dir_refusal, is_gone, is_symlink};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub(super) struct CachePart {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) path: PathBuf,
}

/// Identificador que nunca é o mesmo para dois nomes de arquivo diferentes.
pub(super) fn lossless_id(name: &OsStr) -> String {
    match name.to_str() {
        Some(text) => text.to_string(),
        // "/" não existe em nome de arquivo, então este id não colide.
        None => name
            .as_bytes()
            .iter()
            .fold("/".to_string(), |id, byte| id + &format!("{byte:02x}")),
    }
}

fn cache_part(name: &OsStr, path: PathBuf) -> CachePart {
    CachePart {
        id: lossless_id(name),
        name: name.to_string_lossy().to_string(),
        path,
    }
}

/// Miniaturas do sistema e prévias do Cascade: têm categoria própria.
const PREVIEW_FOLDERS: [&str; 2] = ["thumbnails", APP_FOLDER];

/// Pastas de ~/.cache que a categoria "Cache de aplicativos" não mostra.
const USER_CACHE_SKIP: &[&str] = &[
    "dconf",
    "fontconfig",
    "mesa_shader_cache",
    "gstreamer-1.0",
    "tracker3",
    "gvfs",
    "ibus",
];

/// Partes de uma categoria de cache e os erros ao listá-las. A análise e a
/// limpeza usam esta mesma lista, então o que a tela mostra é o que é apagado.
pub(super) fn cache_parts(category: Category, dirs: &Dirs) -> (Vec<CachePart>, Vec<FsIssue>) {
    let mut errors = Vec::new();
    // Um ~/.cache que aponte para uma pasta pessoal faria dela um cache.
    let in_cache = matches!(category, Category::Thumbnails | Category::UserCache);
    let personal = covers(&dirs.cache, &dirs.home)
        || (is_symlink(&dirs.cache) && !looks_like_cache(&resolve(&dirs.cache)));
    if in_cache && personal {
        errors.push(path_issue(IssueKind::Symlink, &dirs.cache));
        return (Vec::new(), errors);
    }
    // Já um ~/.var/app que aponte para Documentos faria de cada pasta um app.
    // Levado inteiro para outro disco, o caminho real ainda termina em .var/app.
    if category == Category::Flatpak && !resolve(&dirs.var_app).ends_with(".var/app") {
        errors.push(path_issue(IssueKind::Symlink, &dirs.var_app));
        return (Vec::new(), errors);
    }
    let parts = match category {
        Category::Thumbnails => PREVIEW_FOLDERS
            .iter()
            .map(|name| cache_part(name.as_ref(), dirs.cache.join(name)))
            .collect(),
        Category::UserCache => dir_entries(&dirs.cache, &mut errors)
            .into_iter()
            .filter(|(name, _)| {
                let mut skipped = PREVIEW_FOLDERS.iter().chain(USER_CACHE_SKIP);
                !skipped.any(|&skip| name == skip)
            })
            .map(|(name, path)| cache_part(&name, path))
            .collect(),
        Category::Flatpak => dir_entries(&dirs.var_app, &mut errors)
            .into_iter()
            .map(|(name, app_dir)| cache_part(&name, app_dir.join("cache")))
            .filter(|part| match fs::symlink_metadata(&part.path) {
                Ok(m) => m.is_dir() || m.is_symlink(),
                // Sem cache/, ou um arquivo solto em ~/.var/app: não é parte.
                // Outras falhas ficam na lista, para serem mostradas.
                Err(e) => !matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)),
            })
            .collect(),
        Category::Trash
        | Category::UserTmp
        | Category::FolderIcons
        | Category::Apt
        | Category::Pacman
        | Category::Dnf
        | Category::Logs => Vec::new(),
    };
    (parts, errors)
}

/// Motivo para não tocar na parte, se houver.
fn lock_reason(category: Category, path: &Path) -> Option<IssueKind> {
    if category == Category::Flatpak && path.parent().is_some_and(is_symlink) {
        return Some(IssueKind::Symlink);
    }
    // Quando a entrada inteira sai, de um link sai só o próprio link.
    dir_refusal(path).filter(|kind| *kind != IssueKind::Symlink || !category.removes_whole_entry())
}

/// Mede cada parte e ordena da maior para a menor.
pub(super) fn measure_cache_parts(category: Category, dirs: &Dirs) -> Scanned {
    let (found, mut listing_errors) = cache_parts(category, dirs);
    drop_missing(&mut listing_errors);
    let mut parts = Vec::new();
    let mut whole = Total::default();
    for part in found.into_iter().filter(|part| !is_gone(&part.path)) {
        let locked = lock_reason(category, &part.path);
        let mut errors = Vec::new();
        let total = match locked {
            Some(kind) => {
                errors.push(path_issue(kind, &part.path));
                Total::default()
            }
            None if category.removes_whole_entry() => measure_entry(&part.path, &mut errors),
            None => measure_dir(&part.path, &mut errors),
        };
        let size = total.size();
        // Em ~/.cache até pasta vazia é apagada, então todas aparecem.
        if !category.removes_whole_entry() && size.items == 0 && errors.is_empty() {
            continue;
        }
        whole.absorb(&total);
        parts.push(CleanerPart {
            id: part.id,
            name: part.name,
            path: part.path.to_string_lossy().to_string(),
            bytes: size.bytes,
            item_count: size.items,
            errors,
            locked: locked.is_some(),
        });
    }
    parts.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    Scanned {
        size: whole.size(),
        parts,
        errors: listing_errors,
    }
}

/// Apaga só as partes marcadas. Os ids vindos da interface servem apenas de
/// filtro: nunca são usados para montar um caminho.
pub(super) fn clean_cache_parts(category: Category, dirs: &Dirs, selected: &[String]) -> Deleted {
    if selected.is_empty() {
        return Deleted::refused(issue(IssueKind::NoSelection, category.id(), ""));
    }
    let (parts, issues) = cache_parts(category, dirs);
    let mut done = Deleted {
        issues,
        ..Deleted::default()
    };
    // Uma parte que sumiu desde a análise não é falha: já não há o que apagar.
    for part in parts.iter().filter(|part| selected.contains(&part.id)) {
        done.absorb(match lock_reason(category, &part.path) {
            Some(kind) => Deleted::refused(path_issue(kind, &part.path)),
            None if category.removes_whole_entry() => remove(&part.path, ReadOnly::Keep),
            None => clear(&part.path, ReadOnly::Keep),
        });
    }
    done
}
