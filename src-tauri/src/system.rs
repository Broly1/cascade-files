use crate::fs_ops::{entry_from_path, home_dir, sort_entries, RECENT_PATH, TRASH_PATH};
use crate::models::{
    AppCandidate, CleanerCategory, CleanerResult, DriveInfo, DriveStorageReport, FileEntry, FolderIcon,
    InitialTarget, NetworkMount, SidebarPlace, StorageCategory, SystemClipboardData,
    SystemPreferences, TagDef, TagsStore, UpdateInfo, WindowControlAssetSet, WindowControlsAssets,
    WindowControlsDotColors, WindowControlsTheme,
};
use serde_json::Value;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(target_os = "linux")]
use std::sync::{Mutex, OnceLock};

pub(crate) fn is_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists()
}

const APPIMAGE_SANITIZE_ENV_VARS: &[&str] = &[
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "GIO_EXTRA_MODULES",
    "GIO_MODULE_DIR",
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GSETTINGS_SCHEMA_DIR",
    "QT_PLUGIN_PATH",
    "QML2_IMPORT_PATH",
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SCANNER",
];

fn sanitize_appimage_env(cmd: &mut Command) {
    for var in APPIMAGE_SANITIZE_ENV_VARS {
        cmd.env_remove(var);
    }
    if let Ok(orig) = std::env::var("APPIMAGE_ORIG_LD_LIBRARY_PATH") {
        if !orig.is_empty() {
            cmd.env("LD_LIBRARY_PATH", orig);
        }
    }
}

pub(crate) fn host_command(program: &str) -> Command {
    if is_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.arg("--host").arg(program);
        c
    } else {
        let mut c = Command::new(program);
        if std::env::var_os("APPIMAGE").is_some() {
            sanitize_appimage_env(&mut c);
        }
        c
    }
}

fn host_has_bin(program: &str) -> bool {
    host_command("sh")
        .args(["-c", "command -v \"$1\" >/dev/null 2>&1", "_", program])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn parse_user_dirs(home: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let cfg = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".config"))
        .join("user-dirs.dirs");
    let Ok(content) = fs::read_to_string(cfg) else {
        return map;
    };
    let home_str = home.to_string_lossy();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            let clean = v.trim().trim_matches('"');
            let resolved = if let Some(rest) = clean.strip_prefix("$HOME") {
                format!("{home_str}{rest}")
            } else {
                clean.to_string()
            };
            if !resolved.is_empty() {
                map.insert(k.trim().to_string(), resolved);
            }
        }
    }
    map
}

/// An XDG user folder, or `None` when the user turned it off (set it to the
/// home folder itself, as the XDG spec allows; file managers then hide it).
/// A folder that is not configured at all is the usual `~/<fallback>`:
/// `xdg-user-dir` answers the home folder for those, which would make the
/// place a second Home.
fn xdg_dir(
    dirs_map: &HashMap<String, String>,
    key: &str,
    name: &str,
    fallback: &str,
) -> Option<String> {
    let home = home_dir();
    let is_home = |p: &str| Path::new(p.trim_end_matches('/')) == home.as_path() || p == "/";
    if let Some(p) = dirs_map.get(key) {
        return (!is_home(p)).then(|| p.clone());
    }
    let fallback = || home.join(fallback).to_string_lossy().to_string();
    let found = host_command("xdg-user-dir")
        .arg(name)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty() && !is_home(s));
    Some(found.unwrap_or_else(fallback))
}

/// XDG user folders (localized paths from user-dirs.dirs) → freedesktop icon
/// names, so special folders get their themed icons in every view.
#[tauri::command]
pub async fn get_special_folders() -> Result<HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = home_dir();
        let map = parse_user_dirs(&home);
        let mut out = HashMap::new();
        out.insert(home.to_string_lossy().to_string(), "user-home".to_string());
        for (key, fallback, icon) in [
            ("XDG_DESKTOP_DIR", "Desktop", "user-desktop"),
            ("XDG_DOCUMENTS_DIR", "Documents", "folder-documents"),
            ("XDG_DOWNLOAD_DIR", "Downloads", "folder-download"),
            ("XDG_MUSIC_DIR", "Music", "folder-music"),
            ("XDG_PICTURES_DIR", "Pictures", "folder-pictures"),
            ("XDG_VIDEOS_DIR", "Videos", "folder-videos"),
            ("XDG_TEMPLATES_DIR", "Templates", "folder-templates"),
            ("XDG_PUBLICSHARE_DIR", "Public", "folder-publicshare"),
        ] {
            let path = map
                .get(key)
                .cloned()
                .unwrap_or_else(|| home.join(fallback).to_string_lossy().to_string());
            // A disabled XDG dir points at $HOME itself: keep the home icon.
            if Path::new(&path) != home.as_path() {
                out.insert(path, icon.to_string());
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_sidebar_places() -> Result<Vec<SidebarPlace>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = home_dir();
        let map = parse_user_dirs(&home);
        let p = |id: &str, name: &str, path: String, icon: &str, kind: &str| SidebarPlace {
            id: id.into(),
            name: name.into(),
            path,
            icon: icon.into(),
            kind: kind.into(),
        };
        let user = |id: &str, name: &str, key: &str, xdg: &str, fallback: &str, icon: &str| {
            xdg_dir(&map, key, xdg, fallback).map(|path| p(id, name, path, icon, "standard"))
        };
        Ok([
            Some(p("home", "Pasta pessoal", home.to_string_lossy().to_string(), "home", "standard")),
            Some(p("recent", "Recentes", RECENT_PATH.into(), "clock", "recent")),
            user("documents", "Documentos", "XDG_DOCUMENTS_DIR", "DOCUMENTS", "Documents", "file-text"),
            user("pictures", "Imagens", "XDG_PICTURES_DIR", "PICTURES", "Pictures", "image"),
            user("music", "Músicas", "XDG_MUSIC_DIR", "MUSIC", "Music", "music"),
            user("videos", "Vídeos", "XDG_VIDEOS_DIR", "VIDEOS", "Videos", "film"),
            user("downloads", "Downloads", "XDG_DOWNLOAD_DIR", "DOWNLOAD", "Downloads", "download"),
            Some(p("trash", "Lixeira", TRASH_PATH.into(), "trash", "trash")),
        ]
        .into_iter()
        .flatten()
        .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn walk_lsblk(nodes: &[Value], out: &mut Vec<Value>) {
    for n in nodes {
        out.push(n.clone());
        if let Some(c) = n.get("children").and_then(|c| c.as_array()) {
            walk_lsblk(c, out);
        }
    }
}

fn jstr(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn jbool(v: &Value, k: &str) -> bool {
    match v.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "1" || s == "true",
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        _ => false,
    }
}

fn jnum(v: &Value, k: &str) -> u64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

#[tauri::command]
pub async fn list_drives() -> Result<Vec<DriveInfo>, String> {
    tauri::async_runtime::spawn_blocking(list_drives_sync)
        .await
        .map_err(|e| e.to_string())?
}

fn list_drives_sync() -> Result<Vec<DriveInfo>, String> {
    let out = host_command("lsblk")
        .args(["-J", "-b", "-o", "NAME,LABEL,MOUNTPOINT,SIZE,RM,HOTPLUG,FSTYPE,TYPE"])
        .output()
        .map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let mut flat = Vec::new();
    if let Some(a) = json.get("blockdevices").and_then(|b| b.as_array()) {
        walk_lsblk(a, &mut flat);
    }

    let df = Command::new("df")
        .args(["-B1", "--output=target,size,used,avail"])
        .output()
        .map_err(|e| e.to_string())?;
    let mut usage: HashMap<String, (u64, u64, u64)> = HashMap::new();
    for line in String::from_utf8_lossy(&df.stdout).lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let n = parts.len();
            let target = parts[..n - 3].join(" ");
            let nums: Vec<u64> = parts[n - 3..].iter().map(|v| v.parse().unwrap_or(0)).collect();
            usage.insert(target, (nums[0], nums[1], nums[2]));
        }
    }

    let mut drives = Vec::new();
    for n in flat {
        let mp = jstr(&n, "mountpoint");
        let fs_type = jstr(&n, "fstype");
        if mp.is_empty()
            || mp.starts_with("/boot")
            || mp.starts_with("/snap")
            || mp.starts_with("/var/snap")
            || fs_type == "squashfs"
            || fs_type == "swap"
            || mp == "[SWAP]"
        {
            continue;
        }
        let (total, used, avail) = usage
            .get(&mp)
            .copied()
            .unwrap_or((jnum(&n, "size"), 0, jnum(&n, "size")));
        let label = jstr(&n, "label");
        let display = if mp == "/" {
            "Sistema de Arquivos".to_string()
        } else if !label.is_empty() {
            label.clone()
        } else {
            mp.rsplit('/').next().unwrap_or(&mp).to_string()
        };
        drives.push(DriveInfo {
            name: display,
            label,
            removable: jbool(&n, "rm")
                || jbool(&n, "hotplug")
                || mp.starts_with("/media/")
                || mp.starts_with("/run/media/"),
            device: format!("/dev/{}", jstr(&n, "name")),
            mount_point: mp,
            fs_type,
            total_bytes: total,
            used_bytes: used,
            avail_bytes: avail,
        });
    }
    Ok(drives)
}

#[tauri::command]
pub async fn eject_drive(mount_point: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ok = |args: &[&str]| {
            host_command("gio")
                .args(args)
                .arg(&mount_point)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if ok(&["mount", "-e"]) || ok(&["mount", "-u"]) {
            Ok(())
        } else {
            Err("Não foi possível ejetar o dispositivo.".into())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_network_mounts() -> Result<Vec<NetworkMount>, String> {
    tauri::async_runtime::spawn_blocking(list_network_mounts_sync)
        .await
        .map_err(|e| e.to_string())?
}

fn list_network_mounts_sync() -> Result<Vec<NetworkMount>, String> {
    let mut out = Vec::new();
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let gvfs = PathBuf::from(&runtime).join("gvfs");
    if let Ok(rd) = fs::read_dir(&gvfs) {
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            let protocol = if name.starts_with("smb-share") {
                "SMB"
            } else if name.starts_with("sftp") {
                "SFTP"
            } else if name.starts_with("nfs") {
                "NFS"
            } else {
                "Rede"
            };
            out.push(NetworkMount {
                name: name.clone(),
                path: item.path().to_string_lossy().to_string(),
                protocol: protocol.into(),
            });
        }
    }
    if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 {
                let protocol = match p[2] {
                    "cifs" => "SMB",
                    "nfs" | "nfs4" => "NFS",
                    "fuse.sshfs" => "SFTP",
                    _ => continue,
                };
                let path = p[1].replace("\\040", " ");
                out.push(NetworkMount {
                    name: path.rsplit('/').next().unwrap_or(&path).to_string(),
                    path,
                    protocol: protocol.into(),
                });
            }
        }
    }
    Ok(out)
}

fn spawn_detached(cmd: &str, args: &[&str]) -> Result<(), String> {
    host_command(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Falha ao executar {cmd}: {e}"))
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    spawn_detached("xdg-open", &[&path])
}

fn desktop_dirs() -> Vec<PathBuf> {
    let home = home_dir();
    vec![
        PathBuf::from("/usr/share/applications"),
        home.join(".local/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
    ]
}

fn desktop_field(content: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    let mut in_entry = false;
    for line in content.lines() {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if in_entry {
            if let Some(v) = line.strip_prefix(&prefix) {
                return Some(v.to_string());
            }
        }
    }
    None
}

pub fn parse_gio_mime_ids(stdout: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for line in stdout.lines() {
        let token = line.rsplit(':').next().unwrap_or(line).trim();
        if token.ends_with(".desktop") && !token.contains(char::is_whitespace) && !ids.iter().any(|i| i == token) {
            ids.push(token.to_string());
        }
    }
    ids
}

#[tauri::command]
pub async fn list_open_with_apps(path: String) -> Result<Vec<AppCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || list_open_with_apps_sync(path))
        .await
        .map_err(|e| e.to_string())?
}

fn list_open_with_apps_sync(path: String) -> Result<Vec<AppCandidate>, String> {
    let info = host_command("gio")
        .args(["info", "-a", "standard::content-type", "--", &path])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&info.stdout);
    let mime = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("standard::content-type:"))
        .map(|s| s.trim().to_string())
        .ok_or("Tipo MIME desconhecido.")?;
    let apps = host_command("gio")
        .args(["mime", &mime])
        .output()
        .map_err(|e| e.to_string())?;
    let ids = parse_gio_mime_ids(&String::from_utf8_lossy(&apps.stdout));
    let mut out = Vec::new();
    for id in ids {
        for dir in desktop_dirs() {
            let f = dir.join(&id);
            if let Ok(c) = fs::read_to_string(&f) {
                out.push(AppCandidate {
                    name: desktop_field(&c, "Name").unwrap_or_else(|| id.clone()),
                    exec: desktop_field(&c, "Exec").unwrap_or_default(),
                    desktop_id: id.clone(),
                });
                break;
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn open_path_with(path: String, desktop_id: String) -> Result<(), String> {
    let id = desktop_id.trim_end_matches(".desktop");
    spawn_detached("gtk-launch", &[id, &path])
}

fn pinned_file() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_dir().join(".config"));
    base.join("cascade-files/pinned.json")
}

#[tauri::command]
pub fn get_pinned_paths() -> Result<Vec<String>, String> {
    let content = fs::read_to_string(pinned_file()).unwrap_or_default();
    let list: Vec<String> = serde_json::from_str(&content).unwrap_or_default();
    Ok(list.into_iter().filter(|p| Path::new(p).exists()).collect())
}

#[tauri::command]
pub fn save_pinned_paths(paths: Vec<String>) -> Result<(), String> {
    let f = pinned_file();
    if let Some(dir) = f.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&paths).map_err(|e| e.to_string())?;
    fs::write(f, json).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_in_terminal(path: String) -> Result<(), String> {
    let mut dir = if path.starts_with("cascade://") { home_dir() } else { PathBuf::from(&path) };
    if !dir.is_dir() {
        dir = dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(home_dir);
    }
    let d = dir.to_string_lossy().to_string();
    let wd = format!("--working-directory={d}");
    let attempts: [(&str, Vec<&str>); 12] = [
        ("ptyxis", vec!["--new-window", &wd]),
        ("gnome-terminal", vec![&wd]),
        ("kgx", vec![&wd]),
        ("konsole", vec!["--workdir", &d]),
        ("kitty", vec!["--directory", &d]),
        ("alacritty", vec!["--working-directory", &d]),
        ("wezterm", vec!["start", "--cwd", &d]),
        ("xfce4-terminal", vec![&wd]),
        ("foot", vec!["-D", &d]),
        ("tilix", vec![&wd]),
        ("terminator", vec![&wd]),
        ("x-terminal-emulator", vec![]),
    ];
    for (cmd, args) in attempts {
        if is_flatpak() && !host_has_bin(cmd) {
            continue;
        }
        let spawned = host_command(cmd)
            .args(&args)
            .current_dir(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if spawned.is_ok() {
            return Ok(());
        }
    }
    Err("Nenhum terminal encontrado.".into())
}

fn find_filee_bin() -> Option<PathBuf> {
    let local = home_dir().join(".local/bin/filee");
    if local.is_file() {
        return Some(local);
    }
    let out = host_command("which").arg("filee").output().ok()?;
    if out.status.success() {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    None
}

#[tauri::command]
pub fn has_filee() -> bool {
    find_filee_bin().is_some()
}

#[tauri::command]
pub async fn convert_with_filee(paths: Vec<String>, format: String) -> Result<String, String> {
    let fmt = format.trim().to_lowercase();
    if fmt.is_empty() || !fmt.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Formato de destino inválido.".into());
    }
    if paths.is_empty() {
        return Err("Nenhum arquivo selecionado.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let bin = find_filee_bin().ok_or("Filee CLI não encontrado.")?;
        let bin_str = bin.to_string_lossy().to_string();
        let out = host_command(&bin_str)
            .arg("convert")
            .args(&paths)
            .args(["--to", &fmt])
            .output()
            .map_err(|e| format!("Falha ao executar Filee: {e}"))?;
        if out.status.success() {
            Ok("Convertido com sucesso.".into())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if err.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                err
            };
            Err(if msg.is_empty() {
                "Filee retornou erro na conversão.".into()
            } else {
                msg
            })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn resolve_cli_target(arg: &str) -> Option<InitialTarget> {
    let raw_path = if arg.starts_with("file://") {
        url::Url::parse(arg).ok()?.to_file_path().ok()?
    } else {
        let p = PathBuf::from(arg);
        if p.is_absolute() {
            p
        } else {
            std::env::current_dir().ok()?.join(p)
        }
    };
    let resolved = fs::canonicalize(&raw_path).unwrap_or(raw_path);
    if resolved.is_dir() {
        Some(InitialTarget {
            dir: resolved.to_string_lossy().to_string(),
            select: None,
        })
    } else if resolved.is_file() {
        let parent = resolved.parent()?.to_string_lossy().to_string();
        Some(InitialTarget {
            dir: parent,
            select: Some(resolved.to_string_lossy().to_string()),
        })
    } else {
        None
    }
}

#[tauri::command]
pub fn get_initial_target() -> Option<InitialTarget> {
    let arg = std::env::args().skip(1).find(|a| !a.starts_with('-'))?;
    resolve_cli_target(&arg)
}

#[cfg(any(target_os = "linux", test))]
fn encode_clipboard_uris(paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|p| url::Url::from_file_path(p).ok().map(|u| u.to_string()))
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn decode_file_uri_line(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('\0');
    if trimmed.is_empty() {
        return None;
    }
    let url = url::Url::parse(trimmed).ok()?;
    let path = url.to_file_path().ok()?;
    Some(path.to_string_lossy().to_string())
}

#[cfg(any(target_os = "linux", test))]
fn parse_gnome_copied_files(bytes: &[u8]) -> Option<SystemClipboardData> {
    let text = String::from_utf8_lossy(bytes);
    let cleaned = text.trim_matches('\0');
    let mut lines = cleaned.lines();
    let header = lines.find(|l| !l.trim().is_empty())?.trim();
    let mode = match header {
        "cut" => "cut",
        "copy" => "copy",
        _ => return None,
    };
    let mut paths = Vec::new();
    for line in lines {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(path) = decode_file_uri_line(t) {
            paths.push(path);
        }
    }
    if paths.is_empty() {
        None
    } else {
        Some(SystemClipboardData {
            mode: mode.into(),
            paths,
        })
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_uri_list(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let cleaned = text.trim_matches('\0');
    let mut paths = Vec::new();
    for line in cleaned.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(path) = decode_file_uri_line(t) {
            paths.push(path);
        }
    }
    paths
}

#[cfg(any(target_os = "linux", test))]
fn parse_kde_cutselection(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes)
        .trim_matches(|c: char| c.is_whitespace() || c == '\0')
        == "1"
}

#[tauri::command]
pub async fn set_system_clipboard(
    app: tauri::AppHandle,
    paths: Vec<String>,
    cut: bool,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        if paths.is_empty() {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
            app.run_on_main_thread(move || {
                let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
                clipboard.clear();
                let _ = tx.send(Ok(()));
            })
            .map_err(|e| e.to_string())?;
            return tauri::async_runtime::spawn_blocking(move || {
                rx.recv_timeout(std::time::Duration::from_secs(3))
                    .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .map_err(|e| e.to_string())?;
        }

        let uris = encode_clipboard_uris(&paths);
        if uris.is_empty() {
            return Err("Nenhum caminho válido para a área de transferência.".into());
        }
        let op = if cut { "cut" } else { "copy" };
        let gnome_payload = format!("{op}\n{}", uris.join("\n"));
        let uri_list_payload = format!("{}\r\n", uris.join("\r\n"));
        let kde_payload: &'static [u8] = if cut { b"1" } else { b"0" };
        let text_payload = paths.join("\n");

        let mut png_bytes: Option<Vec<u8>> = None;
        if paths.len() == 1 {
            let p = Path::new(&paths[0]);
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
                if let Ok(meta) = fs::metadata(p) {
                    if meta.len() <= 25 * 1024 * 1024 {
                        png_bytes = if ext == "png" {
                            fs::read(p).ok()
                        } else {
                            gdk_pixbuf::Pixbuf::from_file(p)
                                .ok()
                                .and_then(|pb| pb.save_to_bufferv("png", &[]).ok())
                        };
                    }
                }
            }
        }

        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
        app.run_on_main_thread(move || {
            let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            let mut targets = Vec::new();
            targets.push(gtk::TargetEntry::new(
                "x-special/gnome-copied-files",
                gtk::TargetFlags::empty(),
                1,
            ));
            targets.push(gtk::TargetEntry::new(
                "text/uri-list",
                gtk::TargetFlags::empty(),
                2,
            ));
            targets.push(gtk::TargetEntry::new(
                "application/x-kde-cutselection",
                gtk::TargetFlags::empty(),
                3,
            ));
            targets.push(gtk::TargetEntry::new(
                "UTF8_STRING",
                gtk::TargetFlags::empty(),
                4,
            ));
            targets.push(gtk::TargetEntry::new(
                "text/plain;charset=utf-8",
                gtk::TargetFlags::empty(),
                5,
            ));
            if png_bytes.is_some() {
                targets.push(gtk::TargetEntry::new(
                    "image/png",
                    gtk::TargetFlags::empty(),
                    6,
                ));
            }

            let ok = clipboard.set_with_data(&targets, move |_cb, selection, info| match info {
                1 => selection.set(
                    &gdk::Atom::intern("x-special/gnome-copied-files"),
                    8,
                    gnome_payload.as_bytes(),
                ),
                2 => selection.set(
                    &gdk::Atom::intern("text/uri-list"),
                    8,
                    uri_list_payload.as_bytes(),
                ),
                3 => selection.set(
                    &gdk::Atom::intern("application/x-kde-cutselection"),
                    8,
                    kde_payload,
                ),
                4 => selection.set(
                    &gdk::Atom::intern("UTF8_STRING"),
                    8,
                    text_payload.as_bytes(),
                ),
                5 => selection.set(
                    &gdk::Atom::intern("text/plain;charset=utf-8"),
                    8,
                    text_payload.as_bytes(),
                ),
                6 => {
                    if let Some(ref b) = png_bytes {
                        selection.set(&gdk::Atom::intern("image/png"), 8, b);
                    }
                }
                _ => {}
            });

            if ok {
                use gtk::glib::translate::ToGlibPtr;
                unsafe {
                    gtk::ffi::gtk_clipboard_set_can_store(
                        clipboard.to_glib_none().0,
                        std::ptr::null(),
                        0,
                    );
                }
                clipboard.store();
                let _ = tx.send(Ok(()));
            } else {
                let _ = tx.send(Err("Falha ao definir a área de transferência do sistema.".into()));
            }
        })
        .map_err(|e| e.to_string())?;

        return tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(std::time::Duration::from_secs(3))
                .unwrap_or_else(|e| Err(e.to_string()))
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, paths, cut);
        Ok(())
    }
}

#[tauri::command]
pub async fn get_system_clipboard(app: tauri::AppHandle) -> Result<SystemClipboardData, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(SystemClipboardData {
            mode: "copy".into(),
            paths: Vec::new(),
        })
    }
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::sync_channel::<SystemClipboardData>(1);
        app.run_on_main_thread(move || {
            let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            clipboard.request_contents(
                &gdk::Atom::intern("x-special/gnome-copied-files"),
                move |cb, sel| {
                    if sel.length() > 0 {
                        if let Some(data) = parse_gnome_copied_files(&sel.data()) {
                            let _ = tx.send(data);
                            return;
                        }
                    }
                    cb.request_contents(
                        &gdk::Atom::intern("text/uri-list"),
                        move |cb2, sel_uri| {
                            let paths = if sel_uri.length() > 0 {
                                parse_uri_list(&sel_uri.data())
                            } else {
                                Vec::new()
                            };
                            if paths.is_empty() {
                                let _ = tx.send(SystemClipboardData {
                                    mode: "copy".into(),
                                    paths,
                                });
                                return;
                            }
                            cb2.request_contents(
                                &gdk::Atom::intern("application/x-kde-cutselection"),
                                move |_cb3, sel_kde| {
                                    let is_cut = sel_kde.length() > 0
                                        && parse_kde_cutselection(&sel_kde.data());
                                    let _ = tx.send(SystemClipboardData {
                                        mode: if is_cut { "cut" } else { "copy" }.into(),
                                        paths,
                                    });
                                },
                            );
                        },
                    );
                },
            );
        })
        .map_err(|e| e.to_string())?;

        let data = tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(std::time::Duration::from_millis(1500))
        })
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|_| SystemClipboardData {
            mode: "copy".into(),
            paths: Vec::new(),
        });

        Ok(data)
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(target_os = "linux")]
static MIME_ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

/// Forgets resolved file-type icons, e.g. after the icon theme changed.
#[cfg(target_os = "linux")]
pub(crate) fn clear_mime_icon_cache() {
    if let Some(cache) = MIME_ICON_CACHE.get() {
        if let Ok(mut guard) = cache.lock() {
            guard.clear();
        }
    }
}

#[tauri::command]
pub async fn resolve_mime_icons(
    app: tauri::AppHandle,
    keys: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, keys);
        Ok(HashMap::new())
    }
    #[cfg(target_os = "linux")]
    {
        let mut unique = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for k in keys {
            if !k.is_empty() && k.len() <= 128 && seen.insert(k.clone()) {
                unique.push(k);
            }
        }
        if unique.is_empty() {
            return Ok(HashMap::new());
        }

        let cache = MIME_ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut result = HashMap::new();
        let mut misses = Vec::new();
        {
            let guard = cache.lock().map_err(|e| e.to_string())?;
            for k in unique {
                match guard.get(&k) {
                    Some(Some(path)) => {
                        result.insert(k, path.clone());
                    }
                    Some(None) => {}
                    None => misses.push(k),
                }
            }
        }

        if !misses.is_empty() {
            let (tx, rx) = std::sync::mpsc::channel::<Vec<(String, Option<String>)>>();
            app.run_on_main_thread(move || {
                use gtk::prelude::IconThemeExt;
                let theme = gtk::IconTheme::default();
                let mut resolved_pairs = Vec::with_capacity(misses.len());
                for key in misses {
                    let (ctype, _) = gtk::gio::content_type_guess(Some(&key), None);
                    let gicon = gtk::gio::content_type_get_icon(ctype.as_str());
                    let info = theme.as_ref().and_then(|t| {
                        t.lookup_by_gicon(&gicon, 96, gtk::IconLookupFlags::FORCE_REGULAR)
                            .or_else(|| {
                                t.lookup_by_gicon(&gicon, 96, gtk::IconLookupFlags::empty())
                            })
                    });
                    let resolved = info
                        .and_then(|i| i.load_icon().ok())
                        .and_then(|pb| pb.save_to_bufferv("png", &[]).ok())
                        .map(|bytes| format!("data:image/png;base64,{}", base64_encode(&bytes)));
                    resolved_pairs.push((key, resolved));
                }
                let _ = tx.send(resolved_pairs);
            })
            .map_err(|e| e.to_string())?;

            let pairs = tauri::async_runtime::spawn_blocking(move || rx.recv().ok())
                .await
                .ok()
                .flatten()
                .unwrap_or_default();

            let mut guard = cache.lock().map_err(|e| e.to_string())?;
            for (k, v) in pairs {
                if let Some(ref path) = v {
                    result.insert(k.clone(), path.clone());
                }
                guard.insert(k, v);
            }
        }

        Ok(result)
    }
}

fn parse_button_layout(raw: &str) -> (String, Vec<String>) {
    let cleaned = raw.trim().trim_matches(|c| c == '\'' || c == '"');
    let extract = |part: &str| -> Vec<String> {
        let mut out = Vec::new();
        for tok in part.split(',') {
            let k = tok.trim().to_ascii_lowercase();
            if matches!(k.as_str(), "minimize" | "maximize" | "close") && !out.contains(&k) {
                out.push(k);
            }
        }
        out
    };
    let (side, buttons) = if let Some((left, right)) = cleaned.split_once(':') {
        let l = extract(left);
        let r = extract(right);
        if !l.is_empty() && r.is_empty() {
            ("left".to_string(), l)
        } else if !r.is_empty() {
            ("right".to_string(), r)
        } else {
            ("right".to_string(), l)
        }
    } else {
        ("right".to_string(), extract(cleaned))
    };
    if buttons.is_empty() {
        (
            "right".to_string(),
            vec!["minimize".into(), "maximize".into(), "close".into()],
        )
    } else {
        (side, buttons)
    }
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = css[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn normalize_hex_color(val: &str) -> Option<(String, u8, u8, u8)> {
    let v = val.trim();
    if let Some(hex) = v.strip_prefix('#') {
        let h: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        if h.len() == 3 {
            let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
            return Some((format!("#{:02x}{:02x}{:02x}", r, g, b), r, g, b));
        }
        if h.len() == 6 || h.len() == 8 {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            return Some((format!("#{:02x}{:02x}{:02x}", r, g, b), r, g, b));
        }
        return None;
    }
    if let Some(inner) = v
        .strip_prefix("rgb(")
        .or_else(|| v.strip_prefix("rgba("))
        .and_then(|s| s.split(')').next())
    {
        let nums: Vec<u8> = inner
            .split(',')
            .take(3)
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if nums.len() == 3 {
            let (r, g, b) = (nums[0], nums[1], nums[2]);
            return Some((format!("#{:02x}{:02x}{:02x}", r, g, b), r, g, b));
        }
    }
    None
}

fn is_chromatic(r: u8, g: u8, b: u8) -> bool {
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    max_c - min_c >= 20
}

fn selector_has_class(sel: &str, class_name: &str) -> bool {
    let pat = format!(".{}", class_name);
    let mut start = 0;
    while let Some(idx) = sel[start..].find(&pat) {
        let end = start + idx + pat.len();
        let next = sel[end..].chars().next();
        if !matches!(next, Some(c) if c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return true;
        }
        start = end;
    }
    false
}

fn extract_urls(val: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = val;
    while let Some(pos) = rest.find("url(") {
        let after = &rest[pos + 4..];
        if let Some(end) = after.find(')') {
            let raw = after[..end].trim().trim_matches(|c| c == '"' || c == '\'');
            if !raw.is_empty() {
                urls.push(raw.to_string());
            }
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    urls
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetTone {
    LightMonochrome,
    DarkMonochrome,
    Chromatic,
}

fn classify_svg_tone(svg: &str) -> Option<AssetTone> {
    let mut sum_luma = 0.0f64;
    let mut mono_count = 0usize;
    let bytes = svg.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let prev = if i > 0 { bytes[i - 1] } else { b' ' };
            if prev != b'(' {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                    end += 1;
                }
                let hex = &svg[start..end];
                if hex.len() == 6 || hex.len() == 3 {
                    if let Some((_, r, g, b)) = normalize_hex_color(&format!("#{hex}")) {
                        if is_chromatic(r, g, b) {
                            return Some(AssetTone::Chromatic);
                        }
                        sum_luma += 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
                        mono_count += 1;
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    let low = svg.to_ascii_lowercase();
    for word in low.split(|c: char| !c.is_ascii_alphanumeric()) {
        if word == "white" {
            sum_luma += 255.0;
            mono_count += 1;
        } else if word == "black" {
            mono_count += 1;
        }
    }
    if mono_count == 0 {
        return None;
    }
    let avg = sum_luma / mono_count as f64;
    if avg >= 165.0 {
        Some(AssetTone::LightMonochrome)
    } else if avg <= 105.0 {
        Some(AssetTone::DarkMonochrome)
    } else {
        None
    }
}

fn classify_asset_tone(path: &Path) -> Option<AssetTone> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    if ext == "svg" {
        let svg = fs::read_to_string(path).ok()?;
        return classify_svg_tone(&svg);
    }
    #[cfg(target_os = "linux")]
    if ext == "png" {
        let pb = gdk_pixbuf::Pixbuf::from_file(path).ok()?;
        let w = pb.width();
        let h = pb.height();
        let stride = pb.rowstride() as usize;
        let ch = pb.n_channels() as usize;
        let has_alpha = pb.has_alpha();
        if w <= 0 || h <= 0 || ch < 3 {
            return None;
        }
        let pixels = unsafe { pb.pixels() };
        let mut visible = 0usize;
        let mut chromatic = 0usize;
        let mut sum_luma = 0.0f64;
        for y in 0..h as usize {
            let row_off = y * stride;
            for x in 0..w as usize {
                let idx = row_off + x * ch;
                if idx + 2 >= pixels.len() {
                    continue;
                }
                let alpha = if has_alpha && idx + 3 < pixels.len() {
                    pixels[idx + 3]
                } else {
                    255
                };
                if alpha < 40 {
                    continue;
                }
                let r = pixels[idx];
                let g = pixels[idx + 1];
                let b = pixels[idx + 2];
                visible += 1;
                if is_chromatic(r, g, b) {
                    chromatic += 1;
                }
                sum_luma += 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
            }
        }
        if visible == 0 {
            return None;
        }
        if (chromatic as f64) / (visible as f64) >= 0.15 {
            return Some(AssetTone::Chromatic);
        }
        let avg = sum_luma / (visible as f64);
        if avg >= 165.0 {
            return Some(AssetTone::LightMonochrome);
        }
        if avg <= 105.0 {
            return Some(AssetTone::DarkMonochrome);
        }
    }
    None
}

fn encode_asset_file_with_tone(base_dir: &Path, rel: &str) -> Option<(String, Option<AssetTone>)> {
    let rel_clean = rel.split('?').next().unwrap_or(rel).trim();
    if rel_clean.is_empty() || rel_clean.starts_with("data:") {
        return None;
    }
    let path = if Path::new(rel_clean).is_absolute() {
        PathBuf::from(rel_clean)
    } else {
        base_dir.join(rel_clean)
    };
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 65536 {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => return None,
    };
    let tone = classify_asset_tone(&path);
    Some((format!("data:{};base64,{}", mime, base64_encode(&bytes)), tone))
}

#[derive(Default)]
struct ParsedButtonAssets {
    normal: Option<String>,
    normal_tone: Option<AssetTone>,
    hover: Option<String>,
    active: Option<String>,
    backdrop: Option<String>,
}

fn parse_css_window_controls(
    css: &str,
    base_dir: &Path,
) -> (
    Option<WindowControlsAssets>,
    Option<WindowControlsDotColors>,
    Option<AssetTone>,
) {
    let cleaned = strip_css_comments(css);
    let bytes = cleaned.as_bytes();
    let mut i = 0;

    let mut min_color: Option<(String, u8, u8, u8)> = None;
    let mut max_color: Option<(String, u8, u8, u8)> = None;
    let mut close_color: Option<(String, u8, u8, u8)> = None;
    let mut hover_icon_color: Option<String> = None;

    let mut min_assets = ParsedButtonAssets::default();
    let mut max_assets = ParsedButtonAssets::default();
    let mut close_assets = ParsedButtonAssets::default();

    while i < bytes.len() {
        let header_start = i;
        while i < bytes.len() && bytes[i] != b'{' && bytes[i] != b'}' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'}' {
            i += 1;
            continue;
        }
        let header = cleaned[header_start..i].trim();
        i += 1; // skip '{'
        let body_start = i;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            if bytes[i] == b'{' {
                depth += 1;
            } else if bytes[i] == b'}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            i += 1;
        }
        let body = &cleaned[body_start..i];
        if i < bytes.len() && bytes[i] == b'}' {
            i += 1;
        }

        if header.starts_with('@') || body.contains('{') {
            continue;
        }

        let mut targets: Vec<(usize, bool, bool, bool, bool)> = Vec::new();
        for sel in header.split(',') {
            let s = sel.trim();
            if !(s.contains("windowcontrols") || s.contains("titlebutton")) {
                continue;
            }
            let kind = if selector_has_class(s, "minimize") {
                0
            } else if selector_has_class(s, "maximize") {
                1
            } else if selector_has_class(s, "close") {
                2
            } else {
                continue;
            };
            let is_backdrop = s.contains(":backdrop");
            let is_hover = s.contains(":hover");
            let is_active = s.contains(":active") || s.contains(":checked");
            let is_normal = !is_backdrop && !is_hover && !is_active;
            targets.push((kind, is_normal, is_hover, is_active, is_backdrop));
        }

        if targets.is_empty() {
            continue;
        }

        for decl in body.split(';') {
            let Some((prop_raw, val_raw)) = decl.split_once(':') else {
                continue;
            };
            let prop = prop_raw.trim().to_ascii_lowercase();
            let val = val_raw.trim();

            if prop == "background-image" || prop == "background" {
                let urls = extract_urls(val);
                if !urls.is_empty() {
                    let encoded = urls
                        .iter()
                        .rev()
                        .find_map(|u| encode_asset_file_with_tone(base_dir, u));
                    if let Some((data_uri, tone)) = encoded {
                        for &(kind, is_normal, is_hover, is_active, is_backdrop) in &targets {
                            let slot = match kind {
                                0 => &mut min_assets,
                                1 => &mut max_assets,
                                _ => &mut close_assets,
                            };
                            if is_normal {
                                slot.normal = Some(data_uri.clone());
                                slot.normal_tone = tone;
                            } else if is_hover && !is_backdrop {
                                slot.hover = Some(data_uri.clone());
                            } else if is_active && !is_backdrop {
                                slot.active = Some(data_uri.clone());
                            } else if is_backdrop && !is_hover && !is_active {
                                slot.backdrop = Some(data_uri.clone());
                            }
                        }
                    }
                }
            }

            if prop == "background-color" {
                if let Some(parsed) = normalize_hex_color(val) {
                    for &(kind, is_normal, _, _, _) in &targets {
                        if !is_normal {
                            continue;
                        }
                        match kind {
                            0 => min_color = Some(parsed.clone()),
                            1 => max_color = Some(parsed.clone()),
                            _ => close_color = Some(parsed.clone()),
                        }
                    }
                }
            }

            if prop == "color" {
                let lower = val.to_ascii_lowercase();
                let resolved = if lower == "white" {
                    Some("#ffffff".to_string())
                } else if lower == "black" {
                    Some("#000000".to_string())
                } else {
                    normalize_hex_color(val).map(|c| c.0)
                };
                if let Some(col) = resolved {
                    if targets
                        .iter()
                        .any(|&(_, _, is_hover, _, is_backdrop)| is_hover && !is_backdrop)
                    {
                        hover_icon_color = Some(col);
                    }
                }
            }
        }
    }

    let assets = match (min_assets.normal, max_assets.normal, close_assets.normal) {
        (Some(min_n), Some(max_n), Some(close_n)) => Some(WindowControlsAssets {
            minimize: WindowControlAssetSet {
                normal: min_n,
                hover: min_assets.hover,
                active: min_assets.active,
                backdrop: min_assets.backdrop,
            },
            maximize: WindowControlAssetSet {
                normal: max_n,
                hover: max_assets.hover,
                active: max_assets.active,
                backdrop: max_assets.backdrop,
            },
            close: WindowControlAssetSet {
                normal: close_n,
                hover: close_assets.hover,
                active: close_assets.active,
                backdrop: close_assets.backdrop,
            },
        }),
        _ => None,
    };

    let dots = match (min_color, max_color, close_color) {
        (Some(cmin), Some(cmax), Some(cclose)) => {
            let chromatic_count = [cmin.clone(), cmax.clone(), cclose.clone()]
                .iter()
                .filter(|(_, r, g, b)| is_chromatic(*r, *g, *b))
                .count();
            if chromatic_count >= 2 {
                Some(WindowControlsDotColors {
                    minimize: cmin.0,
                    maximize: cmax.0,
                    close: cclose.0,
                    icon_color: hover_icon_color.unwrap_or_else(|| "#ffffff".into()),
                })
            } else {
                None
            }
        }
        _ => None,
    };

    let tones = [
        min_assets.normal_tone,
        max_assets.normal_tone,
        close_assets.normal_tone,
    ];
    let combined_tone = if tones.iter().any(|t| matches!(t, Some(AssetTone::Chromatic))) {
        Some(AssetTone::Chromatic)
    } else if tones
        .iter()
        .any(|t| matches!(t, Some(AssetTone::LightMonochrome)))
    {
        Some(AssetTone::LightMonochrome)
    } else if tones
        .iter()
        .any(|t| matches!(t, Some(AssetTone::DarkMonochrome)))
    {
        Some(AssetTone::DarkMonochrome)
    } else {
        None
    };

    (assets, dots, combined_tone)
}

#[cfg(target_os = "linux")]
fn load_css_with_imports(path: &Path) -> Option<(String, PathBuf)> {
    let raw = fs::read_to_string(path).ok()?;
    let parent = path.parent()?.to_path_buf();
    if raw.len() < 4096 && raw.contains("@import") {
        for line in raw.lines() {
            let l = line.trim();
            if l.starts_with("@import") {
                if let Some(rel) = extract_urls(l)
                    .into_iter()
                    .next()
                    .or_else(|| {
                        l.split('"')
                            .nth(1)
                            .or_else(|| l.split('\'').nth(1))
                            .map(|s| s.to_string())
                    })
                {
                    let target = parent.join(rel);
                    if let Ok(imported) = fs::read_to_string(&target) {
                        let base = target.parent().unwrap_or(&parent).to_path_buf();
                        return Some((imported, base));
                    }
                }
            }
        }
    }
    Some((raw, parent))
}

#[cfg(target_os = "linux")]
pub(crate) fn read_gsetting(schema: &str, key: &str) -> Option<String> {
    let out = host_command("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout)
        .trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

#[cfg(target_os = "linux")]
fn is_stock_theme(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "adwaita"
            | "adwaita-dark"
            | "yaru"
            | "yaru-dark"
            | "default"
            | "highcontrast"
            | "highcontrastinverse"
    )
}

#[cfg(target_os = "linux")]
fn parse_portal_color_scheme(stdout: &str) -> Option<&'static str> {
    if stdout.contains("uint32 1") {
        Some("dark")
    } else if stdout.contains("uint32 2") {
        Some("light")
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn parse_kdeglobals_color_scheme(content: &str) -> Option<&'static str> {
    let mut section = String::new();
    let mut color_scheme: Option<String> = None;
    let mut look_and_feel: Option<String> = None;
    let mut window_bg_luma: Option<f64> = None;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if section == "colors:window" && key.eq_ignore_ascii_case("BackgroundNormal") {
                let rgb: Vec<u8> = val
                    .split(',')
                    .filter_map(|p| p.trim().parse::<u8>().ok())
                    .collect();
                if rgb.len() >= 3 {
                    window_bg_luma =
                        Some(0.299 * rgb[0] as f64 + 0.587 * rgb[1] as f64 + 0.114 * rgb[2] as f64);
                }
            } else if section == "general" && key.eq_ignore_ascii_case("ColorScheme") {
                color_scheme = Some(val.to_string());
            } else if section == "kde" && key.eq_ignore_ascii_case("LookAndFeelPackage") {
                look_and_feel = Some(val.to_string());
            }
        }
    }
    if let Some(luma) = window_bg_luma {
        return Some(if luma < 128.0 { "dark" } else { "light" });
    }
    for candidate in [color_scheme, look_and_feel].into_iter().flatten() {
        let low = candidate.to_ascii_lowercase();
        if low.contains("dark") || low.contains("noir") || low.contains("night") {
            return Some("dark");
        }
        if low.contains("light") || low == "breeze" || low == "org.kde.breeze.desktop" {
            return Some("light");
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn parse_kwin_button_layout(content: &str) -> Option<(String, Vec<String>)> {
    let map_char = |ch: char| -> Option<&'static str> {
        match ch {
            'I' => Some("minimize"),
            'A' => Some("maximize"),
            'X' => Some("close"),
            _ => None,
        }
    };
    let mut in_kdec = false;
    let mut left_raw = None;
    let mut right_raw = None;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_kdec = line.eq_ignore_ascii_case("[org.kde.kdecoration2]");
            continue;
        }
        if !in_kdec {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("ButtonsOnLeft") {
                left_raw = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("ButtonsOnRight") {
                right_raw = Some(val.to_string());
            }
        }
    }
    let left_btns: Vec<String> = left_raw
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter_map(map_char)
        .map(String::from)
        .collect();
    let right_btns: Vec<String> = right_raw
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter_map(map_char)
        .map(String::from)
        .collect();
    if left_btns.contains(&"close".to_string()) {
        Some(("left".into(), left_btns))
    } else if !right_btns.is_empty() {
        Some(("right".into(), right_btns))
    } else if !left_btns.is_empty() {
        Some(("left".into(), left_btns))
    } else {
        None
    }
}

fn parse_posix_locale(raw: &str) -> Option<String> {
    let first = raw.split(':').next()?.trim();
    if first.is_empty() {
        return None;
    }
    let no_enc = first.split('.').next().unwrap_or(first);
    let no_mod = no_enc.split('@').next().unwrap_or(no_enc).trim();
    if no_mod.is_empty() || no_mod.eq_ignore_ascii_case("C") || no_mod.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    Some(no_mod.replace('_', "-"))
}

fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let core = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat))
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// `gdbus` run inside our own environment (the Flatpak sandbox can talk to the
/// portal directly). Under AppImage the bundled library paths are stripped so
/// the host binary does not load the AppImage's libraries.
#[cfg(target_os = "linux")]
fn gdbus_command() -> Command {
    let mut c = Command::new("gdbus");
    if std::env::var_os("APPIMAGE").is_some() {
        sanitize_appimage_env(&mut c);
    }
    c
}

#[cfg(target_os = "linux")]
fn read_portal_appearance(key: &str) -> Option<String> {
    let out = gdbus_command()
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            key,
        ])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses the portal's `accent-color` reply, e.g. `(<<(0.24, 0.68, 0.91)>>,)`.
/// Values outside 0..=1 mean "no accent set".
#[cfg(target_os = "linux")]
fn parse_portal_accent_color(stdout: &str) -> Option<String> {
    let nums: Vec<f64> = stdout
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e'))
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    if nums.len() < 3 {
        return None;
    }
    let rgb = &nums[nums.len() - 3..];
    if rgb.iter().any(|v| !(0.0..=1.0).contains(v)) {
        return None;
    }
    let to8 = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(format!("#{:02x}{:02x}{:02x}", to8(rgb[0]), to8(rgb[1]), to8(rgb[2])))
}

/// Maps GNOME 47+ `accent-color` names to libadwaita's accent colors.
#[cfg(target_os = "linux")]
fn gnome_accent_hex(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "blue" => "#3584e4",
        "teal" => "#2190a4",
        "green" => "#3a944a",
        "yellow" => "#c88800",
        "orange" => "#ed5b00",
        "red" => "#e62d42",
        "pink" => "#d56199",
        "purple" => "#9141ac",
        "slate" => "#6f8396",
        _ => return None,
    })
}

#[cfg(target_os = "linux")]
fn parse_kdeglobals_accent_color(content: &str) -> Option<String> {
    let mut section = String::new();
    let mut accent: Option<String> = None;
    let mut selection: Option<String> = None;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let rgb: Vec<u8> = v.split(',').filter_map(|p| p.trim().parse::<u8>().ok()).collect();
        if rgb.len() < 3 {
            continue;
        }
        let hex = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
        let key = k.trim();
        if section == "general" && key.eq_ignore_ascii_case("AccentColor") {
            accent = Some(hex);
        } else if section == "colors:selection" && key.eq_ignore_ascii_case("BackgroundNormal") {
            selection = Some(hex);
        }
    }
    accent.or(selection)
}

fn detect_system_accent_color() -> Option<String> {
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(c) = read_portal_appearance("accent-color")
            .as_deref()
            .and_then(parse_portal_accent_color)
        {
            return Some(c);
        }
        if detect_desktop() == "kde" {
            if let Some(c) = fs::read_to_string(home_dir().join(".config/kdeglobals"))
                .ok()
                .as_deref()
                .and_then(parse_kdeglobals_accent_color)
            {
                return Some(c);
            }
        }
        read_gsetting("org.gnome.desktop.interface", "accent-color")
            .as_deref()
            .and_then(gnome_accent_hex)
            .map(String::from)
    }
}

/// Keeps a font family name safe to embed in a CSS string.
fn clean_font_family(raw: &str) -> Option<String> {
    let name: String = raw
        .chars()
        .filter(|c| !matches!(c, '"' | '\\' | '\'' | ';' | '{' | '}' | '<' | '>'))
        .collect();
    let name = name.trim();
    (!name.is_empty() && name.len() <= 80).then(|| name.to_string())
}

/// COSMIC stores the interface font as RON: `(family: "Open Sans", weight: Normal, ...)`.
fn parse_cosmic_font(ron: &str) -> Option<String> {
    let rest = &ron[ron.find("family")? ..];
    let start = rest.find('"')? + 1;
    let end = start + rest[start..].find('"')?;
    clean_font_family(&rest[start..end])
}

/// gsettings `font-name`, e.g. `Cantarell 11` or `Noto Sans Bold 10`: drop the size.
fn parse_gnome_font(value: &str) -> Option<String> {
    let mut parts: Vec<&str> = value.split_whitespace().collect();
    if parts.last().is_some_and(|p| p.parse::<f32>().is_ok()) {
        parts.pop();
    }
    clean_font_family(&parts.join(" "))
}

/// kdeglobals `[General] font=Noto Sans,10,-1,5,400,...`: the family is the first field.
fn parse_kde_font(content: &str) -> Option<String> {
    let mut section = String::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        if section == "general" {
            if let Some(v) = line.strip_prefix("font=") {
                return clean_font_family(v.split(',').next().unwrap_or(""));
            }
        }
    }
    None
}

/// The desktop's interface font family, so desktop styles can render text
/// with the system font (hinted by fontconfig) instead of a bundled web font.
fn detect_ui_font() -> Option<String> {
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
    #[cfg(target_os = "linux")]
    {
        match detect_desktop() {
            "cosmic" => {
                let user = home_dir().join(".config/cosmic/com.system76.CosmicTk/v1/interface_font");
                let system = Path::new("/usr/share/cosmic/com.system76.CosmicTk/v1/interface_font");
                fs::read_to_string(user)
                    .ok()
                    .or_else(|| fs::read_to_string(system).ok())
                    .as_deref()
                    .and_then(parse_cosmic_font)
                    // libcosmic's built-in default.
                    .or_else(|| Some("Open Sans".into()))
            }
            "kde" => fs::read_to_string(home_dir().join(".config/kdeglobals"))
                .ok()
                .as_deref()
                .and_then(parse_kde_font)
                .or_else(|| Some("Noto Sans".into())),
            _ => read_gsetting("org.gnome.desktop.interface", "font-name")
                .as_deref()
                .and_then(parse_gnome_font),
        }
    }
}

fn parse_desktop_name(raw: &str) -> Option<&'static str> {
    for part in raw.split(':') {
        let p = part.trim().to_ascii_lowercase();
        if p == "kde" || p.contains("plasma") {
            return Some("kde");
        }
        if p == "cosmic" {
            return Some("cosmic");
        }
        if p == "x-cinnamon" || p == "cinnamon" {
            return Some("cinnamon");
        }
        if p == "xfce" {
            return Some("xfce");
        }
        if p == "mate" {
            return Some("mate");
        }
        if p == "lxqt" {
            return Some("lxqt");
        }
        if p == "gnome" || p.contains("gnome") || p == "unity" || p == "pantheon" || p == "budgie" {
            return Some("gnome");
        }
    }
    None
}

/// "gnome", "kde", "cosmic", "xfce", "cinnamon", "mate", "lxqt" or "other". `XDG_CURRENT_DESKTOP` is passed into Flatpak
/// sandboxes and AppImages alike.
pub(crate) fn detect_desktop() -> &'static str {
    for var in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"] {
        if let Ok(v) = std::env::var(var) {
            if let Some(d) = parse_desktop_name(&v) {
                return d;
            }
        }
    }
    if std::env::var_os("KDE_FULL_SESSION").is_some() {
        return "kde";
    }
    "other"
}

/// The desktop's light/dark setting. `theme_dark` (whether the user's theme
/// itself is dark, from its colors) decides on desktops without such a setting.
fn detect_system_color_scheme_with(theme_dark: Option<bool>) -> String {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = theme_dark;
        "unknown".into()
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(scheme) = read_portal_appearance("color-scheme")
            .as_deref()
            .and_then(parse_portal_color_scheme)
        {
            return scheme.into();
        }
        let gnome_scheme = read_gsetting("org.gnome.desktop.interface", "color-scheme");
        if let Some(val) = &gnome_scheme {
            let low = val.to_ascii_lowercase();
            if low.contains("dark") {
                return "dark".into();
            }
            if low.contains("light") {
                return "light".into();
            }
        }
        if let Ok(kde) = fs::read_to_string(home_dir().join(".config/kdeglobals")) {
            if let Some(scheme) = parse_kdeglobals_color_scheme(&kde) {
                return scheme.into();
            }
        }
        if let Some(dark) = theme_dark {
            return if dark { "dark" } else { "light" }.into();
        }
        // GNOME's "default" is its light look (Settings → Appearance → Default).
        // Elsewhere the key is just GNOME's untouched default and says nothing.
        if detect_desktop() == "gnome"
            && gnome_scheme.as_deref().is_some_and(|v| v.contains("default"))
        {
            return "light".into();
        }
        if let Some(gtk_theme) = read_gsetting("org.gnome.desktop.interface", "gtk-theme") {
            if gtk_theme.to_ascii_lowercase().contains("dark") {
                return "dark".into();
            }
        }
        "unknown".into()
    }
}

fn detect_system_color_scheme() -> String {
    detect_system_color_scheme_with(None)
}

fn detect_system_locale() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(loc) = parse_posix_locale(&val) {
                return Some(loc);
            }
        }
    }
    None
}

/// Reads a COSMIC toolkit flag such as `show_minimize` (stored as `true`/`false`).
#[cfg(target_os = "linux")]
fn read_cosmic_tk_flag(key: &str) -> Option<bool> {
    let user = home_dir().join(".config/cosmic/com.system76.CosmicTk/v1").join(key);
    let system = Path::new("/usr/share/cosmic/com.system76.CosmicTk/v1").join(key);
    let raw = fs::read_to_string(user).or_else(|_| fs::read_to_string(system)).ok()?;
    parse_cosmic_bool(&raw)
}

fn parse_cosmic_bool(raw: &str) -> Option<bool> {
    match raw.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// COSMIC's window buttons: always on the right, close always shown,
/// minimize and maximize on unless turned off in COSMIC Settings.
#[cfg(target_os = "linux")]
fn cosmic_button_layout() -> (String, Vec<String>) {
    let mut buttons = Vec::new();
    if read_cosmic_tk_flag("show_minimize").unwrap_or(true) {
        buttons.push("minimize".to_string());
    }
    if read_cosmic_tk_flag("show_maximize").unwrap_or(true) {
        buttons.push("maximize".to_string());
    }
    buttons.push("close".to_string());
    ("right".to_string(), buttons)
}

fn detect_window_controls_theme() -> WindowControlsTheme {
    #[cfg(not(target_os = "linux"))]
    {
        WindowControlsTheme {
            style: "default".into(),
            side: "right".into(),
            buttons: vec!["minimize".into(), "maximize".into(), "close".into()],
            theme_name: None,
            dots: None,
            assets: None,
            assets_for_dark: None,
        }
    }
    #[cfg(target_os = "linux")]
    {
        // Follow the running desktop's own setting: COSMIC and Plasma keep
        // theirs outside gsettings, whose GNOME default is close-only.
        let gnome_layout = || {
            read_gsetting("org.gnome.desktop.wm.preferences", "button-layout")
                .map(|v| parse_button_layout(&v))
        };
        let kwin_layout = || {
            fs::read_to_string(home_dir().join(".config/kwinrc"))
                .ok()
                .and_then(|c| parse_kwin_button_layout(&c))
        };
        let layout = match detect_desktop() {
            "cosmic" => Some(cosmic_button_layout()),
            "kde" => kwin_layout().or_else(gnome_layout),
            _ => gnome_layout().or_else(kwin_layout),
        };
        let (side, buttons) = layout
            .unwrap_or_else(|| {
                (
                    "right".into(),
                    vec!["minimize".into(), "maximize".into(), "close".into()],
                )
            });

        let theme_name = read_gsetting("org.gnome.desktop.interface", "gtk-theme");
        let home = home_dir();
        let mut candidates = vec![home.join(".config/gtk-4.0/gtk.css")];

        if let Some(ref name) = theme_name {
            if !is_stock_theme(name) {
                for ver in ["gtk-4.0", "gtk-3.0"] {
                    candidates.push(home.join(".themes").join(name).join(ver).join("gtk.css"));
                    candidates.push(
                        home.join(".local/share/themes")
                            .join(name)
                            .join(ver)
                            .join("gtk.css"),
                    );
                    candidates.push(
                        PathBuf::from("/usr/share/themes")
                            .join(name)
                            .join(ver)
                            .join("gtk.css"),
                    );
                }
            }
        }

        for cand in candidates {
            if !cand.is_file() {
                continue;
            }
            if let Some((css, base_dir)) = load_css_with_imports(&cand) {
                let (assets, dots, tone) = parse_css_window_controls(&css, &base_dir);
                if let Some(assets) = assets {
                    let assets_for_dark = match tone {
                        Some(AssetTone::Chromatic) => None,
                        Some(AssetTone::LightMonochrome) => Some(true),
                        Some(AssetTone::DarkMonochrome) => Some(false),
                        None => {
                            let sys_dark = detect_system_color_scheme() == "dark";
                            let name_dark = theme_name
                                .as_deref()
                                .map(|n| n.to_ascii_lowercase().contains("dark"))
                                .unwrap_or(false);
                            let path_dark =
                                cand.to_string_lossy().to_ascii_lowercase().contains("dark");
                            Some(sys_dark || name_dark || path_dark)
                        }
                    };
                    return WindowControlsTheme {
                        style: "assets".into(),
                        side,
                        buttons,
                        theme_name,
                        dots: None,
                        assets: Some(assets),
                        assets_for_dark,
                    };
                }
                if let Some(dots) = dots {
                    return WindowControlsTheme {
                        style: "dots".into(),
                        side,
                        buttons,
                        theme_name,
                        dots: Some(dots),
                        assets: None,
                        assets_for_dark: None,
                    };
                }
            }
        }

        WindowControlsTheme {
            style: "default".into(),
            side,
            buttons,
            theme_name,
            dots: None,
            assets: None,
            assets_for_dark: None,
        }
    }
}

#[tauri::command]
pub fn get_window_controls_theme() -> WindowControlsTheme {
    detect_window_controls_theme()
}

pub(crate) fn collect_system_preferences() -> SystemPreferences {
    let desktop = detect_desktop();
    let palettes = crate::palette::detect_palettes(desktop);
    SystemPreferences {
        color_scheme: detect_system_color_scheme_with(palettes.primary_dark),
        locale: detect_system_locale(),
        is_flatpak: is_flatpak(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        desktop: desktop.to_string(),
        accent_color: detect_system_accent_color(),
        ui_font: detect_ui_font(),
        icon_theme: crate::icons::detect_icon_theme(),
        palette_light: palettes.light,
        palette_dark: palettes.dark,
    }
}

#[tauri::command]
pub async fn get_system_preferences(app: tauri::AppHandle) -> Result<SystemPreferences, String> {
    let prefs = tauri::async_runtime::spawn_blocking(collect_system_preferences)
        .await
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    crate::icons::apply_icon_theme(&app, prefs.icon_theme.clone());
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    Ok(prefs)
}

/// Follows the desktop's theme, icon theme, colors and light/dark mode live,
/// listening to the same signals the desktop's own file manager reacts to, and
/// emits `system-appearance-changed` with fresh preferences when they change:
///
/// - settings portal `SettingChanged` (GNOME, Plasma, COSMIC, any portal desktop);
/// - XSETTINGS, through GTK's own settings object (XFCE's xfsettingsd, Cinnamon's
///   and MATE's settings daemons, GNOME on X11);
/// - xfconf `PropertyChanged` on the `xsettings` channel (XFCE);
/// - dconf `Notify` under the interface keys (GNOME, Cinnamon, MATE);
/// - KDE `KGlobalSettings.notifyChange` (Plasma);
/// - the settings files themselves: LXQt's lxqt.conf, COSMIC's theme files,
///   kdeglobals and the user's GTK settings.ini / gtk.css.
///
/// Signals are collapsed (desktops send several per change) and the
/// preferences are re-read on a worker thread.
#[cfg(target_os = "linux")]
pub fn spawn_appearance_watcher(app: tauri::AppHandle) {
    use std::sync::mpsc;
    use tauri::Emitter;
    let (tx, rx) = mpsc::channel::<&'static str>();
    let worker_app = app.clone();
    std::thread::spawn(move || {
        let mut last: Option<SystemPreferences> = None;
        while rx.recv().is_ok() {
            // Let a burst of signals (theme + icons + colors) settle into one refresh.
            std::thread::sleep(std::time::Duration::from_millis(250));
            while rx.try_recv().is_ok() {}
            let prefs = collect_system_preferences();
            if last.as_ref() != Some(&prefs) {
                crate::icons::apply_icon_theme(&worker_app, prefs.icon_theme.clone());
                let _ = worker_app.emit("system-appearance-changed", &prefs);
                last = Some(prefs);
            }
        }
    });
    let _ = app.run_on_main_thread(move || appearance_watch::start(tx));
}

#[cfg(target_os = "linux")]
mod appearance_watch {
    use gtk::gio::{self, prelude::*};
    use gtk::prelude::*;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::sync::mpsc::Sender;

    thread_local! {
        /// Monitors stop when dropped; they live as long as the app.
        static KEEP: RefCell<Vec<gio::FileMonitor>> = const { RefCell::new(Vec::new()) };
        /// D-Bus subscriptions end when dropped; they live as long as the app.
        static SUBS: RefCell<Vec<gio::SignalSubscription>> = const { RefCell::new(Vec::new()) };
    }

    /// File names whose change means the appearance may have changed.
    const WATCHED_FILES: &[&str] = &["lxqt.conf", "kdeglobals", "settings.ini", "gtk.css", "colors.css"];

    /// dconf paths of the interface settings GNOME, Cinnamon and MATE use.
    const DCONF_PREFIXES: &[&str] = &[
        "/org/gnome/desktop/interface/",
        "/org/cinnamon/desktop/interface/",
        "/org/cinnamon/theme/",
        "/org/mate/desktop/interface/",
    ];

    pub(super) fn start(tx: Sender<&'static str>) {
        if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
            subscribe_dbus(&bus, &tx);
        }
        if let Some(settings) = gtk::Settings::default() {
            let t = tx.clone();
            settings.connect_gtk_theme_name_notify(move |_| {
                let _ = t.send("xsettings");
            });
            let t = tx.clone();
            settings.connect_gtk_icon_theme_name_notify(move |_| {
                let _ = t.send("xsettings");
            });
            let t = tx.clone();
            settings.connect_gtk_application_prefer_dark_theme_notify(move |_| {
                let _ = t.send("xsettings");
            });
        }
        for dir in watched_dirs() {
            watch_dir(dir, &tx);
        }
    }

    /// Subscribes to one D-Bus signal; the subscription lives as long as the app.
    fn on_signal(
        bus: &gio::DBusConnection,
        interface: &str,
        member: &str,
        path: Option<&str>,
        arg0: Option<&str>,
        f: impl Fn(&gtk::glib::Variant) + 'static,
    ) {
        let sub = bus.subscribe_to_signal(None, Some(interface), Some(member), path, arg0, gio::DBusSignalFlags::NONE, move |sig| {
            f(sig.parameters)
        });
        SUBS.with(|s| s.borrow_mut().push(sub));
    }

    fn subscribe_dbus(bus: &gio::DBusConnection, tx: &Sender<&'static str>) {
        // Settings portal (GNOME, Plasma, COSMIC and others).
        let t = tx.clone();
        on_signal(bus, "org.freedesktop.portal.Settings", "SettingChanged", Some("/org/freedesktop/portal/desktop"), None, move |params| {
            let ns = params.try_child_value(0).and_then(|v| v.str().map(str::to_owned)).unwrap_or_default();
            let key = params.try_child_value(1).and_then(|v| v.str().map(str::to_owned)).unwrap_or_default();
            if portal_setting_matters(&ns, &key) {
                let _ = t.send("portal");
            }
        });
        // XFCE: xfconf announces every change of the xsettings channel.
        let t = tx.clone();
        on_signal(bus, "org.xfce.Xfconf", "PropertyChanged", None, Some("xsettings"), move |_| {
            let _ = t.send("xfconf");
        });
        // GNOME, Cinnamon, MATE: dconf writes.
        let t = tx.clone();
        on_signal(bus, "ca.desrt.dconf.Writer", "Notify", None, None, move |params| {
            if dconf_change_matters(params) {
                let _ = t.send("dconf");
            }
        });
        // Plasma: colors, icons and style changes.
        let t = tx.clone();
        on_signal(bus, "org.kde.KGlobalSettings", "notifyChange", None, None, move |_| {
            let _ = t.send("kde");
        });
    }

    pub(super) fn portal_setting_matters(namespace: &str, key: &str) -> bool {
        namespace == "org.freedesktop.appearance"
            || key.contains("icon-theme")
            || key.contains("gtk-theme")
            || key == "IconTheme"
            || namespace.starts_with("org.kde.kdeglobals.Colors")
            || namespace == "org.kde.kdeglobals.Icons"
            || namespace == "org.kde.kdeglobals.General"
    }

    /// dconf `Notify(prefix, changed_keys, tag)`: true when any changed key is
    /// under an interface path.
    fn dconf_change_matters(params: &gtk::glib::Variant) -> bool {
        let Some(prefix) = params.try_child_value(0).and_then(|v| v.str().map(str::to_owned)) else {
            return false;
        };
        let keys: Vec<String> = params
            .try_child_value(1)
            .and_then(|v| v.get::<Vec<String>>())
            .unwrap_or_default();
        let paths: Vec<String> = if keys.is_empty() {
            vec![prefix.clone()]
        } else {
            keys.iter().map(|k| format!("{prefix}{k}")).collect()
        };
        paths.iter().any(|p| dconf_path_matters(p))
    }

    pub(super) fn dconf_path_matters(path: &str) -> bool {
        DCONF_PREFIXES.iter().any(|pre| path.starts_with(pre) || pre.starts_with(path))
    }

    fn watched_dirs() -> Vec<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| crate::system::home_dir().join(".config"));
        let mut dirs = vec![
            config.clone(), // kdeglobals
            config.join("lxqt"),
            config.join("gtk-3.0"),
            config.join("gtk-4.0"),
        ];
        for comp in [
            "com.system76.CosmicTheme.Mode",
            "com.system76.CosmicTheme.Dark",
            "com.system76.CosmicTheme.Light",
            "com.system76.CosmicTk",
        ] {
            // v2 is COSMIC's current theme format, v1 the older one
            for v in ["v1", "v2"] {
                dirs.push(config.join("cosmic").join(comp).join(v));
            }
        }
        dirs
    }

    fn watch_dir(dir: PathBuf, tx: &Sender<&'static str>) {
        // Directories are watched (not files): settings tools replace files
        // atomically, and a directory that does not exist yet is skipped.
        if !dir.is_dir() {
            return;
        }
        let is_cosmic = dir.components().any(|c| c.as_os_str() == "cosmic");
        let Ok(monitor) = gio::File::for_path(&dir).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
        else {
            return;
        };
        let t = tx.clone();
        monitor.connect_changed(move |_, file, other, event| {
            use gio::FileMonitorEvent as E;
            if !matches!(event, E::ChangesDoneHint | E::Created | E::Deleted | E::MovedIn | E::Renamed) {
                return;
            }
            let named = |f: Option<&gio::File>| {
                f.and_then(|f| f.basename())
                    .and_then(|n| n.to_str().map(str::to_owned))
                    .is_some_and(|n| is_cosmic || WATCHED_FILES.contains(&n.as_str()))
            };
            if named(Some(file)) || named(other) {
                let _ = t.send("file");
            }
        });
        KEEP.with(|k| k.borrow_mut().push(monitor));
    }
}

#[cfg(not(target_os = "linux"))]
pub fn spawn_appearance_watcher(_app: tauri::AppHandle) {}

#[tauri::command]
pub async fn check_for_updates(force: bool) -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let fallback_url = "https://github.com/andremporto/cascade-files/releases/latest".to_string();
    if is_flatpak() && !force {
        return Ok(UpdateInfo {
            current_version: current_version.clone(),
            latest_version: current_version,
            has_update: false,
            release_url: fallback_url,
            release_notes: None,
            skipped_flatpak: true,
        });
    }
    tauri::async_runtime::spawn_blocking(move || {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "6",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                "User-Agent: cascade-files",
                "https://api.github.com/repos/andremporto/cascade-files/releases/latest",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err("Falha ao consultar GitHub Releases".into());
        }
        let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let tag = json
            .get("tag_name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Release sem tag_name".to_string())?;
        let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
        let release_url = json
            .get("html_url")
            .and_then(|v| v.as_str())
            .map(String::from)
            .unwrap_or(fallback_url);
        let release_notes = json
            .get("body")
            .and_then(|v| v.as_str())
            .map(|s| s.chars().take(400).collect());
        let has_update = is_newer_version(&current_version, &latest_version);
        Ok(UpdateInfo {
            current_version,
            latest_version,
            has_update,
            release_url,
            release_notes,
            skipped_flatpak: false,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn config_file(name: &str) -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_dir().join(".config"));
    base.join("cascade-files").join(name)
}

fn default_tags() -> Vec<TagDef> {
    vec![
        TagDef { id: "red".into(), name: "Vermelho".into(), color: "#ff3b30".into() },
        TagDef { id: "orange".into(), name: "Laranja".into(), color: "#ff9500".into() },
        TagDef { id: "yellow".into(), name: "Amarelo".into(), color: "#ffcc00".into() },
        TagDef { id: "green".into(), name: "Verde".into(), color: "#34c759".into() },
        TagDef { id: "blue".into(), name: "Azul".into(), color: "#007aff".into() },
        TagDef { id: "purple".into(), name: "Roxo".into(), color: "#af52de".into() },
        TagDef { id: "gray".into(), name: "Cinza".into(), color: "#8e8e93".into() },
    ]
}

#[tauri::command]
pub fn get_tags_store() -> TagsStore {
    let path = config_file("tags.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut parsed) = serde_json::from_str::<TagsStore>(&raw) {
            if parsed.tags.is_empty() {
                parsed.tags = default_tags();
            }
            return parsed;
        }
    }
    TagsStore {
        tags: default_tags(),
        assignments: HashMap::new(),
    }
}

#[tauri::command]
pub fn save_tags_store(store: TagsStore) -> Result<(), String> {
    let path = config_file("tags.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_tagged_entries(tag_id: String) -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = get_tags_store();
        let mut out = Vec::new();
        for (p_str, ids) in store.assignments {
            if ids.iter().any(|id| id == &tag_id) {
                let p = Path::new(&p_str);
                if p.exists() {
                    if let Ok(entry) = entry_from_path(p) {
                        out.push(entry);
                    }
                }
            }
        }
        sort_entries(&mut out);
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_folder_colors() -> HashMap<String, String> {
    let path = config_file("folder-colors.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn save_folder_colors(colors: HashMap<String, String>) -> Result<(), String> {
    let path = config_file("folder-colors.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&colors).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

const FOLDER_ICON_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico"];
const MAX_FOLDER_ICON_BYTES: u64 = 5 * 1024 * 1024;

pub(crate) fn folder_icons_dir() -> PathBuf {
    config_file("folder-icons")
}

#[tauri::command]
pub fn get_folder_icons() -> HashMap<String, FolderIcon> {
    fs::read_to_string(config_file("folder-icons.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn save_folder_icons(icons: HashMap<String, FolderIcon>) -> Result<(), String> {
    let path = config_file("folder-icons.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&icons).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;

    // Remove cópias que nenhuma pasta usa mais.
    if let Ok(dir) = fs::read_dir(folder_icons_dir()) {
        for file in dir.flatten().map(|f| f.path()) {
            if !icons.values().any(|used| Path::new(&used.image) == file) {
                let _ = fs::remove_file(file);
            }
        }
    }
    Ok(())
}

const MAX_FOLDER_ICON_DIM: i32 = 256;

fn maybe_downscale_raster_icon(source: &Path, ext: &str) -> Option<(Vec<u8>, &'static str)> {
    if matches!(ext, "svg" | "ico" | "gif") {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        let pb = gdk_pixbuf::Pixbuf::from_file(source).ok()?;
        let (w, h) = (pb.width(), pb.height());
        if w <= MAX_FOLDER_ICON_DIM && h <= MAX_FOLDER_ICON_DIM {
            return None;
        }
        let (nw, nh) = if w >= h {
            (
                MAX_FOLDER_ICON_DIM,
                ((h as f64 * MAX_FOLDER_ICON_DIM as f64) / w as f64).round().max(1.0) as i32,
            )
        } else {
            (
                ((w as f64 * MAX_FOLDER_ICON_DIM as f64) / h as f64).round().max(1.0) as i32,
                MAX_FOLDER_ICON_DIM,
            )
        };
        let scaled = pb.scale_simple(nw, nh, gdk_pixbuf::InterpType::Bilinear)?;
        let png_bytes = scaled.save_to_bufferv("png", &[]).ok()?;
        Some((png_bytes, "png"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = source;
        None
    }
}

/// Copia a imagem para a configuração do app, para o ícone não sumir se o original for movido.
fn import_folder_icon(source: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| FOLDER_ICON_EXTS.contains(&e.as_str()))
        .ok_or("Unsupported image format")?;
    let meta = fs::metadata(source).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_FOLDER_ICON_BYTES {
        return Err("Image must be a file of at most 5 MB".into());
    }
    let (bytes, out_ext) = match maybe_downscale_raster_icon(source, &ext) {
        Some((scaled, new_ext)) => (scaled, new_ext.to_string()),
        None => (fs::read(source).map_err(|e| e.to_string())?, ext),
    };
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let dest = dest_dir.join(format!("{:016x}.{out_ext}", hasher.finish()));
    fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Abre o seletor de arquivos nativo. Retorna `None` se o usuário cancelar.
#[tauri::command]
pub async fn choose_folder_icon(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    title: String,
    filter_name: String,
) -> Result<Option<String>, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, window, title, filter_name);
        Ok(None)
    }
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Option<PathBuf>>(1);
        app.run_on_main_thread(move || {
            use gtk::prelude::{FileChooserExt, NativeDialogExt};
            let parent = window.gtk_window().ok();
            let dialog = gtk::FileChooserNative::new(
                Some(&title),
                parent.as_ref(),
                gtk::FileChooserAction::Open,
                None,
                None,
            );
            dialog.set_modal(true);
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(&filter_name));
            for ext in FOLDER_ICON_EXTS {
                filter.add_pattern(&format!("*.{ext}"));
                filter.add_pattern(&format!("*.{}", ext.to_ascii_uppercase()));
            }
            dialog.add_filter(filter);
            let picked = (dialog.run() == gtk::ResponseType::Accept)
                .then(|| dialog.filename())
                .flatten();
            let _ = tx.send(picked);
        })
        .map_err(|e| e.to_string())?;

        tauri::async_runtime::spawn_blocking(move || {
            let Some(source) = rx.recv().map_err(|e| e.to_string())? else {
                return Ok(None);
            };
            let dest = import_folder_icon(&source, &folder_icons_dir())?;
            Ok(Some(dest.to_string_lossy().into_owned()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

#[tauri::command]
pub async fn copy_text_to_clipboard(app: tauri::AppHandle, text: String) -> Result<(), String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, text);
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let (tx, rx) = std::sync::mpsc::sync_channel::<()>(1);
        app.run_on_main_thread(move || {
            let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            clipboard.set_text(&text);
            clipboard.store();
            let _ = tx.send(());
        })
        .map_err(|e| e.to_string())?;
        let _ = tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(std::time::Duration::from_millis(1200))
        })
        .await;
        Ok(())
    }
}

fn classify_storage_bucket(path: &Path, is_root_fs: bool) -> usize {
    let s = path.to_string_lossy();
    if s.contains("/.local/share/flatpak/") {
        return 0; // apps
    }
    if is_root_fs
        && (s.starts_with("/usr/")
            || s.starts_with("/opt/")
            || s.starts_with("/var/lib/flatpak/")
            || s.starts_with("/var/lib/snapd/"))
    {
        return 0; // apps
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "appimage" | "deb" | "rpm" | "flatpak" | "exe" | "msi" | "so" | "bin" => 0,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "tiff" | "tif"
        | "avif" | "heic" | "psd" | "psb" | "raw" | "cr2" | "nef" | "dng" => 1,
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx"
        | "odp" | "txt" | "md" | "csv" | "json" | "xml" | "yaml" | "yml" | "toml" | "html"
        | "css" | "js" | "ts" | "tsx" | "rs" | "py" | "c" | "cpp" | "h" | "java" | "go"
        | "sh" | "sql" | "epub" => 2,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "flv" => 3,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus" | "aac" | "wma" => 4,
        _ => 5,
    }
}

fn analyze_dir_categories_sync(
    root: &Path,
    same_dev: bool,
    is_root_fs: bool,
    max_entries: usize,
    max_ms: u64,
) -> ([u64; 5], [u64; 5], bool) {
    let mut bytes = [0u64; 5];
    let mut counts = [0u64; 5];
    let mut partial = false;
    let started = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(max_ms);

    #[cfg(unix)]
    let root_dev = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(root).ok().map(|m| m.dev())
    };
    #[cfg(not(unix))]
    let _ = same_dev;

    let mut normal_queue = std::collections::VecDeque::new();
    let mut hidden_queue = std::collections::VecDeque::new();
    normal_queue.push_back(root.to_path_buf());
    let mut visited = 0usize;

    while let Some(dir) = normal_queue
        .pop_front()
        .or_else(|| hidden_queue.pop_front())
    {
        if visited >= max_entries || started.elapsed() >= limit {
            partial = true;
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            visited += 1;
            if visited >= max_entries || started.elapsed() >= limit {
                partial = true;
                break;
            }
            let p = item.path();
            let Ok(sym) = fs::symlink_metadata(&p) else {
                continue;
            };
            if sym.file_type().is_symlink() {
                continue;
            }
            #[cfg(unix)]
            if same_dev {
                use std::os::unix::fs::MetadataExt;
                if let Some(rd_id) = root_dev {
                    if sym.dev() != rd_id {
                        continue;
                    }
                }
            }
            if sym.is_dir() {
                if is_root_fs {
                    let s = p.to_string_lossy();
                    if matches!(
                        s.as_ref(),
                        "/proc" | "/sys" | "/dev" | "/run" | "/snap" | "/media" | "/mnt"
                    ) {
                        continue;
                    }
                }
                let fname = item.file_name();
                if fname == "lost+found" {
                    continue;
                }
                if fname.to_string_lossy().starts_with('.') {
                    hidden_queue.push_back(p);
                } else {
                    normal_queue.push_back(p);
                }
            } else if sym.is_file() {
                let b = classify_storage_bucket(&p, is_root_fs);
                if b < 5 {
                    bytes[b] = bytes[b].saturating_add(sym.len());
                    counts[b] = counts[b].saturating_add(1);
                }
            }
        }
    }
    (bytes, counts, partial)
}

#[tauri::command]
pub async fn analyze_drive_storage(mount_point: String) -> Result<DriveStorageReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let drives = list_drives_sync().unwrap_or_default();
        let matched = drives.into_iter().find(|d| d.mount_point == mount_point);
        let (name, device, total_bytes, used_bytes, avail_bytes, removable) = match matched {
            Some(d) => (
                d.name,
                d.device,
                d.total_bytes,
                d.used_bytes,
                d.avail_bytes,
                d.removable,
            ),
            None => {
                let out = Command::new("df")
                    .args(["-B1", "--output=source,size,used,avail", &mount_point])
                    .output()
                    .map_err(|e| e.to_string())?;
                let line = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .nth(1)
                    .unwrap_or("")
                    .to_string();
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 4 {
                    return Err("Não foi possível obter informações do disco.".into());
                }
                let n = parts.len();
                let dev = parts[..n - 3].join(" ");
                let total = parts[n - 3].parse().unwrap_or(0);
                let used = parts[n - 2].parse().unwrap_or(0);
                let avail = parts[n - 1].parse().unwrap_or(0);
                let label = if mount_point == "/" {
                    "Sistema de Arquivos".to_string()
                } else {
                    mount_point
                        .rsplit('/')
                        .next()
                        .unwrap_or(&mount_point)
                        .to_string()
                };
                (label, dev, total, used, avail, false)
            }
        };

        let is_root = mount_point == "/";
        let (bytes, counts, partial) = if is_root {
            let mut b = [0u64; 5];
            let mut c = [0u64; 5];
            let mut part = false;
            let home = crate::fs_ops::home_dir();
            let home_on_root = {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    matches!(
                        (fs::metadata(&home), fs::metadata("/")),
                        (Ok(hm), Ok(rm)) if hm.dev() == rm.dev()
                    )
                }
                #[cfg(not(unix))]
                {
                    home.exists()
                }
            };
            if home_on_root {
                let (hb, hc, hp) =
                    analyze_dir_categories_sync(&home, true, false, 250_000, 5_000);
                for i in 0..5 {
                    b[i] = b[i].saturating_add(hb[i]);
                    c[i] = c[i].saturating_add(hc[i]);
                }
                part |= hp;
            }
            for app_dir in ["/usr", "/opt", "/var/lib/flatpak", "/var/lib/snapd"] {
                let ap = Path::new(app_dir);
                if !ap.exists() {
                    continue;
                }
                let (ab, ac, ap_part) = analyze_dir_categories_sync(ap, true, true, 90_000, 1_500);
                let total_app_bytes: u64 = ab.iter().sum();
                let total_app_files: u64 = ac.iter().sum();
                b[0] = b[0].saturating_add(total_app_bytes);
                c[0] = c[0].saturating_add(total_app_files);
                part |= ap_part;
            }
            (b, c, part)
        } else {
            analyze_dir_categories_sync(Path::new(&mount_point), true, false, 350_000, 12_000)
        };
        let known_sum: u64 = bytes.iter().sum();
        let other_bytes = used_bytes.saturating_sub(known_sum);

        let categories = vec![
            StorageCategory {
                id: "apps".into(),
                label: "Aplicativos".into(),
                color: "#E05A4F".into(),
                bytes: bytes[0],
                files: counts[0],
            },
            StorageCategory {
                id: "images".into(),
                label: "Imagens".into(),
                color: "#D99B26".into(),
                bytes: bytes[1],
                files: counts[1],
            },
            StorageCategory {
                id: "documents".into(),
                label: "Documentos".into(),
                color: "#4C7BD9".into(),
                bytes: bytes[2],
                files: counts[2],
            },
            StorageCategory {
                id: "videos".into(),
                label: "Vídeos".into(),
                color: "#2FA86E".into(),
                bytes: bytes[3],
                files: counts[3],
            },
            StorageCategory {
                id: "audio".into(),
                label: "Áudios".into(),
                color: "#8B63D2".into(),
                bytes: bytes[4],
                files: counts[4],
            },
            StorageCategory {
                id: "other".into(),
                label: "Sistema e Outros".into(),
                color: "#A3A19D".into(),
                bytes: other_bytes,
                files: 0,
            },
        ];

        Ok(DriveStorageReport {
            mount_point,
            name,
            device,
            total_bytes,
            used_bytes,
            avail_bytes,
            removable,
            categories,
            partial,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn dir_size_and_count(root: &Path) -> (u64, u64) {
    if !root.exists() {
        return (0, 0);
    }
    let mut total_bytes = 0u64;
    let mut count = 0u64;
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(root.to_path_buf());
    while let Some(dir) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            let p = item.path();
            let Ok(sym) = fs::symlink_metadata(&p) else {
                continue;
            };
            if sym.file_type().is_symlink() {
                count = count.saturating_add(1);
                continue;
            }
            if sym.is_dir() {
                queue.push_back(p);
            } else if sym.is_file() {
                total_bytes = total_bytes.saturating_add(sym.len());
                count = count.saturating_add(1);
            }
        }
    }
    (total_bytes, count)
}

fn clear_dir_contents(dir: &Path, skip_names: &[&str]) -> (u64, Vec<String>) {
    let mut freed = 0u64;
    let mut errors = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, errors);
    };
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if skip_names.iter().any(|&s| s == name) {
            continue;
        }
        let p = item.path();
        let Ok(sym) = fs::symlink_metadata(&p) else {
            continue;
        };
        if sym.file_type().is_symlink() || sym.is_file() {
            let sz = if sym.is_file() { sym.len() } else { 0 };
            match fs::remove_file(&p) {
                Ok(_) => freed = freed.saturating_add(sz),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound
                    ) => {}
                Err(e) => errors.push(format!("{}: {}", p.display(), e)),
            }
        } else if sym.is_dir() {
            let (sz, _) = dir_size_and_count(&p);
            match fs::remove_dir_all(&p) {
                Ok(_) => freed = freed.saturating_add(sz),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound
                    ) => {}
                Err(e) => errors.push(format!("{}: {}", p.display(), e)),
            }
        }
    }
    (freed, errors)
}

/// Apaga as imagens copiadas e a lista que liga cada pasta à sua imagem.
fn clear_folder_icons(icons_dir: &Path, index: &Path) -> (u64, Vec<String>) {
    let (freed, mut errors) = clear_dir_contents(icons_dir, &[]);
    if let Err(e) = fs::remove_file(index) {
        if e.kind() != std::io::ErrorKind::NotFound {
            errors.push(format!("{}: {}", index.display(), e));
        }
    }
    (freed, errors)
}

fn current_uid() -> Option<u32> {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok())
}

const USER_CACHE_SKIP: &[&str] = &[
    "thumbnails",
    "cascade-files",
    "dconf",
    "fontconfig",
    "mesa_shader_cache",
    "gstreamer-1.0",
    "tracker3",
    "gvfs",
    "ibus",
];

fn measure_user_cache(cache_dir: &Path) -> (u64, u64) {
    let mut total = 0u64;
    let mut count = 0u64;
    let Ok(rd) = fs::read_dir(cache_dir) else {
        return (0, 0);
    };
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if USER_CACHE_SKIP.iter().any(|&s| s == name) {
            continue;
        }
        let p = item.path();
        let Ok(sym) = fs::symlink_metadata(&p) else {
            continue;
        };
        if sym.is_dir() {
            let (b, c) = dir_size_and_count(&p);
            total = total.saturating_add(b);
            count = count.saturating_add(c);
        } else if sym.is_file() {
            total = total.saturating_add(sym.len());
            count = count.saturating_add(1);
        }
    }
    (total, count)
}

fn measure_flatpak_cache(var_app_dir: &Path) -> (u64, u64) {
    let mut total = 0u64;
    let mut count = 0u64;
    let Ok(rd) = fs::read_dir(var_app_dir) else {
        return (0, 0);
    };
    for item in rd.flatten() {
        let cdir = item.path().join("cache");
        if cdir.is_dir() {
            let (b, c) = dir_size_and_count(&cdir);
            total = total.saturating_add(b);
            count = count.saturating_add(c);
        }
    }
    (total, count)
}

fn measure_old_user_tmp(uid: Option<u32>) -> (u64, u64) {
    let Some(my_uid) = uid else {
        return (0, 0);
    };
    let mut total = 0u64;
    let mut count = 0u64;
    let cutoff = std::time::Duration::from_secs(24 * 3600);
    let now = std::time::SystemTime::now();
    let Ok(rd) = fs::read_dir("/tmp") else {
        return (0, 0);
    };
    for item in rd.flatten() {
        let p = item.path();
        let Ok(sym) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !sym.is_file() {
            continue;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if sym.uid() != my_uid {
                continue;
            }
        }
        if let Ok(mtime) = sym.modified() {
            if now.duration_since(mtime).unwrap_or_default() >= cutoff {
                total = total.saturating_add(sym.len());
                count = count.saturating_add(1);
            }
        }
    }
    (total, count)
}

fn measure_apt_cache() -> (u64, u64) {
    let dir = Path::new("/var/cache/apt/archives");
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut total = 0u64;
    let mut count = 0u64;
    for item in rd.flatten() {
        let p = item.path();
        if p.extension().and_then(|e| e.to_str()) == Some("deb") {
            if let Ok(m) = fs::symlink_metadata(&p) {
                if m.is_file() {
                    total = total.saturating_add(m.len());
                    count = count.saturating_add(1);
                }
            }
        }
    }
    (total, count)
}

fn measure_pacman_cache() -> (u64, u64) {
    let dir = Path::new("/var/cache/pacman/pkg");
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut total = 0u64;
    let mut count = 0u64;
    for item in rd.flatten() {
        let p = item.path();
        if let Ok(m) = fs::symlink_metadata(&p) {
            if m.is_file() {
                total = total.saturating_add(m.len());
                count = count.saturating_add(1);
            }
        }
    }
    (total, count)
}

fn measure_dnf_cache() -> (u64, u64) {
    let (b1, c1) = dir_size_and_count(Path::new("/var/cache/dnf"));
    let (b2, c2) = dir_size_and_count(Path::new("/var/cache/libdnf5"));
    (b1.saturating_add(b2), c1.saturating_add(c2))
}

fn scan_cleaner_sync() -> Vec<CleanerCategory> {
    let home = home_dir();
    let cache_dir = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".cache"));
    let data_dir = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".local/share"));

    let (trash_f_b, trash_f_c) = dir_size_and_count(&data_dir.join("Trash/files"));
    let (trash_i_b, trash_i_c) = dir_size_and_count(&data_dir.join("Trash/info"));

    let (th_b, th_c) = dir_size_and_count(&cache_dir.join("thumbnails"));
    let (cc_b, cc_c) = dir_size_and_count(&cache_dir.join("cascade-files"));

    let (uc_b, uc_c) = measure_user_cache(&cache_dir);
    let (fp_b, fp_c) = measure_flatpak_cache(&home.join(".var/app"));
    let (tmp_b, tmp_c) = measure_old_user_tmp(current_uid());

    let mut categories = vec![
        CleanerCategory {
            id: "trash".into(),
            name: "Lixeira".into(),
            description: "Arquivos excluídos aguardando remoção definitiva".into(),
            bytes: trash_f_b.saturating_add(trash_i_b),
            item_count: trash_f_c.saturating_add(trash_i_c),
            requires_root: false,
            default_selected: true,
        },
        CleanerCategory {
            id: "thumbnails".into(),
            name: "Miniaturas e Previews".into(),
            description: "Cache de miniaturas do sistema e prévias do Cascade".into(),
            bytes: th_b.saturating_add(cc_b),
            item_count: th_c.saturating_add(cc_c),
            requires_root: false,
            default_selected: true,
        },
        CleanerCategory {
            id: "user_cache".into(),
            name: "Cache de Aplicativos".into(),
            description: "Arquivos temporários em ~/.cache (configurações intactas)".into(),
            bytes: uc_b,
            item_count: uc_c,
            requires_root: false,
            default_selected: true,
        },
        CleanerCategory {
            id: "flatpak_cache".into(),
            name: "Cache de Apps Flatpak".into(),
            description: "Somente subpastas cache/ em ~/.var/app".into(),
            bytes: fp_b,
            item_count: fp_c,
            requires_root: false,
            default_selected: true,
        },
        CleanerCategory {
            id: "user_tmp".into(),
            name: "Temporários Antigos".into(),
            description: "Arquivos do seu usuário em /tmp com mais de 24 horas".into(),
            bytes: tmp_b,
            item_count: tmp_c,
            requires_root: false,
            default_selected: true,
        },
    ];

    // Só aparece para quem usa ícones personalizados.
    let (icons_b, icons_c) = dir_size_and_count(&folder_icons_dir());
    if icons_c > 0 {
        categories.push(CleanerCategory {
            id: "folder_icons".into(),
            name: "Ícones de Pastas".into(),
            description: "Imagens dos ícones personalizados. Ao limpar, as pastas voltam ao ícone padrão".into(),
            bytes: icons_b,
            item_count: icons_c,
            requires_root: false,
            default_selected: false,
        });
    }

    if Path::new("/var/cache/apt/archives").is_dir() {
        let (apt_b, apt_c) = measure_apt_cache();
        categories.push(CleanerCategory {
            id: "apt_cache".into(),
            name: "Cache de Pacotes APT".into(),
            description: "Instaladores .deb já aplicados em /var/cache/apt/archives".into(),
            bytes: apt_b,
            item_count: apt_c,
            requires_root: true,
            default_selected: false,
        });
    }

    if Path::new("/var/cache/pacman/pkg").is_dir() {
        let (pac_b, pac_c) = measure_pacman_cache();
        categories.push(CleanerCategory {
            id: "pacman_cache".into(),
            name: "Cache de Pacotes Pacman".into(),
            description: "Pacotes baixados em /var/cache/pacman/pkg".into(),
            bytes: pac_b,
            item_count: pac_c,
            requires_root: true,
            default_selected: false,
        });
    }

    if Path::new("/var/cache/dnf").is_dir() || Path::new("/var/cache/libdnf5").is_dir() {
        let (dnf_b, dnf_c) = measure_dnf_cache();
        categories.push(CleanerCategory {
            id: "dnf_cache".into(),
            name: "Cache de Pacotes DNF".into(),
            description: "Pacotes RPM baixados em /var/cache/dnf".into(),
            bytes: dnf_b,
            item_count: dnf_c,
            requires_root: true,
            default_selected: false,
        });
    }

    if Path::new("/var/log/journal").is_dir() {
        let (log_b, log_c) = dir_size_and_count(Path::new("/var/log/journal"));
        categories.push(CleanerCategory {
            id: "system_logs".into(),
            name: "Logs Antigos do Sistema".into(),
            description: "Reduz logs do systemd journal mantendo os últimos 7 dias".into(),
            bytes: log_b,
            item_count: log_c,
            requires_root: true,
            default_selected: false,
        });
    }

    categories
}

#[tauri::command]
pub async fn scan_cleaner() -> Result<Vec<CleanerCategory>, String> {
    tauri::async_runtime::spawn_blocking(scan_cleaner_sync)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_cleaner(category_ids: Vec<String>) -> Result<CleanerResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home_dir();
        let cache_dir = std::env::var("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".cache"));
        let data_dir = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".local/share"));

        let mut freed_bytes = 0u64;
        let mut cleaned_ids = Vec::new();
        let mut errors = Vec::new();
        let mut need_apt = false;
        let mut need_pacman = false;
        let mut need_dnf = false;
        let mut need_logs = false;

        for id in &category_ids {
            match id.as_str() {
                "trash" => {
                    let (b1, e1) = clear_dir_contents(&data_dir.join("Trash/files"), &[]);
                    let (b2, e2) = clear_dir_contents(&data_dir.join("Trash/info"), &[]);
                    freed_bytes = freed_bytes.saturating_add(b1).saturating_add(b2);
                    errors.extend(e1);
                    errors.extend(e2);
                    cleaned_ids.push(id.clone());
                }
                "thumbnails" => {
                    let (b1, e1) = clear_dir_contents(&cache_dir.join("thumbnails"), &[]);
                    let (b2, e2) = clear_dir_contents(&cache_dir.join("cascade-files"), &[]);
                    freed_bytes = freed_bytes.saturating_add(b1).saturating_add(b2);
                    errors.extend(e1);
                    errors.extend(e2);
                    cleaned_ids.push(id.clone());
                }
                "user_cache" => {
                    let (b, errs) = clear_dir_contents(&cache_dir, USER_CACHE_SKIP);
                    freed_bytes = freed_bytes.saturating_add(b);
                    errors.extend(errs);
                    cleaned_ids.push(id.clone());
                }
                "flatpak_cache" => {
                    if let Ok(rd) = fs::read_dir(home.join(".var/app")) {
                        for item in rd.flatten() {
                            let cdir = item.path().join("cache");
                            if cdir.is_dir() {
                                let (b, errs) = clear_dir_contents(&cdir, &[]);
                                freed_bytes = freed_bytes.saturating_add(b);
                                errors.extend(errs);
                            }
                        }
                    }
                    cleaned_ids.push(id.clone());
                }
                "user_tmp" => {
                    if let Some(my_uid) = current_uid() {
                        let cutoff = std::time::Duration::from_secs(24 * 3600);
                        let now = std::time::SystemTime::now();
                        if let Ok(rd) = fs::read_dir("/tmp") {
                            for item in rd.flatten() {
                                let p = item.path();
                                let Ok(sym) = fs::symlink_metadata(&p) else {
                                    continue;
                                };
                                if !sym.is_file() {
                                    continue;
                                }
                                #[cfg(unix)]
                                {
                                    use std::os::unix::fs::MetadataExt;
                                    if sym.uid() != my_uid {
                                        continue;
                                    }
                                }
                                if let Ok(mtime) = sym.modified() {
                                    if now.duration_since(mtime).unwrap_or_default() >= cutoff {
                                        let sz = sym.len();
                                        if fs::remove_file(&p).is_ok() {
                                            freed_bytes = freed_bytes.saturating_add(sz);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    cleaned_ids.push(id.clone());
                }
                "folder_icons" => {
                    let (b, errs) = clear_folder_icons(
                        &folder_icons_dir(),
                        &config_file("folder-icons.json"),
                    );
                    freed_bytes = freed_bytes.saturating_add(b);
                    if errs.is_empty() {
                        cleaned_ids.push(id.clone());
                    }
                    errors.extend(errs);
                }
                "apt_cache" => need_apt = true,
                "pacman_cache" => need_pacman = true,
                "dnf_cache" => need_dnf = true,
                "system_logs" => need_logs = true,
                _ => {}
            }
        }

        if need_apt || need_pacman || need_dnf || need_logs {
            let apt_before = if need_apt { measure_apt_cache().0 } else { 0 };
            let pacman_before = if need_pacman { measure_pacman_cache().0 } else { 0 };
            let dnf_before = if need_dnf { measure_dnf_cache().0 } else { 0 };
            let logs_before = if need_logs {
                dir_size_and_count(Path::new("/var/log/journal")).0
            } else {
                0
            };
            let mut cmds = Vec::new();
            if need_apt {
                cmds.push("apt-get clean");
            }
            if need_pacman {
                cmds.push("if command -v paccache >/dev/null 2>&1; then paccache -rk1; else pacman -Sc --noconfirm; fi");
            }
            if need_dnf {
                cmds.push("dnf clean packages");
            }
            if need_logs {
                cmds.push("journalctl --rotate && journalctl --vacuum-time=7d && if [ -r /etc/machine-id ]; then mid=$(tr -d ' \\n\\r' </etc/machine-id); for d in /var/log/journal/*/; do [ -d \"$d\" ] || continue; base=$(basename \"$d\"); if [ -n \"$mid\" ] && [ \"$base\" != \"$mid\" ] && [ -z \"$(find \"$d\" -type f -mtime -7 2>/dev/null)\" ]; then rm -rf \"$d\"; fi; done; fi");
            }
            let joined = cmds.join(" && ");
            match host_command("pkexec").args(["sh", "-c", &joined]).output() {
                Ok(out) if out.status.success() => {
                    if need_apt {
                        let after = measure_apt_cache().0;
                        let freed = apt_before.saturating_sub(after);
                        freed_bytes = freed_bytes.saturating_add(freed);
                        if freed > 0 || after == 0 {
                            cleaned_ids.push("apt_cache".into());
                        }
                    }
                    if need_pacman {
                        let after = measure_pacman_cache().0;
                        let freed = pacman_before.saturating_sub(after);
                        freed_bytes = freed_bytes.saturating_add(freed);
                        if freed > 0 || after == 0 {
                            cleaned_ids.push("pacman_cache".into());
                        }
                    }
                    if need_dnf {
                        let after = measure_dnf_cache().0;
                        let freed = dnf_before.saturating_sub(after);
                        freed_bytes = freed_bytes.saturating_add(freed);
                        if freed > 0 || after == 0 {
                            cleaned_ids.push("dnf_cache".into());
                        }
                    }
                    if need_logs {
                        let after = dir_size_and_count(Path::new("/var/log/journal")).0;
                        let freed = logs_before.saturating_sub(after);
                        freed_bytes = freed_bytes.saturating_add(freed);
                        if freed > 0 || after == 0 {
                            cleaned_ids.push("system_logs".into());
                        }
                    }
                }
                Ok(out) => {
                    let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    errors.push(if msg.is_empty() {
                        "Autenticação cancelada ou não autorizada.".into()
                    } else {
                        msg
                    });
                }
                Err(e) => errors.push(format!("Falha ao executar pkexec: {e}")),
            }
        }

        CleanerResult {
            freed_bytes,
            cleaned_ids,
            errors,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn imports_only_supported_folder_icons() {
        let root = std::env::temp_dir().join(format!("cascade-icon-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let image = root.join("Photo.PNG");
        let text = root.join("notes.txt");
        std::fs::write(&image, b"png").unwrap();
        std::fs::write(&text, b"txt").unwrap();
        let dest = root.join("icons");

        let copied = super::import_folder_icon(&image, &dest).unwrap();
        assert_eq!(copied.extension().unwrap(), "png");
        assert_eq!(std::fs::read(&copied).unwrap(), b"png");
        assert!(super::import_folder_icon(&text, &dest).is_err());

        std::fs::remove_dir_all(&root).unwrap();
    }

    use super::*;

    #[test]
    fn parse_gio_mime_pt_br() {
        let out = "Aplicativo padrão para “image/png”: org.gnome.Loupe.desktop\nAplicativos registrados:\n\tcom.tenzen.photon.desktop\n\torg.gnome.Loupe.desktop\nAplicativos recomendados:\n\tcom.tenzen.photon.desktop\n";
        assert_eq!(
            parse_gio_mime_ids(out),
            vec!["org.gnome.Loupe.desktop", "com.tenzen.photon.desktop"]
        );
    }

    #[test]
    fn base64_encode_rfc4648() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn resolve_cli_target_file_and_uri() {
        let d = std::env::temp_dir().join(format!("cascade-cli-{}", std::process::id()));
        let sub = d.join("Área Test");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("foto 1.png");
        fs::write(&file, "x").unwrap();

        let t_dir = resolve_cli_target(&sub.to_string_lossy()).unwrap();
        assert_eq!(t_dir.dir, fs::canonicalize(&sub).unwrap().to_string_lossy());
        assert_eq!(t_dir.select, None);

        let uri = url::Url::from_file_path(&file).unwrap().to_string();
        let t_file = resolve_cli_target(&uri).unwrap();
        assert_eq!(t_file.dir, fs::canonicalize(&sub).unwrap().to_string_lossy());
        assert_eq!(
            t_file.select.as_deref(),
            Some(fs::canonicalize(&file).unwrap().to_string_lossy().as_ref())
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn clipboard_uri_encode_decode_special_chars() {
        let inputs = vec![
            "/tmp/açaí café.txt".to_string(),
            "/tmp/hash#q?pct%dir/file.txt".to_string(),
            "/tmp/bad\nname.txt".to_string(),
        ];
        let uris = encode_clipboard_uris(&inputs);
        assert_eq!(uris.len(), 3);
        assert!(!uris[2].contains('\n'));
        assert!(uris[2].contains("%0A"));
        for (raw, uri) in inputs.iter().zip(uris.iter()) {
            assert_eq!(decode_file_uri_line(uri).as_deref(), Some(raw.as_str()));
        }
    }

    #[test]
    fn parse_gnome_copied_files_copy_cut_and_invalid() {
        let copy_data = b"copy\nfile:///tmp/a%20b.txt\nfile:///tmp/c%23d.txt\0";
        let parsed_copy = parse_gnome_copied_files(copy_data).unwrap();
        assert_eq!(
            parsed_copy,
            SystemClipboardData {
                mode: "copy".into(),
                paths: vec!["/tmp/a b.txt".into(), "/tmp/c#d.txt".into()],
            }
        );

        let cut_data = b"cut\r\nfile:///tmp/move%20me.txt\r\n";
        let parsed_cut = parse_gnome_copied_files(cut_data).unwrap();
        assert_eq!(parsed_cut.mode, "cut");
        assert_eq!(parsed_cut.paths, vec!["/tmp/move me.txt"]);

        assert_eq!(parse_gnome_copied_files(b"invalid\nfile:///tmp/x"), None);
        assert_eq!(parse_gnome_copied_files(b"copy\n"), None);
    }

    #[test]
    fn parse_uri_list_filters_comments_and_non_file_schemes() {
        let payload = b"# comment line\r\n\r\nfile:///tmp/uno.txt\r\nhttps://example.com/nope\r\nfile://localhost/tmp/dos%202.txt\r\n";
        let paths = parse_uri_list(payload);
        assert_eq!(paths, vec!["/tmp/uno.txt", "/tmp/dos 2.txt"]);
    }

    #[test]
    fn parse_kde_cutselection_values() {
        assert!(parse_kde_cutselection(b"1"));
        assert!(parse_kde_cutselection(b"1\n"));
        assert!(parse_kde_cutselection(b"1\0"));
        assert!(!parse_kde_cutselection(b"0"));
        assert!(!parse_kde_cutselection(b""));
    }

    #[test]
    fn parse_button_layout_right_left_and_fallback() {
        assert_eq!(
            parse_button_layout("':minimize,maximize,close'"),
            (
                "right".into(),
                vec!["minimize".into(), "maximize".into(), "close".into()]
            )
        );
        assert_eq!(
            parse_button_layout("close,minimize,maximize:"),
            (
                "left".into(),
                vec!["close".into(), "minimize".into(), "maximize".into()]
            )
        );
        assert_eq!(
            parse_button_layout("appmenu:close"),
            ("right".into(), vec!["close".into()])
        );
        assert_eq!(
            parse_button_layout(""),
            (
                "right".into(),
                vec!["minimize".into(), "maximize".into(), "close".into()]
            )
        );
    }

    #[test]
    fn parse_css_window_controls_colloid_dots() {
        let css = r#"
            windowcontrols > button.minimize:hover:not(.opaque),
            windowcontrols > button.maximize:hover:not(.opaque),
            windowcontrols > button.close:hover:not(.opaque) {
                color: white;
            }
            windowcontrols > button.minimize:not(.raised) > image {
                background-color: #fdbe04;
            }
            windowcontrols > button.maximize:not(.raised) > image {
                background-color: #38c76a;
            }
            windowcontrols > button.close:not(.raised) > image {
                background-color: #fd5f51;
            }
        "#;
        let (assets, dots, _) = parse_css_window_controls(css, Path::new("/tmp"));
        assert!(assets.is_none());
        assert_eq!(
            dots,
            Some(WindowControlsDotColors {
                minimize: "#fdbe04".into(),
                maximize: "#38c76a".into(),
                close: "#fd5f51".into(),
                icon_color: "#ffffff".into(),
            })
        );
    }

    #[test]
    fn parse_css_window_controls_whitesur_assets() {
        let d = std::env::temp_dir().join(format!("cascade-wc-assets-{}", std::process::id()));
        let assets_dir = d.join("windows-assets");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&assets_dir).unwrap();
        for name in [
            "min.png",
            "max.png",
            "close.png",
            "close-hover.png",
            "close-backdrop.png",
        ] {
            fs::write(assets_dir.join(name), b"\x89PNG\r\n\x1a\nfake").unwrap();
        }
        let css = r#"
            headerbar windowcontrols button.minimize {
                background-image: -gtk-scaled(url("windows-assets/min.png"));
            }
            headerbar windowcontrols button.maximize {
                background-image: url("windows-assets/max.png");
            }
            headerbar windowcontrols button.close {
                background-image: url("windows-assets/close.png");
            }
            headerbar windowcontrols button.close:hover {
                background-image: url("windows-assets/close-hover.png");
            }
            headerbar windowcontrols button.close:backdrop {
                background-image: url("windows-assets/close-backdrop.png");
            }
        "#;
        let (assets, _, _) = parse_css_window_controls(css, &d);
        let parsed = assets.expect("expected assets");
        assert!(parsed.minimize.normal.starts_with("data:image/png;base64,"));
        assert!(parsed.maximize.normal.starts_with("data:image/png;base64,"));
        assert!(parsed.close.normal.starts_with("data:image/png;base64,"));
        assert!(parsed.close.hover.is_some());
        assert!(parsed.close.backdrop.is_some());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parse_css_window_controls_stock_monochrome_falls_back_to_none() {
        let css = r#"
            windowcontrols > button.minimize { background-color: #dcdcdc; }
            windowcontrols > button.maximize { background-color: #dcdcdc; }
            windowcontrols > button.close { background-color: #dcdcdc; }
        "#;
        let (assets, dots, _) = parse_css_window_controls(css, Path::new("/tmp"));
        assert!(assets.is_none());
        assert!(dots.is_none());
    }

    #[test]
    fn tags_default_palette_has_seven_finder_colors() {
        let tags = default_tags();
        assert_eq!(tags.len(), 7);
        assert_eq!(tags[0].id, "red");
        assert_eq!(tags[6].id, "gray");
    }

    #[test]
    fn analyze_dir_categories_classifies_files() {
        let d = std::env::temp_dir().join(format!("cascade-storage-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("foto.png"), vec![1u8; 100]).unwrap();
        fs::write(d.join("doc.pdf"), vec![2u8; 200]).unwrap();
        fs::write(d.join("clip.mp4"), vec![3u8; 300]).unwrap();
        fs::write(d.join("song.mp3"), vec![4u8; 400]).unwrap();
        fs::write(d.join("app.deb"), vec![5u8; 500]).unwrap();

        let (bytes, counts, partial) = analyze_dir_categories_sync(&d, false, false, 1000, 2000);
        assert!(!partial);
        assert_eq!(bytes, [500, 100, 200, 300, 400]);
        assert_eq!(counts, [1, 1, 1, 1, 1]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn clear_dir_contents_respects_exclusions() {
        let d = std::env::temp_dir().join(format!("cascade-clean-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("keep_me")).unwrap();
        fs::create_dir_all(d.join("drop_me")).unwrap();
        fs::write(d.join("keep_me/a.bin"), vec![1u8; 64]).unwrap();
        fs::write(d.join("drop_me/b.bin"), vec![2u8; 128]).unwrap();
        fs::write(d.join("junk.tmp"), vec![3u8; 32]).unwrap();

        let (freed, errs) = clear_dir_contents(&d, &["keep_me"]);
        assert!(errs.is_empty());
        assert_eq!(freed, 160);
        assert!(d.join("keep_me/a.bin").exists());
        assert!(!d.join("drop_me").exists());
        assert!(!d.join("junk.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parses_accent_colors() {
        assert_eq!(
            parse_portal_accent_color("(<<(0.23921568691730499, 0.68235296010971069, 0.91372549533843994)>>,)"),
            Some("#3daee9".into())
        );
        assert_eq!(parse_portal_accent_color("(<(-1.0, -1.0, -1.0)>,)"), None);
        assert_eq!(parse_portal_accent_color("(<uint32 0>,)"), None);
        let kde = "[General]\nAccentColor=233,100,58\n[Colors:Selection]\nBackgroundNormal=61,174,233\n";
        assert_eq!(parse_kdeglobals_accent_color(kde), Some("#e9643a".into()));
        let kde_sel = "[Colors:Selection]\nBackgroundNormal=61,174,233\n";
        assert_eq!(parse_kdeglobals_accent_color(kde_sel), Some("#3daee9".into()));
        assert_eq!(gnome_accent_hex("teal"), Some("#2190a4"));
        assert_eq!(gnome_accent_hex("nope"), None);
    }

    #[test]
    fn parses_cosmic_flags() {
        assert_eq!(parse_cosmic_bool("true\n"), Some(true));
        assert_eq!(parse_cosmic_bool("false"), Some(false));
        assert_eq!(parse_cosmic_bool("(oops)"), None);
    }

    #[test]
    fn parses_desktop_fonts() {
        assert_eq!(
            parse_cosmic_font(r#"(family: "Fira Sans", weight: Normal, stretch: Normal, style: Normal)"#),
            Some("Fira Sans".into())
        );
        assert_eq!(parse_cosmic_font(""), None);
        assert_eq!(parse_gnome_font("Cantarell 11"), Some("Cantarell".into()));
        assert_eq!(parse_gnome_font("Noto Sans Bold 10.5"), Some("Noto Sans Bold".into()));
        assert_eq!(
            parse_kde_font("[General]\nfont=Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\n"),
            Some("Noto Sans".into())
        );
        assert_eq!(parse_kde_font("[KDE]\nfont=Nope,10\n"), None);
        assert_eq!(clean_font_family("Evil\"; } body {"), Some("Evil  body".into()));
    }

    #[test]
    fn parses_desktop_names() {
        assert_eq!(parse_desktop_name("KDE"), Some("kde"));
        assert_eq!(parse_desktop_name("ubuntu:GNOME"), Some("gnome"));
        assert_eq!(parse_desktop_name("plasmawayland"), Some("kde"));
        assert_eq!(parse_desktop_name("COSMIC"), Some("cosmic"));
        assert_eq!(parse_desktop_name("X-Cinnamon"), Some("cinnamon"));
        assert_eq!(parse_desktop_name("XFCE"), Some("xfce"));
        assert_eq!(parse_desktop_name("MATE"), Some("mate"));
        assert_eq!(parse_desktop_name("LXQt"), Some("lxqt"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn appearance_signals_are_filtered() {
        use super::appearance_watch::{dconf_path_matters, portal_setting_matters};
        assert!(portal_setting_matters("org.freedesktop.appearance", "color-scheme"));
        assert!(portal_setting_matters("org.gnome.desktop.interface", "icon-theme"));
        assert!(portal_setting_matters("org.kde.kdeglobals.Colors:Window", "BackgroundNormal"));
        assert!(!portal_setting_matters("org.gnome.desktop.interface", "clock-format"));
        assert!(dconf_path_matters("/org/cinnamon/desktop/interface/gtk-theme"));
        assert!(dconf_path_matters("/org/mate/desktop/interface/icon-theme"));
        assert!(dconf_path_matters("/org/")); // a whole-tree reset
        assert!(!dconf_path_matters("/org/gnome/desktop/background/picture-uri"));
    }

    #[test]
    fn user_folder_set_to_home_is_turned_off() {
        let home = home_dir().to_string_lossy().to_string();
        let mut map = HashMap::new();
        map.insert("XDG_DOCUMENTS_DIR".to_string(), home.clone());
        map.insert("XDG_MUSIC_DIR".to_string(), format!("{home}/"));
        map.insert("XDG_PICTURES_DIR".to_string(), format!("{home}/Fotos"));
        assert_eq!(xdg_dir(&map, "XDG_DOCUMENTS_DIR", "DOCUMENTS", "Documents"), None);
        assert_eq!(xdg_dir(&map, "XDG_MUSIC_DIR", "MUSIC", "Music"), None);
        assert_eq!(xdg_dir(&map, "XDG_PICTURES_DIR", "PICTURES", "Pictures"), Some(format!("{home}/Fotos")));
    }

    #[test]
    fn clear_folder_icons_removes_images_and_index() {
        let d = std::env::temp_dir().join(format!("cascade-icons-clean-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let icons = d.join("folder-icons");
        fs::create_dir_all(&icons).unwrap();
        fs::write(icons.join("a.png"), vec![1u8; 64]).unwrap();
        let index = d.join("folder-icons.json");
        fs::write(&index, "{}").unwrap();

        let (freed, errs) = clear_folder_icons(&icons, &index);
        assert!(errs.is_empty());
        assert_eq!(freed, 64);
        assert!(!icons.join("a.png").exists());
        assert!(!index.exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parses_portal_and_kde_color_schemes() {
        assert_eq!(parse_portal_color_scheme("(<uint32 1>,)"), Some("dark"));
        assert_eq!(parse_portal_color_scheme("(<uint32 2>,)"), Some("light"));
        assert_eq!(parse_portal_color_scheme("(<uint32 0>,)"), None);

        let kde_dark = "[General]\nColorScheme=BreezeDark\n";
        assert_eq!(parse_kdeglobals_color_scheme(kde_dark), Some("dark"));
        let kde_light = "[KDE]\nLookAndFeelPackage=org.kde.breeze.desktop\n";
        assert_eq!(parse_kdeglobals_color_scheme(kde_light), Some("light"));
        let kde_custom_dark = "[General]\nColorScheme=CatppuccinMocha\n[Colors:Window]\nBackgroundNormal=30,30,46\n";
        assert_eq!(parse_kdeglobals_color_scheme(kde_custom_dark), Some("dark"));
        let kde_custom_light = "[Colors:Window]\nBackgroundNormal=239,240,241\n";
        assert_eq!(parse_kdeglobals_color_scheme(kde_custom_light), Some("light"));
    }

    #[test]
    fn classifies_window_control_asset_tones() {
        let d = std::env::temp_dir().join(format!("cascade-tone-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();

        let make_png = |name: &str, r: u8, g: u8, b: u8| {
            let pb = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, true, 8, 8, 8).unwrap();
            pb.fill(
                ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 0xff,
            );
            let p = d.join(name);
            pb.savev(&p, "png", &[]).unwrap();
            p
        };

        let white_png = make_png("white.png", 245, 245, 245);
        let dark_png = make_png("dark.png", 32, 32, 32);
        let red_png = make_png("red.png", 253, 95, 81);
        let white_svg = d.join("white.svg");
        fs::write(&white_svg, r##"<svg><path fill="#ffffff" d="M0 0h10v10z"/></svg>"##).unwrap();

        assert_eq!(classify_asset_tone(&white_png), Some(AssetTone::LightMonochrome));
        assert_eq!(classify_asset_tone(&dark_png), Some(AssetTone::DarkMonochrome));
        assert_eq!(classify_asset_tone(&red_png), Some(AssetTone::Chromatic));
        assert_eq!(classify_asset_tone(&white_svg), Some(AssetTone::LightMonochrome));

        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parses_kwin_button_layout_and_posix_locale() {
        let kwin = "[org.kde.kdecoration2]\nButtonsOnLeft=XIA\nButtonsOnRight=\n";
        assert_eq!(
            parse_kwin_button_layout(kwin),
            Some((
                "left".into(),
                vec!["close".into(), "minimize".into(), "maximize".into()]
            ))
        );
        assert_eq!(parse_posix_locale("pt_BR.UTF-8"), Some("pt-BR".into()));
        assert_eq!(parse_posix_locale("en_US.UTF-8:en"), Some("en-US".into()));
        assert_eq!(parse_posix_locale("C.UTF-8"), None);
    }

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("0.1.1", "0.2.0"));
        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn sanitize_appimage_env_strips_bundled_vars() {
        let mut cmd = Command::new("echo");
        cmd.env("LD_LIBRARY_PATH", "/tmp/.mount_Cascade/usr/lib");
        cmd.env("GIO_EXTRA_MODULES", "/tmp/.mount_Cascade/usr/lib/gio/modules");
        cmd.env("GTK_PATH", "/tmp/.mount_Cascade/usr/lib/gtk-3.0");
        sanitize_appimage_env(&mut cmd);
        let envs: Vec<_> = cmd.get_envs().collect();
        for var in ["LD_LIBRARY_PATH", "GIO_EXTRA_MODULES", "GTK_PATH"] {
            assert!(
                envs.iter().any(|(k, v)| *k == var && v.is_none()),
                "expected {var} to be removed"
            );
        }
    }

    #[test]
    fn dir_size_and_count_does_not_delete_symlinks() {
        let d = std::env::temp_dir().join(format!("cascade-symlink-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let target = d.join("real.txt");
        let link = d.join("link.txt");
        fs::write(&target, vec![1u8; 42]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let (bytes, count) = dir_size_and_count(&d);
        assert_eq!(bytes, 42);
        #[cfg(unix)]
        {
            assert_eq!(count, 2);
            assert!(fs::symlink_metadata(&link).is_ok());
        }
        let _ = fs::remove_dir_all(&d);
    }
}
