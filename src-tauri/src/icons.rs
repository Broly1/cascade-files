//! Follows the desktop's icon theme.
//!
//! Each desktop keeps its icon theme in a different place, and GTK only sees
//! some of them (COSMIC, for one, leaves GTK on Adwaita). We read the right
//! setting for the running desktop, point GTK's icon theme at it, and resolve
//! named icons (folders, places, drives) from it for the sidebar and views.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::paths::home_dir;

/// `[Icons] Theme=` from kdeglobals.
fn parse_kde_icon_theme(content: &str) -> Option<String> {
    let mut section = String::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        if section == "icons"
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == "Theme"
        {
            return clean_theme_name(v);
        }
    }
    None
}

/// `[General] icon_theme=` from LXQt's lxqt.conf.
fn parse_lxqt_icon_theme(content: &str) -> Option<String> {
    let mut section = String::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        if section == "general"
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == "icon_theme"
        {
            return clean_theme_name(v);
        }
    }
    None
}

/// `gtk-icon-theme-name=` from gtk-3.0/settings.ini.
fn parse_gtk_settings_icon_theme(content: &str) -> Option<String> {
    content.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == "gtk-icon-theme-name")
            .then(|| clean_theme_name(v))
            .flatten()
    })
}

/// `<property name="IconThemeName" type="string" value="..."/>` from XFCE's xsettings.xml.
fn parse_xfce_xsettings_icon_theme(xml: &str) -> Option<String> {
    let at = xml.find("name=\"IconThemeName\"")?;
    let rest = &xml[at..];
    let tag_end = rest.find('>')?;
    let tag = &rest[..tag_end];
    let v = tag.find("value=\"")? + "value=\"".len();
    let end = v + tag[v..].find('"')?;
    clean_theme_name(&tag[v..end])
}

/// Trims quotes (gsettings / COSMIC RON strings) and rejects path tricks.
pub(crate) fn clean_theme_name(raw: &str) -> Option<String> {
    let name = raw.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    let ok = !name.is_empty()
        && name.len() <= 100
        && !name.contains('/')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control());
    ok.then(|| name.to_string())
}

/// Directories that may hold icon themes, in GTK's search order, plus the
/// host's when running in a Flatpak sandbox.
fn icon_theme_bases() -> Vec<PathBuf> {
    let home = home_dir();
    let data_home = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".local/share"));
    let mut bases = vec![data_home.join("icons"), home.join(".icons")];
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    bases.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("icons")),
    );
    for extra in [
        "/usr/share/icons",
        "/run/host/share/icons",
        "/run/host/usr/share/icons",
    ] {
        bases.push(PathBuf::from(extra));
    }
    bases.dedup();
    bases
}

fn icon_theme_installed(name: &str) -> bool {
    icon_theme_bases()
        .iter()
        .any(|b| b.join(name).join("index.theme").is_file())
}

#[cfg(target_os = "linux")]
fn read_xfconf_icon_theme() -> Option<String> {
    let out = crate::host::host_command("xfconf-query")
        .args(["-c", "xsettings", "-p", "/Net/IconThemeName"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    clean_theme_name(&String::from_utf8_lossy(&out.stdout))
}

/// The running desktop's icon theme, if it is set and installed.
pub fn detect_icon_theme() -> Option<String> {
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
    #[cfg(target_os = "linux")]
    {
        use crate::system::read_gsetting;
        let home = home_dir();
        let read = |p: PathBuf| fs::read_to_string(p).ok();
        let gtk_ini = || {
            read(home.join(".config/gtk-3.0/settings.ini"))
                .as_deref()
                .and_then(parse_gtk_settings_icon_theme)
        };
        let gsetting = |schema: &str| {
            read_gsetting(schema, "icon-theme")
                .as_deref()
                .and_then(clean_theme_name)
        };

        let candidates: Vec<Option<String>> = match crate::system::detect_desktop() {
            "cosmic" => vec![
                read(home.join(".config/cosmic/com.system76.CosmicTk/v1/icon_theme"))
                    .as_deref()
                    .and_then(clean_theme_name),
                read(PathBuf::from(
                    "/usr/share/cosmic/com.system76.CosmicTk/v1/icon_theme",
                ))
                .as_deref()
                .and_then(clean_theme_name),
                Some("Cosmic".into()), // COSMIC's built-in default
            ],
            "kde" => vec![
                read(home.join(".config/kdeglobals"))
                    .as_deref()
                    .and_then(parse_kde_icon_theme),
                gtk_ini(), // Plasma syncs its theme here for GTK apps
                Some("breeze".into()),
            ],
            "xfce" => vec![
                read_xfconf_icon_theme(),
                read(home.join(".config/xfce4/xfconf/xfce-perchannel-xml/xsettings.xml"))
                    .as_deref()
                    .and_then(parse_xfce_xsettings_icon_theme),
                gtk_ini(),
            ],
            "cinnamon" => vec![gsetting("org.cinnamon.desktop.interface"), gtk_ini()],
            "mate" => vec![gsetting("org.mate.interface"), gtk_ini()],
            // LXQt: the user's lxqt.conf, then the distribution's default.
            "lxqt" => vec![
                read(home.join(".config/lxqt/lxqt.conf"))
                    .as_deref()
                    .and_then(parse_lxqt_icon_theme),
                read(PathBuf::from("/usr/share/lxqt/lxqt.conf"))
                    .as_deref()
                    .and_then(parse_lxqt_icon_theme),
                gtk_ini(),
            ],
            _ => vec![gsetting("org.gnome.desktop.interface"), gtk_ini()],
        };
        candidates
            .into_iter()
            .flatten()
            .find(|name| icon_theme_installed(name))
    }
}

#[cfg(target_os = "linux")]
mod gtk_side {
    use super::*;
    use gtk::prelude::*;
    use std::sync::{Mutex, Once, OnceLock};

    static NAMED_ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    static SEARCH_PATHS: Once = Once::new();

    fn clear_named_cache() {
        if let Some(cache) = NAMED_ICON_CACHE.get()
            && let Ok(mut g) = cache.lock()
        {
            g.clear();
        }
    }

    /// GTK already searches the XDG data dirs; in a Flatpak, also look at the
    /// host's themes so the user's icon theme is found there too.
    fn ensure_search_paths() {
        SEARCH_PATHS.call_once(|| {
            if !crate::host::is_flatpak() {
                return;
            }
            let Some(theme) = gtk::IconTheme::default() else {
                return;
            };
            let home = home_dir();
            for base in [
                PathBuf::from("/run/host/share/icons"),
                PathBuf::from("/run/host/usr/share/icons"),
                home.join(".local/share/icons"),
                home.join(".icons"),
            ] {
                if base.is_dir() {
                    theme.append_search_path(&base);
                }
            }
        });
    }

    /// The icon theme Cascade's cached icons come from.
    static LOADED_THEME: Mutex<Option<String>> = Mutex::new(None);

    /// Points GTK at the desktop's icon theme (main thread) and drops cached
    /// icons when it changes. On X11 desktops GTK may already have switched by
    /// itself (XSETTINGS), so the caches are compared with the theme they were
    /// filled from, not with GTK's current setting.
    pub fn apply_icon_theme(app: &tauri::AppHandle, name: Option<String>) {
        let Some(name) = name else { return };
        let _ = app.run_on_main_thread(move || {
            ensure_search_paths();
            let Some(settings) = gtk::Settings::default() else {
                return;
            };
            if settings.gtk_icon_theme_name().as_deref() != Some(name.as_str()) {
                settings.set_gtk_icon_theme_name(Some(&name));
            }
            let Ok(mut loaded) = LOADED_THEME.lock() else {
                return;
            };
            if loaded.as_deref() != Some(name.as_str()) {
                crate::system::clear_mime_icon_cache();
                clear_named_cache();
                *loaded = Some(name);
            }
        });
    }

    fn data_url_for(info: &gtk::IconInfo) -> Option<String> {
        if let Some(path) = info.filename() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            let mime = match ext.as_deref() {
                Some("svg") => Some("image/svg+xml"),
                Some("png") => Some("image/png"),
                _ => None,
            };
            if let (Some(mime), Ok(bytes)) = (mime, fs::read(&path)) {
                return Some(format!(
                    "data:{mime};base64,{}",
                    crate::system::base64_encode(&bytes)
                ));
            }
        }
        // Compressed SVG, XPM or built-in icons: let GTK rasterize them.
        let pixbuf = info.load_icon().ok()?;
        let png = pixbuf.save_to_bufferv("png", &[]).ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            crate::system::base64_encode(&png)
        ))
    }

    pub fn resolve(names: Vec<String>) -> HashMap<String, String> {
        ensure_search_paths();
        let cache = NAMED_ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut out = HashMap::new();
        let Some(theme) = gtk::IconTheme::default() else {
            return out;
        };
        let mut guard = match cache.lock() {
            Ok(g) => g,
            Err(_) => return out,
        };
        for name in names {
            let url = guard
                .entry(name.clone())
                .or_insert_with(|| {
                    // Large size: SVG themes return the scalable file, PNG
                    // themes their biggest bitmap, sharp at every zoom level.
                    theme
                        .lookup_icon(&name, 256, gtk::IconLookupFlags::empty())
                        .as_ref()
                        .and_then(data_url_for)
                })
                .clone();
            if let Some(url) = url {
                out.insert(name, url);
            }
        }
        out
    }
}

#[cfg(target_os = "linux")]
pub use gtk_side::apply_icon_theme;

fn valid_icon_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Resolves icon names (e.g. `folder-documents`) in the current icon theme
/// to data URLs. Names the theme lacks are left out.
#[tauri::command]
pub async fn resolve_named_icons(
    app: tauri::AppHandle,
    names: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let names: Vec<String> = names
        .into_iter()
        .filter(|n| valid_icon_name(n))
        .take(64)
        .collect();
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(gtk_side::resolve(names));
        })
        .map_err(|e| e.to_string())?;
        tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or_default())
            .await
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, names);
        Ok(HashMap::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_icon_theme_settings() {
        assert_eq!(
            parse_kde_icon_theme("[General]\nfoo=1\n[Icons]\nTheme=Papirus-Dark\n"),
            Some("Papirus-Dark".into())
        );
        assert_eq!(parse_kde_icon_theme("[General]\nTheme=nope\n"), None);
        assert_eq!(
            parse_gtk_settings_icon_theme("[Settings]\ngtk-icon-theme-name=breeze-dark\n"),
            Some("breeze-dark".into())
        );
        let xml = r#"<channel name="xsettings" version="1.0">
  <property name="Net" type="empty">
    <property name="ThemeName" type="string" value="Greybird"/>
    <property name="IconThemeName" type="string" value="elementary-xfce-dark"/>
  </property></channel>"#;
        assert_eq!(
            parse_xfce_xsettings_icon_theme(xml),
            Some("elementary-xfce-dark".into())
        );
        assert_eq!(
            clean_theme_name("'Mint-Y-Aqua'\n"),
            Some("Mint-Y-Aqua".into())
        );
        assert_eq!(clean_theme_name("\"Cosmic\""), Some("Cosmic".into()));
        assert_eq!(clean_theme_name("../../etc"), None);
        assert_eq!(clean_theme_name("  "), None);
    }

    #[test]
    fn validates_icon_names() {
        assert!(valid_icon_name("folder-documents"));
        assert!(valid_icon_name("user-trash-full"));
        assert!(!valid_icon_name("../folder"));
        assert!(!valid_icon_name(""));
    }
}
