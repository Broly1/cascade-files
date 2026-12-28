export interface FileEntry {
  name: string;
  path: string;
  /** Por onde a janela lê o arquivo, quando não é `path`: no Flatpak, fora do sandbox. */
  localPath?: string;
  isDir: boolean;
  isSymlink: boolean;
  isHidden: boolean;
  size: number;
  modified: number | null;
  extension: string | null;
  kind: string;
  category:
    | "folder"
    | "image"
    | "text"
    | "video"
    | "audio"
    | "archive"
    | "psd"
    | "pdf"
    | "docx"
    | "package"
    | "executable"
    | "spreadsheet"
    | "presentation"
    | "other";
}

export interface SidebarPlace {
  id: string;
  name: string;
  path: string;
  icon: string;
  kind: "standard" | "recent" | "trash";
}

export interface DriveInfo {
  name: string;
  label: string;
  mountPoint: string;
  device: string;
  fsType: string;
  totalBytes: number;
  usedBytes: number;
  availBytes: number;
  removable: boolean;
}

export interface NetworkMount {
  name: string;
  path: string;
  protocol: string;
}

export interface DocBlock {
  kind: "heading" | "paragraph" | "list" | "table";
  level: number | null;
  text: string | null;
  rows: string[][] | null;
}

export interface FilePreview {
  entry: FileEntry;
  mimeGuess: string;
  imageWidth: number | null;
  imageHeight: number | null;
  textContent: string | null;
  textTruncated: boolean;
  childCount: number | null;
  pdfPageCount: number | null;
  pdfPreviewPath: string | null;
  docBlocks: DocBlock[] | null;
  docTruncated: boolean;
  previewImagePath: string | null;
  mediaUrl?: string | null;
}

export interface AppCandidate {
  name: string;
  desktopId: string;
  exec: string;
}

export interface SpaceInfo {
  totalBytes: number;
  availBytes: number;
}

export interface InitialTarget {
  dir: string;
  select: string | null;
}

export interface ColumnData {
  path: string;
  entries: FileEntry[];
  selected: string | null;
  selectedPaths: string[];
}

export interface SelectModifiers {
  ctrl?: boolean;
  shift?: boolean;
}

export interface TabState {
  id: string;
  columns: ColumnData[];
  activeIndex: number;
  history: { stack: string[]; index: number };
  search: string;
}

export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";
/** Visual style: Cascade's own look, GNOME (Adwaita), Plasma (Breeze), or match the running desktop. */
/** "system" = Match desktop: the user's own desktop colors, icons and fonts. */
export type StylePreference = "system" | "cascade";
/** The look actually applied: Cascade's, or GNOME/Plasma shapes for Match desktop. */
export type ResolvedStyle = "cascade" | "adwaita" | "breeze";
export type ThemeMode = ResolvedTheme;
export type LanguagePreference = "system" | "en" | "pt-BR" | "es" | "zh-CN" | "ru";
export type ResolvedLanguage = "en" | "pt-BR" | "es" | "zh-CN" | "ru";
export type ViewMode = "columns" | "list" | "grid" | "gallery";
export type SearchScope = "folder" | "computer";
export type SortKey = "name" | "size" | "kind" | "modified";
export interface SortState {
  key: SortKey;
  asc: boolean;
}

export interface ClipboardState {
  mode: "copy" | "cut";
  paths: string[];
}

export interface SystemClipboardData {
  mode: "copy" | "cut";
  paths: string[];
}

export interface ContextMenuState {
  x: number;
  y: number;
  entry: FileEntry | null;
  columnPath: string;
}

export type DialogState =
  | { type: "newFolder"; parent: string }
  | { type: "newFile"; parent: string }
  | { type: "rename"; entry: FileEntry }
  | { type: "openWith"; entry: FileEntry }
  | { type: "confirmEmptyTrash" }
  /** Onde não há Lixeira, como numa pasta de rede. */
  | { type: "confirmDeleteWithoutTrash"; entries: FileEntry[] }
  | { type: "confirmPermanentDelete"; entries: FileEntry[] }
  | { type: "fileeConvert"; entries: FileEntry[] }
  | { type: "newTag" }
  | { type: "folderIcon"; paths: string[]; icon: FolderIcon }
  | { type: "confirmDeleteTag"; id: string; name: string }
  | null;

export type FolderIconStyle = "inside" | "shape" | "original";

export interface FolderIcon {
  image: string;
  style: FolderIconStyle;
  /** Largura / altura da imagem. */
  aspect: number;
  /** Parte visível no recorte: 0 a 1 em cada eixo, 0.5 é o centro. */
  x: number;
  y: number;
  zoom: number;
}

export interface TagDef {
  id: string;
  name: string;
  color: string;
}

export interface TagsStore {
  tags: TagDef[];
  assignments: Record<string, string[]>;
}

export interface StorageCategory {
  id: string;
  label: string;
  color: string;
  bytes: number;
  files: number;
}

export interface DriveStorageReport {
  mountPoint: string;
  name: string;
  device: string;
  totalBytes: number;
  usedBytes: number;
  availBytes: number;
  removable: boolean;
  categories: StorageCategory[];
  partial: boolean;
}

export type CleanerCategoryId =
  | "trash"
  | "thumbnails"
  | "user_cache"
  | "flatpak_cache"
  | "user_tmp"
  | "folder_icons"
  | "apt_cache"
  | "pacman_cache"
  | "dnf_cache"
  | "system_logs";

export interface CleanerCategory {
  id: CleanerCategoryId;
  /** Dividida em partes marcáveis, mesmo que nenhuma tenha sido listada. */
  byParts: boolean;
  /** Os bytes são o máximo que pode ser liberado. */
  upperBound: boolean;
  /** O que sai apagando a categoria inteira; pode passar da soma das partes. */
  bytes: number;
  itemCount: number;
  requiresRoot: boolean;
  defaultSelected: boolean;
  /** As partes marcáveis ou, na Lixeira, os itens que serão apagados. */
  parts: CleanerPart[];
  errors: FsIssue[];
}

export type IssueKind =
  | "auth"
  | "elevation"
  | "permission"
  | "missing"
  | "busy"
  | "readOnly"
  | "symlink"
  | "noSelection"
  | "unknownCategory"
  | "needsRoot"
  | "otherDevice"
  | "linkedTrash"
  | "silent"
  | "ambiguousName"
  | "notice"
  | "other";

/** O que impediu, ou só acompanhou, uma leitura ou exclusão. */
export interface FsIssue {
  kind: IssueKind;
  path: string;
  detail: string;
  /** Ficou no lugar de propósito: é aviso, e não falha. */
  protective: boolean;
}

export interface CleanerPart {
  id: string;
  name: string;
  path: string;
  bytes: number;
  itemCount: number;
  errors: FsIssue[];
  locked: boolean;
}

export interface CleanerResult {
  freedBytes: number;
  cleanedIds: CleanerCategoryId[];
  /** Categorias em que uma parte saiu e outra não. */
  partialIds: CleanerCategoryId[];
  errors: FsIssue[];
  /** O que não é falha: mensagens de comandos e itens protegidos. */
  notices: FsIssue[];
  /** O pedido de senha foi fechado e nada foi apagado. */
  cancelled: boolean;
  /** Sem a senha, por desistência ou por falha, a limpeza nem começou. */
  stopped: boolean;
}

/** Erros dos comandos que a interface traduz; ver utils/userError.ts. */
export type UserErrorCode =
  | "invalidName"
  | "nameTaken"
  | "nameTooLong"
  | "invalidPath"
  | "invalidDestination"
  | "intoItself"
  | "transferCancelled"
  | "sourceKept"
  | "notFlushed"
  | "trashFailed"
  | "notInTrash"
  | "noRestoreInfo"
  | "badRestoreInfo"
  | "ambiguousName"
  | "missing"
  | "noPermission"
  | "readOnlyDisk"
  | "diskFull"
  | "specialFile"
  | "ejectFailed"
  | "noTerminal"
  | "launchFailed"
  | "badFormat"
  | "nothingSelected"
  | "fileeMissing"
  | "fileeFailed"
  | "conversionCancelled"
  | "unsupportedImage"
  | "rotateFailed"
  | "unknownFileType"
  | "clipboardFailed"
  | "diskInfoFailed";

export type WindowControlKind = "minimize" | "maximize" | "close";

export interface WindowControlsDotColors {
  minimize: string;
  maximize: string;
  close: string;
  iconColor: string;
}

export interface WindowControlAssetSet {
  normal: string;
  hover: string | null;
  active: string | null;
  backdrop: string | null;
}

export interface WindowControlsAssets {
  minimize: WindowControlAssetSet;
  maximize: WindowControlAssetSet;
  close: WindowControlAssetSet;
}

export interface WindowControlsTheme {
  style: "default" | "dots" | "assets";
  side: "right" | "left";
  buttons: WindowControlKind[];
  themeName: string | null;
  dots: WindowControlsDotColors | null;
  assets: WindowControlsAssets | null;
  assetsForDark?: boolean | null;
}

export interface SystemPreferences {
  colorScheme: "dark" | "light" | "unknown";
  locale: string | null;
  isFlatpak: boolean;
  appVersion: string;
  desktop: "gnome" | "kde" | "cosmic" | "xfce" | "cinnamon" | "mate" | "lxqt" | "other";
  accentColor: string | null;
  uiFont: string | null;
  iconTheme: string | null;
  /** The user's own theme colors, light and dark (either may be missing). */
  paletteLight: ThemePalette | null;
  paletteDark: ThemePalette | null;
  /** COSMIC only: which windows its compositor is set to cut to its own corners. */
  windowClip: { floating: boolean; tiled: boolean } | null;
  /** A window manager on its own, which shapes every window by its own settings. */
  bareWm: boolean;
}

/** One set of the user's theme colors, each as CSS; null = the theme doesn't say. */
export interface ThemePalette {
  /** "kde", "cosmic" or "gtk:<theme name>". */
  source: string;
  windowBg: string | null;
  windowFg: string | null;
  viewBg: string | null;
  viewFg: string | null;
  viewAltBg: string | null;
  sidebarBg: string | null;
  headerBg: string | null;
  cardBg: string | null;
  buttonBg: string | null;
  border: string | null;
  dimFg: string | null;
  accent: string | null;
  accentFg: string | null;
  /** How solid a frosted window is, from 0 to 255; null = the desktop doesn't say. */
  glassAlpha: number | null;
  /** Corner radius of the desktop's own windows, in pixels; null = the desktop doesn't say. */
  windowRadius: number | null;
}

export interface GlassStatus {
  /** The compositor can blur behind the window (ext-background-effect-v1). */
  supported: boolean;
  active: boolean;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  releaseNotes: string | null;
  skippedFlatpak: boolean;
}

/** O que uma cópia pergunta no meio do caminho; ver src-tauri/src/transfer.rs. */
export interface TransferQuestion {
  id: string;
  number: number;
  kind: "copy" | "move";
  question:
    | { about: "failed"; error: string; canRetry: boolean; multiple: boolean }
    | { about: "noSpace"; needed: number; available: number }
    | {
        about: "conflict";
        name: string;
        source: TransferSide;
        existing: TransferSide;
        canReplace: boolean;
        canMerge: boolean;
        multiple: boolean;
      };
}

/** Um dos dois itens que disputam o mesmo nome. */
export interface TransferSide {
  isDir: boolean;
  size: number;
  modified: number | null;
}

export type TransferChoice =
  | "cancel"
  | "proceed"
  | "retry"
  | "skip"
  | "keepBoth"
  | "replace"
  | "merge";

export interface TransferAnswer {
  choice: TransferChoice;
  /** Vale também para as próximas perguntas iguais. */
  all: boolean;
}

export interface Transferred {
  entries: FileEntry[];
  /** Quantos itens a pessoa mandou deixar de fora. */
  skipped: number;
}

export interface TransferProgress {
  id: string;
  kind: "copy" | "move";
  currentFile: string;
  bytesDone: number;
  bytesTotal: number;
  filesDone: number;
  filesTotal: number;
  bytesPerSec: number;
  /** Tudo foi copiado, e falta o disco gravar: não há mais o que cancelar. */
  flushing: boolean;
  done: boolean;
  cancelled: boolean;
}
