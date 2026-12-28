use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    /// Por onde a janela lê o arquivo, quando não é `path`. Ver `host::local_path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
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
    /// COSMIC only: which windows its compositor is set to cut to its own corners.
    pub window_clip: Option<crate::palette::WindowClip>,
    /// A window manager on its own, which shapes every window by its own settings.
    pub bare_wm: bool,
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
    /// Dividida em partes marcáveis, mesmo que nenhuma tenha sido listada.
    pub by_parts: bool,
    /// Os bytes são o máximo que pode ser liberado.
    pub upper_bound: bool,
    /// O que sai apagando a categoria inteira. Pode passar da soma das partes: um
    /// arquivo com hardlinks em duas delas só libera espaço quando as duas saem.
    pub bytes: u64,
    pub item_count: u64,
    pub requires_root: bool,
    pub default_selected: bool,
    /// As partes marcáveis ou, na Lixeira, os itens: só o que a pessoa viu aqui
    /// pode ser apagado.
    pub parts: Vec<CleanerPart>,
    /// Falhas de leitura na análise desta categoria.
    pub errors: Vec<FsIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanerPart {
    /// Identificador sem perda: dois nomes diferentes nunca têm o mesmo.
    pub id: String,
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub item_count: u64,
    pub errors: Vec<FsIssue>,
    /// Não pode ser apagada: é um link simbólico ou um ponto de montagem.
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum IssueKind {
    /// A senha não foi aceita: a limpeza parou antes de começar.
    Auth,
    /// Não foi possível rodar nada como administrador: a limpeza parou.
    Elevation,
    Permission,
    Missing,
    Busy,
    ReadOnly,
    Symlink,
    NoSelection,
    UnknownCategory,
    /// Tamanho incompleto: só o administrador lê a pasta.
    NeedsRoot,
    OtherDevice,
    /// A Lixeira, ou uma pasta dela, é um link: nada foi apagado.
    LinkedTrash,
    /// Um disco de rede que não respondeu: o que há nele ficou de fora.
    Silent,
    /// Dois itens da Lixeira aparecem com o mesmo nome na interface.
    AmbiguousName,
    /// Mensagem de um comando que terminou bem.
    Notice,
    Other,
}

impl IssueKind {
    /// O item ficou no lugar de propósito, para não atingir outra pasta: é aviso, e
    /// não falha.
    pub fn is_protective(self) -> bool {
        matches!(
            self,
            Self::Symlink | Self::OtherDevice | Self::LinkedTrash | Self::Silent
        )
    }
}

/// O que impediu, ou só acompanhou, uma leitura ou exclusão. Usado pela Limpeza e
/// pela Lixeira.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FsIssue {
    pub kind: IssueKind,
    /// Caminho, comando ou categoria que falhou.
    pub path: String,
    /// Mensagem do sistema; vazia quando `kind` já explica tudo.
    pub detail: String,
    /// Ver `IssueKind::is_protective`.
    pub protective: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanerResult {
    pub freed_bytes: u64,
    pub cleaned_ids: Vec<String>,
    /// Categorias em que uma parte saiu e outra não.
    pub partial_ids: Vec<String>,
    pub errors: Vec<FsIssue>,
    /// O que não é falha: mensagens de comandos e itens protegidos.
    pub notices: Vec<FsIssue>,
    /// O pedido de senha foi fechado e nada foi apagado.
    pub cancelled: bool,
    /// Sem a senha, por desistência ou por falha, a limpeza nem começou.
    pub stopped: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub id: String,
    pub kind: crate::transfer::Kind,
    pub current_file: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_per_sec: u64,
    pub flushing: bool,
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
