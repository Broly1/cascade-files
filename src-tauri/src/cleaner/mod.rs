//! Tela de Limpeza: análise e exclusão de lixeira, caches e temporários.

mod caches;
mod category;
mod icons;
mod measure;
mod root;
mod tmp;

#[cfg(test)]
mod tests;

use crate::models::{CleanerCategory, CleanerPart, CleanerResult, FsIssue, IssueKind};
use crate::paths::{APP_FOLDER, cache_home, config_home, data_home, home_dir};
use crate::safe_fs::delete::Deleted;
use crate::safe_fs::errors::{drop_missing, issue, path_issue};
use crate::safe_fs::fsutil::{current_uid, dir_entries};
use crate::safe_fs::trash::{self, Trash};
use caches::{clean_cache_parts, lossless_id, measure_cache_parts};
use category::Category;
use measure::{Size, Total, measure_entry, measure_system};
use root::{run_as_root, run_root_cleanup};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::SystemTime;
use tmp::{clear_old_user_tmp, old_user_tmp_files};

/// Pastas onde a limpeza atua.
struct Dirs {
    home: PathBuf,
    cache: PathBuf,
    data: PathBuf,
    /// A pasta de configuração do Cascade.
    config: PathBuf,
    var_app: PathBuf,
    tmp: PathBuf,
    /// As Lixeiras dos outros discos.
    elsewhere: Vec<Trash>,
    /// Os de rede que não responderam.
    silent: Vec<PathBuf>,
    /// Raiz das pastas do sistema: "/", ou uma pasta de teste.
    system: PathBuf,
}

impl Dirs {
    fn current() -> Self {
        let home = home_dir();
        let (elsewhere, silent) = trash::elsewhere();
        Self {
            cache: cache_home(),
            data: data_home(),
            config: config_home().join(APP_FOLDER),
            var_app: home.join(".var/app"),
            tmp: "/tmp".into(),
            elsewhere,
            silent,
            system: "/".into(),
            home,
        }
    }

    fn trashes(&self) -> Vec<Trash> {
        let home = Trash::new(self.data.join("Trash"));
        Trash::once(home, self.elsewhere.iter().cloned())
    }

    fn system_dirs(&self, category: Category) -> Vec<PathBuf> {
        let dirs = category.system_dirs().iter();
        dirs.map(|dir| self.system.join(dir)).collect()
    }
}

/// O que a análise de uma categoria achou.
#[derive(Default)]
struct Scanned {
    size: Size,
    parts: Vec<CleanerPart>,
    errors: Vec<FsIssue>,
}

fn build_category(category: Category, scanned: Scanned) -> CleanerCategory {
    CleanerCategory {
        id: category.id().into(),
        by_parts: category.by_parts(),
        upper_bound: category.upper_bound(),
        bytes: scanned.size.bytes,
        item_count: scanned.size.items,
        requires_root: category.root_command().is_some(),
        default_selected: category.default_selected(),
        parts: scanned.parts,
        errors: scanned.errors,
    }
}

/// Identifica o item que está na Lixeira agora, e não só o nome: outro jogado fora
/// depois com o mesmo nome tem outro id. Mover para a Lixeira renova o ctime.
fn trash_id(name: &OsStr, path: &Path) -> String {
    let stamp = fs::symlink_metadata(path)
        .map(|meta| (meta.ino(), meta.ctime(), meta.ctime_nsec()))
        .unwrap_or_default();
    let (inode, seconds, nanos) = stamp;
    format!("{}@{inode}.{seconds}.{nanos}", lossless_id(name))
}

/// Os itens da Lixeira, cada um com o que apagá-lo libera.
fn scan_trash(trashes: &[Trash], silent: &[PathBuf]) -> Scanned {
    let mut scanned = Scanned::default();
    let unheard = silent
        .iter()
        .map(|disk| path_issue(IssueKind::Silent, disk));
    scanned.errors.extend(unheard);
    let mut whole = Total::default();
    let mut items = Vec::new();
    for trash in trashes {
        match trash.refusal() {
            Some(issue) => scanned.errors.push(issue),
            None => items.extend(
                dir_entries(&trash.files(), &mut scanned.errors)
                    .into_iter()
                    .map(|(name, path)| (trash, name, path)),
            ),
        }
    }
    for (trash, name, path) in items {
        let mut errors = Vec::new();
        let mut total = measure_entry(&path, &mut errors);
        // O .trashinfo só sai junto com o item, então um item preso não o conta.
        if errors.is_empty() {
            total.absorb(&measure_entry(&trash.info_of(&name), &mut Vec::new()));
        }
        scanned.errors.extend(errors.iter().cloned());
        scanned.parts.push(CleanerPart {
            id: trash_id(&name, &path),
            name: name.to_string_lossy().to_string(),
            path: path.to_string_lossy().to_string(),
            bytes: total.size().bytes,
            item_count: 1,
            errors,
            locked: false,
        });
        whole.absorb(&total);
    }
    drop_missing(&mut scanned.errors);
    // Itens são o que foi mandado para a lixeira, não cada arquivo dentro.
    scanned.size = Size {
        bytes: whole.size().bytes,
        items: scanned.parts.len() as u64,
    };
    scanned
}

/// Analisa uma categoria; `None` se ela não se aplica a este sistema.
fn scan_category(category: Category, dirs: &Dirs) -> Option<CleanerCategory> {
    let scanned = match category {
        Category::Trash => scan_trash(&dirs.trashes(), &dirs.silent),
        // Só aparece para quem usa ícones personalizados.
        Category::FolderIcons => icons::measure(&dirs.config)?,
        Category::Thumbnails | Category::UserCache | Category::Flatpak => {
            measure_cache_parts(category, dirs)
        }
        Category::UserTmp => {
            let (files, mut errors) =
                old_user_tmp_files(&dirs.tmp, current_uid(), SystemTime::now());
            drop_missing(&mut errors);
            let mut total = Total::default();
            files.iter().for_each(|(_, meta)| total.add(meta));
            Scanned {
                size: total.size(),
                parts: Vec::new(),
                errors,
            }
        }
        Category::Apt | Category::Pacman | Category::Dnf | Category::Logs => {
            let paths = dirs.system_dirs(category);
            if !paths.iter().any(|path| path.is_dir()) {
                return None;
            }
            let (size, errors) = measure_system(category, &paths);
            Scanned {
                size,
                parts: Vec::new(),
                errors,
            }
        }
    };
    Some(build_category(category, scanned))
}

/// Apaga da Lixeira só os itens que a pessoa viu: o que chegou depois fica.
fn clean_trash(trashes: &[Trash], seen: &[String]) -> Deleted {
    if seen.is_empty() {
        // Uma Lixeira recusada não mostra itens para escolher: o motivo é esse.
        if let Some(issue) = trashes.iter().find_map(Trash::refusal) {
            return Deleted::refused(issue);
        }
        let error = issue(IssueKind::NoSelection, Category::Trash.id(), "");
        return Deleted::refused(error);
    }
    let seen: HashSet<&str> = seen.iter().map(String::as_str).collect();
    let mut done = Deleted::default();
    for trash in trashes {
        if let Some(issue) = trash.refusal() {
            done.absorb(Deleted::refused(issue));
            continue;
        }
        let names: Vec<_> = dir_entries(&trash.files(), &mut done.issues)
            .into_iter()
            .filter(|(name, path)| seen.contains(trash_id(name, path).as_str()))
            .map(|(name, _)| name)
            .collect();
        if !names.is_empty() {
            done.absorb(trash.delete(&names));
        }
    }
    done
}

/// Limpa uma categoria que não pede senha.
fn clean_category(category: Category, dirs: &Dirs, selected: &[String]) -> Deleted {
    match category {
        Category::Trash => clean_trash(&dirs.trashes(), selected),
        Category::FolderIcons => icons::clean(&dirs.config),
        Category::UserTmp => clear_old_user_tmp(&dirs.tmp, current_uid(), SystemTime::now()),
        Category::Thumbnails | Category::UserCache | Category::Flatpak => {
            clean_cache_parts(category, dirs, selected)
        }
        Category::Apt | Category::Pacman | Category::Dnf | Category::Logs => {
            unreachable!("{} pede senha e roda em run_root_cleanup", category.id())
        }
    }
}

/// `as_root` pede a senha e roda um script; os testes passam um falso.
fn clean(
    dirs: &Dirs,
    category_ids: &[String],
    selected_parts: &HashMap<String, Vec<String>>,
    as_root: impl FnOnce(&str) -> io::Result<Output>,
) -> CleanerResult {
    let mut categories: Vec<Category> = Vec::new();
    let mut errors = Vec::new();
    for id in category_ids {
        match Category::from_id(id) {
            // Um id repetido contaria o mesmo espaço duas vezes.
            Some(category) if categories.contains(&category) => {}
            Some(category) => categories.push(category),
            None => errors.push(issue(IssueKind::UnknownCategory, id, "")),
        }
    }
    let (with_password, others): (Vec<Category>, Vec<Category>) = categories
        .into_iter()
        .partition(|category| category.root_command().is_some());

    // A senha vem primeiro: sem ela, por desistência ou por falha, nada é apagado.
    let root = run_root_cleanup(&with_password, dirs, as_root);
    errors.extend(root.errors);
    let mut result = CleanerResult {
        freed_bytes: root.freed,
        cleaned_ids: root.cleaned,
        partial_ids: Vec::new(),
        errors,
        notices: root.notices,
        cancelled: root.cancelled,
        stopped: root.stopped,
    };
    if result.stopped {
        return result;
    }

    for category in others {
        let selected = selected_parts.get(category.id()).map(Vec::as_slice);
        let mut done = clean_category(category, dirs, selected.unwrap_or_default());
        drop_missing(&mut done.issues);
        result.freed_bytes = result.freed_bytes.saturating_add(done.freed);
        if done.issues.is_empty() {
            result.cleaned_ids.push(category.id().into());
        } else if done.removed > 0 {
            result.partial_ids.push(category.id().into());
        }
        let (protected, failures): (Vec<FsIssue>, Vec<FsIssue>) =
            done.issues.into_iter().partition(|issue| issue.protective);
        result.notices.extend(protected);
        result.errors.extend(failures);
    }
    result
}

#[tauri::command]
pub async fn scan_cleaner() -> Result<Vec<CleanerCategory>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let dirs = Dirs::current();
        Category::ALL
            .into_iter()
            .filter_map(|category| scan_category(category, &dirs))
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_cleaner(
    category_ids: Vec<String>,
    selected_parts: HashMap<String, Vec<String>>,
) -> Result<CleanerResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clean(
            &Dirs::current(),
            &category_ids,
            &selected_parts,
            run_as_root,
        )
    })
    .await
    .map_err(|e| e.to_string())
}
