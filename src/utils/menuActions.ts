import type { ContextMenuItem } from "../components/Overlays";
import type { I18nApi } from "../i18n";
import type {
  ClipboardState,
  ColumnData,
  ContextMenuState,
  DialogState,
  FileEntry,
  FolderIcon,
  SearchScope,
  TagsStore,
} from "../types/files";
import { parentOf } from "./format";
import { isVirtual } from "./isVirtual";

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

/** O que o menu de contexto consulta e aciona na janela principal. */
export interface MenuContext {
  menu: ContextMenuState | null;
  t: I18nApi["t"];
  tagLabel: I18nApi["tagLabel"];
  selectedEntries: FileEntry[];
  activeCol: ColumnData | undefined;
  clipboard: ClipboardState;
  osHasFiles: boolean;
  searchScope: SearchScope;
  search: string;
  fileeAvailable: boolean;
  pinned: string[];
  tagsStore: TagsStore;
  folderColors: Record<string, string>;
  trash: { emptying: boolean };
  folderIcons: Record<string, FolderIcon>;
  chooseFolderIcon: (paths: string[]) => Promise<void>;
  updateFolderIcons: (
    paths: string[],
    update: (current?: FolderIcon) => FolderIcon | undefined,
  ) => void;
  setDialog: (dialog: DialogState) => void;
  setQuickLook: (open: boolean) => void;
  paste: (destination: string) => Promise<void>;
  openTerminal: (path: string) => void;
  restoreEntries: (entries: FileEntry[]) => Promise<void>;
  openEntry: (entry: FileEntry) => void;
  navigateTo: (path: string) => Promise<unknown>;
  togglePin: (path: string) => Promise<void>;
  toggleEntryTag: (paths: string[], tagId: string) => void;
  setFolderColor: (paths: string[], color: string | null) => void;
  copyEntriesToClipboard: (mode: "copy" | "cut", entries: FileEntry[]) => void;
  copyPathToClipboard: (path: string) => Promise<void>;
  trashEntries: (entries: FileEntry[]) => Promise<void>;
}

/** Os itens do menu aberto no momento. */
export function buildMenuActions(context: MenuContext): ContextMenuItem[] {
  const {
    menu,
    t,
    tagLabel,
    selectedEntries,
    activeCol,
    clipboard,
    osHasFiles,
    searchScope,
    search,
    fileeAvailable,
    pinned,
    tagsStore,
    folderColors,
    trash,
    folderIcons,
    chooseFolderIcon,
    updateFolderIcons,
    setDialog,
    setQuickLook,
    paste,
    openTerminal,
    restoreEntries,
    openEntry,
    navigateTo,
    togglePin,
    toggleEntryTag,
    setFolderColor,
    copyEntriesToClipboard,
    copyPathToClipboard,
    trashEntries,
  } = context;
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
        label: t(trash.emptying ? "emptyingTrash" : "emptyTrashAction"),
        danger: true,
        disabled: trash.emptying || !activeCol?.entries.length,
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
}
