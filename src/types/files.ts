export interface FileEntry {
  name: string;
  path: string;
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
export type StylePreference = "system" | "cascade" | "adwaita" | "breeze";
export type ResolvedStyle = Exclude<StylePreference, "system">;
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
  | { type: "rename"; entry: FileEntry }
  | { type: "openWith"; entry: FileEntry }
  | { type: "confirmEmptyTrash" }
  | { type: "confirmPermanentDelete"; entries: FileEntry[] }
  | { type: "fileeConvert"; entries: FileEntry[] }
  | { type: "newTag" }
  | null;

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

export interface CleanerCategory {
  id: string;
  name: string;
  description: string;
  bytes: number;
  itemCount: number;
  requiresRoot: boolean;
  defaultSelected: boolean;
}

export interface CleanerResult {
  freedBytes: number;
  cleanedIds: string[];
  errors: string[];
}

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
  desktop: "gnome" | "kde" | "cosmic" | "xfce" | "cinnamon" | "mate" | "other";
  accentColor: string | null;
  uiFont: string | null;
  iconTheme: string | null;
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

export interface TransferProgress {
  id: string;
  kind: "copy" | "move";
  currentFile: string;
  bytesDone: number;
  bytesTotal: number;
  filesDone: number;
  filesTotal: number;
  bytesPerSec: number;
  done: boolean;
  cancelled: boolean;
}
