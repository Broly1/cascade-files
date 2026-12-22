import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { RotateCcw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api/tauri";
import { I18nProvider, createI18n, resolveLanguage } from "./i18n";
import { formatBytes } from "./utils/format";
import { CleanerView } from "./components/CleanerView";
import { GalleryView } from "./components/GalleryView";
import { MillerColumns } from "./components/MillerColumns";
import { ContextMenu, Dialogs, type ContextMenuItem } from "./components/Overlays";
import { FolderIconsContext } from "./components/FolderGlyph";
import { FolderIconDialog } from "./components/FolderIconDialog";
import { PreviewPanel } from "./components/PreviewPanel";
import { QuickLookModal } from "./components/QuickLookModal";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { StorageView } from "./components/StorageView";
import { TabBar } from "./components/TabBar";
import { TopBar } from "./components/TopBar";
import { TraditionalView } from "./components/TraditionalView";
import type {
  CleanerCategory,
  CleanerResult,
  ClipboardState,
  ColumnData,
  ContextMenuState,
  FolderIcon,
  DialogState,
  DriveInfo,
  DriveStorageReport,
  FileEntry,
  FilePreview,
  LanguagePreference,
  NetworkMount,
  ResolvedTheme,
  SearchScope,
  SelectModifiers,
  SidebarPlace,
  SortKey,
  SortState,
  SpaceInfo,
  SystemPreferences,
  TabState,
  TagDef,
  TransferProgress,
  TagsStore,
  ThemePreference,
  ResolvedStyle,
  StylePreference,
  UpdateInfo,
  ViewMode,
} from "./types/files";
import { parentOf, sortEntries } from "./utils/format";
import { ZOOM_DEFAULT, clampZoom, readStoredZoom } from "./utils/zoom";
import { SYSTEM_ICON_NAMES, SystemIconsProvider, specialFoldersFromPlaces, type SystemIcons } from "./utils/systemIcons";
import { resetThemeFileIcons } from "./utils/iconCache";
import { applyPaletteVars, paletteCssVars } from "./utils/themePalette";
import "./App.css";

const isVirtual = (p: string) => p.startsWith("cascade://");

const FOLDER_PALETTE: { id: string; key: "colorDefault" | "colorBlue" | "colorGreen" | "colorOrange" | "colorRed" | "colorPurple" | "colorYellow" | "colorTeal" | "colorWhite"; color: string | null }[] = [
  { id: "default", key: "colorDefault", color: null },
  { id: "blue", key: "colorBlue", color: "#007aff" },
  { id: "green", key: "colorGreen", color: "#34c759" },
  { id: "orange", key: "colorOrange", color: "#ff9500" },
  { id: "red", key: "colorRed", color: "#ff3b30" },
  { id: "purple", key: "colorPurple", color: "#af52de" },
  { id: "yellow", key: "colorYellow", color: "#eab308" },
  { id: "teal", key: "colorTeal", color: "#14b8a6" },
  { id: "white", key: "colorWhite", color: "#ffffff" },
];

const UPDATE_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

function readStoredThemePref(): ThemePreference {
  const v = localStorage.getItem("cascade-theme-pref");
  return v === "system" || v === "light" || v === "dark" ? v : "system";
}

function readStoredStylePref(): StylePreference {
  const v = localStorage.getItem("cascade-style-pref");
  // The former GNOME and Plasma choices are now part of Match desktop.
  return v === "cascade" ? "cascade" : "system";
}

/** null = automatic (on for COSMIC, whose desktop style is frosted glass). */
function readStoredGlassPref(): boolean | null {
  const v = localStorage.getItem("cascade-glass");
  return v === "on" ? true : v === "off" ? false : null;
}

function readStoredSystemIconsPref(): boolean {
  return localStorage.getItem("cascade-system-icons") !== "off";
}

function readStoredLangPref(): LanguagePreference {
  const v = localStorage.getItem("cascade-lang-pref");
  return v === "system" || v === "en" || v === "pt-BR" || v === "es" || v === "zh-CN" || v === "ru"
    ? v
    : "system";
}

const ROTATABLE_EXTS = new Set(["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico"]);

let tabSeq = 1;
const makeTab = (): TabState => ({
  id: `tab-${tabSeq++}`,
  columns: [],
  activeIndex: 0,
  history: { stack: [], index: -1 },
  search: "",
});

export default function App() {
  const [places, setPlaces] = useState<SidebarPlace[]>([]);
  const [pinned, setPinned] = useState<string[]>([]);
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [network, setNetwork] = useState<NetworkMount[]>([]);
  const [tabs, setTabs] = useState<TabState[]>(() => [makeTab()]);
  const [activeTabId, setActiveTabId] = useState<string>(() => tabs[0].id);
  const [showHidden, setShowHidden] = useState(false);
  const [showPreview, setShowPreview] = useState(true);
  const [themePref, setThemePref] = useState<ThemePreference>(readStoredThemePref);
  const [stylePref, setStylePref] = useState<StylePreference>(readStoredStylePref);
  const [glassPref, setGlassPref] = useState<boolean | null>(readStoredGlassPref);
  const [glassSupported, setGlassSupported] = useState(false);
  const [systemIconsPref, setSystemIconsPref] = useState<boolean>(readStoredSystemIconsPref);
  const [systemIconUrls, setSystemIconUrls] = useState<Record<string, string>>({});
  const [specialFolders, setSpecialFolders] = useState<Record<string, string>>({});
  const [langPref, setLangPref] = useState<LanguagePreference>(readStoredLangPref);
  const [systemPrefs, setSystemPrefs] = useState<SystemPreferences>({
    colorScheme: "unknown",
    locale: null,
    isFlatpak: false,
    appVersion: "0.2.0",
    desktop: "other",
    accentColor: null,
    uiFont: null,
    iconTheme: null,
    paletteLight: null,
    paletteDark: null,
  });
  const [systemPrefsLoaded, setSystemPrefsLoaded] = useState(false);
  const [mediaDark, setMediaDark] = useState<boolean>(() =>
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
      : false,
  );
  const [availableUpdate, setAvailableUpdate] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [viewMode, setViewMode] = useState<ViewMode>(() => {
    const v = localStorage.getItem("cascade-view-mode");
    return v === "list" || v === "grid" || v === "columns" || v === "gallery" ? v : "columns";
  });
  const [searchScope, setSearchScope] = useState<SearchScope>("folder");
  const [globalResults, setGlobalResults] = useState<FileEntry[] | null>(null);
  const [globalSearching, setGlobalSearching] = useState(false);
  const [cacheBust, setCacheBust] = useState(0);
  const [rotating, setRotating] = useState(false);
  const [tagsStore, setTagsStore] = useState<TagsStore>({ tags: [], assignments: {} });
  const [folderColors, setFolderColors] = useState<Record<string, string>>({});
  const [folderIcons, setFolderIcons] = useState<Record<string, FolderIcon>>({});
  const [storageReports, setStorageReports] = useState<Record<string, DriveStorageReport>>({});
  const [storageLoading, setStorageLoading] = useState<Record<string, boolean>>({});
  const [cleanerItems, setCleanerItems] = useState<CleanerCategory[] | null>(null);
  const [cleanerScanning, setCleanerScanning] = useState(false);
  const [cleanerCleaning, setCleanerCleaning] = useState(false);
  const [cleanerResult, setCleanerResult] = useState<CleanerResult | null>(null);
  const [pathEditTrigger, setPathEditTrigger] = useState(0);
  const [sort, setSort] = useState<SortState>({ key: "name", asc: true });
  const [iconScale, setIconScale] = useState<number>(readStoredZoom);
  const [fontSize, setFontSize] = useState<number>(() => {
    const n = Number(localStorage.getItem("cascade-font-size"));
    return Number.isFinite(n) && n >= 11 && n <= 18 ? n : 13;
  });
  const [fileeAvailable, setFileeAvailable] = useState(false);
  const [preview, setPreview] = useState<FilePreview | null>(null);
  const [quickLook, setQuickLook] = useState(false);
  const [clipboard, setClipboard] = useState<ClipboardState>({ mode: "copy", paths: [] });
  const [osHasFiles, setOsHasFiles] = useState(false);
  const [menu, setMenu] = useState<ContextMenuState | null>(null);
  const [dialog, setDialog] = useState<DialogState>(null);
  const [space, setSpace] = useState<SpaceInfo | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [transfers, setTransfers] = useState<
    Record<string, TransferProgress & { startedAt: number }>
  >({});

  const colReq = useRef(0);
  const prevReq = useRef(0);
  const searchRef = useRef<HTMLInputElement>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<{ paths: string[]; entries: FileEntry[] }>({ paths: [], entries: [] });

  const activeTab = useMemo(
    () => tabs.find((t) => t.id === activeTabId) ?? tabs[0],
    [tabs, activeTabId],
  );
  const columns = activeTab.columns;
  const activeIndex = activeTab.activeIndex;
  const history = activeTab.history;
  const search = activeTab.search;

  const activeTabRef = useRef(activeTab);
  const tabsRef = useRef(tabs);
  const showHiddenRef = useRef(showHidden);
  const dialogRef = useRef(dialog);
  const quickLookRef = useRef(quickLook);
  activeTabRef.current = activeTab;
  tabsRef.current = tabs;
  showHiddenRef.current = showHidden;
  dialogRef.current = dialog;
  quickLookRef.current = quickLook;

  const home = places.find((p) => p.id === "home")?.path ?? "/";

  const systemTheme: ResolvedTheme =
    systemPrefs.colorScheme !== "unknown"
      ? systemPrefs.colorScheme
      : mediaDark
        ? "dark"
        : "light";
  const resolvedTheme: ResolvedTheme = themePref === "system" ? systemTheme : themePref;

  // The desktop switched between light and dark: follow it again, even after
  // a manual pick with the top bar's light/dark button.
  const lastSystemTheme = useRef<ResolvedTheme | null>(null);
  useEffect(() => {
    if (!systemPrefsLoaded) return;
    if (lastSystemTheme.current !== null && lastSystemTheme.current !== systemTheme) {
      setThemePref("system");
    }
    lastSystemTheme.current = systemTheme;
  }, [systemTheme, systemPrefsLoaded]);

  // Match desktop: the user's own colors (below) on Plasma's shapes under KDE
  // and on GNOME's everywhere else; the built-in colors fill what a theme lacks.
  const resolvedStyle: ResolvedStyle =
    stylePref === "cascade" ? "cascade" : systemPrefs.desktop === "kde" ? "breeze" : "adwaita";

  const resolvedLang = useMemo(
    () => resolveLanguage(langPref, systemPrefs.locale),
    [langPref, systemPrefs.locale],
  );
  const i18n = useMemo(() => createI18n(resolvedLang), [resolvedLang]);
  const { t, tagLabel } = i18n;

  const updateTab = useCallback((id: string, fn: (t: TabState) => TabState) => {
    setTabs((prev) => prev.map((t) => (t.id === id ? fn(t) : t)));
  }, []);

  const updateActiveTab = useCallback(
    (fn: (t: TabState) => TabState) => {
      const id = activeTabRef.current.id;
      setTabs((prev) => prev.map((t) => (t.id === id ? fn(t) : t)));
    },
    [],
  );

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((t) => (t === msg ? null : t)), 3500);
  }, []);

  // ---------- derived ----------
  const activeCol = columns[activeIndex];
  const inTrash = activeCol?.path === "cascade://trash";
  const selectedEntries = useMemo(() => {
    if (!activeCol) return [];
    const set = new Set(activeCol.selectedPaths);
    if (activeCol.selected) set.add(activeCol.selected);
    return activeCol.entries.filter((e) => set.has(e.path));
  }, [activeCol]);
  const selectedEntry = useMemo(
    () => activeCol?.entries.find((e) => e.path === activeCol.selected) ?? selectedEntries[0] ?? null,
    [activeCol, selectedEntries],
  );
  const selectedTotalBytes = useMemo(
    () => selectedEntries.reduce((acc, e) => acc + (e.isDir ? 0 : e.size), 0),
    [selectedEntries],
  );
  const cutPaths = useMemo(
    () => new Set(clipboard.mode === "cut" ? clipboard.paths : []),
    [clipboard],
  );
  const activePath =
    viewMode === "columns" && selectedEntry?.isDir ? selectedEntry.path : (activeCol?.path ?? home);

  const visibleOf = useCallback(
    (col: ColumnData, idx: number) => {
      const q = search.trim().toLowerCase();
      const filtered =
        idx === activeIndex && q
          ? col.entries.filter((e) => e.name.toLowerCase().includes(q))
          : col.entries;
      return sortEntries(filtered, sort);
    },
    [search, activeIndex, sort],
  );

  const flatEntries = useMemo(() => {
    if (searchScope === "computer" && search.trim().length >= 2 && globalResults !== null) {
      return sortEntries(globalResults, sort);
    }
    const q = search.trim().toLowerCase();
    const list = activeCol
      ? q
        ? activeCol.entries.filter((e) => e.name.toLowerCase().includes(q))
        : activeCol.entries
      : [];
    return sortEntries(list, sort);
  }, [activeCol, search, searchScope, globalResults, sort]);

  const tagsById = useMemo(() => {
    const map: Record<string, TagDef> = {};
    for (const t of tagsStore.tags) map[t.id] = t;
    return map;
  }, [tagsStore.tags]);

  const tagCounts = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const ids of Object.values(tagsStore.assignments)) {
      for (const id of ids) {
        counts[id] = (counts[id] ?? 0) + 1;
      }
    }
    return counts;
  }, [tagsStore.assignments]);

  const loadDirectoryOrVirtual = useCallback(async (path: string, hidden: boolean) => {
    if (path === "cascade://storage" || path === "cascade://cleaner") {
      return [];
    }
    if (path.startsWith("cascade://tag/")) {
      return api.listTaggedEntries(path.slice("cascade://tag/".length));
    }
    return api.listDirectory(path, hidden);
  }, []);

  const activeVisibleList = useMemo(() => {
    if (!activeCol) return [];
    return viewMode === "columns" ? visibleOf(activeCol, activeIndex) : flatEntries;
  }, [activeCol, activeIndex, viewMode, visibleOf, flatEntries]);

  // ---------- navigation ----------
  const navigateTo = useCallback(
    async (path: string, push = true, targetTabId?: string) => {
      const tid = targetTabId ?? activeTabRef.current.id;
      const id = ++colReq.current;
      try {
        const entries = await loadDirectoryOrVirtual(path, showHiddenRef.current);
        if (id !== colReq.current && tid === activeTabRef.current.id) return;
        updateTab(tid, (t) => {
          const stack = push ? [...t.history.stack.slice(0, t.history.index + 1), path] : t.history.stack;
          const index = push ? stack.length - 1 : t.history.index;
          return {
            ...t,
            columns: [{ path, entries, selected: null, selectedPaths: [] }],
            activeIndex: 0,
            search: "",
            history: { stack, index },
          };
        });
        setQuickLook(false);
      } catch (e) {
        notify(String(e));
      }
    },
    [notify, updateTab],
  );

  const computeSelection = (
    col: ColumnData,
    visible: FileEntry[],
    entry: FileEntry,
    mods?: SelectModifiers,
  ): { selected: string | null; selectedPaths: string[]; isSingle: boolean } => {
    if (mods?.ctrl) {
      const exists = col.selectedPaths.includes(entry.path);
      const next = exists
        ? col.selectedPaths.filter((p) => p !== entry.path)
        : [...col.selectedPaths, entry.path];
      const primary = exists ? (next[next.length - 1] ?? null) : entry.path;
      return { selected: primary, selectedPaths: next, isSingle: false };
    }
    if (mods?.shift && col.selected) {
      const a = visible.findIndex((e) => e.path === col.selected);
      const b = visible.findIndex((e) => e.path === entry.path);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a <= b ? [a, b] : [b, a];
        const range = visible.slice(lo, hi + 1).map((e) => e.path);
        return { selected: entry.path, selectedPaths: range, isSingle: false };
      }
    }
    return { selected: entry.path, selectedPaths: [entry.path], isSingle: true };
  };

  const selectEntry = useCallback(
    async (ci: number, entry: FileEntry, mods?: SelectModifiers) => {
      const tid = activeTabRef.current.id;
      const curCol = activeTabRef.current.columns[ci];
      if (!curCol) return;
      const vis = visibleOf(curCol, ci);
      const sel = computeSelection(curCol, vis, entry, mods);
      const id = ++colReq.current;

      updateTab(tid, (t) => {
        const next = sel.isSingle ? t.columns.slice(0, ci + 1) : [...t.columns];
        if (next[ci]) {
          next[ci] = { ...next[ci], selected: sel.selected, selectedPaths: sel.selectedPaths };
        }
        return { ...t, columns: next, activeIndex: ci };
      });

      if (sel.isSingle && entry.isDir) {
        try {
          const entries = await api.listDirectory(entry.path, showHiddenRef.current);
          if (id !== colReq.current) return;
          updateTab(tid, (t) => ({
            ...t,
            columns: t.columns
              .slice(0, ci + 1)
              .concat({ path: entry.path, entries, selected: null, selectedPaths: [] }),
          }));
        } catch (e) {
          notify(String(e));
        }
      }
    },
    [notify, updateTab, visibleOf],
  );

  const selectFlatEntry = useCallback(
    (entry: FileEntry, mods?: SelectModifiers) => {
      const curCol = activeTabRef.current.columns[0];
      if (!curCol) return;
      const sel = computeSelection(curCol, flatEntries, entry, mods);
      updateActiveTab((t) => ({
        ...t,
        activeIndex: 0,
        columns: t.columns.length
          ? [{ ...t.columns[0], selected: sel.selected, selectedPaths: sel.selectedPaths }]
          : t.columns,
      }));
    },
    [flatEntries, updateActiveTab],
  );

  const selectFlatPaths = useCallback(
    (paths: string[]) => {
      updateActiveTab((t) => ({
        ...t,
        activeIndex: 0,
        columns: t.columns.length
          ? [
              {
                ...t.columns[0],
                selected: paths[0] ?? null,
                selectedPaths: paths,
              },
            ]
          : t.columns,
      }));
    },
    [updateActiveTab],
  );

  const selectColumnPaths = useCallback(
    (ci: number, paths: string[]) => {
      updateActiveTab((t) => {
        const base = paths.length !== 1 ? t.columns.slice(0, ci + 1) : [...t.columns];
        if (base[ci]) {
          base[ci] = {
            ...base[ci],
            selected: paths[0] ?? null,
            selectedPaths: paths,
          };
        }
        return { ...t, columns: base, activeIndex: ci };
      });
    },
    [updateActiveTab],
  );

  const onBreadcrumbNavigate = useCallback(
    async (targetPath: string) => {
      if (viewMode !== "columns") {
        void navigateTo(targetPath);
        return;
      }
      const cols = activeTabRef.current.columns;
      const existingIdx = cols.findIndex((c) => c.path === targetPath);
      if (existingIdx >= 0) {
        updateActiveTab((t) => {
          const sliced = t.columns.slice(0, existingIdx + 1);
          sliced[existingIdx] = { ...sliced[existingIdx], selected: null, selectedPaths: [] };
          return { ...t, columns: sliced, activeIndex: existingIdx };
        });
        return;
      }
      const root = cols[0]?.path;
      if (root && !isVirtual(root) && (root === "/" || targetPath.startsWith(root + "/"))) {
        const rel = root === "/" ? targetPath.slice(1) : targetPath.slice(root.length + 1);
        const parts = rel.split("/").filter(Boolean);
        const chainPaths: string[] = [root];
        let acc = root === "/" ? "" : root;
        for (const part of parts) {
          acc += "/" + part;
          chainPaths.push(acc);
        }
        try {
          const loaded = await Promise.all(
            chainPaths.map((p) => api.listDirectory(p, showHiddenRef.current)),
          );
          const rebuilt: ColumnData[] = chainPaths.map((p, i) => ({
            path: p,
            entries: loaded[i],
            selected: i < chainPaths.length - 1 ? chainPaths[i + 1] : null,
            selectedPaths: i < chainPaths.length - 1 ? [chainPaths[i + 1]] : [],
          }));
          updateActiveTab((t) => ({
            ...t,
            columns: rebuilt,
            activeIndex: rebuilt.length - 1,
          }));
          return;
        } catch (e) {
          notify(String(e));
        }
      }
      void navigateTo(targetPath);
    },
    [viewMode, navigateTo, updateActiveTab, notify],
  );

  const toggleSort = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, asc: !s.asc } : { key, asc: true }));

  const changeViewMode = (next: ViewMode) => {
    if (next === viewMode) return;
    if (viewMode === "columns") {
      const child = columns[activeIndex + 1];
      updateActiveTab((t) => {
        if (selectedEntry?.isDir && child && child.path === selectedEntry.path) {
          return { ...t, columns: [child], activeIndex: 0 };
        }
        return activeCol ? { ...t, columns: [activeCol], activeIndex: 0 } : t;
      });
    } else if (next === "columns" && selectedEntry?.isDir) {
      void selectEntry(0, selectedEntry);
    }
    if (next === "gallery") {
      setShowPreview(true);
      if (!selectedEntry && activeCol?.entries.length) {
        const first = sortEntries(activeCol.entries, sort)[0];
        if (first) {
          updateActiveTab((t) => ({
            ...t,
            columns: t.columns.length
              ? [{ ...t.columns[0], selected: first.path, selectedPaths: [first.path] }]
              : t.columns,
          }));
        }
      }
    }
    setViewMode(next);
  };

  const reorderTabs = useCallback((fromId: string, toId: string, pos: "before" | "after") => {
    setTabs((prev) => {
      const fromIdx = prev.findIndex((t) => t.id === fromId);
      const toIdx = prev.findIndex((t) => t.id === toId);
      if (fromIdx < 0 || toIdx < 0 || fromIdx === toIdx) return prev;
      const next = [...prev];
      const [moved] = next.splice(fromIdx, 1);
      const targetIdx = next.findIndex((t) => t.id === toId);
      const insertAt = pos === "before" ? targetIdx : targetIdx + 1;
      next.splice(insertAt, 0, moved);
      return next;
    });
  }, []);

  const persistTags = useCallback((updater: (prev: TagsStore) => TagsStore) => {
    setTagsStore((prev) => {
      const next = updater(prev);
      api.saveTagsStore(next).catch((e) => notify(String(e)));
      return next;
    });
  }, [notify]);

  const toggleEntryTag = useCallback(
    (paths: string[], tagId: string) => {
      if (!paths.length) return;
      persistTags((prev) => {
        const nextAssign = { ...prev.assignments };
        const allHave = paths.every((p) => (nextAssign[p] ?? []).includes(tagId));
        for (const p of paths) {
          const cur = nextAssign[p] ?? [];
          if (allHave) {
            const filtered = cur.filter((id) => id !== tagId);
            if (filtered.length) nextAssign[p] = filtered;
            else delete nextAssign[p];
          } else if (!cur.includes(tagId)) {
            nextAssign[p] = [...cur, tagId];
          }
        }
        return { ...prev, assignments: nextAssign };
      });
    },
    [persistTags],
  );

  const createCustomTag = useCallback(
    (name: string, color: string) => {
      const id = `tag-${Date.now().toString(36)}`;
      persistTags((prev) => ({
        ...prev,
        tags: [...prev.tags, { id, name, color }],
      }));
      setDialog(null);
      notify(t("tagCreated", { name }));
    },
    [persistTags, notify, t],
  );

  const deleteCustomTag = useCallback(
    (tagId: string) => {
      persistTags((prev) => {
        const nextAssign: Record<string, string[]> = {};
        for (const [p, ids] of Object.entries(prev.assignments)) {
          const rest = ids.filter((id) => id !== tagId);
          if (rest.length) nextAssign[p] = rest;
        }
        return {
          tags: prev.tags.filter((t) => t.id !== tagId),
          assignments: nextAssign,
        };
      });
      if (activePath === `cascade://tag/${tagId}`) {
        void navigateTo(home);
      }
    },
    [persistTags, activePath, home, navigateTo],
  );

  const setFolderColor = useCallback(
    (paths: string[], color: string | null) => {
      setFolderColors((prev) => {
        const next = { ...prev };
        for (const p of paths) {
          if (color) next[p] = color;
          else delete next[p];
        }
        api.saveFolderColors(next).catch((e) => notify(String(e)));
        return next;
      });
    },
    [notify],
  );

  const updateFolderIcons = useCallback(
    (paths: string[], update: (current?: FolderIcon) => FolderIcon | undefined) => {
      setFolderIcons((prev) => {
        const next = { ...prev };
        for (const p of paths) {
          const icon = update(next[p]);
          if (icon) next[p] = icon;
          else delete next[p];
        }
        api.saveFolderIcons(next).catch((e) => notify(String(e)));
        return next;
      });
    },
    [notify],
  );

  const chooseFolderIcon = useCallback(
    async (paths: string[]) => {
      try {
        const image = await api.chooseFolderIcon(t("chooseFolderIconTitle"), t("imageFilesFilter"));
        if (image) {
          const icon: FolderIcon = { image, style: "shape", aspect: 1, x: 0.5, y: 0.5, zoom: 1 };
          setDialog({ type: "folderIcon", paths, icon });
        }
      } catch (e) {
        notify(String(e));
      }
    },
    [notify, t],
  );

  const syncMetadataOnMove = useCallback(
    (oldPath: string, newPath: string) => {
      const prefix = oldPath.endsWith("/") ? oldPath : oldPath + "/";
      persistTags((prev) => {
        let changed = false;
        const nextAssign: Record<string, string[]> = {};
        for (const [p, ids] of Object.entries(prev.assignments)) {
          if (p === oldPath) {
            nextAssign[newPath] = ids;
            changed = true;
          } else if (p.startsWith(prefix)) {
            nextAssign[newPath + p.slice(oldPath.length)] = ids;
            changed = true;
          } else {
            nextAssign[p] = ids;
          }
        }
        return changed ? { ...prev, assignments: nextAssign } : prev;
      });
      setFolderColors((prev) => {
        let changed = false;
        const next: Record<string, string> = {};
        for (const [p, col] of Object.entries(prev)) {
          if (p === oldPath) {
            next[newPath] = col;
            changed = true;
          } else if (p.startsWith(prefix)) {
            next[newPath + p.slice(oldPath.length)] = col;
            changed = true;
          } else {
            next[p] = col;
          }
        }
        if (changed) api.saveFolderColors(next).catch(() => {});
        return changed ? next : prev;
      });
      setFolderIcons((prev) => {
        let changed = false;
        const next: Record<string, FolderIcon> = {};
        for (const [p, image] of Object.entries(prev)) {
          if (p === oldPath) {
            next[newPath] = image;
            changed = true;
          } else if (p.startsWith(prefix)) {
            next[newPath + p.slice(oldPath.length)] = image;
            changed = true;
          } else {
            next[p] = image;
          }
        }
        if (changed) api.saveFolderIcons(next).catch(() => {});
        return changed ? next : prev;
      });
    },
    [persistTags],
  );

  const reloadTabColumns = useCallback(
    async (tab: TabState) => {
      const cols = tab.columns;
      if (!cols.length) return;
      const results = await Promise.all(
        cols.map(async (c) => {
          try {
            const entries = await loadDirectoryOrVirtual(c.path, showHiddenRef.current);
            return { ok: true as const, path: c.path, entries };
          } catch {
            return { ok: false as const, path: c.path };
          }
        }),
      );
      const firstFailedIdx = results.findIndex((r) => !r.ok);
      const validResults = firstFailedIdx >= 0 ? results.slice(0, firstFailedIdx) : results;
      if (!validResults.length) return;
      const valid = new Map<string, FileEntry[]>();
      for (const r of validResults) {
        if (r.ok) valid.set(r.path, r.entries);
      }
      updateTab(tab.id, (t) => {
        if (!t.columns.length || t.columns[0]?.path !== validResults[0]?.path) return t;
        const limit = firstFailedIdx >= 0 ? Math.min(t.columns.length, firstFailedIdx) : t.columns.length;
        const nextCols = t.columns.slice(0, limit).map((cur) => {
          const entries = valid.get(cur.path);
          if (!entries) return cur;
          const existing = new Set(entries.map((e) => e.path));
          const selectedPaths = cur.selectedPaths.filter((p) => existing.has(p));
          const selected =
            cur.selected && existing.has(cur.selected) ? cur.selected : (selectedPaths[0] ?? null);
          return { ...cur, entries, selected, selectedPaths };
        });
        return {
          ...t,
          columns: nextCols,
          activeIndex: Math.min(t.activeIndex, nextCols.length - 1),
        };
      });
    },
    [updateTab],
  );

  const reloadColumns = useCallback(async () => {
    await Promise.all(tabsRef.current.map((t) => reloadTabColumns(t)));
  }, [reloadTabColumns]);

  const refreshAll = useCallback(() => {
    setCacheBust((n) => n + 1);
    void reloadColumns();
    if (activePath) {
      api.getDiskSpace(activePath).then(setSpace).catch(() => {});
    }
    api.listDrives().then(setDrives).catch(() => {});
    api.listNetworkMounts().then(setNetwork).catch(() => {});
  }, [reloadColumns, activePath]);

  const goBack = () => {
    if (history.index > 0) {
      const target = history.stack[history.index - 1];
      updateActiveTab((t) => ({
        ...t,
        history: { ...t.history, index: t.history.index - 1 },
      }));
      void navigateTo(target, false);
    }
  };
  const goForward = () => {
    if (history.index < history.stack.length - 1) {
      const target = history.stack[history.index + 1];
      updateActiveTab((t) => ({
        ...t,
        history: { ...t.history, index: t.history.index + 1 },
      }));
      void navigateTo(target, false);
    }
  };
  const goUp = () => {
    const root = columns[0]?.path ?? home;
    if (!isVirtual(root) && root !== "/") void navigateTo(parentOf(root));
  };

  // ---------- tabs ----------
  const newTab = () => {
    const t = makeTab();
    const startPath = activeCol?.path ?? home;
    setTabs((prev) => [...prev, t]);
    setActiveTabId(t.id);
    void navigateTo(startPath, true, t.id);
  };

  const closeTab = (id: string) => {
    setTabs((prev) => {
      if (prev.length <= 1) return prev;
      const idx = prev.findIndex((t) => t.id === id);
      const next = prev.filter((t) => t.id !== id);
      if (id === activeTabId) {
        const fallback = next[Math.min(idx, next.length - 1)];
        setActiveTabId(fallback.id);
      }
      return next;
    });
  };

  const cycleTab = (delta: number) => {
    if (tabs.length <= 1) return;
    const idx = tabs.findIndex((t) => t.id === activeTabId);
    const next = tabs[(idx + delta + tabs.length) % tabs.length];
    setActiveTabId(next.id);
  };

  // ---------- actions ----------
  const openEntry = (e: FileEntry) => {
    if (e.isDir) void navigateTo(e.path);
    else api.openPath(e.path).catch((err) => notify(String(err)));
  };

  const togglePin = async (path: string) => {
    const next = pinned.includes(path) ? pinned.filter((p) => p !== path) : [...pinned, path];
    setPinned(next);
    await api.savePinnedPaths(next).catch((e) => notify(String(e)));
  };

  const copyEntriesToClipboard = (mode: "copy" | "cut", entries: FileEntry[] = selectedEntries) => {
    if (!entries.length) return;
    if (mode === "cut" && inTrash) return;
    const paths = entries.map((e) => e.path);
    setClipboard({ mode, paths });
    api.setSystemClipboard(paths, mode === "cut").catch((e) => notify(String(e)));
    notify(t(mode === "cut" ? "cutCount" : "copiedCount", { count: entries.length }));
  };

  const canWrite = !!activeCol && !isVirtual(activeCol.path);

  const paste = async (destDir?: string) => {
    const targetDir = destDir ?? activeCol?.path;
    if (!targetDir || isVirtual(targetDir)) return;
    let sourceMode = clipboard.mode;
    let sourcePaths = clipboard.paths;
    try {
      const sys = await api.getSystemClipboard();
      if (sys.paths.length > 0) {
        sourceMode = sys.mode;
        sourcePaths = sys.paths;
      }
    } catch {
      // Fallback para área de transferência interna se a leitura do SO falhar
    }
    if (!sourcePaths.length) return;
    try {
      if (sourceMode === "cut") {
        await api.moveEntries(sourcePaths, targetDir);
        setClipboard({ mode: "copy", paths: [] });
        setOsHasFiles(false);
        api.setSystemClipboard([], false).catch(() => {});
        notify(t("itemsMoved"));
      } else {
        await api.copyEntries(sourcePaths, targetDir);
        notify(t("itemsPasted"));
      }
      await reloadColumns();
      api.getDiskSpace(targetDir).then(setSpace).catch(() => {});
    } catch (e) {
      notify(String(e));
    }
  };

  const trashEntries = async (entries: FileEntry[] = selectedEntries) => {
    if (!entries.length || inTrash) return;
    try {
      await api.moveToTrash(entries.map((e) => e.path));
      notify(
        entries.length === 1
          ? t("movedOneToTrash", { name: entries[0].name })
          : t("movedManyToTrash", { count: entries.length }),
      );
      await reloadColumns();
    } catch (err) {
      notify(String(err));
    }
  };

  const restoreEntries = async (entries: FileEntry[] = selectedEntries) => {
    if (!entries.length || !inTrash) return;
    try {
      await api.restoreFromTrash(entries.map((e) => e.path));
      notify(
        entries.length === 1
          ? t("restoredOne", { name: entries[0].name })
          : t("restoredMany", { count: entries.length }),
      );
      await reloadColumns();
    } catch (err) {
      notify(String(err));
    }
  };

  const deletePermanently = async (entries: FileEntry[]) => {
    if (!entries.length) return;
    try {
      await api.deletePermanently(entries.map((e) => e.path));
      notify(t("deletedPermanentlyToast"));
      await reloadColumns();
    } catch (err) {
      notify(String(err));
    }
  };

  const emptyTrashNow = async () => {
    try {
      await api.emptyTrash();
      notify(t("trashEmptiedToast"));
      await reloadColumns();
    } catch (err) {
      notify(String(err));
    }
  };

  const createItem = async (kind: "folder" | "file", parent: string, name: string) => {
    const preCol = activeTabRef.current.columns.find((c) => c.path === parent);
    const preSel = preCol?.selected ?? null;
    const preSelKey = (preCol?.selectedPaths ?? []).join("\0");
    try {
      const created =
        kind === "folder"
          ? await api.createDirectory(parent, name)
          : await api.createFile(parent, name);
      setDialog(null);
      await reloadColumns();
      const ci = activeTabRef.current.columns.findIndex((c) => c.path === parent);
      if (ci >= 0) {
        const curCol = activeTabRef.current.columns[ci];
        if (curCol && curCol.selected === preSel && curCol.selectedPaths.join("\0") === preSelKey) {
          if (viewMode === "columns") void selectEntry(ci, created);
          else selectFlatEntry(created);
        }
      }
    } catch (e) {
      notify(String(e));
    }
  };
  const createFolder = (parent: string, name: string) => void createItem("folder", parent, name);
  const createFile = (parent: string, name: string) => void createItem("file", parent, name);

  const renameEntry = async (entry: FileEntry, name: string) => {
    try {
      const renamed = await api.renameEntry(entry.path, name);
      syncMetadataOnMove(entry.path, renamed.path);
      setDialog(null);
      await reloadColumns();
    } catch (e) {
      notify(String(e));
    }
  };

  const ejectDrive = async (mp: string) => {
    try {
      await api.ejectDrive(mp);
      setDrives(await api.listDrives());
    } catch (e) {
      notify(String(e));
    }
  };

  const openTerminal = (path: string) => {
    api.openInTerminal(path).catch((e) => notify(String(e)));
  };

  // ---------- drag & drop ----------
  const handleDragStart = (ev: React.DragEvent, entry: FileEntry, col: ColumnData) => {
    const inSel = col.selectedPaths.includes(entry.path);
    const entries = inSel
      ? col.entries.filter((e) => col.selectedPaths.includes(e.path))
      : [entry];
    const paths = entries.map((e) => e.path);
    dragRef.current = { paths, entries };
    const uriList =
      paths.map((p) => "file://" + p.split("/").map(encodeURIComponent).join("/")).join("\r\n") +
      "\r\n";
    ev.dataTransfer.setData("text/uri-list", uriList);
    ev.dataTransfer.setData("text/plain", paths.join("\n"));
    ev.dataTransfer.setData("application/x-cascade-paths", JSON.stringify(paths));
    ev.dataTransfer.effectAllowed = "copyMove";
  };

  const handleDropOnPath = async (
    destPath: string,
    copy: boolean,
    dt?: DataTransfer,
    forceMove = false,
  ) => {
    let { paths } = dragRef.current;
    dragRef.current = { paths: [], entries: [] };
    if (!paths.length && dt) {
      const rawJson = dt.getData("application/x-cascade-paths");
      if (rawJson) {
        try {
          const parsed = JSON.parse(rawJson);
          if (Array.isArray(parsed)) paths = parsed.filter((x): x is string => typeof x === "string");
        } catch {
          // ignore malformed payload
        }
      }
      if (!paths.length) {
        const uriList = dt.getData("text/uri-list");
        if (uriList) {
          paths = uriList
            .split(/\r?\n/)
            .map((line) => line.trim())
            .filter((line) => line.startsWith("file://"))
            .map((line) => decodeURIComponent(line.slice(7)));
        }
      }
    }
    if (!paths.length || isVirtual(destPath)) return;
    if (paths.includes(destPath)) return;
    let shouldCopy = copy;
    if (!copy && !forceMove) {
      const sameFs = await api.sameFilesystem(paths[0], destPath).catch(() => true);
      if (!sameFs) shouldCopy = true;
    }
    if (!shouldCopy && paths.every((p) => parentOf(p) === destPath)) return;
    try {
      if (shouldCopy) {
        await api.copyEntries(paths, destPath);
        notify(t("itemsCopiedToast", { count: paths.length }));
      } else {
        await api.moveEntries(paths, destPath);
        notify(t("itemsMovedToast", { count: paths.length }));
      }
      await reloadColumns();
      api.getDiskSpace(destPath).then(setSpace).catch(() => {});
    } catch (e) {
      notify(String(e));
    }
  };

  const handleDropToTrash = async () => {
    const { entries } = dragRef.current;
    dragRef.current = { paths: [], entries: [] };
    if (entries.length) await trashEntries(entries);
  };

  const handleDropToPin = async () => {
    const { entries } = dragRef.current;
    dragRef.current = { paths: [], entries: [] };
    const folders = entries.filter((e) => e.isDir && !pinned.includes(e.path)).map((e) => e.path);
    if (!folders.length) return;
    const next = [...pinned, ...folders];
    setPinned(next);
    await api.savePinnedPaths(next).catch((e) => notify(String(e)));
    notify(t("pinnedToSidebarToast"));
  };

  const copyPathToClipboard = useCallback(
    async (targetPath: string) => {
      if (!targetPath || isVirtual(targetPath)) return;
      try {
        await api.copyTextToClipboard(targetPath);
        notify(t("pathCopiedToast"));
      } catch {
        try {
          await navigator.clipboard.writeText(targetPath);
          notify(t("pathCopiedToast"));
        } catch (e) {
          notify(String(e));
        }
      }
    },
    [notify, t],
  );

  const analyzeDrive = useCallback((mountPoint: string) => {
    setStorageLoading((prev) => ({ ...prev, [mountPoint]: true }));
    api
      .analyzeDriveStorage(mountPoint)
      .then((rep) => setStorageReports((prev) => ({ ...prev, [mountPoint]: rep })))
      .catch((e) => notify(String(e)))
      .finally(() => setStorageLoading((prev) => ({ ...prev, [mountPoint]: false })));
  }, [notify]);

  const refreshStorageAll = useCallback(() => {
    api
      .listDrives()
      .then((list) => {
        setDrives(list);
        for (const d of list) analyzeDrive(d.mountPoint);
      })
      .catch(() => {});
  }, [analyzeDrive]);

  const scanSystemCleaner = useCallback(async () => {
    setCleanerScanning(true);
    try {
      const res = await api.scanCleaner();
      setCleanerItems(res);
    } catch (e) {
      notify(String(e));
    } finally {
      setCleanerScanning(false);
    }
  }, [notify]);

  const runSystemCleaner = useCallback(
    async (ids: string[]) => {
      if (!ids.length) return;
      setCleanerCleaning(true);
      try {
        const res = await api.runCleaner(ids);
        setCleanerResult(res);
        if (res.cleanedIds.includes("folder_icons")) setFolderIcons({});
        if (res.errors.length) notify(res.errors[0]);
        else notify(t("cleanerDone"));
        setStorageReports({});
        await scanSystemCleaner();
        api.listDrives().then(setDrives).catch(() => {});
        void reloadColumns();
      } catch (e) {
        notify(String(e));
      } finally {
        setCleanerCleaning(false);
      }
    },
    [notify, scanSystemCleaner, reloadColumns, t],
  );
  const handleDropToTag = (tagId: string) => {
    const { paths } = dragRef.current;
    dragRef.current = { paths: [], entries: [] };
    if (!paths.length) return;
    persistTags((prev) => {
      const nextAssign = { ...prev.assignments };
      for (const p of paths) {
        const cur = nextAssign[p] ?? [];
        if (!cur.includes(tagId)) nextAssign[p] = [...cur, tagId];
      }
      return { ...prev, assignments: nextAssign };
    });
    const found = tagsById[tagId];
    const tagName = found ? tagLabel(found) : t("tagFallback");
    notify(t("itemsTagged", { count: paths.length, tag: tagName }));
  };

  const handleRotateLeft = async () => {
    if (!preview || rotating) return;
    setRotating(true);
    try {
      await api.rotateImageLeft(preview.entry.path);
      setCacheBust((n) => n + 1);
      await reloadColumns();
      const updated = await api.getFilePreview(preview.entry.path);
      setPreview(updated);
    } catch (e) {
      notify(String(e));
    } finally {
      setRotating(false);
    }
  };

  // ---------- quick look nav ----------
  const qlIndex = useMemo(
    () => (selectedEntry ? activeVisibleList.findIndex((e) => e.path === selectedEntry.path) : -1),
    [selectedEntry, activeVisibleList],
  );

  const stepSelection = useCallback(
    (delta: number) => {
      if (!activeVisibleList.length) return;
      const cur = qlIndex;
      const nextIdx =
        cur === -1
          ? delta > 0
            ? 0
            : activeVisibleList.length - 1
          : Math.max(0, Math.min(activeVisibleList.length - 1, cur + delta));
      const item = activeVisibleList[nextIdx];
      if (!item) return;
      if (viewMode === "columns") void selectEntry(activeIndex, item);
      else selectFlatEntry(item);
    },
    [activeVisibleList, qlIndex, viewMode, selectEntry, activeIndex, selectFlatEntry],
  );

  // ---------- context menu ----------
  const openContext = (ev: React.MouseEvent, entry: FileEntry | null, columnPath: string) => {
    ev.preventDefault();
    const ci = activeTabRef.current.columns.findIndex((c) => c.path === columnPath);
    if (entry && ci >= 0) {
      const alreadySel = activeTabRef.current.columns[ci]?.selectedPaths.includes(entry.path);
      if (!alreadySel) {
        if (viewMode === "columns") void selectEntry(ci, entry);
        else selectFlatEntry(entry);
      }
    }
    api
      .getSystemClipboard()
      .then((c) => setOsHasFiles(c.paths.length > 0))
      .catch(() => setOsHasFiles(false));
    setMenu({ x: ev.clientX, y: ev.clientY, entry, columnPath });
  };

  const convertWithFilee = async (entries: FileEntry[], format: string) => {
    try {
      const msg = await api.convertWithFilee(
        entries.map((e) => e.path),
        format,
      );
      setDialog(null);
      notify(msg);
      await reloadColumns();
    } catch (e) {
      notify(String(e));
    }
  };

  const menuActions = (): ContextMenuItem[] => {
    if (!menu) return [];
    const e = menu.entry;
    const writable = !isVirtual(menu.columnPath);
    const trashCol = menu.columnPath === "cascade://trash";
    const batch = e && selectedEntries.some((s) => s.path === e.path) ? selectedEntries : e ? [e] : [];
    const paste_: ContextMenuItem = {
      label: t("paste"),
      hint: "Ctrl+V",
      disabled: (!clipboard.paths.length && !osHasFiles) || !writable,
      run: () => void paste(menu.columnPath),
    };
    if (!e) {
      const list: ContextMenuItem[] = [
        {
          label: t("newFolder"),
          hint: "Ctrl+Shift+N",
          disabled: !writable,
          run: () => setDialog({ type: "newFolder", parent: menu.columnPath }),
        },
        {
          label: t("newFile"),
          disabled: !writable,
          run: () => setDialog({ type: "newFile", parent: menu.columnPath }),
        },
        paste_,
      ];
      if (writable) {
        list.push("sep", {
          label: t("openInTerminal"),
          run: () => openTerminal(menu.columnPath),
        });
      }
      if (trashCol) {
        list.push("sep", {
          label: t("emptyTrashAction"),
          danger: true,
          run: () => setDialog({ type: "confirmEmptyTrash" }),
        });
      }
      return list;
    }

    if (trashCol) {
      return [
        {
          label:
            batch.length > 1
              ? t("restoreCount", { count: batch.length })
              : t("restoreAction"),
          run: () => void restoreEntries(batch),
        },
        { label: "Quick Look", hint: "Space", run: () => setQuickLook(true) },
        "sep",
        {
          label:
            batch.length > 1
              ? t("deletePermanentlyCount", { count: batch.length })
              : t("deletePermanently"),
          danger: true,
          run: () => setDialog({ type: "confirmPermanentDelete", entries: batch }),
        },
      ];
    }

    const list: ContextMenuItem[] = [
      { label: t("open"), hint: "Enter", run: () => openEntry(e) },
      { label: t("openWith"), run: () => setDialog({ type: "openWith", entry: e }) },
      ...(isVirtual(menu.columnPath) || (searchScope === "computer" && search.trim().length >= 2)
        ? [
            {
              label: t("showInFolder"),
              run: () => void navigateTo(parentOf(e.path)),
            },
          ]
        : []),
      ...(fileeAvailable && batch.some((x) => !x.isDir)
        ? [
            {
              label: t("convertWithFileeMenu"),
              run: () =>
                setDialog({ type: "fileeConvert", entries: batch.filter((x) => !x.isDir) }),
            },
          ]
        : []),
      { label: "Quick Look", hint: "Space", run: () => setQuickLook(true) },
    ];
    if (e.isDir) {
      list.push(
        {
          label: pinned.includes(e.path) ? t("unpin") : t("pinToSidebar"),
          run: () => void togglePin(e.path),
        },
        { label: t("openInTerminal"), run: () => openTerminal(e.path) },
      );
    } else if (writable) {
      list.push({ label: t("openFolderInTerminal"), run: () => openTerminal(menu.columnPath) });
    }
    const batchPaths = batch.map((x) => x.path);
    const dirPaths = batch.filter((x) => x.isDir).map((x) => x.path);
    if (tagsStore.tags.length) {
      list.push("sep", {
        type: "swatches",
        title: t("sideTags"),
        items: tagsStore.tags.map((tag) => ({
          id: tag.id,
          label: tagLabel(tag),
          color: tag.color,
          active: batchPaths.every((p) => (tagsStore.assignments[p] ?? []).includes(tag.id)),
          onClick: () => toggleEntryTag(batchPaths, tag.id),
        })),
      });
    }
    if (dirPaths.length) {
      const currentColor = dirPaths.length === 1 ? (folderColors[dirPaths[0]] ?? null) : null;
      list.push("sep", {
        type: "swatches",
        title: t("folderColorTitle"),
        items: FOLDER_PALETTE.map((sw) => ({
          id: sw.id,
          label: t(sw.key),
          color: sw.color,
          active: currentColor === sw.color,
          onClick: () => setFolderColor(dirPaths, sw.color),
        })),
      });
      list.push({
        label: t("changeFolderIcon"),
        run: () => void chooseFolderIcon(dirPaths),
      });
      const withIcon = dirPaths.filter((p) => folderIcons[p]);
      if (withIcon.length) {
        const icon = folderIcons[withIcon[0]];
        // Ajustar em lote só faz sentido quando todas usam a mesma imagem.
        if (withIcon.every((p) => folderIcons[p].image === icon.image)) {
          list.push({
            label: t("adjustFolderIcon"),
            run: () => setDialog({ type: "folderIcon", paths: withIcon, icon }),
          });
        }
        list.push({
          label: t("removeFolderIcon"),
          run: () => updateFolderIcons(withIcon, () => undefined),
        });
      }
    }
    list.push(
      "sep",
      {
        label: t("renameTitleDlg"),
        hint: "F2",
        disabled: batch.length !== 1,
        run: () => setDialog({ type: "rename", entry: e }),
      },
      { label: t("copy"), hint: "Ctrl+C", run: () => copyEntriesToClipboard("copy", batch) },
      { label: t("cut"), hint: "Ctrl+X", run: () => copyEntriesToClipboard("cut", batch) },
      {
        label: t("copyPath"),
        hint: "Ctrl+Shift+C",
        run: () => void copyPathToClipboard(e.path),
      },
      paste_,
      "sep",
      {
        label:
          batch.length > 1
            ? t("moveManyToTrash", { count: batch.length })
            : t("moveToTrash"),
        hint: "Del",
        danger: true,
        run: () => void trashEntries(batch),
      },
    );
    return list;
  };

  // ---------- effects ----------
  useEffect(() => {
    localStorage.setItem("cascade-view-mode", viewMode);
  }, [viewMode]);

  useEffect(() => {
    localStorage.setItem("cascade-zoom", String(iconScale));
  }, [iconScale]);

  // Ctrl+wheel zooms icons (touchpad pinch arrives the same way). Small
  // deltas are accumulated so a touchpad does not jump several levels.
  useEffect(() => {
    let acc = 0;
    const onWheel = (ev: WheelEvent) => {
      if (!ev.ctrlKey) return;
      ev.preventDefault();
      acc += ev.deltaMode === 1 ? ev.deltaY * 33 : ev.deltaY;
      if (Math.abs(acc) < 50) return;
      const step = acc < 0 ? 1 : -1;
      acc = 0;
      setIconScale((z) => clampZoom(z + step));
    };
    window.addEventListener("wheel", onWheel, { passive: false });
    return () => window.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => {
    document.documentElement.style.setProperty("--ui-font-size", `${fontSize}px`);
    localStorage.setItem("cascade-font-size", String(fontSize));
  }, [fontSize]);

  useEffect(() => {
    api.hasFilee().then(setFileeAvailable).catch(() => {});
  }, []);

  useEffect(() => {
    const t = window.setTimeout(() => {
      api.showMainWindow().catch(() => {});
    }, 16);
    return () => window.clearTimeout(t);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
    localStorage.setItem("cascade-theme-pref", themePref);
    // Resolved value, read by main.tsx before first paint to avoid a flash.
    localStorage.setItem("cascade-theme", resolvedTheme);
  }, [resolvedTheme, themePref]);

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.style = resolvedStyle;
    localStorage.setItem("cascade-style-pref", stylePref);
    localStorage.setItem("cascade-style", resolvedStyle);
    // Match desktop follows the user's theme colors and accent; Cascade keeps its own.
    const palette =
      resolvedStyle === "cascade"
        ? null
        : resolvedTheme === "dark"
          ? systemPrefs.paletteDark
          : systemPrefs.paletteLight;
    applyPaletteVars(root, paletteCssVars(palette));
    const accent = systemPrefs.accentColor ?? palette?.accent ?? null;
    if (resolvedStyle !== "cascade" && accent) {
      root.style.setProperty("--sys-accent", accent);
    } else {
      root.style.removeProperty("--sys-accent");
    }
    // Desktop styles use the desktop's own UI font through fontconfig, so text
    // is hinted like native apps (the bundled Inter web font renders softer).
    if (resolvedStyle !== "cascade" && systemPrefs.uiFont) {
      root.style.setProperty("--font", `"${systemPrefs.uiFont}", system-ui, sans-serif`);
    } else {
      root.style.removeProperty("--font");
    }
  }, [
    resolvedStyle,
    resolvedTheme,
    stylePref,
    systemPrefs.accentColor,
    systemPrefs.uiFont,
    systemPrefs.paletteLight,
    systemPrefs.paletteDark,
  ]);

  const glassEnabled = glassPref ?? systemPrefs.desktop === "cosmic";

  useEffect(() => {
    if (glassPref === null) localStorage.removeItem("cascade-glass");
    else localStorage.setItem("cascade-glass", glassPref ? "on" : "off");
  }, [glassPref]);

  // Compositor blur behind the window; the CSS turns translucent only when the
  // compositor actually blurs, so unsupported desktops keep a solid window.
  useEffect(() => {
    if (!systemPrefsLoaded) return;
    const root = document.documentElement;
    const radius =
      parseFloat(getComputedStyle(root).getPropertyValue("--window-radius")) || 12;
    let cancelled = false;
    api
      .setWindowGlass(glassEnabled, Math.round(radius))
      .then((status) => {
        if (cancelled) return;
        setGlassSupported(status.supported);
        if (status.active) root.dataset.glass = "true";
        else delete root.dataset.glass;
      })
      .catch(() => {
        if (!cancelled) delete root.dataset.glass;
      });
    return () => {
      cancelled = true;
    };
  }, [glassEnabled, resolvedStyle, systemPrefsLoaded]);

  useEffect(() => {
    localStorage.setItem("cascade-system-icons", systemIconsPref ? "on" : "off");
  }, [systemIconsPref]);

  // The Cascade style means Cascade's own icons; Match desktop uses the theme's.
  const systemIconsActive = systemIconsPref && stylePref !== "cascade";
  // Icons from the user's icon theme. The backend points GTK at the desktop's
  // theme before answering, so file-type icons follow it too.
  const prevIconTheme = useRef<string | null | undefined>(undefined);
  useEffect(() => {
    if (!systemPrefsLoaded) return;
    if (prevIconTheme.current !== undefined && prevIconTheme.current !== systemPrefs.iconTheme) {
      resetThemeFileIcons();
    }
    prevIconTheme.current = systemPrefs.iconTheme;
    if (!systemIconsActive) return;
    let cancelled = false;
    api
      .resolveNamedIcons(SYSTEM_ICON_NAMES)
      .then((urls) => {
        if (!cancelled) setSystemIconUrls(urls);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [systemPrefsLoaded, systemIconsActive, systemPrefs.iconTheme]);

  const systemIcons: SystemIcons = useMemo(
    () => ({
      enabled: systemIconsActive,
      cascadeIcons: stylePref === "cascade",
      urls: systemIconUrls,
      specialFolders: { ...specialFoldersFromPlaces(places), ...specialFolders },
    }),
    [systemIconsActive, stylePref, systemIconUrls, places, specialFolders],
  );

  useEffect(() => {
    api.getSpecialFolders().then(setSpecialFolders).catch(() => {});
  }, []);

  // Desktops that do not announce changes (COSMIC, XFCE): re-read the
  // appearance when the window regains focus.
  useEffect(() => {
    const onFocus = () => {
      api
        .getSystemPreferences()
        .then((prefs) => setSystemPrefs(prefs))
        .catch(() => {});
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  useEffect(() => {
    const unlisten = listen<SystemPreferences>("system-appearance-changed", (ev) => {
      setSystemPrefs(ev.payload);
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    localStorage.setItem("cascade-lang-pref", langPref);
    document.documentElement.lang = resolvedLang;
  }, [langPref, resolvedLang]);

  useEffect(() => {
    api
      .getSystemPreferences()
      .then((prefs) => {
        setSystemPrefs(prefs);
        setSystemPrefsLoaded(true);
      })
      .catch(() => setSystemPrefsLoaded(true));
  }, []);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (ev: MediaQueryListEvent) => setMediaDark(ev.matches);
    setMediaDark(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    if (!systemPrefsLoaded || systemPrefs.isFlatpak) return;
    const lastCheck = Number(localStorage.getItem("cascade-update-last-check") || "0");
    if (Date.now() - lastCheck < UPDATE_CHECK_INTERVAL_MS) return;
    const timer = window.setTimeout(() => {
      api
        .checkForUpdates(false)
        .then((info) => {
          localStorage.setItem("cascade-update-last-check", String(Date.now()));
          const dismissed = localStorage.getItem("cascade-update-dismissed");
          if (info.hasUpdate && dismissed !== info.latestVersion) {
            setAvailableUpdate(info);
          }
        })
        .catch(() => {});
    }, 2500);
    return () => window.clearTimeout(timer);
  }, [systemPrefsLoaded, systemPrefs.isFlatpak]);

  const openUpdateUrl = useCallback((url: string) => {
    openUrl(url).catch(() => api.openPath(url).catch(() => {}));
  }, []);

  const handleManualUpdateCheck = useCallback(async () => {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    try {
      const info = await api.checkForUpdates(true);
      localStorage.setItem("cascade-update-last-check", String(Date.now()));
      if (info.hasUpdate) {
        localStorage.removeItem("cascade-update-dismissed");
        setAvailableUpdate(info);
        notify(t("updateAvailableToast", { version: info.latestVersion }));
      } else {
        setAvailableUpdate(null);
        notify(t("upToDate", { version: info.currentVersion }));
      }
    } catch {
      notify(t("updateCheckError"));
    } finally {
      setCheckingUpdate(false);
    }
  }, [checkingUpdate, notify, t]);

  useEffect(() => {
    (async () => {
      try {
        const [pl, pins, target] = await Promise.all([
          api.getSidebarPlaces(),
          api.getPinnedPaths(),
          api.getInitialTarget(),
        ]);
        setPlaces(pl);
        setPinned(pins);
        api.getTagsStore().then(setTagsStore).catch(() => {});
        api.getFolderColors().then(setFolderColors).catch(() => {});
        api.getFolderIcons().then(setFolderIcons).catch(() => {});
        const startDir = target?.dir ?? pl[0].path;
        await navigateTo(startDir);
        if (target?.select) {
          const selPath = target.select;
          updateActiveTab((t) => ({
            ...t,
            columns: t.columns.map((c, idx) =>
              idx === 0 && c.entries.some((e) => e.path === selPath)
                ? { ...c, selected: selPath, selectedPaths: [selPath] }
                : c,
            ),
          }));
        }
      } catch (e) {
        notify(String(e));
      }
    })();
  }, [navigateTo, notify, updateActiveTab]);

  useEffect(() => {
    const load = () => {
      api.listDrives().then(setDrives).catch(() => {});
      api.listNetworkMounts().then(setNetwork).catch(() => {});
    };
    const initTimer = window.setTimeout(load, 150);
    const t = window.setInterval(load, 15000);
    return () => {
      window.clearTimeout(initTimer);
      window.clearInterval(t);
    };
  }, []);

  useEffect(() => {
    const q = search.trim();
    if (searchScope !== "computer" || q.length < 2) {
      setGlobalResults(null);
      setGlobalSearching(false);
      return;
    }
    let cancelled = false;
    setGlobalSearching(true);
    const timer = window.setTimeout(() => {
      api
        .searchFilesystem("/", q, showHidden, 200)
        .then((res) => {
          if (!cancelled) {
            setGlobalResults(res);
            setGlobalSearching(false);
          }
        })
        .catch(() => {
          if (!cancelled) {
            setGlobalResults([]);
            setGlobalSearching(false);
          }
        });
    }, 180);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [searchScope, search, showHidden]);

  useEffect(() => {
    const onFocus = () => {
      if (!dialogRef.current && !quickLookRef.current) {
        setCacheBust((n) => n + 1);
        void reloadColumns();
      }
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [reloadColumns]);

  useEffect(() => {
    void reloadColumns();
  }, [showHidden, reloadColumns]);

  useEffect(() => {
    if (!activePath) return;
    if (activePath === "cascade://storage") {
      api
        .listDrives()
        .then((list) => {
          setDrives(list);
          for (const d of list) {
            if (!storageReports[d.mountPoint] && !storageLoading[d.mountPoint]) {
              analyzeDrive(d.mountPoint);
            }
          }
        })
        .catch(() => {});
      return;
    }
    if (activePath === "cascade://cleaner") {
      if (cleanerItems === null && !cleanerScanning) {
        void scanSystemCleaner();
      }
      return;
    }
    api.getDiskSpace(activePath).then(setSpace).catch(() => setSpace(null));
  }, [
    activePath,
    storageReports,
    storageLoading,
    analyzeDrive,
    cleanerItems,
    cleanerScanning,
    scanSystemCleaner,
  ]);

  useEffect(() => {
    const tauriInternals = (
      window as unknown as { __TAURI_INTERNALS__?: { transformCallback?: unknown } }
    ).__TAURI_INTERNALS__;
    if (typeof tauriInternals?.transformCallback !== "function") return;
    let unlisten: (() => void) | null = null;
    let cancelled = false;
    listen<TransferProgress>("transfer-progress", (ev) => {
      const p = ev.payload;
      setTransfers((prev) => {
        if (p.done) {
          if (!(p.id in prev)) return prev;
          const next = { ...prev };
          delete next[p.id];
          return next;
        }
        const startedAt = prev[p.id]?.startedAt ?? Date.now();
        return { ...prev, [p.id]: { ...p, startedAt } };
      });
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const selPath = selectedEntry?.path ?? null;
  const selMod = selectedEntry?.modified ?? null;
  const selSize = selectedEntry?.size ?? null;
  useEffect(() => {
    const id = ++prevReq.current;
    if (!selPath) {
      setPreview(null);
      setQuickLook(false);
      return;
    }
    api
      .getFilePreview(selPath)
      .then((p) => id === prevReq.current && setPreview(p))
      .catch(() => id === prevReq.current && setPreview(null));
  }, [selPath, selMod, selSize, cacheBust]);

  // ---------- keyboard ----------
  const onKey = useCallback(
    (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement;
      const typing =
        target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable;
      const ctrl = ev.ctrlKey || ev.metaKey;

      if (ev.key === "Escape") {
        if (quickLook) setQuickLook(false);
        else if (menu) setMenu(null);
        else if (dialog) setDialog(null);
        return;
      }
      if (ctrl && ev.key.toLowerCase() === "l") {
        ev.preventDefault();
        setPathEditTrigger((n) => n + 1);
        return;
      }
      if (ctrl && ev.shiftKey && ev.key.toLowerCase() === "c") {
        ev.preventDefault();
        void copyPathToClipboard(selectedEntry?.path ?? activePath);
        return;
      }
      if (ctrl && ev.key.toLowerCase() === "f") {
        ev.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (typing || dialog) return;

      if (ev.key === "F5" || (ctrl && ev.key.toLowerCase() === "r")) {
        ev.preventDefault();
        refreshAll();
        return;
      }
      if (ctrl && ev.key.toLowerCase() === "t") {
        ev.preventDefault();
        newTab();
        return;
      }
      if (ctrl && ev.key.toLowerCase() === "w") {
        ev.preventDefault();
        closeTab(activeTabId);
        return;
      }
      if (ctrl && ev.key === "Tab") {
        ev.preventDefault();
        cycleTab(ev.shiftKey ? -1 : 1);
        return;
      }
      if (ctrl && ev.key.toLowerCase() === "a") {
        ev.preventDefault();
        if (!activeCol || !activeVisibleList.length) return;
        const allPaths = activeVisibleList.map((e) => e.path);
        updateActiveTab((t) => {
          const nextCols = [...t.columns];
          const c = nextCols[t.activeIndex];
          if (c) {
            nextCols[t.activeIndex] = {
              ...c,
              selected: c.selected ?? allPaths[0],
              selectedPaths: allPaths,
            };
          }
          return { ...t, columns: nextCols };
        });
        return;
      }
      // Icon zoom, as in Dolphin: Ctrl + / Ctrl - with or without Shift
      // (Ctrl+Shift+= types "+"), by key or physical key for any layout.
      if (ctrl && !ev.altKey) {
        const zoomIn =
          ev.key === "+" || ev.key === "=" || ev.code === "Equal" || ev.code === "NumpadAdd";
        const zoomOut =
          ev.key === "-" || ev.key === "_" || ev.code === "Minus" || ev.code === "NumpadSubtract";
        const zoomReset = !ev.shiftKey && (ev.key === "0" || ev.code === "Numpad0");
        if (zoomIn || zoomOut || zoomReset) {
          ev.preventDefault();
          setIconScale((z) => (zoomReset ? ZOOM_DEFAULT : clampZoom(z + (zoomIn ? 1 : -1))));
          return;
        }
      }
      if (ctrl && (ev.key === "1" || ev.key === "2" || ev.key === "3" || ev.key === "4")) {
        ev.preventDefault();
        changeViewMode(
          ev.key === "1"
            ? "grid"
            : ev.key === "2"
              ? "list"
              : ev.key === "3"
                ? "columns"
                : "gallery",
        );
      } else if (ctrl && ev.key.toLowerCase() === "h") {
        ev.preventDefault();
        setShowHidden((v) => !v);
      } else if (ctrl && ev.shiftKey && ev.key.toLowerCase() === "n") {
        ev.preventDefault();
        if (canWrite) setDialog({ type: "newFolder", parent: activeCol.path });
      } else if (ctrl && !ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === "c") {
        if (window.getSelection()?.toString()) return;
        ev.preventDefault();
        copyEntriesToClipboard("copy");
      } else if (ctrl && !ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === "x") {
        if (window.getSelection()?.toString()) return;
        ev.preventDefault();
        copyEntriesToClipboard("cut");
      } else if (ctrl && !ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === "v") {
        ev.preventDefault();
        void paste();
      } else if (ev.altKey && ev.key === "ArrowLeft") {
        goBack();
      } else if (ev.altKey && ev.key === "ArrowRight") {
        goForward();
      } else if (ev.key === " ") {
        ev.preventDefault();
        if (selectedEntry) setQuickLook((v) => !v);
      } else if (quickLook && ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(ev.key)) {
        ev.preventDefault();
        stepSelection(ev.key === "ArrowDown" || ev.key === "ArrowRight" ? 1 : -1);
      } else if (viewMode !== "columns" && ["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].includes(ev.key)) {
        ev.preventDefault();
        if (!flatEntries.length) return;
        const horizontal = ev.key === "ArrowLeft" || ev.key === "ArrowRight";
        if (viewMode === "list" && horizontal) return;
        const cols =
          viewMode === "grid" && gridRef.current
            ? Math.max(1, getComputedStyle(gridRef.current).gridTemplateColumns.split(" ").length)
            : 1;
        const step = horizontal
          ? ev.key === "ArrowRight"
            ? 1
            : -1
          : (ev.key === "ArrowDown" ? 1 : -1) * (viewMode === "grid" ? cols : 1);
        const cur = flatEntries.findIndex((e) => e.path === activeCol?.selected);
        const next = cur === -1 ? 0 : Math.max(0, Math.min(flatEntries.length - 1, cur + step));
        selectFlatEntry(flatEntries[next]);
      } else if (ev.key === "Backspace" && viewMode !== "columns") {
        goUp();
      } else if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
        ev.preventDefault();
        if (!activeCol) return;
        const list = visibleOf(activeCol, activeIndex);
        if (!list.length) return;
        const cur = list.findIndex((e) => e.path === activeCol.selected);
        const next =
          ev.key === "ArrowDown"
            ? Math.min(list.length - 1, cur + 1)
            : Math.max(0, cur === -1 ? 0 : cur - 1);
        void selectEntry(activeIndex, list[next]);
      } else if (ev.key === "ArrowRight") {
        ev.preventDefault();
        const child = columns[activeIndex + 1];
        if (selectedEntry?.isDir && child) {
          updateActiveTab((t) => ({ ...t, activeIndex: activeIndex + 1 }));
          if (child.entries.length) void selectEntry(activeIndex + 1, child.entries[0]);
        }
      } else if (ev.key === "ArrowLeft") {
        ev.preventDefault();
        if (activeIndex > 0) updateActiveTab((t) => ({ ...t, activeIndex: activeIndex - 1 }));
      } else if (ev.key === "Enter") {
        if (selectedEntry) openEntry(selectedEntry);
      } else if (ev.key === "F2") {
        if (selectedEntry && !inTrash) setDialog({ type: "rename", entry: selectedEntry });
      } else if (ev.key === "Delete") {
        if (inTrash && selectedEntries.length) {
          setDialog({ type: "confirmPermanentDelete", entries: selectedEntries });
        } else {
          void trashEntries();
        }
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [
      quickLook,
      menu,
      dialog,
      tabs,
      activeTabId,
      columns,
      activeIndex,
      selectedEntry,
      selectedEntries,
      activeCol,
      activeVisibleList,
      search,
      clipboard,
      history,
      pinned,
      viewMode,
      flatEntries,
      inTrash,
    ],
  );

  useEffect(() => {
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onKey]);

  return (
    <I18nProvider lang={resolvedLang}>
      <SystemIconsProvider value={systemIcons}>
        <FolderIconsContext.Provider value={folderIcons}>
    <div className="app">
      <TabBar
        tabs={tabs}
        activeTabId={activeTabId}
        home={home}
        tags={tagsStore.tags}
        resolvedTheme={resolvedTheme}
        onSelect={setActiveTabId}
        onClose={closeTab}
        onNew={newTab}
        onReorder={reorderTabs}
        onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
      />
      <TopBar
        home={home}
        activePath={activePath}
        canBack={history.index > 0}
        canForward={history.index < history.stack.length - 1}
        canNewFolder={canWrite}
        showHidden={showHidden}
        showPreview={showPreview}
        theme={resolvedTheme}
        themePref={themePref}
        stylePref={stylePref}
        langPref={langPref}
        appVersion={systemPrefs.appVersion}
        isFlatpak={systemPrefs.isFlatpak}
        checkingUpdate={checkingUpdate}
        viewMode={viewMode}
        iconScale={iconScale}
        fontSize={fontSize}
        sort={sort}
        onViewMode={changeViewMode}
        onIconScale={setIconScale}
        onFontSize={setFontSize}
        onSetSort={setSort}
        search={search}
        searchScope={searchScope}
        searchRef={searchRef}
        tags={tagsStore.tags}
        copyTargetPath={selectedEntry?.path ?? activePath}
        pathEditTrigger={pathEditTrigger}
        onCopyPath={(p) => void copyPathToClipboard(p)}
        onBack={goBack}
        onForward={goForward}
        onUp={goUp}
        onRefresh={refreshAll}
        onNavigate={(p) => void onBreadcrumbNavigate(p)}
        onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
        onSearch={(v) => updateActiveTab((t) => ({ ...t, search: v }))}
        onSearchScope={setSearchScope}
        onNewFolder={() => canWrite && setDialog({ type: "newFolder", parent: activeCol.path })}
        onToggleHidden={() => setShowHidden((v) => !v)}
        onTogglePreview={() => setShowPreview((v) => !v)}
        onToggleTheme={() => {
          const next = resolvedTheme === "dark" ? "light" : "dark";
          // back to the desktop's own mode: follow the desktop again
          setThemePref(next === systemTheme ? "system" : next);
        }}
        onThemePref={setThemePref}
        onStylePref={setStylePref}
        glassSupported={glassSupported}
        glassEnabled={glassEnabled}
        onToggleGlass={() => setGlassPref(!glassEnabled)}
        systemIcons={systemIconsPref}
        onToggleSystemIcons={() => setSystemIconsPref((v) => !v)}
        onLangPref={setLangPref}
        onCheckUpdates={() => void handleManualUpdateCheck()}
      />
      <div className="body">
        <Sidebar
          places={places}
          pinned={pinned}
          drives={drives}
          network={network}
          tags={tagsStore.tags}
          tagCounts={tagCounts}
          folderColors={folderColors}
          activePath={columns[0]?.path ?? ""}
          onNavigate={(p) => void navigateTo(p)}
          onUnpin={(p) => void togglePin(p)}
          onEject={(mp) => void ejectDrive(mp)}
          onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
          onDropToTrash={() => void handleDropToTrash()}
          onDropToPin={() => void handleDropToPin()}
          onSelectTag={(tagId) => void navigateTo(`cascade://tag/${tagId}`)}
          onDropToTag={handleDropToTag}
          onNewTag={() => setDialog({ type: "newTag" })}
          onDeleteTag={deleteCustomTag}
        />
        <main className="main">
          {searchScope === "computer" && search.trim().length >= 2 && (
            <div className="search-banner">
              <span>
                {globalSearching
                  ? t("searchingComputer")
                  : t("computerSearchResults", {
                      count: flatEntries.length,
                      query: search.trim(),
                    })}
              </span>
              <button
                className="btn sm"
                onClick={() => {
                  setSearchScope("folder");
                  updateActiveTab((t) => ({ ...t, search: "" }));
                }}
              >
                {t("backToFolder")}
              </button>
            </div>
          )}
          {inTrash && (
            <div className="trash-banner">
              <span>{t("itemsInTrash")}</span>
              <div className="trash-actions">
                {selectedEntries.length > 0 && (
                  <button className="btn sm" onClick={() => void restoreEntries()}>
                    <RotateCcw size={13} /> {t("restoreAction")}
                  </button>
                )}
                <button
                  className="btn sm danger"
                  disabled={!activeCol?.entries.length}
                  onClick={() => setDialog({ type: "confirmEmptyTrash" })}
                >
                  <Trash2 size={13} /> {t("emptyTrashAction")}
                </button>
              </div>
            </div>
          )}
          <div className="main-content">
            {activePath === "cascade://storage" ? (
              <StorageView
                drives={drives}
                reports={storageReports}
                loading={storageLoading}
                onRefreshAll={refreshStorageAll}
                onOpenDrive={(mp) => void navigateTo(mp)}
                onEjectDrive={(mp) => void ejectDrive(mp)}
              />
            ) : activePath === "cascade://cleaner" ? (
              <CleanerView
                items={cleanerItems}
                scanning={cleanerScanning}
                cleaning={cleanerCleaning}
                lastResult={cleanerResult}
                onScan={() => void scanSystemCleaner()}
                onClean={(ids) => void runSystemCleaner(ids)}
              />
            ) : viewMode === "columns" &&
              !(searchScope === "computer" && search.trim().length >= 2) ? (
              <MillerColumns
                tabId={activeTabId}
                columns={columns}
                activeIndex={activeIndex}
                search={search}
                iconScale={iconScale}
                sort={sort}
                cutPaths={cutPaths}
                folderColors={folderColors}
                tagsById={tagsById}
                tagAssignments={tagsStore.assignments}
                cacheBust={cacheBust}
                onSelect={(ci, e, mods) => void selectEntry(ci, e, mods)}
                onSelectPaths={selectColumnPaths}
                onOpen={openEntry}
                onContext={openContext}
                onFocusColumn={(ci) => updateActiveTab((t) => ({ ...t, activeIndex: ci }))}
                onDragStart={handleDragStart}
                onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
              />
            ) : viewMode === "gallery" ? (
              activeCol && (
                <GalleryView
                  entries={flatEntries}
                  column={activeCol}
                  preview={preview}
                  searching={!!search.trim()}
                  cutPaths={cutPaths}
                  folderColors={folderColors}
                  tagsById={tagsById}
                  tagAssignments={tagsStore.assignments}
                  cacheBust={cacheBust}
                  onSelect={selectFlatEntry}
                  onOpen={openEntry}
                  onContext={openContext}
                  onQuickLook={() => setQuickLook(true)}
                  onDragStart={handleDragStart}
                  onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
                  onStep={(delta) => stepSelection(delta)}
                />
              )
            ) : (
              activeCol && (
                <TraditionalView
                  entries={flatEntries}
                  column={activeCol}
                  mode={viewMode === "list" ? "list" : "grid"}
                  searching={!!search.trim()}
                  iconScale={iconScale}
                  sort={sort}
                  cutPaths={cutPaths}
                  folderColors={folderColors}
                  tagsById={tagsById}
                  tagAssignments={tagsStore.assignments}
                  cacheBust={cacheBust}
                  gridRef={gridRef}
                  onSort={toggleSort}
                  onSelect={selectFlatEntry}
                  onSelectPaths={selectFlatPaths}
                  onOpen={openEntry}
                  onContext={openContext}
                  onDragStart={handleDragStart}
                  onDropOnPath={(dest, copy, dt, forceMove) => void handleDropOnPath(dest, copy, dt, forceMove)}
                />
              )
            )}
          </div>
        </main>
        {showPreview && activePath !== "cascade://storage" && activePath !== "cascade://cleaner" && (
          <PreviewPanel
            preview={preview}
            pinned={!!preview && pinned.includes(preview.entry.path)}
            selectedCount={selectedEntries.length}
            selectedTotalBytes={selectedTotalBytes}
            inTrash={inTrash}
            folderColor={preview?.entry.isDir ? folderColors[preview.entry.path] : undefined}
            allTags={tagsStore.tags}
            entryTagIds={preview ? (tagsStore.assignments[preview.entry.path] ?? []) : []}
            galleryMode={viewMode === "gallery"}
            canRotate={
              !!preview &&
              !preview.entry.isDir &&
              ROTATABLE_EXTS.has(preview.entry.extension?.toLowerCase() ?? "")
            }
            rotating={rotating}
            cacheBust={cacheBust}
            onToggleTag={(tagId) => preview && toggleEntryTag([preview.entry.path], tagId)}
            onRotateLeft={() => void handleRotateLeft()}
            onMoreActions={(ev) => {
              if (!preview || !activeCol) return;
              const r = ev.currentTarget.getBoundingClientRect();
              setMenu({
                x: r.left,
                y: r.top - 10,
                entry: preview.entry,
                columnPath: activeCol.path,
              });
            }}
            onClose={() => setShowPreview(false)}
            onQuickLook={() => setQuickLook(true)}
            onOpen={() => preview && openEntry(preview.entry)}
            onOpenWith={() => preview && setDialog({ type: "openWith", entry: preview.entry })}
            onTogglePin={() => preview && void togglePin(preview.entry.path)}
            onCopy={() => copyEntriesToClipboard("copy")}
            onCut={() => copyEntriesToClipboard("cut")}
            onTrash={() => void trashEntries()}
            onRestore={() => void restoreEntries()}
            onDeletePermanently={() =>
              selectedEntries.length &&
              setDialog({ type: "confirmPermanentDelete", entries: selectedEntries })
            }
          />
        )}
      </div>
      <StatusBar
        count={activeCol?.entries.length ?? 0}
        selectedEntries={selectedEntries}
        clipboard={clipboard}
        space={space}
        availableUpdate={availableUpdate}
        zoom={iconScale}
        onZoom={setIconScale}
        onOpenUpdate={() => availableUpdate && openUpdateUrl(availableUpdate.releaseUrl)}
        onDismissUpdate={() => {
          if (availableUpdate) {
            localStorage.setItem("cascade-update-dismissed", availableUpdate.latestVersion);
          }
          setAvailableUpdate(null);
        }}
      />
      {quickLook && preview && (
        <QuickLookModal
          preview={preview}
          cacheBust={cacheBust}
          canPrev={qlIndex > 0}
          canNext={qlIndex >= 0 && qlIndex < activeVisibleList.length - 1}
          onPrev={() => stepSelection(-1)}
          onNext={() => stepSelection(1)}
          onClose={() => setQuickLook(false)}
          onOpen={() => openEntry(preview.entry)}
          onOpenWith={() => setDialog({ type: "openWith", entry: preview.entry })}
        />
      )}
      {menu && <ContextMenu state={menu} actions={menuActions()} onClose={() => setMenu(null)} />}
      {dialog?.type === "folderIcon" && (
        <FolderIconDialog
          initial={dialog.icon}
          color={folderColors[dialog.paths[0]]}
          onCancel={() => setDialog(null)}
          onSave={(icon) => {
            updateFolderIcons(dialog.paths, () => icon);
            setDialog(null);
          }}
        />
      )}
      <Dialogs
        dialog={dialog}
        onClose={() => setDialog(null)}
        onCreateFolder={createFolder}
        onCreateFile={createFile}
        onRename={renameEntry}
        onEmptyTrash={() => void emptyTrashNow()}
        onDeletePermanently={(entries) => void deletePermanently(entries)}
        onConvertFilee={convertWithFilee}
        onCreateTag={createCustomTag}
      />
      {Object.values(transfers).some(
        (t) => t.bytesTotal >= 2 * 1024 * 1024 || Date.now() - t.startedAt > 250,
      ) && (
        <div className="transfer-stack" aria-live="polite">
          {Object.values(transfers)
            .filter((t) => t.bytesTotal >= 2 * 1024 * 1024 || Date.now() - t.startedAt > 250)
            .map((t) => {
              const pct =
                t.bytesTotal > 0 ? Math.min(100, Math.round((t.bytesDone / t.bytesTotal) * 100)) : 0;
              return (
                <div key={t.id} className="transfer-card">
                  <div className="transfer-head">
                    <strong>
                      {t.kind === "move" ? i18n.t("movingProgress") : i18n.t("copyingProgress")} {pct}%
                    </strong>
                    <button
                      type="button"
                      className="transfer-cancel"
                      onClick={() => void api.cancelTransfer(t.id)}
                    >
                      {i18n.t("cancel")}
                    </button>
                  </div>
                  {t.currentFile && <div className="transfer-file">{t.currentFile}</div>}
                  <div className="transfer-bar">
                    <div className="transfer-fill" style={{ width: `${pct}%` }} />
                  </div>
                  <div className="transfer-meta">
                    <span>
                      {formatBytes(t.bytesDone, resolvedLang)} / {formatBytes(t.bytesTotal, resolvedLang)}
                    </span>
                    {t.bytesPerSec > 0 && <span>{formatBytes(t.bytesPerSec, resolvedLang)}/s</span>}
                  </div>
                </div>
              );
            })}
        </div>
      )}
      {toast && <div className="toast">{toast}</div>}
    </div>
        </FolderIconsContext.Provider>
      </SystemIconsProvider>
    </I18nProvider>
  );
}
