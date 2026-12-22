//! Pastas do usuário, validadas: HOME, cache, dados e configurações.

use crate::host::is_flatpak;
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Pasta do Cascade dentro do cache e das configurações do usuário.
pub(crate) const APP_FOLDER: &str = "cascade-files";

/// Um HOME vazio ou relativo faria as outras pastas dependerem de onde o app foi
/// aberto; "/" não tem cache nem lixeira, então nada é tocado.
fn valid_home(value: Option<OsString>) -> PathBuf {
    value
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| "/".into())
}

pub(crate) fn home_dir() -> PathBuf {
    valid_home(std::env::var_os("HOME"))
}

/// No Flatpak, XDG_* aponta para dentro do sandbox; a do sistema vem em HOST_XDG_*.
fn xdg_variable(name: &str, in_flatpak: bool) -> String {
    if in_flatpak {
        format!("HOST_{name}")
    } else {
        name.to_string()
    }
}

fn xdg_value(name: &str) -> Option<OsString> {
    std::env::var_os(xdg_variable(name, is_flatpak()))
}

/// XDG_DATA_HOME, o mesmo para o gerenciador e para a Limpeza.
pub(crate) fn data_home() -> PathBuf {
    data_home_from(xdg_value("XDG_DATA_HOME"), &home_dir())
}

fn data_home_from(value: Option<OsString>, home: &Path) -> PathBuf {
    xdg_base(value, home, home.join(".local/share"), |_| true)
}

/// XDG_CACHE_HOME, o mesmo para as prévias e para a Limpeza.
pub(crate) fn cache_home() -> PathBuf {
    cache_home_from(xdg_value("XDG_CACHE_HOME"), &home_dir())
}

fn cache_home_from(value: Option<OsString>, home: &Path) -> PathBuf {
    xdg_base(value, home, home.join(".cache"), looks_like_cache)
}

/// XDG_CONFIG_HOME. No Flatpak é a do sandbox, onde o app guarda o que é seu.
pub(crate) fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home_dir().join(".config"))
}

/// Um arquivo de configuração do Cascade.
pub(crate) fn config_file(name: &str) -> PathBuf {
    config_home().join(APP_FOLDER).join(name)
}

/// Uma pasta de cache fora do padrão precisa dizer no próprio nome que é cache.
/// Um "cache" mais acima não basta: /mnt/cache/Fotos guarda fotos.
pub(crate) fn looks_like_cache(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy().to_lowercase();
        name == "cache"
            || [".cache", "-cache", "_cache"]
                .iter()
                .any(|end| name.ends_with(end))
    })
}

pub(crate) fn resolve(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `path` é o HOME ou uma pasta que o contém, depois de resolver os links?
pub(crate) fn covers(path: &Path, home: &Path) -> bool {
    home.starts_with(path) || resolve(home).starts_with(resolve(path))
}

/// Ignora valor vazio, relativo, com "..", que abrangeria o HOME inteiro ou
/// que `accept` recuse.
fn xdg_base(
    value: Option<OsString>,
    home: &Path,
    fallback: PathBuf,
    accept: fn(&Path) -> bool,
) -> PathBuf {
    value
        .map(PathBuf::from)
        .filter(|path| {
            path.is_absolute()
                && !path.components().any(|part| part == Component::ParentDir)
                && !covers(path, home)
                && accept(&resolve(path))
        })
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use std::os::unix::fs::symlink;

    #[test]
    fn flatpak_reads_the_host_variables() {
        assert_eq!(xdg_variable("XDG_DATA_HOME", false), "XDG_DATA_HOME");
        assert_eq!(xdg_variable("XDG_DATA_HOME", true), "HOST_XDG_DATA_HOME");
        assert_eq!(xdg_variable("XDG_CACHE_HOME", true), "HOST_XDG_CACHE_HOME");
    }

    #[test]
    fn an_empty_or_relative_home_never_makes_paths_relative() {
        for bad in ["", "ana", "./home"] {
            assert_eq!(valid_home(Some(bad.into())), Path::new("/"), "{bad:?}");
        }
        assert_eq!(valid_home(None), Path::new("/"));
        assert_eq!(valid_home(Some("/home/ana".into())), Path::new("/home/ana"));
    }

    #[test]
    fn a_strange_cache_home_is_ignored() {
        let d = TestDir::new("xdg-cache");
        let home = d.join("home/u");
        for dir in [".cache", "Fotos"] {
            fs::create_dir_all(home.join(dir)).unwrap();
        }
        symlink(&home, d.join("home-cache")).unwrap();
        // Nome de cache, mas o destino é uma pasta pessoal.
        symlink(home.join("Fotos"), d.join("my.cache")).unwrap();
        let fallback = home.join(".cache");
        let choose = |value: PathBuf| cache_home_from(Some(value.into()), &home);
        for bad in [
            PathBuf::new(),
            "relative/cache".into(),
            "~/.cache".into(),
            "/".into(),
            d.join("home"),
            home.clone(),
            home.join(".cache/.."),
            home.join("missing/.."),
            d.join("home-cache"),
            d.join("my.cache"),
            home.join("Fotos"),
            home.join(".config"),
            d.join("projects/selective-cache-cleanup"),
            d.join("Fotos-cachecol"),
            d.join("cache/Fotos"),
        ] {
            assert_eq!(choose(bad.clone()), fallback, "{bad:?}");
        }
        for good in ["cache", "my-cache", "my_cache", "x/y.cache", "CACHE"] {
            assert_eq!(choose(d.join(good)), d.join(good));
        }
        assert_eq!(cache_home_from(None, &home), fallback);
    }

    #[test]
    fn a_cache_named_folder_that_covers_home_is_ignored() {
        let d = TestDir::new("xdg-covers");
        let home = d.join("x.cache/u");
        fs::create_dir_all(&home).unwrap();
        let chosen = cache_home_from(Some(d.join("x.cache").into()), &home);
        assert_eq!(chosen, home.join(".cache"));
        assert!(!covers(&d.join("elsewhere"), &home));
    }

    #[test]
    fn data_home_needs_no_special_name() {
        let home = Path::new("/home/ana");
        let chosen = data_home_from(Some("/mnt/dados".into()), home);
        assert_eq!(chosen, Path::new("/mnt/dados"));
        assert_eq!(
            data_home_from(Some("/home".into()), home),
            home.join(".local/share")
        );
    }
}
