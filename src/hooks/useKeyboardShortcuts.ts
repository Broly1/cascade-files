import { useEffect, useRef, type Dispatch, type RefObject, type SetStateAction } from "react";
import { modalJustClosed } from "../components/ModalDialog";
import { ZOOM_DEFAULT, clampZoom } from "../utils/zoom";
import type {
  ColumnData,
  ContextMenuState,
  DialogState,
  FileEntry,
  TabState,
  ViewMode,
} from "../types/files";

/** O que os atalhos consultam e acionam na janela principal. */
export interface ShortcutContext {
  quickLook: boolean;
  menu: ContextMenuState | null;
  dialog: DialogState;
  viewMode: ViewMode;
  columns: ColumnData[];
  activeIndex: number;
  activeCol: ColumnData | undefined;
  activeTabId: string;
  activePath: string;
  activeVisibleList: FileEntry[];
  flatEntries: FileEntry[];
  selectedEntry: FileEntry | null;
  selectedEntries: FileEntry[];
  inTrash: boolean;
  canWrite: boolean;
  searchRef: RefObject<HTMLInputElement | null>;
  gridRef: RefObject<HTMLDivElement | null>;
  setQuickLook: Dispatch<SetStateAction<boolean>>;
  setMenu: (menu: ContextMenuState | null) => void;
  setDialog: (dialog: DialogState) => void;
  setPathEditTrigger: Dispatch<SetStateAction<number>>;
  setIconScale: Dispatch<SetStateAction<number>>;
  setShowHidden: Dispatch<SetStateAction<boolean>>;
  updateActiveTab: (fn: (tab: TabState) => TabState) => void;
  copyPathToClipboard: (path: string) => Promise<void>;
  copyEntriesToClipboard: (mode: "copy" | "cut") => void;
  paste: () => Promise<void>;
  trashEntries: () => Promise<void>;
  openEntry: (entry: FileEntry) => void;
  selectEntry: (column: number, entry: FileEntry) => unknown;
  selectFlatEntry: (entry: FileEntry) => void;
  stepSelection: (delta: number) => void;
  visibleOf: (column: ColumnData, index: number) => FileEntry[];
  refreshView: () => void;
  newTab: () => void;
  closeTab: (id: string) => void;
  cycleTab: (delta: number) => void;
  changeViewMode: (mode: ViewMode) => void;
  goBack: () => void;
  goForward: () => void;
  goUp: () => void;
}

function handleShortcut(ev: KeyboardEvent, context: ShortcutContext) {
  const {
    quickLook,
    menu,
    dialog,
    viewMode,
    columns,
    activeIndex,
    activeCol,
    activeTabId,
    activePath,
    activeVisibleList,
    flatEntries,
    selectedEntry,
    selectedEntries,
    inTrash,
    canWrite,
    searchRef,
    gridRef,
    setQuickLook,
    setMenu,
    setDialog,
    setPathEditTrigger,
    setIconScale,
    setShowHidden,
    updateActiveTab,
    copyPathToClipboard,
    copyEntriesToClipboard,
    paste,
    trashEntries,
    openEntry,
    selectEntry,
    selectFlatEntry,
    stepSelection,
    visibleOf,
    refreshView,
    newTab,
    closeTab,
    cycleTab,
    changeViewMode,
    goBack,
    goForward,
    goUp,
  } = context;
    const target = ev.target as HTMLElement;
    const typing =
      // Uma caixa de seleção em foco não recebe texto: os atalhos continuam valendo.
      (target instanceof HTMLInputElement && target.type !== "checkbox") ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT" ||
      target.isContentEditable;
    const ctrl = ev.ctrlKey || ev.metaKey;

    // Uma janela modal aberta trata o próprio teclado.
    if (document.querySelector("dialog[open]")) return;

    if (ev.key === "Escape") {
      if (quickLook) setQuickLook(false);
      else if (menu) setMenu(null);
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
    // Na Limpeza o Espaço aciona o botão em foco, não a visualização rápida.
    if (ev.key === " " && activePath === "cascade://cleaner") return;
    const control = target.closest<HTMLElement>("button, a[href], summary, input");
    // Quem chegou a um botão pelo teclado espera que o Espaço o acione.
    if (ev.key === " " && control?.matches(":focus-visible")) return;
    // O Enter de um botão em foco é do botão, e o que fecha uma janela é da janela.
    if (ev.key === "Enter" && (control || ev.repeat || modalJustClosed())) return;
    // As setas levam a pessoa de volta aos arquivos: o próximo Enter é para eles.
    if (ev.key.startsWith("Arrow") && !ev.altKey) control?.blur();

    if (ev.key === "F5" || (ctrl && ev.key.toLowerCase() === "r")) {
      ev.preventDefault();
      refreshView();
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
    // Zoom dos ícones, como no Dolphin: Ctrl + e Ctrl -, com ou sem Shift
    // (Ctrl+Shift+= digita "+"), pela tecla ou pela posição dela no teclado.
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
      if (canWrite && activeCol) setDialog({ type: "newFolder", parent: activeCol.path });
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
      if (!ev.repeat) void paste();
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
    } else if (ev.key === "Delete" && !ev.repeat) {
      if (inTrash && selectedEntries.length) {
        setDialog({ type: "confirmPermanentDelete", entries: selectedEntries });
      } else {
        void trashEntries();
      }
    }
}

/** Atalhos globais. O ouvinte é um só e sempre enxerga o estado mais recente. */
export function useKeyboardShortcuts(context: ShortcutContext) {
  const latest = useRef(context);
  latest.current = context;

  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => handleShortcut(ev, latest.current);
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
}
