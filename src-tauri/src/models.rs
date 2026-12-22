use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub extension: Option<String>,
    pub kind: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarPlace {
    pub id: String,
    pub name: String,
    pub path: String,
    pub icon: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub name: String,
    pub label: String,
    pub mount_point: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub avail_bytes: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkMount {
    pub name: String,
    pub path: String,
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocBlock {
    pub kind: String,
    pub level: Option<u8>,
    pub text: Option<String>,
    pub rows: Option<Vec<Vec<String>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    pub entry: FileEntry,
    pub mime_guess: String,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub text_content: Option<String>,
    pub text_truncated: bool,
    pub child_count: Option<usize>,
    pub pdf_page_count: Option<u32>,
    pub pdf_preview_path: Option<String>,
    pub doc_blocks: Option<Vec<DocBlock>>,
    pub doc_truncated: bool,
    pub preview_image_path: Option<String>,
    pub media_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppCandidate {
    pub name: String,
    pub desktop_id: String,
    pub exec: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInfo {
    pub total_bytes: u64,
    pub avail_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialTarget {
    pub dir: String,
    pub select: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemClipboardData {
    pub mode: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowControlsDotColors {
    pub minimize: String,
    pub maximize: String,
    pub close: String,
    pub icon_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowControlAssetSet {
    pub normal: String,
    pub hover: Option<String>,
    pub active: Option<String>,
    pub backdrop: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowControlsAssets {
    pub minimize: WindowControlAssetSet,
    pub maximize: WindowControlAssetSet,
    pub close: WindowControlAssetSet,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowControlsTheme {
    pub style: String,
    pub side: String,
    pub buttons: Vec<String>,
    pub theme_name: Option<String>,
    pub dots: Option<WindowControlsDotColors>,
    pub assets: Option<WindowControlsAssets>,
    pub assets_for_dark: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemPreferences {
    pub color_scheme: String,
    pub locale: Option<String>,
    pub is_flatpak: bool,
    pub app_version: String,
    /// "gnome", "kde", "cosmic", "xfce", "cinnamon", "mate", "lxqt" or "other".
    pub desktop: String,
    /// The desktop's accent color as `#rrggbb`, when it exposes one.
    pub accent_color: Option<String>,
    /// The desktop's interface font family, when known.
    pub ui_font: Option<String>,
    /// The desktop's icon theme, when known and installed.
    pub icon_theme: Option<String>,
    /// The user's own theme colors (light and dark), for "Match desktop".
    pub palette_light: Option<crate::palette::ThemePalette>,
    pub palette_dark: Option<crate::palette::ThemePalette>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: Option<String>,
    pub skipped_flatpak: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TagDef {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TagsStore {
    pub tags: Vec<TagDef>,
    pub assignments: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageCategory {
    pub id: String,
    pub label: String,
    pub color: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DriveStorageReport {
    pub mount_point: String,
    pub name: String,
    pub device: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub avail_bytes: u64,
    pub removable: bool,
    pub categories: Vec<StorageCategory>,
    pub partial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanerCategory {
    pub id: String,
    pub name: String,
    pub description: String,
    pub bytes: u64,
    pub item_count: u64,
    pub requires_root: bool,
    pub default_selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanerResult {
    pub freed_bytes: u64,
    pub cleaned_ids: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub id: String,
    pub kind: String,
    pub current_file: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_per_sec: u64,
    pub done: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderIcon {
    pub image: String,
    pub style: String,
    #[serde(default = "one")]
    pub aspect: f64,
    #[serde(default = "half")]
    pub x: f64,
    #[serde(default = "half")]
    pub y: f64,
    #[serde(default = "one")]
    pub zoom: f64,
}

fn one() -> f64 {
    1.0
}

fn half() -> f64 {
    0.5
}
