//! Imagens dos ícones personalizados de pasta e o índice que aponta para elas.

use super::Scanned;
use super::measure::{Total, measure_entry};
use crate::safe_fs::delete::{Deleted, ReadOnly, clear, remove};
use crate::safe_fs::errors::drop_missing;
use crate::safe_fs::fsutil::dir_entries;
use std::path::Path;

const IMAGES: &str = "folder-icons";
const INDEX: &str = "folder-icons.json";

/// `None` quando não há imagem nenhuma para apagar.
pub(super) fn measure(config: &Path) -> Option<Scanned> {
    let mut errors = Vec::new();
    let mut total = Total::default();
    let images = dir_entries(&config.join(IMAGES), &mut errors);
    for (_, path) in &images {
        total.absorb(&measure_entry(path, &mut errors));
    }
    drop_missing(&mut errors);
    (!images.is_empty() || !errors.is_empty()).then(|| Scanned {
        size: total.size(),
        parts: Vec::new(),
        errors,
    })
}

/// Apaga as imagens. O índice só sai se alguma saiu, ou se não sobrou nenhuma:
/// sem elas, as pastas voltam ao ícone padrão.
pub(super) fn clean(config: &Path) -> Deleted {
    let mut done = clear(&config.join(IMAGES), ReadOnly::Keep);
    if done.removed > 0 || done.issues.is_empty() {
        let index = remove(&config.join(INDEX), ReadOnly::Keep);
        done.issues.extend(index.issues);
    }
    done
}
