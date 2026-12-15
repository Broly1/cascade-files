import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Folder, Minus, Plus, Square, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { api } from "../api/tauri";
import { useI18n, type I18nApi } from "../i18n";
import { SystemIcon, useSystemIcons } from "../utils/systemIcons";
import type {
  ResolvedTheme,
  TabState,
  TagDef,
  WindowControlKind,
  WindowControlsTheme,
} from "../types/files";

interface Props {
  tabs: TabState[];
  activeTabId: string;
  home: string;
  tags?: TagDef[];
  resolvedTheme: ResolvedTheme;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
  onReorder?: (fromId: string, toId: string, pos: "before" | "after") => void;
  onDropOnPath?: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
}

const DEFAULT_CONTROLS_THEME: WindowControlsTheme = {
  style: "default",
  side: "right",
  buttons: ["minimize", "maximize", "close"],
  themeName: null,
  dots: null,
  assets: null,
  assetsForDark: null,
};

function pathForTab(tab: TabState, home: string): string {
  const col = tab.columns[tab.activeIndex] ?? tab.columns[0];
  return col?.path ?? home;
}

/** The tab's icon-theme name: its special folder's (Home, Downloads, ...), Recent, Trash or a folder. */
function tabIconName(path: string, special: Record<string, string>): string | undefined {
  if (path === "cascade://recent") return "document-open-recent";
  if (path === "cascade://trash") return "user-trash";
  if (path.startsWith("cascade://")) return undefined; // Storage, Cleaner, tags: Cascade's icon
  return special[path] ?? "folder";
}

function labelForTab(
  tab: TabState,
  home: string,
  i18n: I18nApi,
  tags?: TagDef[],
): string {
  const path = pathForTab(tab, home);
  if (path === "cascade://recent") return i18n.t("placeRecent");
  if (path === "cascade://trash") return i18n.t("placeTrash");
  if (path === "cascade://storage") return i18n.t("storage");
  if (path === "cascade://cleaner") return i18n.t("cleaner");
  if (path.startsWith("cascade://tag/")) {
    const id = path.slice("cascade://tag/".length);
    const found = tags?.find((t) => t.id === id);
    return found ? i18n.tagLabel(found) : i18n.t("tagFallback");
  }
  if (path === home) return i18n.t("placeHome");
  if (path === "/") return "/";
  return path.split("/").filter(Boolean).pop() ?? path;
}

export function TabBar({
  tabs,
  activeTabId,
  home,
  tags,
  resolvedTheme,
  onSelect,
  onClose,
  onNew,
  onReorder,
  onDropOnPath,
}: Props) {
  const i18n = useI18n();
  const sysIcons = useSystemIcons();
  const { t } = i18n;
  const [maximized, setMaximized] = useState(false);
  const [controlsTheme, setControlsTheme] = useState<WindowControlsTheme>(DEFAULT_CONTROLS_THEME);
  const [windowFocused, setWindowFocused] = useState(() =>
    typeof document !== "undefined" ? document.hasFocus() : true,
  );
  const [dropTabId, setDropTabId] = useState<string | null>(null);
  const [tabDropHint, setTabDropHint] = useState<{ id: string; pos: "before" | "after" } | null>(null);
  const hoverTimerRef = useRef<number | null>(null);
  const hoverTabRef = useRef<string | null>(null);
  const draggingTabIdRef = useRef<string | null>(null);

  const clearDragState = useCallback(() => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
    hoverTabRef.current = null;
    draggingTabIdRef.current = null;
    setDropTabId(null);
    setTabDropHint(null);
  }, []);

  useEffect(() => {
    let active = true;
    api
      .getWindowControlsTheme()
      .then((theme) => {
        if (active && theme) setControlsTheme(theme);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    const onFocus = () => setWindowFocused(true);
    const onBlur = () => {
      setWindowFocused(false);
      clearDragState();
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    window.addEventListener("dragend", clearDragState);
    window.addEventListener("drop", clearDragState);
    window.addEventListener("pointerdown", clearDragState);
    return () => {
      clearDragState();
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("dragend", clearDragState);
      window.removeEventListener("drop", clearDragState);
      window.removeEventListener("pointerdown", clearDragState);
    };
  }, [clearDragState]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    const setup = async () => {
      try {
        const win = getCurrentWindow();
        const syncMax = async () => {
          try {
            const max = await win.isMaximized();
            if (active) {
              setMaximized(max);
              document.documentElement.dataset.maximized = max ? "true" : "false";
            }
          } catch {
            // ignore outside Tauri runtime
          }
        };
        await syncMax();
        unlisten = await win.onResized(() => {
          void syncMax();
        });
      } catch {
        // ignore outside Tauri runtime
      }
    };
    void setup();
    return () => {
      active = false;
      if (unlisten) {
        try {
          const res: unknown = unlisten();
          if (res && typeof (res as Promise<unknown>).catch === "function") {
            void (res as Promise<unknown>).catch(() => {});
          }
        } catch {
          // ignore
        }
      }
    };
  }, []);

  const handleMinimize = () => {
    try {
      void getCurrentWindow().minimize().catch(() => {});
    } catch {
      // ignore
    }
  };

  const handleToggleMaximize = async () => {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      const max = await win.isMaximized();
      setMaximized(max);
      document.documentElement.dataset.maximized = max ? "true" : "false";
    } catch {
      // ignore
    }
  };

  const handleCloseWindow = () => {
    try {
      void getCurrentWindow().close().catch(() => {});
    } catch {
      // ignore
    }
  };

  const effectiveStyle =
    controlsTheme.style === "assets" &&
    controlsTheme.assetsForDark != null &&
    controlsTheme.assetsForDark !== (resolvedTheme === "dark")
      ? "default"
      : controlsTheme.style;

  const renderWindowButton = (kind: WindowControlKind) => {
    const isDots = effectiveStyle === "dots";
    const isAssets = effectiveStyle === "assets";
    const assetSet = isAssets ? controlsTheme.assets?.[kind] : undefined;
    const btnStyle: CSSProperties | undefined = assetSet
      ? ({
          "--wc-img": `url("${assetSet.normal}")`,
          ...(assetSet.hover ? { "--wc-img-hover": `url("${assetSet.hover}")` } : {}),
          ...(assetSet.active ? { "--wc-img-active": `url("${assetSet.active}")` } : {}),
          ...(assetSet.backdrop ? { "--wc-img-backdrop": `url("${assetSet.backdrop}")` } : {}),
        } as CSSProperties)
      : undefined;

    if (kind === "minimize") {
      return (
        <button
          key={kind}
          type="button"
          className="win-btn win-btn-min"
          style={btnStyle}
          onClick={handleMinimize}
          title={t("minimize")}
          aria-label={t("minimizeWindow")}
        >
          {!isAssets && <Minus size={isDots ? 10 : 13} strokeWidth={isDots ? 2.4 : 1.85} />}
        </button>
      );
    }
    if (kind === "maximize") {
      return (
        <button
          key={kind}
          type="button"
          className="win-btn win-btn-max"
          style={btnStyle}
          onClick={() => void handleToggleMaximize()}
          title={maximized ? t("restore") : t("maximize")}
          aria-label={maximized ? t("restoreWindow") : t("maximizeWindow")}
        >
          {!isAssets &&
            (maximized ? (
              <Copy size={isDots ? 9 : 11} strokeWidth={isDots ? 2.4 : 1.85} />
            ) : (
              <Square size={isDots ? 9 : 11} strokeWidth={isDots ? 2.4 : 1.85} />
            ))}
        </button>
      );
    }
    return (
      <button
        key={kind}
        type="button"
        className="win-btn win-btn-close"
        style={btnStyle}
        onClick={handleCloseWindow}
        title={t("close")}
        aria-label={t("closeWindow")}
      >
        {!isAssets && <X size={isDots ? 10 : 13} strokeWidth={isDots ? 2.4 : 1.85} />}
      </button>
    );
  };

  const renderWindowControls = () => {
    const styleCls =
      effectiveStyle === "dots"
        ? " win-controls-dots"
        : effectiveStyle === "assets"
          ? " win-controls-assets"
          : "";
    const sideCls = controlsTheme.side === "left" ? " side-left" : "";
    const focusCls = !windowFocused ? " unfocused" : "";
    const containerStyle: CSSProperties | undefined =
      effectiveStyle === "dots" && controlsTheme.dots
        ? ({
            "--wc-min": controlsTheme.dots.minimize,
            "--wc-max": controlsTheme.dots.maximize,
            "--wc-close": controlsTheme.dots.close,
            "--wc-icon": controlsTheme.dots.iconColor,
          } as CSSProperties)
        : undefined;

    return (
      <div className={`win-controls${styleCls}${sideCls}${focusCls}`} style={containerStyle}>
        {controlsTheme.buttons.map((kind) => renderWindowButton(kind))}
      </div>
    );
  };

  return (
    <div className="tabbar">
      {controlsTheme.side === "left" && renderWindowControls()}
      <div className="tabs-scroll" role="tablist">
        {tabs.map((t) => {
          const active = t.id === activeTabId;
          const label = labelForTab(t, home, i18n, tags);
          const hintPos = tabDropHint?.id === t.id ? tabDropHint.pos : null;
          return (
            <div
              key={t.id}
              role="tab"
              aria-selected={active}
              draggable={tabs.length > 1}
              className={
                "tab" +
                (active ? " active" : "") +
                (dropTabId === t.id ? " drop-target" : "") +
                (hintPos === "before" ? " tab-drop-before" : "") +
                (hintPos === "after" ? " tab-drop-after" : "")
              }
              onClick={() => onSelect(t.id)}
              onAuxClick={(e) => {
                if (e.button === 1 && tabs.length > 1) {
                  e.preventDefault();
                  onClose(t.id);
                }
              }}
              onDragStart={(e) => {
                if (tabs.length <= 1) return;
                draggingTabIdRef.current = t.id;
                e.dataTransfer.setData("application/x-cascade-tab", t.id);
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragEnd={() => clearDragState()}
              onDragOver={(e) => {
                const isTabDrag =
                  draggingTabIdRef.current !== null ||
                  e.dataTransfer.types.includes("application/x-cascade-tab");
                if (isTabDrag) {
                  e.preventDefault();
                  e.dataTransfer.dropEffect = "move";
                  if (draggingTabIdRef.current !== t.id) {
                    const rect = e.currentTarget.getBoundingClientRect();
                    const pos = e.clientX < rect.left + rect.width / 2 ? "before" : "after";
                    setTabDropHint((prev) =>
                      prev?.id === t.id && prev.pos === pos ? prev : { id: t.id, pos },
                    );
                  } else {
                    setTabDropHint(null);
                  }
                  return;
                }
                const dest = pathForTab(t, home);
                const virtual = dest.startsWith("cascade://");
                e.preventDefault();
                e.dataTransfer.dropEffect = virtual ? "none" : e.ctrlKey ? "copy" : "move";
                if (!virtual) setDropTabId(t.id);
                if (!active && hoverTabRef.current !== t.id) {
                  if (hoverTimerRef.current !== null) {
                    window.clearTimeout(hoverTimerRef.current);
                  }
                  hoverTabRef.current = t.id;
                  hoverTimerRef.current = window.setTimeout(() => {
                    hoverTimerRef.current = null;
                    hoverTabRef.current = null;
                    onSelect(t.id);
                  }, 450);
                }
              }}
              onDragLeave={(e) => {
                const rel = e.relatedTarget as Node | null;
                if (rel && e.currentTarget.contains(rel)) return;
                setDropTabId((cur) => (cur === t.id ? null : cur));
                setTabDropHint((cur) => (cur?.id === t.id ? null : cur));
                if (hoverTabRef.current === t.id) {
                  if (hoverTimerRef.current !== null) {
                    window.clearTimeout(hoverTimerRef.current);
                    hoverTimerRef.current = null;
                  }
                  hoverTabRef.current = null;
                }
              }}
              onDrop={(e) => {
                e.preventDefault();
                const tabId =
                  draggingTabIdRef.current ?? e.dataTransfer.getData("application/x-cascade-tab");
                if (tabId) {
                  const rect = e.currentTarget.getBoundingClientRect();
                  const pos = e.clientX < rect.left + rect.width / 2 ? "before" : "after";
                  clearDragState();
                  if (tabId !== t.id && onReorder) {
                    onReorder(tabId, t.id, pos);
                  }
                  return;
                }
                clearDragState();
                const dest = pathForTab(t, home);
                if (!dest.startsWith("cascade://") && onDropOnPath) {
                  onDropOnPath(dest, e.ctrlKey, e.dataTransfer, e.shiftKey);
                }
              }}
              title={label}
            >
              <SystemIcon
                name={tabIconName(pathForTab(t, home), sysIcons.specialFolders)}
                size={14}
                className="tab-ic"
                fallback={<Folder size={13} className="tab-ic" />}
              />
              <span className="tab-label">{label}</span>
              {tabs.length > 1 && (
                <button
                  type="button"
                  className="tab-close"
                  title={i18n.t("closeTab")}
                  onClick={(e) => {
                    e.stopPropagation();
                    onClose(t.id);
                  }}
                >
                  <X size={12} />
                </button>
              )}
            </div>
          );
        })}
        <button type="button" className="tab-add" onClick={onNew} title={i18n.t("newTab")}>
          <Plus size={14} />
        </button>
      </div>
      <div className="tabbar-drag" data-tauri-drag-region aria-hidden="true" />
      {controlsTheme.side !== "left" && renderWindowControls()}
    </div>
  );
}
