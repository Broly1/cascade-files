import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  AppCandidate,
  CleanerCategory,
  CleanerCategoryId,
  FsIssue,
  CleanerResult,
  DriveInfo,
  DriveStorageReport,
  FileEntry,
  FilePreview,
  GlassStatus,
  FolderIcon,
  InitialTarget,
  NetworkMount,
  SidebarPlace,
  SpaceInfo,
  SystemClipboardData,
  SystemPreferences,
  TagsStore,
  TransferAnswer,
  Transferred,
  UpdateInfo,
  WindowControlsTheme,
} from "../types/files";
import type { Rgba } from "../utils/cssColor";

export const api = {
  showMainWindow: () => invoke<void>("show_main_window"),
  resetWindowSize: () => invoke<void>("reset_window_size"),
  windowTiled: () => invoke<boolean>("window_tiled"),
  setWindowGlass: (enabled: boolean, radius: number, glass: Rgba, solid: Rgba) =>
    invoke<GlassStatus>("set_window_glass", { enabled, radius, glass, solid }),
  renderPdfPage: (path: string, page: number, maxDim: number) =>
    invoke<string>("render_pdf_page", { path, page, maxDim }),
  listDirectory: (path: string, showHidden: boolean) =>
    invoke<FileEntry[]>("list_directory", { path, showHidden }),
  getFilePreview: (path: string) => invoke<FilePreview>("get_file_preview", { path }),
  createDirectory: (parentPath: string, name: string) =>
    invoke<FileEntry>("create_directory", { parentPath, name }),
  createFile: (parentPath: string, name: string) =>
    invoke<FileEntry>("create_file", { parentPath, name }),
  renameEntry: (oldPath: string, newName: string) =>
    invoke<FileEntry>("rename_entry", { oldPath, newName }),
  copyEntries: (sources: string[], destDir: string, copyLabel: string) =>
    invoke<Transferred>("copy_entries", { sources, destDir, copyLabel }),
  cancelConversion: () => invoke<void>("cancel_conversion"),
  cancelTransfer: (id: string) => invoke<void>("cancel_transfer", { id }),
  answerTransfer: (id: string, number: number, answer: TransferAnswer) =>
    invoke<void>("answer_transfer", { id, number, answer }),
  sameFilesystem: (source: string, dest: string) =>
    invoke<boolean>("same_filesystem", { source, dest }),
  moveEntries: (sources: string[], destDir: string, copyLabel: string) =>
    invoke<Transferred>("move_entries", { sources, destDir, copyLabel }),
  moveToTrash: (paths: string[]) => invoke<string[]>("move_to_trash", { paths }),
  restoreFromTrash: (paths: string[], copyLabel: string) =>
    invoke<string[]>("restore_from_trash", { paths, copyLabel }),
  deleteWithoutTrash: (paths: string[]) => invoke<FsIssue[]>("delete_without_trash", { paths }),
  deletePermanently: (paths: string[]) => invoke<FsIssue[]>("delete_permanently", { paths }),
  waitTrashDisks: () => invoke<{ arrived: boolean; silent: string[] }>("wait_trash_disks"),
  emptyTrash: () => invoke<FsIssue[]>("empty_trash"),
  getDiskSpace: (path: string) => invoke<SpaceInfo>("get_disk_space", { path }),
  getSidebarPlaces: () => invoke<SidebarPlace[]>("get_sidebar_places"),
  getSpecialFolders: () => invoke<Record<string, string>>("get_special_folders"),
  listDrives: () => invoke<DriveInfo[]>("list_drives"),
  ejectDrive: (mountPoint: string) => invoke<void>("eject_drive", { mountPoint }),
  listNetworkMounts: () => invoke<NetworkMount[]>("list_network_mounts"),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  openInTerminal: (path: string) => invoke<void>("open_in_terminal", { path }),
  listOpenWithApps: (path: string) => invoke<AppCandidate[]>("list_open_with_apps", { path }),
  openPathWith: (path: string, desktopId: string) =>
    invoke<void>("open_path_with", { path, desktopId }),
  getPinnedPaths: () => invoke<string[]>("get_pinned_paths"),
  savePinnedPaths: (paths: string[]) => invoke<void>("save_pinned_paths", { paths }),
  hasFilee: () => invoke<boolean>("has_filee"),
  convertWithFilee: (paths: string[], format: string) =>
    invoke<string>("convert_with_filee", { paths, format }),
  getInitialTarget: () => invoke<InitialTarget | null>("get_initial_target"),
  setSystemClipboard: (paths: string[], cut: boolean) =>
    invoke<void>("set_system_clipboard", { paths, cut }),
  getSystemClipboard: () => invoke<SystemClipboardData>("get_system_clipboard"),
  resolveNamedIcons: (names: readonly string[]) =>
    invoke<Record<string, string>>("resolve_named_icons", { names }),
  resolveMimeIcons: (keys: string[]) =>
    invoke<Record<string, string>>("resolve_mime_icons", { keys }),
  getWindowControlsTheme: () => invoke<WindowControlsTheme>("get_window_controls_theme"),
  getSystemPreferences: () => invoke<SystemPreferences>("get_system_preferences"),
  checkForUpdates: (force = false) => invoke<UpdateInfo>("check_for_updates", { force }),
  searchFilesystem: (root: string, query: string, showHidden: boolean, maxResults?: number) =>
    invoke<FileEntry[]>("search_filesystem", { root, query, showHidden, maxResults }),
  rotateImageLeft: (path: string) => invoke<FileEntry>("rotate_image_left", { path }),
  getImageThumbnail: (path: string, maxDim: number) =>
    invoke<string>("get_image_thumbnail", { path, maxDim }),
  getTagsStore: () => invoke<TagsStore>("get_tags_store"),
  saveTagsStore: (store: TagsStore) => invoke<void>("save_tags_store", { store }),
  listTaggedEntries: (tagId: string) => invoke<FileEntry[]>("list_tagged_entries", { tagId }),
  getFolderColors: () => invoke<Record<string, string>>("get_folder_colors"),
  saveFolderColors: (colors: Record<string, string>) =>
    invoke<void>("save_folder_colors", { colors }),
  getFolderIcons: () => invoke<Record<string, FolderIcon>>("get_folder_icons"),
  saveFolderIcons: (icons: Record<string, FolderIcon>) =>
    invoke<void>("save_folder_icons", { icons }),
  chooseFolderIcon: (title: string, filterName: string) =>
    invoke<string | null>("choose_folder_icon", { title, filterName }),
  copyTextToClipboard: (text: string) => invoke<void>("copy_text_to_clipboard", { text }),
  analyzeDriveStorage: (mountPoint: string) =>
    invoke<DriveStorageReport>("analyze_drive_storage", { mountPoint }),
  scanCleaner: () => invoke<CleanerCategory[]>("scan_cleaner"),
  runCleaner: (categoryIds: CleanerCategoryId[], selectedParts: Record<string, string[]>) =>
    invoke<CleanerResult>("run_cleaner", { categoryIds, selectedParts }),
};

export const getAssetUrl = (path: string, version?: string | number | null) => {
  const base = convertFileSrc(path);
  if (version === undefined || version === null || version === "") return base;
  const sep = base.includes("?") ? "&" : "?";
  return `${base}${sep}v=${encodeURIComponent(String(version))}`;
};

export const getEntryUrl = (entry: FileEntry, version?: string | number | null) =>
  getAssetUrl(entry.localPath ?? entry.path, version);
