use crate::host::{followed, local_path, local_paths, real_path, real_string};
use crate::models::{DocBlock, FileEntry, FilePreview, FsIssue, SpaceInfo, TransferProgress};
use crate::paths::home_dir;
use crate::preview_cache::{preview_cache_dir, prune_cache};
use crate::safe_fs::delete::{ReadOnly, Stamp, remove, remove_copied, stamp};
use crate::safe_fs::fsutil::{is_gone, is_writable_dir};
use crate::safe_fs::mounts::WaitedDisks;
use crate::safe_fs::trash::{self, Listed, Trash};
use crate::user_error::UserError;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

static TRANSFER_CANCELS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
static NEXT_TRANSFER_ID: AtomicU64 = AtomicU64::new(1);

fn transfer_registry() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    TRANSFER_CANCELS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[tauri::command]
pub fn cancel_transfer(id: String) {
    if let Ok(guard) = transfer_registry().lock()
        && let Some(flag) = guard.get(&id)
    {
        flag.store(true, Ordering::Relaxed);
    }
}

pub const RECENT_PATH: &str = "cascade://recent";
pub const TRASH_PATH: &str = "cascade://trash";

fn ext_of(path: &Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().to_lowercase())
}

pub fn classify_file(path: &Path, is_dir: bool) -> (String, String) {
    if is_dir {
        return ("Pasta".into(), "folder".into());
    }
    let lower_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if [
        ".tar.gz",
        ".tar.xz",
        ".tar.bz2",
        ".tar.zst",
        ".tar.lz",
        ".tar.lzma",
        ".tgz",
    ]
    .iter()
    .any(|s| lower_name.ends_with(s))
    {
        return ("Arquivo compactado TAR".into(), "archive".into());
    }
    let ext = ext_of(path).unwrap_or_default();
    let (kind, cat): (String, &str) = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "ico" => {
            (format!("Imagem {}", ext.to_uppercase()), "image")
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => {
            (format!("Vídeo {}", ext.to_uppercase()), "video")
        }
        "mp3" | "flac" | "ogg" | "wav" | "m4a" | "opus" | "aac" => {
            (format!("Áudio {}", ext.to_uppercase()), "audio")
        }
        "zip" | "tar" | "gz" | "xz" | "7z" | "rar" | "bz2" | "zst" => (
            format!("Arquivo compactado {}", ext.to_uppercase()),
            "archive",
        ),
        "deb" => ("Pacote Debian".into(), "package"),
        "rpm" => ("Pacote RPM".into(), "package"),
        "flatpak" | "flatpakref" | "flatpakrepo" => ("Pacote Flatpak".into(), "package"),
        "snap" => ("Pacote Snap".into(), "package"),
        "appimage" => ("Aplicativo AppImage".into(), "executable"),
        "exe" | "msi" => ("Executável Windows".into(), "executable"),
        "bin" | "run" => ("Executável".into(), "executable"),
        "iso" | "img" => ("Imagem de disco".into(), "archive"),
        "psd" | "psb" => ("Documento Photoshop".into(), "psd"),
        "pdf" => ("Documento PDF".into(), "pdf"),
        "docx" => ("Documento Word".into(), "docx"),
        "odt" => ("Documento ODT".into(), "docx"),
        "xlsx" | "xls" | "ods" => ("Planilha".into(), "spreadsheet"),
        "pptx" | "ppt" | "odp" => ("Apresentação".into(), "presentation"),
        "rs" => ("Código Rust".into(), "text"),
        "ts" | "tsx" => ("Código TypeScript".into(), "text"),
        "js" | "jsx" | "mjs" => ("Código JavaScript".into(), "text"),
        "py" => ("Código Python".into(), "text"),
        "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml" | "sh" | "c" | "h" | "cpp"
        | "go" | "java" | "sql" | "ini" | "conf" | "desktop" => {
            (format!("Código {}", ext.to_uppercase()), "text")
        }
        "md" | "txt" | "log" | "csv" | "tsv" => (format!("Texto {}", ext.to_uppercase()), "text"),
        "" => ("Arquivo".into(), "other"),
        _ => (format!("Arquivo {}", ext.to_uppercase()), "other"),
    };
    (kind, cat.into())
}

fn mime_guess(path: &Path, category: &str) -> String {
    let ext = ext_of(path).unwrap_or_default();
    match (category, ext.as_str()) {
        ("folder", _) => "inode/directory".into(),
        ("image", "svg") => "image/svg+xml".into(),
        ("image", "jpg") => "image/jpeg".into(),
        ("image", e) => format!("image/{e}"),
        ("video", e) => format!("video/{e}"),
        ("audio", e) => format!("audio/{e}"),
        ("psd", _) => "image/vnd.adobe.photoshop".into(),
        ("pdf", _) => "application/pdf".into(),
        ("docx", "odt") => "application/vnd.oasis.opendocument.text".into(),
        ("docx", _) => {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document".into()
        }
        ("text", _) => "text/plain".into(),
        _ => "application/octet-stream".into(),
    }
}

pub fn entry_from_path(path: &Path) -> Result<FileEntry, String> {
    let sym = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let is_symlink = sym.file_type().is_symlink();
    let place = followed(path);
    let meta = fs::metadata(&place).unwrap_or(sym);
    let is_dir = meta.is_dir();
    let real = real_string(path);
    let name = Path::new(&real)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| real.clone());
    let (kind, category) = classify_file(path, is_dir);
    let local = place.to_string_lossy();
    Ok(FileEntry {
        is_hidden: name.starts_with('.'),
        name,
        local_path: (*local != real).then(|| local.to_string()),
        path: real,
        is_dir,
        is_symlink,
        size: if is_dir { 0 } else { meta.len() },
        modified: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64),
        extension: ext_of(path),
        kind,
        category,
    })
}

pub(crate) fn sort_entries(entries: &mut [FileEntry]) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

pub(crate) fn read_dir_entries(dir: &Path, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    let rd = fs::read_dir(followed(dir)).map_err(io_error)?;
    let mut out = Vec::new();
    for item in rd.flatten() {
        if let Ok(e) = entry_from_path(&item.path())
            && (show_hidden || !e.is_hidden)
        {
            out.push(e);
        }
    }
    sort_entries(&mut out);
    Ok(out)
}

pub fn parse_xbel_recent(content: &str) -> Vec<(String, Option<i64>)> {
    let mut out = Vec::new();
    for chunk in content.split("<bookmark ").skip(1) {
        let head = chunk.split('>').next().unwrap_or("");
        let attr = |name: &str| -> Option<String> {
            let key = format!("{name}=\"");
            let start = head.find(&key)? + key.len();
            let end = head[start..].find('"')? + start;
            Some(head[start..end].to_string())
        };
        let Some(href) = attr("href") else { continue };
        let Ok(url) = url::Url::parse(&href) else {
            continue;
        };
        let Ok(path) = url.to_file_path() else {
            continue;
        };
        let ts = attr("modified").and_then(|m| parse_iso_secs(&m));
        out.push((path.to_string_lossy().to_string(), ts));
    }
    out.sort_by_key(|item| std::cmp::Reverse(item.1));
    out
}

fn parse_iso_secs(s: &str) -> Option<i64> {
    // Formato: 2026-12-01T10:52:00Z (aproximação suficiente para ordenar)
    let (date, time) = s.split_once('T')?;
    let d: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    let t: Vec<f64> = time
        .trim_end_matches('Z')
        .split(':')
        .filter_map(|x| x.parse().ok())
        .collect();
    if d.len() != 3 || t.len() != 3 {
        return None;
    }
    let days = (d[0] - 1970) * 365 + (d[0] - 1969) / 4 + (d[1] - 1) * 31 + d[2];
    Some(days * 86400 + (t[0] as i64) * 3600 + (t[1] as i64) * 60 + t[2] as i64)
}

fn list_recent() -> Result<Vec<FileEntry>, String> {
    let xbel = home_dir().join(".local/share/recently-used.xbel");
    let content = fs::read_to_string(xbel).unwrap_or_default();
    let mut out = Vec::new();
    for (p, _) in parse_xbel_recent(&content) {
        if let Ok(e) = entry_from_path(&local_path(&p)) {
            out.push(e);
            if out.len() >= 100 {
                break;
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn list_directory(path: String, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || list_directory_sync(path, show_hidden))
        .await
        .map_err(|e| e.to_string())?
}

/// O que há em todas as Lixeiras, junto. Um disco com problema não esconde os demais.
fn list_trash(trashes: Vec<Listed>) -> Result<Vec<FileEntry>, String> {
    let mut entries = Vec::new();
    for (i, trash) in trashes.into_iter().enumerate() {
        match trash.entries {
            Ok(found) => entries.extend(found),
            // A primeira é a da pasta pessoal.
            Err(e) if i == 0 => return Err(e),
            Err(_) => {}
        }
    }
    sort_entries(&mut entries);
    Ok(entries)
}

fn list_directory_sync(path: String, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    match path.as_str() {
        RECENT_PATH => list_recent(),
        TRASH_PATH => list_trash(Listed::all()),
        _ => read_dir_entries(&local_path(&path), show_hidden),
    }
}

#[tauri::command]
pub async fn get_file_preview(path: String) -> Result<FilePreview, String> {
    tauri::async_runtime::spawn_blocking(move || preview_sync(path))
        .await
        .map_err(|e| e.to_string())?
}

fn preview_sync(path: String) -> Result<FilePreview, String> {
    let p = &local_path(&path);
    let entry = entry_from_path(p)?;
    let p = &followed(p);
    let mime = mime_guess(p, &entry.category);
    let mut prev = FilePreview {
        mime_guess: mime,
        image_width: None,
        image_height: None,
        text_content: None,
        text_truncated: false,
        child_count: None,
        pdf_page_count: None,
        pdf_preview_path: None,
        doc_blocks: None,
        doc_truncated: false,
        preview_image_path: None,
        media_url: None,
        entry: entry.clone(),
    };
    if entry.is_dir {
        prev.child_count = fs::read_dir(p).ok().map(|r| r.count());
        return Ok(prev);
    }
    if entry.category == "image" {
        if let Some((w, h)) = read_image_dimensions(p) {
            prev.image_width = Some(w);
            prev.image_height = Some(h);
        }
        return Ok(prev);
    }
    if entry.category == "psd" {
        if let Ok((img_path, w, h)) = crate::psd_preview::render_psd_preview_cached(p, 1600) {
            prev.preview_image_path = Some(img_path);
            prev.image_width = Some(w);
            prev.image_height = Some(h);
        }
        return Ok(prev);
    }
    if entry.category == "video" {
        prev.preview_image_path = render_video_poster_cached(p).ok();
        prev.media_url = crate::media_server::register_media(p);
        return Ok(prev);
    }
    if entry.category == "audio" {
        prev.media_url = crate::media_server::register_media(p);
        return Ok(prev);
    }
    if entry.category == "pdf" {
        prev.pdf_page_count = read_pdf_page_count(p);
        prev.pdf_preview_path = render_pdf_page_cached(p, 1, 900).ok();
        return Ok(prev);
    }
    if entry.category == "docx" {
        let is_odt = entry.extension.as_deref() == Some("odt");
        let inner = if is_odt {
            "content.xml"
        } else {
            "word/document.xml"
        };
        if let Ok(bytes) = read_zip_entry(p, inner, 4 * 1024 * 1024) {
            let xml = String::from_utf8_lossy(&bytes);
            let (blocks, truncated) = if is_odt {
                parse_odt_xml(&xml, 250)
            } else {
                parse_docx_xml(&xml, 250)
            };
            if !blocks.is_empty() {
                prev.doc_blocks = Some(blocks);
                prev.doc_truncated = truncated;
            }
        }
        return Ok(prev);
    }
    let try_text =
        entry.category == "text" || (entry.category == "other" && entry.size < 256 * 1024);
    if try_text && entry.size > 0 {
        let mut buf = Vec::new();
        if let Ok(f) = fs::File::open(p) {
            let _ = f.take(128 * 1024 + 1).read_to_end(&mut buf);
        }
        let head = &buf[..buf.len().min(4096)];
        if !head.contains(&0) {
            prev.text_truncated = buf.len() > 128 * 1024;
            buf.truncate(128 * 1024);
            prev.text_content = Some(String::from_utf8_lossy(&buf).to_string());
        }
    }
    Ok(prev)
}

pub fn read_image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut f = fs::File::open(path).ok()?;
    let mut head = vec![0u8; 64 * 1024];
    let n = f.read(&mut head).ok()?;
    let b = &head[..n];
    let be32 = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if b.len() >= 24 && b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some((be32(16), be32(20)));
    }
    if b.len() >= 10 && (b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return Some((
            u16::from_le_bytes([b[6], b[7]]) as u32,
            u16::from_le_bytes([b[8], b[9]]) as u32,
        ));
    }
    if b.len() >= 26 && b.starts_with(b"BM") {
        let w = i32::from_le_bytes([b[18], b[19], b[20], b[21]]);
        let h = i32::from_le_bytes([b[22], b[23], b[24], b[25]]);
        return Some((w.unsigned_abs(), h.unsigned_abs()));
    }
    if b.len() >= 30 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        match &b[12..16] {
            b"VP8X" => {
                let w = 1 + (b[24] as u32 | (b[25] as u32) << 8 | (b[26] as u32) << 16);
                let h = 1 + (b[27] as u32 | (b[28] as u32) << 8 | (b[29] as u32) << 16);
                return Some((w, h));
            }
            b"VP8L" => {
                let v = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
                return Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1));
            }
            b"VP8 " => {
                let w = u16::from_le_bytes([b[26], b[27]]) as u32 & 0x3FFF;
                let h = u16::from_le_bytes([b[28], b[29]]) as u32 & 0x3FFF;
                return Some((w, h));
            }
            _ => return None,
        }
    }
    if b.len() > 4 && b[0] == 0xFF && b[1] == 0xD8 {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = b[i + 1];
            if marker == 0xFF {
                i += 1;
                continue;
            }
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
                i += 2;
                continue;
            }
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            i += 2 + len;
        }
    }
    None
}

/// Traduz as recusas comuns do sistema; as demais passam como vieram.
fn io_error(error: io::Error) -> String {
    match error.raw_os_error() {
        Some(libc::EEXIST) => UserError::NameTaken.into(),
        Some(libc::ENAMETOOLONG) => UserError::NameTooLong.into(),
        Some(libc::ENOENT) => UserError::Missing.into(),
        Some(libc::EACCES | libc::EPERM) => UserError::NoPermission.into(),
        Some(libc::EROFS) => UserError::ReadOnlyDisk.into(),
        Some(libc::ENOSPC | libc::EDQUOT) => UserError::DiskFull.into(),
        _ => error.to_string(),
    }
}

/// Diz no erro de qual item ele é: numa pasta grande, só o motivo não ajuda.
fn about(path: &Path, error: String) -> String {
    let Some(name) = path.file_name() else {
        return error;
    };
    if error == String::from(UserError::TransferCancelled) {
        error
    } else if error.starts_with("error:") {
        format!("{error}:{}", name.to_string_lossy())
    } else {
        format!("{}: {error}", name.to_string_lossy())
    }
}

/// Já existe algo aqui? Um link quebrado também conta.
fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(UserError::InvalidName.into());
    }
    Ok(())
}

/// Um caminho livre para `file_name`. Se o nome já existe, `copy_label` entra nele: é a
/// palavra "cópia" no idioma da interface, como em "foto (cópia 2).jpg".
pub fn unique_dest_path(dest_dir: &Path, file_name: &str, copy_label: &str) -> PathBuf {
    let candidate = dest_dir.join(file_name);
    if fs::symlink_metadata(&candidate).is_err() {
        return candidate;
    }
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 1;
    loop {
        let label = if n == 1 {
            copy_label.to_string()
        } else {
            format!("{copy_label} {n}")
        };
        let c = dest_dir.join(format!("{stem} ({label}){ext}"));
        if fs::symlink_metadata(&c).is_err() {
            return c;
        }
        n += 1;
    }
}

struct TransferTracker<'a> {
    app: Option<&'a tauri::AppHandle>,
    id: String,
    kind: &'static str,
    bytes_done: u64,
    bytes_total: u64,
    files_done: u64,
    files_total: u64,
    current_file: String,
    started: Instant,
    last_emit: Instant,
}

impl<'a> TransferTracker<'a> {
    fn new(
        app: Option<&'a tauri::AppHandle>,
        id: String,
        kind: &'static str,
        bytes_total: u64,
        files_total: u64,
    ) -> Self {
        let now = Instant::now();
        Self {
            app,
            id,
            kind,
            bytes_done: 0,
            bytes_total,
            files_done: 0,
            files_total,
            current_file: String::new(),
            started: now,
            last_emit: now
                .checked_sub(std::time::Duration::from_millis(200))
                .unwrap_or(now),
        }
    }

    fn emit(&mut self, force: bool, done: bool, cancelled: bool) {
        let Some(app) = self.app else {
            return;
        };
        if !force && self.last_emit.elapsed().as_millis() < 120 {
            return;
        }
        self.last_emit = Instant::now();
        let elapsed = self.started.elapsed().as_secs_f64();
        let bps = if elapsed > 0.05 {
            (self.bytes_done as f64 / elapsed) as u64
        } else {
            0
        };
        let _ = app.emit(
            "transfer-progress",
            TransferProgress {
                id: self.id.clone(),
                kind: self.kind.to_string(),
                current_file: self.current_file.clone(),
                bytes_done: self.bytes_done,
                bytes_total: self.bytes_total,
                files_done: self.files_done,
                files_total: self.files_total,
                bytes_per_sec: bps,
                done,
                cancelled,
            },
        );
    }
}

fn measure_tree(
    p: &Path,
    cancel: &AtomicBool,
    visited: &mut HashSet<PathBuf>,
) -> Result<(u64, u64), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(UserError::TransferCancelled.into());
    }
    let sym = fs::symlink_metadata(p).map_err(|e| e.to_string())?;
    if sym.file_type().is_symlink() {
        return Ok((0, 1));
    }
    if sym.is_dir() {
        let Ok(canon) = fs::canonicalize(p) else {
            return Ok((0, 0));
        };
        if !visited.insert(canon.clone()) {
            return Ok((0, 0));
        }
        let mut bytes = 0u64;
        let mut files = 0u64;
        if let Ok(rd) = fs::read_dir(p) {
            for item in rd.flatten() {
                let (b, f) = measure_tree(&item.path(), cancel, visited)?;
                bytes = bytes.saturating_add(b);
                files = files.saturating_add(f);
            }
        }
        visited.remove(&canon);
        Ok((bytes, files))
    } else {
        Ok((sym.len(), 1))
    }
}

/// Permissões sem os bits especiais: uma cópia nunca ganha setuid nem setgid.
fn plain_mode(meta: &fs::Metadata) -> u32 {
    meta.permissions().mode() & 0o777
}

/// Leva para a cópia os atributos do usuário (`user.*`), como a origem de um download.
/// Alguns sistemas de arquivos não os guardam, e a cópia vale mesmo sem eles.
fn copy_user_attributes(src: &fs::File, dst: &fs::File) {
    let (src, dst) = (src.as_raw_fd(), dst.as_raw_fd());
    let read = |call: &dyn Fn(*mut libc::c_void, usize) -> isize| -> Option<Vec<u8>> {
        let size = usize::try_from(call(std::ptr::null_mut(), 0)).ok()?;
        let mut data = vec![0u8; size];
        if size > 0 {
            let read = call(data.as_mut_ptr().cast(), size);
            data.truncate(usize::try_from(read).ok()?);
        }
        Some(data)
    };
    // SAFETY: os descritores ficam abertos durante a função, e cada tamanho é o do buffer.
    let names = read(&|buf, size| unsafe { libc::flistxattr(src, buf.cast(), size) });
    for name in names.unwrap_or_default().split_inclusive(|b| *b == 0) {
        let Ok(name) = CStr::from_bytes_with_nul(name) else {
            continue;
        };
        if !name.to_bytes().starts_with(b"user.") {
            continue;
        }
        // SAFETY: como acima; o nome termina em NUL.
        let value = read(&|buf, size| unsafe { libc::fgetxattr(src, name.as_ptr(), buf, size) });
        if let Some(value) = value {
            // SAFETY: como acima.
            unsafe {
                libc::fsetxattr(dst, name.as_ptr(), value.as_ptr().cast(), value.len(), 0);
            }
        }
    }
}

/// As datas de acesso e de modificação de `meta`, para repetir na cópia.
fn times_of(meta: &fs::Metadata) -> fs::FileTimes {
    let mut times = fs::FileTimes::new();
    if let Ok(accessed) = meta.accessed() {
        times = times.set_accessed(accessed);
    }
    if let Ok(modified) = meta.modified() {
        times = times.set_modified(modified);
    }
    times
}

/// O mesmo para um link simbólico, sem mexer no arquivo para onde ele aponta.
fn copy_link_times(meta: &fs::Metadata, link: &Path) {
    let Ok(path) = CString::new(link.as_os_str().as_bytes()) else {
        return;
    };
    let time = |sec, nsec| libc::timespec {
        tv_sec: sec,
        tv_nsec: nsec,
    };
    let times = [
        time(meta.atime(), meta.atime_nsec()),
        time(meta.mtime(), meta.mtime_nsec()),
    ];
    // SAFETY: o caminho termina em NUL e `times` tem os dois valores que a chamada lê.
    unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            path.as_ptr(),
            times.as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        );
    }
}

pub fn copy_file_chunked<F>(
    src: &Path,
    dst: &Path,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> Result<u64, String>
where
    F: FnMut(u64),
{
    if cancel.load(Ordering::Relaxed) {
        return Err(UserError::TransferCancelled.into());
    }
    let mut reader = fs::File::open(src).map_err(io_error)?;
    let meta = reader.metadata().map_err(io_error)?;
    let mode = plain_mode(&meta);
    // Durante a cópia, ninguém lê o que a origem não deixava ler.
    let mut writer = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode | 0o600)
        .open(dst)
        .map_err(io_error)?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut copied = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(writer);
            let _ = fs::remove_file(dst);
            return Err(UserError::TransferCancelled.into());
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(writer);
                let _ = fs::remove_file(dst);
                return Err(io_error(e));
            }
        };
        if let Err(e) = writer.write_all(&buf[..n]) {
            drop(writer);
            let _ = fs::remove_file(dst);
            return Err(io_error(e));
        }
        copied = copied.saturating_add(n as u64);
        on_chunk(n as u64);
    }
    if let Err(e) = writer.flush() {
        drop(writer);
        let _ = fs::remove_file(dst);
        return Err(io_error(e));
    }
    // Antes das permissões: um arquivo só de leitura não aceita atributos.
    copy_user_attributes(&reader, &writer);
    // Alguns sistemas de arquivos, como o FAT, não guardam permissões.
    let _ = writer.set_permissions(fs::Permissions::from_mode(mode));
    let _ = writer.set_times(times_of(&meta));
    Ok(copied)
}

fn copy_recursive_inner(
    src: &Path,
    dst: &Path,
    visited: &mut HashSet<PathBuf>,
    copied: &mut HashSet<Stamp>,
    cancel: &AtomicBool,
    mut tracker: Option<&mut TransferTracker<'_>>,
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(UserError::TransferCancelled.into());
    }
    let failed = |error: io::Error| about(src, io_error(error));
    let sym = fs::symlink_metadata(src).map_err(failed)?;
    if sym.file_type().is_symlink() {
        #[cfg(unix)]
        {
            let target = fs::read_link(src).map_err(failed)?;
            std::os::unix::fs::symlink(&target, dst).map_err(failed)?;
            copy_link_times(&sym, dst);
            copied.insert(stamp(&sym));
            if let Some(t) = tracker.as_deref_mut() {
                t.files_done = t.files_done.saturating_add(1);
                t.emit(false, false, false);
            }
            return Ok(());
        }
        #[cfg(not(unix))]
        {
            return Err("Links simbólicos não suportados nesta plataforma.".into());
        }
    }
    if sym.is_dir() {
        let s = fs::canonicalize(src).map_err(failed)?;
        if let Some(p) = dst.parent()
            && let Ok(d) = fs::canonicalize(p)
            && d.starts_with(&s)
        {
            return Err(UserError::IntoItself.into());
        }
        if !visited.insert(s.clone()) {
            return Err(UserError::IntoItself.into());
        }
        let mode = plain_mode(&sym);
        // Nunca mais aberta que a origem; o dono precisa escrever até o fim da cópia.
        fs::DirBuilder::new()
            .mode(mode | 0o700)
            .create(dst)
            .map_err(failed)?;
        for item in fs::read_dir(src).map_err(failed)? {
            let item = item.map_err(failed)?;
            copy_recursive_inner(
                &item.path(),
                &dst.join(item.file_name()),
                visited,
                copied,
                cancel,
                tracker.as_deref_mut(),
            )?;
        }
        visited.remove(&s);
        // Só agora: criar os itens dentro dela mudaria a data.
        let created = fs::File::open(dst);
        if let (Ok(from), Ok(to)) = (fs::File::open(src), &created) {
            copy_user_attributes(&from, to);
        }
        if mode & 0o700 != 0o700
            && let Ok(created) = fs::metadata(dst)
        {
            let mode = plain_mode(&created) & mode;
            let _ = fs::set_permissions(dst, fs::Permissions::from_mode(mode));
        }
        if let Ok(created) = created {
            let _ = created.set_times(times_of(&sym));
        }
    } else {
        // Abrir um FIFO para ler esperaria para sempre por quem escreva nele.
        if !sym.is_file() {
            return Err(about(src, UserError::SpecialFile.into()));
        }
        if let Some(t) = tracker.as_deref_mut() {
            t.current_file = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            t.emit(false, false, false);
        }
        copy_file_chunked(src, dst, cancel, |chunk| {
            if let Some(t) = tracker.as_deref_mut() {
                t.bytes_done = t.bytes_done.saturating_add(chunk);
                t.emit(false, false, false);
            }
        })
        .map_err(|error| about(src, error))?;
        // A marca é de antes da cópia: se mudou durante ela, a origem fica.
        copied.insert(stamp(&sym));
        if let Some(t) = tracker {
            t.files_done = t.files_done.saturating_add(1);
            t.emit(false, false, false);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn create_directory(parent_path: String, name: String) -> Result<FileEntry, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_name(&name)?;
        let p = local_path(&parent_path).join(&name);
        fs::create_dir(&p).map_err(io_error)?;
        entry_from_path(&p)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_file(parent_path: String, name: String) -> Result<FileEntry, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_name(&name)?;
        let p = local_path(&parent_path).join(&name);
        if is_taken(&p) {
            return Err(UserError::NameTaken.into());
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
            .map_err(io_error)?;
        entry_from_path(&p)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn rename_entry(old_path: String, new_name: String) -> Result<FileEntry, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_name(&new_name)?;
        let old = &local_path(&old_path);
        let target = old.parent().ok_or(UserError::InvalidPath)?.join(&new_name);
        if is_taken(&target) {
            return Err(UserError::NameTaken.into());
        }
        fs::rename(old, &target).map_err(io_error)?;
        entry_from_path(&target)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn copy_entries_sync(
    sources: Vec<String>,
    dest_dir: String,
    copy_label: &str,
    app: Option<&tauri::AppHandle>,
) -> Result<Vec<FileEntry>, String> {
    let dest = Path::new(&dest_dir);
    if !dest.is_dir() {
        return Err(UserError::InvalidDestination.into());
    }
    let mut validated = Vec::with_capacity(sources.len());
    for s in sources {
        let sp = PathBuf::from(&s);
        fs::symlink_metadata(&sp).map_err(|e| about(&sp, io_error(e)))?;
        let name = sp
            .file_name()
            .ok_or(UserError::InvalidPath)?
            .to_string_lossy()
            .to_string();
        validated.push((sp, name));
    }

    let id = format!("tr-{}", NEXT_TRANSFER_ID.fetch_add(1, Ordering::Relaxed));
    let cancel = Arc::new(AtomicBool::new(false));
    if app.is_some()
        && let Ok(mut guard) = transfer_registry().lock()
    {
        guard.insert(id.clone(), Arc::clone(&cancel));
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let mut m_visited = HashSet::new();
    for (sp, _) in &validated {
        if let Ok((b, f)) = measure_tree(sp, &cancel, &mut m_visited) {
            total_bytes = total_bytes.saturating_add(b);
            total_files = total_files.saturating_add(f);
        }
    }

    let mut tracker = TransferTracker::new(app, id.clone(), "copy", total_bytes, total_files);
    tracker.emit(true, false, false);

    let mut out = Vec::with_capacity(validated.len());
    let mut res: Result<(), String> = Ok(());
    for (sp, name) in validated {
        let target = unique_dest_path(dest, &name, copy_label);
        if let Err(e) = copy_item(&sp, &target, &cancel, Some(&mut tracker)) {
            res = Err(e);
            break;
        }
        match entry_from_path(&target) {
            Ok(ent) => out.push(ent),
            Err(e) => {
                res = Err(e);
                break;
            }
        }
    }

    let was_cancelled = cancel.load(Ordering::Relaxed);
    tracker.emit(true, true, was_cancelled);
    if app.is_some()
        && let Ok(mut guard) = transfer_registry().lock()
    {
        guard.remove(&id);
    }

    res?;
    Ok(out)
}

#[tauri::command]
pub async fn copy_entries(
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: String,
) -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dest = local_path(dest_dir).to_string_lossy().to_string();
        copy_entries_sync(local_paths(&sources), dest, &copy_label, Some(&app))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// O motivo que o `gio trash` deu, no idioma do sistema. Ele escreve uma linha por item,
/// como "gio: file:///a%20b: motivo"; aqui fica a primeira, com o nome do item.
fn trash_reason(stderr: &str) -> Option<String> {
    let mut lines = stderr.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.clone().find_map(|line| {
        let (uri, reason) = line.strip_prefix("gio: ")?.split_once(": ")?;
        let path = url::Url::parse(uri).ok()?.to_file_path().ok()?;
        let name = path.file_name()?.to_string_lossy().to_string();
        Some(format!("{name}: {reason}"))
    });
    first.or_else(|| lines.next_back().map(str::to_string))
}

/// O item está num lugar que pode não ter Lixeira, como uma pasta de rede, e daria para
/// apagá-lo? No disco da pasta pessoal sempre há uma: lá, uma falha é só uma falha.
fn may_lack_trash(path: &Path, home_device: Option<u64>) -> bool {
    let Some(home) = home_device else {
        return false;
    };
    let plain = path.is_absolute() && !path.components().any(|c| c == Component::ParentDir);
    let away = fs::symlink_metadata(path).is_ok_and(|meta| meta.dev() != home);
    plain && away && path.parent().is_some_and(is_writable_dir)
}

fn home_device() -> Option<u64> {
    fs::metadata(home_dir()).ok().map(|meta| meta.dev())
}

/// O que sobrou de um envio à Lixeira que falhou, se tudo puder ser apagado no lugar.
fn without_trash(paths: Vec<String>, home_device: Option<u64>) -> Option<Vec<String>> {
    let left: Vec<String> = paths
        .into_iter()
        .filter(|path| !is_gone(Path::new(path)))
        .collect();
    let all = left
        .iter()
        .all(|path| may_lack_trash(Path::new(path), home_device));
    (all && !left.is_empty()).then_some(left)
}

/// Apaga de vez, onde não há Lixeira, o que a pessoa confirmou. Um caminho que não
/// devia estar no pedido recusa tudo.
fn delete_away_from_home(
    paths: &[String],
    home_device: Option<u64>,
) -> Result<Vec<FsIssue>, String> {
    let paths = || paths.iter().map(Path::new);
    // O que já sumiu não impede o resto.
    if paths().any(|path| !is_gone(path) && !may_lack_trash(path, home_device)) {
        return Err(UserError::NoPermission.into());
    }
    let present = paths().filter(|path| !is_gone(path));
    Ok(present
        .flat_map(|path| remove(path, ReadOnly::Unlock).issues)
        .collect())
}

#[tauri::command]
pub async fn delete_without_trash(paths: Vec<String>) -> Result<Vec<FsIssue>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut issues = delete_away_from_home(&local_paths(&paths), home_device())?;
        for issue in &mut issues {
            issue.path = real_string(&issue.path);
        }
        Ok(issues)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Espera os discos de rede que não responderam a tempo de entrar na lista da Lixeira.
#[tauri::command]
pub async fn wait_trash_disks() -> Result<WaitedDisks, String> {
    tauri::async_runtime::spawn_blocking(trash::wait_missing)
        .await
        .map_err(|e| e.to_string())
}

/// Devolve o que ficou porque ali não há Lixeira; a interface oferece apagar de vez.
#[tauri::command]
pub async fn move_to_trash(paths: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let output = crate::host::host_command("gio")
            .arg("trash")
            .arg("--")
            .args(&paths)
            .output();
        let reason = match output {
            Ok(output) if output.status.success() => return Ok(Vec::new()),
            Ok(output) => {
                if let Some(left) = without_trash(local_paths(&paths), home_device()) {
                    return Ok(left.iter().map(real_string).collect());
                }
                trash_reason(&String::from_utf8_lossy(&output.stderr))
            }
            Err(e) => Some(format!("gio: {e}")),
        };
        let error = String::from(UserError::TrashFailed);
        Err(match reason {
            Some(reason) => format!("{error}:{reason}"),
            None => error,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_disk_space(path: String) -> Result<SpaceInfo, String> {
    tauri::async_runtime::spawn_blocking(move || get_disk_space_sync(path))
        .await
        .map_err(|e| e.to_string())?
}

fn get_disk_space_sync(path: String) -> Result<SpaceInfo, String> {
    let target = if path.starts_with("cascade://") {
        home_dir()
    } else {
        local_path(path)
    };
    let out = Command::new("df")
        .args(["-B1", "--output=size,avail", "--"])
        .arg(target)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1).ok_or("df sem saída")?;
    let mut it = line.split_whitespace();
    Ok(SpaceInfo {
        total_bytes: it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
        avail_bytes: it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
    })
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(hex) = std::str::from_utf8(&b[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// O caminho gravado num `.trashinfo`: completo, ou a partir da raiz do disco.
pub fn parse_trashinfo_path(content: &str) -> Option<PathBuf> {
    let raw = content
        .lines()
        .find_map(|l| l.trim().strip_prefix("Path="))?;
    Some(PathBuf::from(percent_decode(raw)))
}

/// Um caminho livre e escondido ao lado de `target`, para a cópia que ainda não terminou.
fn partial_path(target: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!(".cascade-partial-{}-{started}-{n}", std::process::id());
        let path = target.with_file_name(name);
        if !is_taken(&path) {
            return path;
        }
    }
}

/// Dá a `from` o nome `to`, sem nunca escrever por cima do que já esteja lá.
fn rename_to_free(from: &Path, to: &Path) -> io::Result<()> {
    let (Ok(old), Ok(new)) = (
        CString::new(from.as_os_str().as_bytes()),
        CString::new(to.as_os_str().as_bytes()),
    ) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    // SAFETY: os dois caminhos terminam em NUL e vivem até o fim da chamada.
    let done = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            old.as_ptr(),
            libc::AT_FDCWD,
            new.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if done == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        // Nem todo sistema de arquivos sabe recusar sozinho um nome em uso.
        Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP) if !is_taken(to) => fs::rename(from, to),
        Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP) => {
            Err(io::Error::from_raw_os_error(libc::EEXIST))
        }
        _ => Err(error),
    }
}

/// Copia um item e só lhe dá o nome final quando está completo: se o programa for
/// encerrado no meio, o que sobra não passa por uma cópia inteira.
fn copy_item(
    src: &Path,
    dst: &Path,
    cancel: &AtomicBool,
    tracker: Option<&mut TransferTracker<'_>>,
) -> Result<HashSet<Stamp>, String> {
    let partial = partial_path(dst);
    let mut copied = HashSet::new();
    copy_recursive_inner(
        src,
        &partial,
        &mut HashSet::new(),
        &mut copied,
        cancel,
        tracker,
    )
    .and_then(|()| rename_to_free(&partial, dst).map_err(io_error))
    .inspect_err(|_| {
        remove(&partial, ReadOnly::Unlock);
    })?;
    Ok(copied)
}

/// Apaga a origem depois de copiá-la para outro disco.
fn remove_moved(src: &Path, copied: &HashSet<Stamp>) -> Result<(), String> {
    if remove_copied(src, copied).issues.is_empty() {
        Ok(())
    } else {
        Err(about(src, UserError::SourceKept.into()))
    }
}

fn move_path_with_progress(
    src: &Path,
    dst: &Path,
    cancel: &AtomicBool,
    tracker: Option<&mut TransferTracker<'_>>,
) -> Result<(), String> {
    match fs::rename(src, dst) {
        Ok(()) => return Ok(()),
        // Só outro disco pede copiar e apagar. Qualquer outra recusa vale: copiar
        // mesmo assim poderia esvaziar uma origem que não se deixa mover.
        Err(e) if e.raw_os_error() != Some(libc::EXDEV) => return Err(about(src, io_error(e))),
        Err(_) => {}
    }
    let copied = copy_item(src, dst, cancel, tracker)?;
    remove_moved(src, &copied)
}

fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    move_path_with_progress(src, dst, &cancel, None)
}

pub(crate) fn move_entries_sync(
    sources: Vec<String>,
    dest_dir: String,
    copy_label: &str,
    app: Option<&tauri::AppHandle>,
) -> Result<Vec<FileEntry>, String> {
    let dest = Path::new(&dest_dir);
    if !dest.is_dir() {
        return Err(UserError::InvalidDestination.into());
    }
    let dest_canon = fs::canonicalize(dest).map_err(|e| e.to_string())?;
    let mut validated = Vec::with_capacity(sources.len());
    for s in sources {
        let sp = PathBuf::from(&s);
        if sp
            .parent()
            .and_then(|x| fs::canonicalize(x).ok())
            .as_deref()
            == Some(dest_canon.as_path())
        {
            continue;
        }
        let sym = fs::symlink_metadata(&sp).map_err(|e| about(&sp, io_error(e)))?;
        if sym.is_dir() && !sym.file_type().is_symlink() {
            let src_canon = fs::canonicalize(&sp).map_err(|e| e.to_string())?;
            if dest_canon.starts_with(&src_canon) {
                return Err(UserError::IntoItself.into());
            }
        }
        let name = sp
            .file_name()
            .ok_or(UserError::InvalidPath)?
            .to_string_lossy()
            .to_string();
        validated.push((sp, name));
    }

    let id = format!("tr-{}", NEXT_TRANSFER_ID.fetch_add(1, Ordering::Relaxed));
    let cancel = Arc::new(AtomicBool::new(false));
    if app.is_some()
        && let Ok(mut guard) = transfer_registry().lock()
    {
        guard.insert(id.clone(), Arc::clone(&cancel));
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let mut m_visited = HashSet::new();
    for (sp, _) in &validated {
        if let Ok((b, f)) = measure_tree(sp, &cancel, &mut m_visited) {
            total_bytes = total_bytes.saturating_add(b);
            total_files = total_files.saturating_add(f);
        }
    }

    let mut tracker = TransferTracker::new(app, id.clone(), "move", total_bytes, total_files);
    tracker.emit(true, false, false);

    let mut out = Vec::new();
    let mut res: Result<(), String> = Ok(());
    for (sp, name) in validated {
        let target = unique_dest_path(dest, &name, copy_label);
        if let Err(e) = move_path_with_progress(&sp, &target, &cancel, Some(&mut tracker)) {
            res = Err(e);
            break;
        }
        match entry_from_path(&target) {
            Ok(ent) => out.push(ent),
            Err(e) => {
                res = Err(e);
                break;
            }
        }
    }

    let was_cancelled = cancel.load(Ordering::Relaxed);
    tracker.emit(true, true, was_cancelled);
    if app.is_some()
        && let Ok(mut guard) = transfer_registry().lock()
    {
        guard.remove(&id);
    }

    res?;
    Ok(out)
}

fn same_filesystem_sync(source: &Path, dest: &Path) -> Result<bool, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let src_dev = fs::symlink_metadata(source)
            .map_err(|e| e.to_string())?
            .dev();
        let dst_dev = fs::metadata(dest).map_err(|e| e.to_string())?.dev();
        Ok(src_dev == dst_dev)
    }
    #[cfg(not(unix))]
    {
        let _ = (source, dest);
        Ok(true)
    }
}

#[tauri::command]
pub async fn same_filesystem(source: String, dest: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        same_filesystem_sync(&local_path(source), &local_path(dest))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn move_entries(
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: String,
) -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dest = local_path(dest_dir).to_string_lossy().to_string();
        move_entries_sync(local_paths(&sources), dest, &copy_label, Some(&app))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Um item pedido: a Lixeira onde está e o nome real, ou por que não se sabe qual é.
type Trashed<'a> = (&'a Trash, Result<OsString, FsIssue>);

/// A Lixeira e o nome real de cada item, conferindo antes se todos estão em alguma.
fn trash_names<'a>(trashes: &'a [Trash], paths: &[String]) -> Result<Vec<Trashed<'a>>, String> {
    let mut names = Vec::new();
    for path in paths.iter().map(Path::new) {
        let trash = trashes.iter().find(|trash| trash.contains(path));
        match (path.file_name(), trash) {
            (Some(name), Some(trash)) => names.push((trash, trash.find(name))),
            _ => return Err(UserError::NotInTrash.into()),
        }
    }
    Ok(names)
}

/// Devolve um item à pasta de onde ele saiu.
fn restore_item(trash: &Trash, name: &OsStr, copy_label: &str) -> Result<String, String> {
    trash.restore(name, |file, info| {
        let origin = parse_trashinfo_path(info)
            .and_then(|path| trash.origin(&path, &home_dir()))
            .map(local_path)
            .ok_or(UserError::BadRestoreInfo)?;
        let (Some(parent), Some(name)) = (origin.parent(), origin.file_name()) else {
            return Err(UserError::BadRestoreInfo.into());
        };
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let target = unique_dest_path(parent, &name.to_string_lossy(), copy_label);
        move_path(file, &target)?;
        Ok(real_string(&target))
    })
}

#[tauri::command]
pub async fn restore_from_trash(
    paths: Vec<String>,
    copy_label: String,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        trash_names(&Trash::all(), &paths)?
            .into_iter()
            .map(|(trash, name)| {
                restore_item(
                    trash,
                    &name.map_err(|_| UserError::AmbiguousName)?,
                    &copy_label,
                )
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Exclui itens da Lixeira. As falhas vão em código, para a interface traduzir.
fn delete_items(trashes: &[Trash], paths: &[String]) -> Result<Vec<FsIssue>, String> {
    let found = trash_names(trashes, paths)?;
    let mut issues = Vec::new();
    for trash in trashes {
        let mut names = Vec::new();
        for (_, name) in found.iter().filter(|(of, _)| std::ptr::eq(*of, trash)) {
            match name {
                Ok(name) => names.push(name.clone()),
                Err(issue) => issues.push(issue.clone()),
            }
        }
        if !names.is_empty() {
            issues.extend(trash.delete(&names).issues);
        }
    }
    Ok(issues)
}

#[tauri::command]
pub async fn delete_permanently(paths: Vec<String>) -> Result<Vec<FsIssue>, String> {
    tauri::async_runtime::spawn_blocking(move || delete_items(&Trash::all(), &paths))
        .await
        .map_err(|e| e.to_string())?
}

/// Esvazia cada Lixeira; a que falhar não impede as outras.
fn empty_all(trashes: &[Trash]) -> Vec<FsIssue> {
    let issues = trashes.iter().flat_map(|trash| trash.empty().issues);
    issues.collect()
}

#[tauri::command]
pub async fn empty_trash() -> Result<Vec<FsIssue>, String> {
    tauri::async_runtime::spawn_blocking(|| empty_all(&Trash::all()))
        .await
        .map_err(|e| e.to_string())
}

// ---------------- PDF ----------------

pub(crate) fn fnv1a_hex(input: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn read_pdf_page_count(path: &Path) -> Option<u32> {
    let out = crate::host::host_command("pdfinfo")
        .arg(real_path(path))
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|v| v.trim().parse().ok())
}

fn render_pdf_page_cached(path: &Path, page: u32, max_dim: u32) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = format!(
        "{}|{}|{}|{}|{}",
        path.display(),
        mtime,
        meta.len(),
        page,
        max_dim
    );
    let dir = preview_cache_dir()?;
    let stem = format!("pdf_{}", fnv1a_hex(&key));
    let out_png = dir.join(format!("{stem}.png"));
    if out_png.exists() {
        return Ok(out_png.to_string_lossy().to_string());
    }
    let out = crate::host::host_command("pdftoppm")
        .args([
            "-png",
            "-singlefile",
            "-f",
            &page.to_string(),
            "-l",
            &page.to_string(),
            "-scale-to",
            &max_dim.to_string(),
        ])
        .arg(real_path(path))
        .arg(dir.join(&stem))
        .output()
        .map_err(|e| format!("pdftoppm indisponível: {e}"))?;
    if !out.status.success() || !out_png.exists() {
        return Err("Não foi possível renderizar o PDF.".into());
    }
    prune_cache(&dir, 80);
    Ok(out_png.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn render_pdf_page(path: String, page: u32, max_dim: u32) -> Result<String, String> {
    let page = page.max(1);
    let max_dim = max_dim.clamp(200, 4000);
    tauri::async_runtime::spawn_blocking(move || {
        render_pdf_page_cached(&followed(&local_path(&path)), page, max_dim)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn render_video_poster_cached(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = format!("vid|{}|{}|{}", path.display(), mtime, meta.len());
    let dir = preview_cache_dir()?;
    let out_jpg = dir.join(format!("vid_{}.jpg", fnv1a_hex(&key)));
    if out_jpg.exists() && fs::metadata(&out_jpg).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(out_jpg.to_string_lossy().to_string());
    }
    let attempt = |seek: Option<&str>| -> bool {
        let mut cmd = crate::host::local_command("ffmpeg");
        cmd.args(["-y", "-v", "error"]);
        if let Some(s) = seek {
            cmd.args(["-ss", s]);
        }
        cmd.arg("-i")
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale='min(900,iw)':-2",
                "-q:v",
                "3",
            ])
            .arg(&out_jpg);
        cmd.output().map(|o| o.status.success()).unwrap_or(false)
            && fs::metadata(&out_jpg).map(|m| m.len() > 0).unwrap_or(false)
    };
    if attempt(Some("0.5")) || attempt(None) {
        prune_cache(&dir, 120);
        Ok(out_jpg.to_string_lossy().to_string())
    } else {
        let _ = fs::remove_file(&out_jpg);
        Err("Não foi possível extrair miniatura do vídeo.".into())
    }
}

// ---------------- ZIP / DOCX / ODT ----------------

fn le16(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}

fn le32(b: &[u8], i: usize) -> u64 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as u64
}

pub fn read_zip_entry(zip_path: &Path, target: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let bad = || "Arquivo ZIP inválido.".to_string();
    let mut f = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let tail_len = len.min(65_557) as usize;
    f.seek(SeekFrom::End(-(tail_len as i64)))
        .map_err(|e| e.to_string())?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail).map_err(|e| e.to_string())?;
    if tail.len() < 22 {
        return Err(bad());
    }
    let eocd = (0..=tail.len() - 22)
        .rev()
        .find(|&i| tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(bad)?;
    let cd_size = le32(&tail, eocd + 12);
    let cd_off = le32(&tail, eocd + 16);
    if cd_size > 16 * 1024 * 1024 {
        return Err(bad());
    }
    f.seek(SeekFrom::Start(cd_off)).map_err(|e| e.to_string())?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).map_err(|e| e.to_string())?;

    let mut pos = 0usize;
    while pos + 46 <= cd.len() {
        if cd[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let method = le16(&cd, pos + 10);
        let comp_size = le32(&cd, pos + 20);
        let name_len = le16(&cd, pos + 28);
        let extra_len = le16(&cd, pos + 30);
        let comment_len = le16(&cd, pos + 32);
        let local_off = le32(&cd, pos + 42);
        if pos + 46 + name_len > cd.len() {
            break;
        }
        let name = &cd[pos + 46..pos + 46 + name_len];
        if name == target.as_bytes() {
            if comp_size > 32 * 1024 * 1024 {
                return Err("Entrada ZIP grande demais.".into());
            }
            f.seek(SeekFrom::Start(local_off))
                .map_err(|e| e.to_string())?;
            let mut lh = [0u8; 30];
            f.read_exact(&mut lh).map_err(|e| e.to_string())?;
            if lh[0..4] != [0x50, 0x4b, 0x03, 0x04] {
                return Err(bad());
            }
            let skip = le16(&lh, 26) + le16(&lh, 28);
            f.seek(SeekFrom::Current(skip as i64))
                .map_err(|e| e.to_string())?;
            let mut data = vec![0u8; comp_size as usize];
            f.read_exact(&mut data).map_err(|e| e.to_string())?;
            return match method {
                0 => {
                    if data.len() > max_bytes {
                        Err("Conteúdo grande demais.".into())
                    } else {
                        Ok(data)
                    }
                }
                8 => {
                    let mut out = Vec::new();
                    flate2::read::DeflateDecoder::new(&data[..])
                        .take(max_bytes as u64 + 1)
                        .read_to_end(&mut out)
                        .map_err(|e| e.to_string())?;
                    if out.len() > max_bytes {
                        Err("Conteúdo grande demais.".into())
                    } else {
                        Ok(out)
                    }
                }
                _ => Err("Compressão ZIP não suportada.".into()),
            };
        }
        pos += 46 + name_len + extra_len + comment_len;
    }
    Err("Entrada não encontrada no ZIP.".into())
}

fn xml_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(end) = rest.find(';').filter(|&e| e <= 10) {
            let ent = &rest[1..end];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => ent
                    .strip_prefix("#x")
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                    .and_then(char::from_u32),
            };
            if let Some(c) = ch {
                out.push(c);
                rest = &rest[end + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

/// Próxima tag de abertura a partir de `from`: (início, nome, índice do '>').
fn next_tag(s: &str, from: usize) -> Option<(usize, &str, usize)> {
    let b = s.as_bytes();
    let mut i = from;
    while i < b.len() {
        if b[i] == b'<' && i + 1 < b.len() && b[i + 1].is_ascii_alphabetic() {
            let name_start = i + 1;
            let mut j = name_start;
            while j < b.len() && !matches!(b[j], b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r') {
                j += 1;
            }
            let gt = s[j..].find('>').map(|g| g + j)?;
            return Some((i, &s[name_start..j], gt));
        }
        i += 1;
    }
    None
}

fn attr_value(tag: &str, key: &str) -> Option<String> {
    let k = format!("{key}=\"");
    let start = tag.find(&k)? + k.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

fn docx_paragraph_text(p: &str) -> String {
    let mut out = String::new();
    let mut cur = 0;
    while let Some((start, name, gt)) = next_tag(p, cur) {
        cur = gt + 1;
        let self_closing = p[..gt].ends_with('/');
        match name {
            "w:t" if !self_closing => {
                if let Some(end) = p[gt + 1..].find("</w:t>") {
                    out.push_str(&xml_unescape(&p[gt + 1..gt + 1 + end]));
                    cur = gt + 1 + end;
                }
            }
            "w:tab" => out.push(' '),
            "w:br" | "w:cr" => out.push('\n'),
            _ => {}
        }
        let _ = start;
    }
    out.trim().to_string()
}

pub fn parse_docx_xml(xml: &str, max_blocks: usize) -> (Vec<DocBlock>, bool) {
    let mut blocks: Vec<DocBlock> = Vec::new();
    let mut truncated = false;
    let mut cur = xml.find("<w:body").unwrap_or(0);
    while let Some((start, name, gt)) = next_tag(xml, cur) {
        let (end_tag, kind) = match name {
            "w:tbl" => ("</w:tbl>", "table"),
            "w:p" => ("</w:p>", "p"),
            _ => {
                cur = gt + 1;
                continue;
            }
        };
        let end = xml[gt..].find(end_tag).map(|e| e + gt).unwrap_or(xml.len());
        let inner = &xml[gt + 1..end.max(gt + 1)];
        cur = (end + end_tag.len()).min(xml.len());
        if xml[start..gt].ends_with('/') {
            continue;
        }

        let block = if kind == "table" {
            let mut rows = Vec::new();
            let mut rc = 0;
            while let Some((_, rn, rgt)) = next_tag(inner, rc) {
                if rn != "w:tr" {
                    rc = rgt + 1;
                    continue;
                }
                let rend = inner[rgt..]
                    .find("</w:tr>")
                    .map(|e| e + rgt)
                    .unwrap_or(inner.len());
                let row_xml = &inner[rgt + 1..rend];
                let mut cells = Vec::new();
                let mut cc = 0;
                while let Some((_, cn, cgt)) = next_tag(row_xml, cc) {
                    if cn != "w:tc" {
                        cc = cgt + 1;
                        continue;
                    }
                    let cend = row_xml[cgt..]
                        .find("</w:tc>")
                        .map(|e| e + cgt)
                        .unwrap_or(row_xml.len());
                    let cell_xml = &row_xml[cgt + 1..cend];
                    let mut parts = Vec::new();
                    let mut pc = 0;
                    while let Some((_, pn, pgt)) = next_tag(cell_xml, pc) {
                        if pn == "w:p" {
                            let pend = cell_xml[pgt..]
                                .find("</w:p>")
                                .map(|e| e + pgt)
                                .unwrap_or(cell_xml.len());
                            let t = docx_paragraph_text(&cell_xml[pgt + 1..pend]);
                            if !t.is_empty() {
                                parts.push(t);
                            }
                            pc = pend;
                        } else {
                            pc = pgt + 1;
                        }
                    }
                    cells.push(parts.join(" "));
                    cc = cend + 7;
                }
                if !cells.is_empty() {
                    rows.push(cells);
                }
                rc = rend + 7;
            }
            if rows.is_empty() {
                continue;
            }
            DocBlock {
                kind: "table".into(),
                level: None,
                text: None,
                rows: Some(rows),
            }
        } else {
            let text = docx_paragraph_text(inner);
            if text.is_empty() {
                continue;
            }
            let style = inner
                .find("<w:pStyle")
                .and_then(|i| attr_value(&inner[i..], "w:val"))
                .unwrap_or_default()
                .to_lowercase();
            let digits: Option<u8> = style
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok();
            let is_heading = style.starts_with("heading")
                || style.starts_with("ttulo")
                || style.starts_with("título")
                || style == "title"
                || style == "subtitle";
            if is_heading {
                let level = if style == "title" {
                    1
                } else if style == "subtitle" {
                    2
                } else {
                    digits.unwrap_or(1).clamp(1, 6)
                };
                DocBlock {
                    kind: "heading".into(),
                    level: Some(level),
                    text: Some(text),
                    rows: None,
                }
            } else if inner.contains("<w:numPr") {
                DocBlock {
                    kind: "list".into(),
                    level: None,
                    text: Some(text),
                    rows: None,
                }
            } else {
                DocBlock {
                    kind: "paragraph".into(),
                    level: None,
                    text: Some(text),
                    rows: None,
                }
            }
        };

        if blocks.len() >= max_blocks {
            truncated = true;
            break;
        }
        blocks.push(block);
    }
    (blocks, truncated)
}

fn strip_odt_tags(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(gt) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + gt];
        let space = tag.starts_with("text:s") && !tag.starts_with("text:span");
        if space || tag.starts_with("text:tab") {
            out.push(' ');
        } else if tag.starts_with("text:line-break") {
            out.push('\n');
        }
        rest = &rest[i + gt + 1..];
    }
    out.push_str(rest);
    xml_unescape(&out).trim().to_string()
}

pub fn parse_odt_xml(xml: &str, max_blocks: usize) -> (Vec<DocBlock>, bool) {
    let mut blocks = Vec::new();
    let mut truncated = false;
    let mut cur = xml.find("<office:text").unwrap_or(0);
    while let Some((start, name, gt)) = next_tag(xml, cur) {
        let (end_tag, heading) = match name {
            "text:h" => ("</text:h>", true),
            "text:p" => ("</text:p>", false),
            _ => {
                cur = gt + 1;
                continue;
            }
        };
        let open = xml[start..=gt].to_string();
        let end = xml[gt..].find(end_tag).map(|e| e + gt).unwrap_or(xml.len());
        let inner = &xml[gt + 1..end.max(gt + 1)];
        cur = (end + end_tag.len()).min(xml.len());
        if open.ends_with("/>") {
            continue;
        }
        let text = strip_odt_tags(inner);
        if text.is_empty() {
            continue;
        }
        if blocks.len() >= max_blocks {
            truncated = true;
            break;
        }
        blocks.push(if heading {
            let level = attr_value(&open, "text:outline-level")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(1)
                .clamp(1, 6);
            DocBlock {
                kind: "heading".into(),
                level: Some(level),
                text: Some(text),
                rows: None,
            }
        } else {
            DocBlock {
                kind: "paragraph".into(),
                level: None,
                text: Some(text),
                rows: None,
            }
        });
    }
    (blocks, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::{TestDir, chmod, mode_of, write};
    use std::os::unix::ffi::OsStringExt;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cascade-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_refused_move_does_not_empty_the_source() {
        let d = TestDir::new("move-refused");
        write(d.join("locked/folder/a"), 3);
        chmod(&d.join("locked"), 0o500);
        let dst = d.join("moved");
        let result = move_path(&d.join("locked/folder"), &dst);
        chmod(&d.join("locked"), 0o700);
        assert_eq!(result, Err("error:noPermission:folder".into()));
        assert!(d.join("locked/folder/a").exists());
        assert!(!dst.exists());
    }

    #[test]
    fn a_fifo_is_refused_instead_of_blocking_the_copy() {
        let d = TestDir::new("copy-fifo");
        write(d.join("src/a"), 3);
        fs::create_dir(d.join("dst")).unwrap();
        let fifo = std::ffi::CString::new(d.join("src/pipe").into_os_string().into_vec()).unwrap();
        // SAFETY: o caminho é uma string C válida.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        let text = |path: PathBuf| path.to_string_lossy().to_string();
        let result = copy_entries_sync(
            vec![text(d.join("src"))],
            text(d.join("dst")),
            "cópia",
            None,
        );
        assert_eq!(result.unwrap_err(), "error:specialFile:pipe");
        // O que chegou a ser copiado não fica no destino.
        assert!(!d.join("dst/src").exists());
    }

    #[test]
    fn what_was_not_copied_stays_in_the_source() {
        let d = TestDir::new("move-late-file");
        write(d.join("src/copied"), 3);
        write(d.join("src/changed"), 3);
        let cancel = AtomicBool::new(false);
        let (src, dst) = (d.join("src"), d.join("dst"));
        let mut copied = HashSet::new();
        copy_recursive_inner(&src, &dst, &mut HashSet::new(), &mut copied, &cancel, None).unwrap();
        write(d.join("src/late"), 3);
        write(d.join("src/changed"), 9);
        assert_eq!(
            remove_moved(&src, &copied),
            Err("error:sourceKept:src".into())
        );
        assert!(!src.join("copied").exists());
        assert!(src.join("late").exists() && src.join("changed").exists());
    }

    #[test]
    fn a_copy_is_never_more_open_than_the_source() {
        let d = TestDir::new("copy-modes");
        write(d.join("src/private/key"), 3);
        write(d.join("src/private/tool"), 3);
        write(d.join("src/locked/a"), 3);
        for (path, mode) in [
            ("src/private/key", 0o600),
            ("src/private/tool", 0o6755),
            ("src/private", 0o700),
            ("src/locked", 0o500),
        ] {
            chmod(&d.join(path), mode);
        }
        let cancel = AtomicBool::new(false);
        let (src, dst) = (d.join("src"), d.join("dst"));
        let mut copied = HashSet::new();
        copy_recursive_inner(&src, &dst, &mut HashSet::new(), &mut copied, &cancel, None).unwrap();
        assert_eq!(mode_of(&dst.join("private")), 0o700);
        assert_eq!(mode_of(&dst.join("private/key")), 0o600);
        // Os bits especiais não acompanham a cópia.
        assert_eq!(mode_of(&dst.join("private/tool")), 0o755);
        assert_eq!(mode_of(&dst.join("locked")), 0o500);
        assert_eq!(fs::read(dst.join("locked/a")).unwrap(), [1u8; 3]);
    }

    fn set_attribute(path: &Path, name: &CStr, value: &[u8]) -> bool {
        let file = fs::File::open(path).unwrap();
        // SAFETY: o nome termina em NUL e o tamanho é o do valor.
        unsafe {
            libc::fsetxattr(
                file.as_raw_fd(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
            ) == 0
        }
    }

    fn attribute(path: &Path, name: &CStr) -> Vec<u8> {
        let file = fs::File::open(path).unwrap();
        let mut value = vec![0u8; 64];
        // SAFETY: como acima.
        let size = unsafe {
            libc::fgetxattr(
                file.as_raw_fd(),
                name.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
            )
        };
        value.truncate(usize::try_from(size).unwrap_or(0));
        value
    }

    #[test]
    fn a_trash_failure_keeps_the_reason_gio_gave() {
        let stderr = "aviso qualquer\n\
            gio: file:///mnt/a%20b.txt: Trashing on system internal mounts is not supported\n\
            gio: file:///mnt/c: Outro motivo\n";
        assert_eq!(
            trash_reason(stderr).unwrap(),
            "a b.txt: Trashing on system internal mounts is not supported"
        );
        assert_eq!(
            trash_reason("algo deu errado\n").unwrap(),
            "algo deu errado"
        );
        assert_eq!(trash_reason("\n"), None);
    }

    #[test]
    fn a_failed_copy_says_which_file_it_was() {
        let d = TestDir::new("copy-which");
        write(d.join("src/sub/a"), 3);
        let fifo = CString::new(d.join("src/sub/pipe").as_os_str().as_bytes()).unwrap();
        // SAFETY: o caminho termina em NUL.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        let copy = |from: &str, cancelled: bool| {
            let cancel = AtomicBool::new(cancelled);
            copy_item(&d.join(from), &d.join("dst"), &cancel, None).unwrap_err()
        };
        // Só o arquivo, sem repetir as pastas por onde o erro voltou.
        assert_eq!(copy("src", false), "error:specialFile:pipe");
        assert_eq!(copy("gone", false), "error:missing:gone");
        assert_eq!(copy("src", true), "error:transferCancelled");
        assert_eq!(about(Path::new("/x/a: b"), "ruim".into()), "a: b: ruim");
    }

    #[test]
    fn a_copy_only_gets_its_name_when_it_is_complete() {
        let d = TestDir::new("copy-partial");
        write(d.join("src/a"), 3);
        write(d.join("src/locked/b"), 3);
        chmod(&d.join("src/locked"), 0o500);
        chmod(&d.join("src"), 0o500);
        fs::create_dir(d.join("out")).unwrap();
        let names = || -> Vec<OsString> {
            let items = fs::read_dir(d.join("out")).unwrap();
            items.map(|item| item.unwrap().file_name()).collect()
        };
        let cancel = AtomicBool::new(false);
        let target = d.join("out/src");
        let partial = partial_path(&target);
        assert_eq!(partial.parent(), target.parent());
        assert!(
            partial
                .file_name()
                .unwrap()
                .as_bytes()
                .starts_with(b".cascade-partial-")
        );

        // Também uma pasta só de leitura recebe o nome final.
        copy_item(&d.join("src"), &target, &cancel, None).unwrap();
        assert_eq!(names(), ["src"]);
        assert_eq!(fs::read(target.join("locked/b")).unwrap(), [1u8; 3]);
        assert_eq!(mode_of(&target), 0o500);

        // Com o nome já em uso, o que está lá fica e a cópia não deixa sobra.
        let error = copy_item(&d.join("src/a"), &target, &cancel, None).unwrap_err();
        assert_eq!(error, String::from(UserError::NameTaken));
        assert_eq!(names(), ["src"]);
        assert!(target.join("locked/b").exists());

        // Nem a que falha no meio, mesmo com pastas só de leitura já copiadas.
        cancel.store(true, Ordering::Relaxed);
        assert!(copy_item(&d.join("src"), &d.join("out/other"), &cancel, None).is_err());
        assert_eq!(names(), ["src"]);
        for path in ["src", "src/locked", "out/src", "out/src/locked"] {
            chmod(&d.join(path), 0o700);
        }
    }

    #[test]
    fn a_copy_keeps_dates_and_user_attributes() {
        let d = TestDir::new("copy-dates");
        write(d.join("src/sub/a"), 3);
        write(d.join("src/readonly"), 3);
        std::os::unix::fs::symlink("sub/a", d.join("src/link")).unwrap();
        let name = c"user.cascade";
        let stored = ["src/sub/a", "src/readonly", "src/sub"]
            .map(|path| set_attribute(&d.join(path), name, path.as_bytes()));
        chmod(&d.join("src/readonly"), 0o400);
        chmod(&d.join("src/sub"), 0o500);
        // As pastas por último: mexer no que há dentro delas mudaria a data.
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let old =
            |days: u32| UNIX_EPOCH + day * days + std::time::Duration::from_nanos(123_456_700);
        for (path, days) in [
            ("src/sub/a", 17_000),
            ("src/readonly", 17_001),
            ("src/sub", 17_002),
            ("src", 17_003),
        ] {
            let times = fs::FileTimes::new()
                .set_accessed(old(days))
                .set_modified(old(days));
            let file = fs::File::open(d.join(path)).unwrap();
            file.set_times(times).unwrap();
        }
        copy_link_times(
            &fs::metadata(d.join("src/sub/a")).unwrap(),
            &d.join("src/link"),
        );
        let dates = |path: PathBuf| fs::symlink_metadata(path).unwrap().modified().unwrap();

        let cancel = AtomicBool::new(false);
        let (src, dst) = (d.join("src"), d.join("dst"));
        let mut copied = HashSet::new();
        copy_recursive_inner(&src, &dst, &mut HashSet::new(), &mut copied, &cancel, None).unwrap();
        assert_eq!(dates(dst.clone()), old(17_003));
        assert_eq!(dates(dst.join("sub")), old(17_002));
        assert_eq!(dates(dst.join("readonly")), old(17_001));
        assert_eq!(dates(dst.join("sub/a")), old(17_000));
        assert_eq!(dates(dst.join("link")), old(17_000));
        assert_eq!(mode_of(&dst.join("sub")), 0o500);
        // Nem todo sistema de arquivos guarda atributos.
        for (path, stored) in ["sub/a", "readonly", "sub"].into_iter().zip(stored) {
            if stored {
                let expected = format!("src/{path}");
                assert_eq!(attribute(&dst.join(path), name), expected.as_bytes());
            }
        }
        chmod(&d.join("src/sub"), 0o700);
        chmod(&dst.join("sub"), 0o700);
    }

    #[test]
    fn a_private_file_is_private_while_it_is_copied() {
        let d = TestDir::new("copy-window");
        write(d.join("key"), 3 * 1024 * 1024);
        chmod(&d.join("key"), 0o600);
        let cancel = AtomicBool::new(false);
        let copy = d.join("copy");
        copy_file_chunked(&d.join("key"), &copy, &cancel, |_| {
            assert_eq!(mode_of(&copy), 0o600);
        })
        .unwrap();
        // Nunca escreve por cima do que já está lá, nem por um link.
        assert!(copy_file_chunked(&d.join("key"), &copy, &cancel, |_| {}).is_err());
    }

    #[test]
    fn deleting_refuses_everything_when_one_path_is_outside_the_trash() {
        let d = TestDir::new("delete-items");
        let trash = Trash::new(d.join("Trash"));
        write(trash.files().join("a"), 1);
        write(trash.info_of("a".as_ref()), 1);
        write(d.join("thesis"), 1);
        let paths = |list: &[PathBuf]| -> Vec<String> {
            list.iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        };
        let inside = trash.files().join("a");
        let mixed = paths(&[inside.clone(), d.join("thesis")]);
        assert_eq!(
            delete_items(std::slice::from_ref(&trash), &mixed).unwrap_err(),
            "error:notInTrash"
        );
        assert!(inside.exists() && d.join("thesis").exists());
        // Pedido duas vezes, some uma vez, sem falha.
        let twice = paths(&[inside.clone(), inside.clone()]);
        assert_eq!(
            delete_items(std::slice::from_ref(&trash), &twice),
            Ok(Vec::new())
        );
        assert!(!inside.exists() && !trash.info_of("a".as_ref()).exists());
    }

    #[test]
    fn restoring_puts_the_item_back_beside_a_newer_one() {
        let d = TestDir::new("restore-item");
        let trash = Trash::new(d.join("Trash"));
        write(trash.files().join("a.txt"), 5);
        let info = format!("[Trash Info]\nPath={}\n", d.join("home/a.txt").display());
        write(trash.info_of("a.txt".as_ref()), 0);
        fs::write(trash.info_of("a.txt".as_ref()), info).unwrap();
        write(d.join("home/a.txt"), 1);
        let restored = restore_item(&trash, "a.txt".as_ref(), "cópia").unwrap();
        assert_eq!(fs::metadata(restored).unwrap().len(), 5);
        assert_eq!(fs::metadata(d.join("home/a.txt")).unwrap().len(), 1);
        let gone = restore_item(&trash, "a.txt".as_ref(), "cópia");
        assert_eq!(gone.unwrap_err(), "error:noRestoreInfo");
    }

    #[test]
    fn the_trash_covers_every_disk() {
        let d = TestDir::new("trash-disks");
        // SAFETY: getuid não falha.
        let base = d.join(format!("usb/.Trash-{}", unsafe { libc::getuid() }));
        write(d.join("Trash/files/home.txt"), 1);
        for (name, origin) in [
            ("photo.jpg", "trip/photo.jpg"),
            ("old", "old"),
            ("evil", "../thesis"),
        ] {
            write(base.join("files").join(name), 3);
            write(base.join("info").join(format!("{name}.trashinfo")), 0);
            let info = format!("[Trash Info]\nPath={origin}\n");
            fs::write(base.join("info").join(format!("{name}.trashinfo")), info).unwrap();
        }
        let trashes = Trash::with_disks(Trash::new(d.join("Trash")), &[d.join("usb")]);
        let shown = || -> Vec<String> {
            let entries = list_trash(trashes.iter().cloned().map(Listed::read).collect()).unwrap();
            entries.into_iter().map(|entry| entry.name).collect()
        };
        assert_eq!(shown(), ["evil", "home.txt", "old", "photo.jpg"]);

        // Volta para o disco de onde saiu, e nunca para fora dele.
        let restored = restore_item(&trashes[1], "photo.jpg".as_ref(), "cópia").unwrap();
        assert_eq!(Path::new(&restored), d.join("usb/trip/photo.jpg"));
        let refused = restore_item(&trashes[1], "evil".as_ref(), "cópia");
        assert_eq!(refused.unwrap_err(), "error:badRestoreInfo");
        assert!(!d.join("thesis").exists());

        // Itens de Lixeiras diferentes no mesmo pedido.
        write(d.join("Trash/files/stays"), 1);
        let asked = [d.join("Trash/files/home.txt"), base.join("files/old")]
            .map(|path| path.to_string_lossy().to_string());
        assert_eq!(delete_items(&trashes, &asked), Ok(Vec::new()));
        assert_eq!(shown(), ["evil", "stays"]);

        assert_eq!(empty_all(&trashes), []);
        assert!(shown().is_empty());
        assert!(!base.join("info/evil.trashinfo").exists());
        assert!(d.join("usb/trip/photo.jpg").exists());
    }

    #[test]
    fn only_what_has_no_trash_can_be_deleted_in_its_place() {
        use std::os::unix::fs::MetadataExt;
        let d = TestDir::new("no-trash");
        let here = fs::metadata(&*d).unwrap().dev();
        let away = Some(here + 1);
        for name in ["a", "folder/b", "kept", "locked/c", "documents/thesis"] {
            write(d.join(name), 1);
        }
        std::os::unix::fs::symlink(d.join("documents"), d.join("link")).unwrap();
        let paths = |list: &[&str]| -> Vec<String> {
            list.iter()
                .map(|name| d.join(name).to_string_lossy().to_string())
                .collect()
        };

        // No disco da pasta pessoal, ou sem saber qual é, nunca.
        for home in [Some(here), None] {
            assert_eq!(without_trash(paths(&["a"]), home), None);
            assert!(delete_away_from_home(&paths(&["a"]), home).is_err());
        }
        // Só o que sobrou é oferecido.
        let left = without_trash(paths(&["gone", "a"]), away);
        assert_eq!(left, Some(paths(&["a"])));
        assert_eq!(without_trash(paths(&["gone"]), away), None);

        // Um caminho indevido recusa tudo.
        chmod(&d.join("locked"), 0o500);
        for bad in ["locked/c", "folder/../kept"] {
            assert_eq!(without_trash(paths(&["a", bad]), away), None, "{bad}");
            let refused = delete_away_from_home(&paths(&["a", bad]), away);
            assert_eq!(refused.unwrap_err(), "error:noPermission", "{bad}");
        }
        assert!(delete_away_from_home(&["a".into()], away).is_ok());
        assert!(d.join("a").exists());

        let asked = paths(&["a", "gone", "folder", "link"]);
        assert_eq!(delete_away_from_home(&asked, away), Ok(Vec::new()));
        for gone in ["a", "folder", "link"] {
            assert!(is_gone(&d.join(gone)), "{gone}");
        }
        assert!(d.join("kept").exists() && d.join("documents/thesis").exists());
    }

    #[test]
    fn name_problems_reach_the_interface_as_codes() {
        let d = TestDir::new("names");
        write(d.join("a"), 1);
        std::os::unix::fs::symlink("nowhere", d.join("broken")).unwrap();
        let path = |name: &str| d.join(name).to_string_lossy().to_string();
        let create = |name: &str| {
            let created = create_directory(d.to_string_lossy().to_string(), name.into());
            tauri::async_runtime::block_on(created).map(|entry| entry.name)
        };
        let rename = |name: &str| {
            let renamed = rename_entry(path("a"), name.into());
            tauri::async_runtime::block_on(renamed).map(|entry| entry.name)
        };
        for (name, code) in [
            ("x/y", "error:invalidName"),
            ("broken", "error:nameTaken"),
            (&*"n".repeat(300), "error:nameTooLong"),
        ] {
            assert_eq!(create(name), Err(code.into()));
            assert_eq!(rename(name), Err(code.into()));
        }
        assert_eq!(create("a"), Err("error:nameTaken".into()));
        assert_eq!(create("new"), Ok("new".into()));
        assert_eq!(rename("b"), Ok("b".into()));
    }

    #[test]
    fn a_temporary_file_never_reuses_a_name() {
        let d = TestDir::new("beside");
        let image = d.join("photo.WEBP");
        let (first, _) = new_file_beside(&image).unwrap();
        let (second, _) = new_file_beside(&image).unwrap();
        assert_ne!(first, second);
        assert_eq!((first.parent(), mode_of(&first)), (image.parent(), 0o600));
        assert_eq!(first.extension().unwrap(), "webp");
    }

    #[test]
    fn png_dimensions() {
        let d = tmpdir("png");
        let f = d.join("a.png");
        let mut data = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        data.extend_from_slice(b"IHDR");
        data.extend_from_slice(&3840u32.to_be_bytes());
        data.extend_from_slice(&2160u32.to_be_bytes());
        fs::write(&f, data).unwrap();
        assert_eq!(read_image_dimensions(&f), Some((3840, 2160)));
    }

    #[test]
    fn xbel_accents() {
        let x = r#"<bookmark href="file:///home/u/%C3%81rea%20de%20trabalho/a.txt" modified="2026-12-01T10:00:00Z">"#;
        let r = parse_xbel_recent(x);
        assert_eq!(r[0].0, "/home/u/Área de trabalho/a.txt");
    }

    #[test]
    fn unique_names() {
        let d = tmpdir("uniq");
        fs::write(d.join("a.txt"), "x").unwrap();
        assert_eq!(
            unique_dest_path(&d, "a.txt", "cópia"),
            d.join("a (cópia).txt")
        );
        fs::write(d.join("a (cópia).txt"), "x").unwrap();
        assert_eq!(
            unique_dest_path(&d, "a.txt", "cópia"),
            d.join("a (cópia 2).txt")
        );
        // A palavra vem da interface, no idioma da pessoa.
        assert_eq!(
            unique_dest_path(&d, "a.txt", "copy"),
            d.join("a (copy).txt")
        );
    }

    #[test]
    fn list_sorting_and_hidden() {
        let d = tmpdir("list");
        fs::write(d.join("b.txt"), "x").unwrap();
        fs::create_dir(d.join("Zeta")).unwrap();
        fs::write(d.join(".hid"), "x").unwrap();
        let v = list_directory_sync(d.to_string_lossy().to_string(), false).unwrap();
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Zeta", "b.txt"]);
        let all = list_directory_sync(d.to_string_lossy().to_string(), true).unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn move_entries_and_self_guard() {
        let d = tmpdir("move");
        fs::create_dir_all(d.join("a/sub")).unwrap();
        fs::create_dir(d.join("b")).unwrap();
        fs::write(d.join("a/f.txt"), "x").unwrap();
        let moved = move_entries_sync(
            vec![d.join("a/f.txt").to_string_lossy().to_string()],
            d.join("b").to_string_lossy().to_string(),
            "cópia",
            None,
        )
        .unwrap();
        assert_eq!(moved.len(), 1);
        assert!(d.join("b/f.txt").exists() && !d.join("a/f.txt").exists());
        let err = move_entries_sync(
            vec![d.join("a").to_string_lossy().to_string()],
            d.join("a/sub").to_string_lossy().to_string(),
            "cópia",
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn parse_trashinfo_accents_and_relative() {
        let abs = "[Trash Info]\nPath=/home/u/%C3%81rea%20de%20trabalho/a.txt\nDeletionDate=2026-12-01T10:00:00\n";
        assert_eq!(
            parse_trashinfo_path(abs),
            Some(PathBuf::from("/home/u/Área de trabalho/a.txt"))
        );
        let rel = "[Trash Info]\nPath=docs/b.txt\n";
        assert_eq!(parse_trashinfo_path(rel), Some(PathBuf::from("docs/b.txt")));
    }

    #[test]
    fn docx_zip_and_xml_preview() {
        use flate2::Compression;
        use flate2::write::DeflateEncoder;
        use std::io::Write;

        let xml = r#"<?xml version="1.0"?><w:document><w:body>
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Título Principal</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Ação &amp; reação</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>Item de lista</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>A2</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(xml.as_bytes()).unwrap();
        let comp = enc.finish().unwrap();
        let name = b"word/document.xml";

        let mut zip: Vec<u8> = Vec::new();
        // local header
        zip.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&0u32.to_le_bytes()); // crc (ignorado)
        zip.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name);
        zip.extend_from_slice(&comp);
        // central directory
        let cd_off = zip.len() as u32;
        let mut cd: Vec<u8> = vec![0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
        cd.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // extra,comment,disk,attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // local offset
        cd.extend_from_slice(name);
        zip.extend_from_slice(&cd);
        // EOCD
        zip.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        zip.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&[0, 0]);

        let d = tmpdir("docx");
        let f = d.join("t.docx");
        fs::write(&f, &zip).unwrap();

        let bytes = read_zip_entry(&f, "word/document.xml", 1024 * 1024).unwrap();
        assert_eq!(bytes, xml.as_bytes());
        assert!(read_zip_entry(&f, "nao/existe.xml", 1024).is_err());

        let (blocks, truncated) = parse_docx_xml(&String::from_utf8(bytes).unwrap(), 250);
        assert!(!truncated);
        assert_eq!(blocks.len(), 4);
        assert_eq!(blocks[0].kind, "heading");
        assert_eq!(blocks[0].text.as_deref(), Some("Título Principal"));
        assert_eq!(blocks[1].text.as_deref(), Some("Ação & reação"));
        assert_eq!(blocks[2].kind, "list");
        assert_eq!(blocks[3].kind, "table");
        assert_eq!(blocks[3].rows.as_ref().unwrap()[1], vec!["A2", "B2"]);
    }

    #[test]
    fn same_filesystem_detects_same_and_cross_device() {
        let d1 = std::env::temp_dir().join(format!("cascade-fsdev-1-{}", std::process::id()));
        let d2 = std::env::temp_dir().join(format!("cascade-fsdev-2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d1);
        let _ = fs::remove_dir_all(&d2);
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        assert!(same_filesystem_sync(&d1, &d2).unwrap());
        if Path::new("/proc").exists() {
            assert!(!same_filesystem_sync(Path::new("/"), Path::new("/proc")).unwrap());
        }
        let _ = fs::remove_dir_all(&d1);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    fn classify_downloaded_packages_and_apps() {
        assert_eq!(
            classify_file(Path::new("DriveCraft.tar.gz"), false),
            ("Arquivo compactado TAR".into(), "archive".into())
        );
        assert_eq!(
            classify_file(Path::new("DriveCraft.AppImage"), false),
            ("Aplicativo AppImage".into(), "executable".into())
        );
        assert_eq!(
            classify_file(Path::new("mt5setup.exe"), false),
            ("Executável Windows".into(), "executable".into())
        );
        assert_eq!(
            classify_file(Path::new("tracedraw.deb"), false),
            ("Pacote Debian".into(), "package".into())
        );
        assert_eq!(
            classify_file(Path::new("Turbo.flatpak"), false),
            ("Pacote Flatpak".into(), "package".into())
        );
        assert_eq!(
            classify_file(Path::new("planilha.xlsx"), false),
            ("Planilha".into(), "spreadsheet".into())
        );
        assert_eq!(
            classify_file(Path::new("slides.pptx"), false),
            ("Apresentação".into(), "presentation".into())
        );
        assert_eq!(
            classify_file(Path::new("layout.psd"), false),
            ("Documento Photoshop".into(), "psd".into())
        );
    }

    #[test]
    fn copy_entries_rejects_invalid_dest_and_missing_source() {
        let d = tmpdir("copy-guards");
        let existing = d.join("ok.txt");
        let missing = d.join("missing.txt");
        let dest_dir = d.join("dest");
        fs::write(&existing, "hello").unwrap();
        fs::create_dir_all(&dest_dir).unwrap();

        assert!(
            copy_entries_sync(
                vec![existing.to_string_lossy().to_string()],
                d.join("no-such-dest").to_string_lossy().to_string(),
                "cópia",
                None,
            )
            .is_err()
        );

        assert!(
            copy_entries_sync(
                vec![
                    existing.to_string_lossy().to_string(),
                    missing.to_string_lossy().to_string(),
                ],
                dest_dir.to_string_lossy().to_string(),
                "cópia",
                None,
            )
            .is_err()
        );
        assert!(!dest_dir.join("ok.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn copy_entries_preserves_valid_and_broken_symlinks_and_collision() {
        let d = tmpdir("copy-symlinks");
        let src = d.join("src");
        let dest = d.join("dest");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dest).unwrap();

        let target_file = src.join("real.txt");
        fs::write(&target_file, "real").unwrap();
        let valid_link = src.join("valid-link");
        let broken_link = src.join("broken-link");
        std::os::unix::fs::symlink(&target_file, &valid_link).unwrap();
        std::os::unix::fs::symlink(src.join("nonexistent"), &broken_link).unwrap();

        let copied = copy_entries_sync(
            vec![
                valid_link.to_string_lossy().to_string(),
                broken_link.to_string_lossy().to_string(),
            ],
            dest.to_string_lossy().to_string(),
            "cópia",
            None,
        )
        .unwrap();
        assert_eq!(copied.len(), 2);
        assert!(
            fs::symlink_metadata(dest.join("valid-link"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::symlink_metadata(dest.join("broken-link"))
                .unwrap()
                .file_type()
                .is_symlink()
        );

        // Second copy of broken symlink must collide cleanly into "(cópia)" instead of EEXIST
        copy_entries_sync(
            vec![broken_link.to_string_lossy().to_string()],
            dest.to_string_lossy().to_string(),
            "cópia",
            None,
        )
        .unwrap();
        assert!(
            fs::symlink_metadata(dest.join("broken-link (cópia)"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_entries_recursive_and_self_containment_guard() {
        let d = tmpdir("copy-rec");
        let folder = d.join("folder");
        let nested = folder.join("sub");
        let dest = d.join("dest");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&dest).unwrap();
        fs::write(nested.join("a.txt"), "abc").unwrap();

        let copied = copy_entries_sync(
            vec![folder.to_string_lossy().to_string()],
            dest.to_string_lossy().to_string(),
            "cópia",
            None,
        )
        .unwrap();
        assert_eq!(copied.len(), 1);
        assert_eq!(
            fs::read_to_string(dest.join("folder/sub/a.txt")).unwrap(),
            "abc"
        );

        // Copying folder into itself / its child must fail
        assert!(
            copy_entries_sync(
                vec![folder.to_string_lossy().to_string()],
                nested.to_string_lossy().to_string(),
                "cópia",
                None,
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn search_filesystem_bfs_and_hidden() {
        let d = tmpdir("search-bfs");
        let sub = d.join("sub");
        let hid = d.join(".hidden_dir");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(&hid).unwrap();
        fs::write(d.join("alpha.txt"), "1").unwrap();
        fs::write(sub.join("beta_alpha.md"), "2").unwrap();
        fs::write(hid.join("secret_alpha.txt"), "3").unwrap();

        let vis = search_filesystem_sync(Path::new(&d), "alpha", false, 50);
        let names: Vec<String> = vis.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, vec!["alpha.txt", "beta_alpha.md"]);

        let all = search_filesystem_sync(Path::new(&d), "alpha", true, 50);
        assert_eq!(all.len(), 3);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rotate_image_left_png() {
        let d = tmpdir("rotate-png");
        let img_path = d.join("rect.png");
        let pb = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 4, 2).unwrap();
        pb.savev(&img_path, "png", &[]).unwrap();

        let entry = rotate_image_left_sync(&img_path).unwrap();
        assert_eq!(entry.name, "rect.png");
        let pb2 = gdk_pixbuf::Pixbuf::from_file(&img_path).unwrap();
        assert_eq!((pb2.width(), pb2.height()), (2, 4));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_file_chunked_copies_large_payload_and_tracks_bytes() {
        let d = tmpdir("chunked-ok");
        let src = d.join("big.bin");
        let dst = d.join("out.bin");
        let data = vec![0x5Au8; 2 * 1024 * 1024 + 123];
        fs::write(&src, &data).unwrap();

        let cancel = AtomicBool::new(false);
        let mut reported = 0u64;
        let total = copy_file_chunked(&src, &dst, &cancel, |n| reported += n).unwrap();
        assert_eq!(total, data.len() as u64);
        assert_eq!(reported, data.len() as u64);
        assert_eq!(fs::read(&dst).unwrap(), data);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_file_chunked_cancel_cleans_partial_file() {
        let d = tmpdir("chunked-cancel");
        let src = d.join("big.bin");
        let dst = d.join("partial.bin");
        fs::write(&src, vec![0xA5u8; 3 * 1024 * 1024]).unwrap();

        let cancel = AtomicBool::new(false);
        let res = copy_file_chunked(&src, &dst, &cancel, |_| {
            cancel.store(true, Ordering::Relaxed);
        });
        assert!(res.is_err());
        assert!(
            !dst.exists(),
            "partial destination file should be removed on cancel"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn render_image_thumb_cached_scales_large_png_and_caches() {
        let d = tmpdir("thumb-cache");
        let img_path = d.join("wide.png");
        let pb = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 400, 200).unwrap();
        pb.savev(&img_path, "png", &[]).unwrap();

        fs::create_dir(d.join("cache")).unwrap();
        let out1 = render_image_thumb_cached(&d.join("cache"), &img_path, 96).unwrap();
        let out2 = render_image_thumb_cached(&d.join("cache"), &img_path, 96).unwrap();
        assert_eq!(out1, out2);
        let scaled = gdk_pixbuf::Pixbuf::from_file(&out1).unwrap();
        assert_eq!((scaled.width(), scaled.height()), (96, 48));

        let _ = fs::remove_file(&out1);
        let _ = fs::remove_dir_all(&d);
    }
}

fn search_filesystem_sync(
    root: &Path,
    query: &str,
    show_hidden: bool,
    max_results: usize,
) -> Vec<FileEntry> {
    let q = query.trim().to_lowercase();
    if q.len() < 2 {
        return Vec::new();
    }
    let started = std::time::Instant::now();
    let timeout = std::time::Duration::from_millis(4000);
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(root.to_path_buf());
    let mut results = Vec::new();
    let mut dirs_scanned = 0usize;

    while let Some(dir) = queue.pop_front() {
        if results.len() >= max_results || dirs_scanned >= 12_000 || started.elapsed() >= timeout {
            break;
        }
        dirs_scanned += 1;
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            if results.len() >= max_results || started.elapsed() >= timeout {
                break;
            }
            let p = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            if name == "lost+found" {
                continue;
            }
            let Ok(sym) = fs::symlink_metadata(&p) else {
                continue;
            };
            let is_symlink = sym.file_type().is_symlink();
            let is_dir = !is_symlink && sym.is_dir();

            if name.to_lowercase().contains(&q)
                && let Ok(entry) = entry_from_path(&p)
            {
                results.push(entry);
            }
            if is_dir {
                if matches!(real_string(&p).as_str(), "/proc" | "/sys" | "/dev" | "/run") {
                    continue;
                }
                queue.push_back(p);
            }
        }
    }
    sort_entries(&mut results);
    results
}

#[tauri::command]
pub async fn search_filesystem(
    root: String,
    query: String,
    show_hidden: bool,
    max_results: Option<usize>,
) -> Result<Vec<FileEntry>, String> {
    let limit = max_results.unwrap_or(200).min(500);
    tauri::async_runtime::spawn_blocking(move || {
        Ok(search_filesystem_sync(
            &local_path(&root),
            &query,
            show_hidden,
            limit,
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cria, ao lado de `path`, um arquivo novo com nome imprevisível: numa pasta
/// compartilhada, ninguém consegue pôr um link no lugar dele antes.
fn new_file_beside(path: &Path) -> io::Result<(PathBuf, fs::File)> {
    let mut random = [0u8; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let ext = ext_of(path).unwrap_or_default();
    let name = format!(".cascade-{:016x}.{ext}", u64::from_ne_bytes(random));
    let new = path.with_file_name(name);
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    Ok((new, file))
}

fn rotate_image_left_sync(p: &Path) -> Result<FileEntry, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = p;
        Err(UserError::UnsupportedImage.into())
    }
    #[cfg(target_os = "linux")]
    {
        if !p.is_file() {
            return Err(UserError::Missing.into());
        }
        let ext = ext_of(p).unwrap_or_default();
        if ext == "webp" {
            let (tmp, file) = new_file_beside(p).map_err(|e| e.to_string())?;
            let rotated = crate::host::local_command("ffmpeg")
                .args(["-y", "-v", "error", "-i"])
                .arg(p)
                .args(["-vf", "transpose=2"])
                .arg(&tmp)
                .status()
                .map_err(|e| format!("Falha ao executar ffmpeg: {e}"))
                .and_then(|status| {
                    let done = status.success().then_some(());
                    done.ok_or(UserError::RotateFailed.into())
                })
                .and_then(|()| {
                    let mode = fs::metadata(p).map(|meta| plain_mode(&meta));
                    mode.and_then(|mode| file.set_permissions(fs::Permissions::from_mode(mode)))
                        .and_then(|()| fs::rename(&tmp, p))
                        .map_err(|e| e.to_string())
                });
            if rotated.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            rotated?;
            return entry_from_path(p);
        }

        let fmt = match ext.as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "bmp" => "bmp",
            "tif" | "tiff" => "tiff",
            "ico" => "ico",
            _ => return Err(UserError::UnsupportedImage.into()),
        };
        let pb =
            gdk_pixbuf::Pixbuf::from_file(p).map_err(|_| String::from(UserError::RotateFailed))?;
        let rotated = pb
            .rotate_simple(gdk_pixbuf::PixbufRotation::Counterclockwise)
            .ok_or("Falha ao girar a imagem.")?;
        rotated
            .savev(p, fmt, &[])
            .map_err(|_| String::from(UserError::RotateFailed))?;
        entry_from_path(p)
    }
}

#[tauri::command]
pub async fn rotate_image_left(path: String) -> Result<FileEntry, String> {
    tauri::async_runtime::spawn_blocking(move || rotate_image_left_sync(&local_path(&path)))
        .await
        .map_err(|e| e.to_string())?
}

fn render_image_thumb_cached(dir: &Path, path: &Path, max_dim: u32) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > 60 * 1024 * 1024 {
        return Err("Imagem muito grande para miniatura.".into());
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let max_dim = max_dim.clamp(32, 256);
    let key = format!(
        "thumb|{}|{}|{}|{}",
        path.display(),
        mtime,
        meta.len(),
        max_dim
    );
    let out_png = dir.join(format!("thumb_{}.png", fnv1a_hex(&key)));
    if out_png.exists() && fs::metadata(&out_png).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(out_png.to_string_lossy().to_string());
    }

    let ok_pixbuf = {
        #[cfg(target_os = "linux")]
        {
            let dim = max_dim as i32;
            gdk_pixbuf::Pixbuf::from_file_at_scale(path, dim, dim, true)
                .ok()
                .and_then(|pb| pb.savev(&out_png, "png", &[]).ok())
                .is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    };

    if !ok_pixbuf {
        let vf = format!(
            "scale='min({max_dim},iw)':'min({max_dim},ih)':force_original_aspect_ratio=decrease"
        );
        let st = crate::host::local_command("ffmpeg")
            .args(["-y", "-v", "error", "-i"])
            .arg(path)
            .args(["-vf", &vf, "-frames:v", "1"])
            .arg(&out_png)
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() || !fs::metadata(&out_png).map(|m| m.len() > 0).unwrap_or(false) {
            let _ = fs::remove_file(&out_png);
            return Err("Não foi possível gerar a miniatura.".into());
        }
    }

    prune_cache(dir, 400);
    Ok(out_png.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn get_image_thumbnail(path: String, max_dim: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        render_image_thumb_cached(
            &preview_cache_dir()?,
            &followed(&local_path(&path)),
            max_dim,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
