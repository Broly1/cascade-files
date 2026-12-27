import {
  ArrowUp,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Columns3,
  Copy,
  Eye,
  EyeOff,
  FolderPlus,
  GalleryThumbnails,
  Globe,
  LayoutGrid,
  List,
  Minus,
  Moon,
  PanelRight,
  Plus,
  RotateCcw,
  RotateCw,
  Search,
  Settings,
  Sun,
  X,
} from "lucide-react";
import { useEffect, useRef, useState, type RefObject } from "react";
import { LANGUAGE_OPTIONS, useI18n } from "../i18n";
import type {
  CornerPreference,
  LanguagePreference,
  ResolvedTheme,
  SearchScope,
  SortState,
  TagDef,
  ThemePreference,
  StylePreference,
  ViewMode,
} from "../types/files";
import { ZOOM_DEFAULT, ZOOM_MAX, ZOOM_MIN, clampZoom, zoomMetrics } from "../utils/zoom";
import { Dropdown } from "./Dropdown";
import { buildBreadcrumbs } from "../utils/format";

interface Props {
  home: string;
  activePath: string;
  canBack: boolean;
  canForward: boolean;
  canNewFolder: boolean;
  showHidden: boolean;
  showPreview: boolean;
  theme: ResolvedTheme;
  themePref: ThemePreference;
  stylePref: StylePreference;
  langPref: LanguagePreference;
  appVersion: string;
  isFlatpak: boolean;
  checkingUpdate: boolean;
  viewMode: ViewMode;
  iconScale: number;
  fontSize: number;
  sort: SortState;
  onViewMode: (m: ViewMode) => void;
  onIconScale: (n: number) => void;
  onFontSize: (n: number) => void;
  onResetLayout: () => void;
  onSetSort: (s: SortState) => void;
  search: string;
  searchScope: SearchScope;
  searchRef: RefObject<HTMLInputElement | null>;
  tags?: TagDef[];
  copyTargetPath: string;
  pathEditTrigger: number;
  onCopyPath: (path: string) => void;
  onBack: () => void;
  onForward: () => void;
  onUp: () => void;
  onRefresh: () => void;
  onNavigate: (path: string) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
  onSearch: (v: string) => void;
  onSearchScope: (s: SearchScope) => void;
  onNewFolder: () => void;
  onToggleHidden: () => void;
  onTogglePreview: () => void;
  onToggleTheme: () => void;
  onThemePref: (pref: ThemePreference) => void;
  onStylePref: (pref: StylePreference) => void;
  cornerPref: CornerPreference;
  onCornerPref: (pref: CornerPreference) => void;
  glassSupported: boolean;
  glassEnabled: boolean;
  onToggleGlass: () => void;
  systemIcons: boolean;
  onToggleSystemIcons: () => void;
  onLangPref: (pref: LanguagePreference) => void;
  onCheckUpdates: () => void;
}

/** O menu vai até o fim da janela, então a altura máxima depende de onde ele começa. */
const fitWindow = (menu: HTMLDivElement | null) =>
  menu?.style.setProperty("--pop-top", `${menu.getBoundingClientRect().top}px`);

export function TopBar(p: Props) {
  const { t, tagLabel } = useI18n();
  const sortOptions: [string, SortState][] = [
    [t("sortAZ"), { key: "name", asc: true }],
    [t("sortZA"), { key: "name", asc: false }],
    [t("sortLastModified"), { key: "modified", asc: false }],
    [t("sortFirstModified"), { key: "modified", asc: true }],
    [t("sortSize"), { key: "size", asc: false }],
    [t("sortKind"), { key: "kind", asc: true }],
  ];
  const rawCrumbs = buildBreadcrumbs(p.home, p.activePath, {
    home: t("placeHome"),
    recent: t("placeRecent"),
    trash: t("placeTrash"),
  });
  const crumbs =
    p.activePath === "cascade://storage"
      ? [{ label: t("storage"), path: p.activePath }]
      : p.activePath === "cascade://cleaner"
        ? [{ label: t("cleaner"), path: p.activePath }]
        : p.activePath.startsWith("cascade://tag/") && rawCrumbs.length
          ? [
              {
                label: (() => {
                  const found = p.tags?.find(
                    (tg) => tg.id === p.activePath.slice("cascade://tag/".length),
                  );
                  return `${t("tagFallback")}: ${found ? tagLabel(found) : t("tagFallback")}`;
                })(),
                path: p.activePath,
              },
            ]
          : rawCrumbs;
  const [dropPath, setDropPath] = useState<string | null>(null);
  const [popOpen, setPopOpen] = useState(false);
  const [scopeOpen, setScopeOpen] = useState(false);
  const [editingPath, setEditingPath] = useState(false);
  const [pathDraft, setPathDraft] = useState(p.activePath);
  const [copiedNow, setCopiedNow] = useState(false);
  const popRef = useRef<HTMLDivElement>(null);
  const scopeRef = useRef<HTMLDivElement>(null);
  const pathInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!editingPath) setPathDraft(p.activePath);
  }, [p.activePath, editingPath]);

  useEffect(() => {
    if (p.pathEditTrigger === 0) return;
    setPathDraft(p.activePath.startsWith("cascade://") ? p.home : p.activePath);
    setEditingPath(true);
  }, [p.pathEditTrigger, p.activePath, p.home]);

  useEffect(() => {
    if (!editingPath) return;
    const id = window.setTimeout(() => {
      pathInputRef.current?.focus();
      pathInputRef.current?.select();
    }, 0);
    return () => window.clearTimeout(id);
  }, [editingPath]);

  useEffect(() => {
    const clear = () => setDropPath(null);
    window.addEventListener("dragend", clear);
    window.addEventListener("drop", clear);
    window.addEventListener("blur", clear);
    window.addEventListener("pointerdown", clear);
    return () => {
      window.removeEventListener("dragend", clear);
      window.removeEventListener("drop", clear);
      window.removeEventListener("blur", clear);
      window.removeEventListener("pointerdown", clear);
    };
  }, []);

  useEffect(() => {
    if (!popOpen && !scopeOpen) return;
    const onDown = (e: MouseEvent) => {
      if (popOpen && !popRef.current?.contains(e.target as Node)) setPopOpen(false);
      if (scopeOpen && !scopeRef.current?.contains(e.target as Node)) setScopeOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setPopOpen(false);
        setScopeOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [popOpen, scopeOpen]);

  return (
    <header className="topbar">
      <div className="nav-group">
        <button className="icon-btn" disabled={!p.canBack} onClick={p.onBack} title={t("backTitle")}>
          <ChevronLeft size={18} />
        </button>
        <button className="icon-btn" disabled={!p.canForward} onClick={p.onForward} title={t("forwardTitle")}>
          <ChevronRight size={18} />
        </button>
        <button className="icon-btn" onClick={p.onUp} title={t("upTitle")}>
          <ArrowUp size={16} />
        </button>
        <button className="icon-btn" onClick={p.onRefresh} title={t("refreshTitle")}>
          <RotateCw size={15} />
        </button>
      </div>
      <nav
        className={"breadcrumb" + (editingPath ? " editing" : "")}
        title={
          editingPath || p.activePath.startsWith("cascade://")
            ? undefined
            : t("breadcrumbTitle")
        }
        onClick={(e) => {
          if (editingPath || p.activePath.startsWith("cascade://")) return;
          if (e.target === e.currentTarget) {
            setPathDraft(p.activePath);
            setEditingPath(true);
          }
        }}
      >
        {editingPath ? (
          <input
            ref={pathInputRef}
            className="path-input"
            value={pathDraft}
            aria-label={t("folderPathLabel")}
            onChange={(e) => setPathDraft(e.target.value)}
            onBlur={() => setEditingPath(false)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                const target = pathDraft.trim();
                setEditingPath(false);
                if (target) p.onNavigate(target);
              } else if (e.key === "Escape") {
                setEditingPath(false);
              }
            }}
          />
        ) : (
          <>
            {crumbs.map((c, i) => {
              const virtual = c.path.startsWith("cascade://");
              return (
                <span key={c.path} className="crumb-wrap">
                  {i > 0 && <ChevronRight size={12} className="crumb-sep" />}
                  <button
                    className={
                      "crumb" +
                      (i === crumbs.length - 1 ? " current" : "") +
                      (dropPath === c.path ? " drop-target" : "")
                    }
                    onClick={() => p.onNavigate(c.path)}
                    onDragOver={(e) => {
                      if (virtual) return;
                      e.preventDefault();
                      e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                      setDropPath(c.path);
                    }}
                    onDragLeave={(e) => {
                      const rel = e.relatedTarget as Node | null;
                      if (rel && e.currentTarget.contains(rel)) return;
                      setDropPath((d) => (d === c.path ? null : d));
                    }}
                    onDrop={(e) => {
                      if (virtual) return;
                      e.preventDefault();
                      setDropPath(null);
                      p.onDropOnPath(c.path, e.ctrlKey, e.dataTransfer, e.shiftKey);
                    }}
                  >
                    {c.label}
                  </button>
                </span>
              );
            })}
            {!p.activePath.startsWith("cascade://") && (
              <button
                type="button"
                className={"crumb-copy-btn" + (copiedNow ? " copied" : "")}
                title={t("copyPathTitle", { path: p.copyTargetPath })}
                aria-label={t("copyPathLabel")}
                onClick={(e) => {
                  e.stopPropagation();
                  p.onCopyPath(p.copyTargetPath);
                  setCopiedNow(true);
                  window.setTimeout(() => setCopiedNow(false), 1400);
                }}
              >
                {copiedNow ? <Check size={12} /> : <Copy size={12} />}
              </button>
            )}
          </>
        )}
      </nav>
      <div className="search-box">
        <div className="search-scope-wrap" ref={scopeRef}>
          <button
            type="button"
            className={"search-scope-btn" + (p.searchScope === "computer" ? " global" : "")}
            title={
              p.searchScope === "computer"
                ? t("searchScopeComputer")
                : t("searchScopeFolder")
            }
            onClick={() => setScopeOpen((o) => !o)}
          >
            {p.searchScope === "computer" ? <Globe size={13} /> : <Search size={13} />}
            <ChevronDown size={10} />
          </button>
          {scopeOpen && (
            <div className="search-scope-popover">
              <div className="pop-title">{t("whereToSearch")}</div>
              <button
                type="button"
                className={"pop-radio" + (p.searchScope === "folder" ? " active" : "")}
                onClick={() => {
                  p.onSearchScope("folder");
                  setScopeOpen(false);
                  p.searchRef.current?.focus();
                }}
              >
                <span className="pop-dot">
                  {p.searchScope === "folder" ? <Check size={12} /> : null}
                </span>
                <span>{t("thisFolder")}</span>
              </button>
              <button
                type="button"
                className={"pop-radio" + (p.searchScope === "computer" ? " active" : "")}
                onClick={() => {
                  p.onSearchScope("computer");
                  setScopeOpen(false);
                  p.searchRef.current?.focus();
                }}
              >
                <span className="pop-dot">
                  {p.searchScope === "computer" ? <Check size={12} /> : null}
                </span>
                <span>{t("entireComputer")}</span>
              </button>
            </div>
          )}
        </div>
        <input
          ref={p.searchRef}
          value={p.search}
          placeholder={
            p.searchScope === "computer" ? t("searchComputerPlaceholder") : t("searchFolderPlaceholder")
          }
          onChange={(e) => p.onSearch(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              p.onSearch("");
              e.currentTarget.blur();
            }
          }}
        />
        {p.search && (
          <button className="clear-btn" onClick={() => p.onSearch("")}>
            <X size={12} />
          </button>
        )}
      </div>
      <div className="nav-group">
        <div className="view-switch" role="group" aria-label={t("viewModeLabel")}>
          {([
            ["grid", <LayoutGrid size={15} />, t("viewGridTitle")],
            ["list", <List size={15} />, t("viewListTitle")],
            ["columns", <Columns3 size={15} />, t("viewColumnsTitle")],
            ["gallery", <GalleryThumbnails size={15} />, t("viewGalleryTitle")],
          ] as [ViewMode, React.ReactNode, string][]).map(([m, icon, title]) => (
            <button
              key={m}
              className={p.viewMode === m ? "active" : ""}
              aria-pressed={p.viewMode === m}
              title={title}
              onClick={() => p.onViewMode(m)}
            >
              {icon}
            </button>
          ))}
        </div>
        <div className="action-group" role="group" aria-label={t("quickActionsLabel")}>
          <button
            className="icon-btn"
            disabled={!p.canNewFolder}
            onClick={p.onNewFolder}
            title={t("newFolderTitle")}
          >
            <FolderPlus size={16} />
          </button>
          <button className="icon-btn" onClick={p.onToggleHidden} title={t("hiddenFilesTitle")}>
            {p.showHidden ? <Eye size={16} /> : <EyeOff size={16} />}
          </button>
          <button
            className={"icon-btn" + (p.showPreview ? " active" : "")}
            onClick={p.onTogglePreview}
            title={t("previewPanelTitle")}
          >
            <PanelRight size={16} />
          </button>
          <button className="icon-btn" onClick={p.onToggleTheme} title={t("toggleThemeTitle")}>
            {p.theme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
          </button>
          <div className="view-menu-wrap" ref={popRef}>
            <button
              className={"icon-btn" + (popOpen ? " active" : "")}
              title={t("viewSettingsTitle")}
              aria-label={t("viewSettingsTitle")}
              onClick={() => setPopOpen((o) => !o)}
            >
              <Settings size={16} />
            </button>
            {popOpen && (
            <div className="view-popover" ref={fitWindow}>
              <div className="pop-row">
                <span>{t("iconSize")}</span>
                <div className="pop-stepper">
                  <button
                    disabled={p.iconScale <= ZOOM_MIN}
                    onClick={() => p.onIconScale(clampZoom(p.iconScale - 1))}
                    title={t("decreaseIcons")}
                  >
                    <Minus size={13} />
                  </button>
                  <button
                    className="pop-val"
                    onClick={() => p.onIconScale(ZOOM_DEFAULT)}
                    title={t("resetDefaultSize")}
                  >
                    {zoomMetrics(p.iconScale).percent}%
                  </button>
                  <button
                    disabled={p.iconScale >= ZOOM_MAX}
                    onClick={() => p.onIconScale(clampZoom(p.iconScale + 1))}
                    title={t("increaseIcons")}
                  >
                    <Plus size={13} />
                  </button>
                </div>
              </div>
              <div className="pop-row">
                <span>{t("fontSize")}</span>
                <div className="pop-stepper">
                  <button
                    disabled={p.fontSize <= 11}
                    onClick={() => p.onFontSize(Math.max(11, p.fontSize - 1))}
                    title={t("decreaseFont")}
                  >
                    <Minus size={13} />
                  </button>
                  <button
                    className="pop-val"
                    onClick={() => p.onFontSize(13)}
                    title={t("resetFont")}
                  >
                    {p.fontSize} px
                  </button>
                  <button
                    disabled={p.fontSize >= 18}
                    onClick={() => p.onFontSize(Math.min(18, p.fontSize + 1))}
                    title={t("increaseFont")}
                  >
                    <Plus size={13} />
                  </button>
                </div>
              </div>
              <div className="ctx-sep" />
              <div className="pop-title">{t("appearanceTitle")}</div>
              <div className="pop-row">
                <span>{t("themeLabel")}</span>
                <div className="pop-seg">
                  {(["system", "light", "dark"] as ThemePreference[]).map((opt) => (
                    <button
                      key={opt}
                      type="button"
                      className={p.themePref === opt ? "active" : ""}
                      onClick={() => p.onThemePref(opt)}
                    >
                      {opt === "system"
                        ? t("themeSystem")
                        : opt === "light"
                          ? t("themeLight")
                          : t("themeDark")}
                    </button>
                  ))}
                </div>
              </div>
              <div className="pop-row">
                <span>{t("styleLabel")}</span>
                <Dropdown<StylePreference>
                  value={p.stylePref}
                  ariaLabel={t("styleLabel")}
                  onChange={p.onStylePref}
                  options={[
                    { value: "system", label: t("styleSystem") },
                    { value: "cascade", label: "Cascade" },
                  ]}
                />
              </div>
              <div className="pop-row">
                <span>{t("languageLabel")}</span>
                <Dropdown<LanguagePreference>
                  value={p.langPref}
                  ariaLabel={t("languageLabel")}
                  onChange={p.onLangPref}
                  options={LANGUAGE_OPTIONS.map((opt) => ({
                    value: opt.value,
                    label: opt.value === "system" ? t("languageSystem") : (opt.label ?? opt.value),
                  }))}
                />
              </div>
              <div className="pop-row">
                <span>{t("cornersLabel")}</span>
                <Dropdown<CornerPreference>
                  value={p.cornerPref}
                  ariaLabel={t("cornersLabel")}
                  onChange={p.onCornerPref}
                  options={[
                    { value: "auto", label: t("cornersAuto") },
                    { value: "round", label: t("cornersRound") },
                    { value: "square", label: t("cornersSquare") },
                  ]}
                />
              </div>
              {p.stylePref !== "cascade" && (
                <button className="pop-radio" onClick={p.onToggleSystemIcons}>
                  <span className="pop-dot">{p.systemIcons ? <Check size={12} /> : null}</span>
                  <span>{t("systemIcons")}</span>
                </button>
              )}
              {p.glassSupported && (
                <button className="pop-radio" onClick={p.onToggleGlass}>
                  <span className="pop-dot">{p.glassEnabled ? <Check size={12} /> : null}</span>
                  <span>{t("frostedGlass")}</span>
                </button>
              )}
              <button className="pop-radio" title={t("resetLayoutTitle")} onClick={p.onResetLayout}>
                <span className="pop-dot"><RotateCcw size={12} /></span>
                <span>{t("resetLayout")}</span>
              </button>
              <div className="ctx-sep" />
              <div className="pop-title">{t("sortTitle")}</div>
              {sortOptions.map(([label, st]) => {
                const active = p.sort.key === st.key && p.sort.asc === st.asc;
                return (
                  <button
                    key={label}
                    className={"pop-radio" + (active ? " active" : "")}
                    onClick={() => p.onSetSort(st)}
                  >
                    <span className="pop-dot">{active ? <Check size={12} /> : null}</span>
                    <span>{label}</span>
                  </button>
                );
              })}
              <div className="ctx-sep" />
              <button className="pop-radio" onClick={p.onToggleHidden}>
                <span className="pop-dot">{p.showHidden ? <Check size={12} /> : null}</span>
                <span>{t("showHiddenFiles")}</span>
                <span className="ctx-hint">Ctrl+H</span>
              </button>
              <div className="ctx-sep" />
              <div className="pop-update-row">
                <span className="pop-version">v{p.appVersion}</span>
                {p.isFlatpak ? (
                  <span className="pop-update-note">{t("updateFlatpakManaged")}</span>
                ) : (
                  <button
                    type="button"
                    className="btn sm"
                    disabled={p.checkingUpdate}
                    onClick={p.onCheckUpdates}
                  >
                    {p.checkingUpdate ? t("checkingUpdates") : t("checkUpdates")}
                  </button>
                )}
              </div>
            </div>
          )}
          </div>
        </div>
      </div>
    </header>
  );
}
