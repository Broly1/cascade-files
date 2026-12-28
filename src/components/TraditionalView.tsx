import { ChevronDown, ChevronUp } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { useMarqueeSelection } from "../hooks/useMarqueeSelection";
import { useWindowed } from "../hooks/useWindowed";
import { useI18n } from "../i18n";
import type {
  ColumnData,
  FileEntry,
  SelectModifiers,
  SortKey,
  SortState,
  TagDef,
} from "../types/files";
import { formatBytes, formatDate } from "../utils/format";
import { revealPosition } from "../utils/visibleRange";
import { zoomMetrics, zoomStyle } from "../utils/zoom";
import { FileIcon } from "./FileIcon";
import { WindowedRows } from "./WindowedRows";

/** O mesmo que o padding e o gap de .grid-container em App.css. */
const GRID_PADDING = 12;
const GRID_GAP = 6;

/** Quantos cartões há por linha e a altura de cada uma, medidos na tela. */
function measureCards(grid: HTMLElement): { perLine: number; pitch: number } | null {
  const card = grid.querySelector(".grid-card");
  if (!card) return null;
  return {
    perLine: getComputedStyle(grid).gridTemplateColumns.split(" ").length,
    pitch: card.getBoundingClientRect().height + GRID_GAP,
  };
}

interface Props {
  entries: FileEntry[];
  column: ColumnData;
  mode: "list" | "grid";
  searching: boolean;
  iconScale: number;
  sort: SortState;
  cutPaths: Set<string>;
  folderColors: Record<string, string>;
  tagsById: Record<string, TagDef>;
  tagAssignments: Record<string, string[]>;
  cacheBust: number;
  gridRef: RefObject<HTMLDivElement | null>;
  onSort: (key: SortKey) => void;
  onSelect: (entry: FileEntry, mods?: SelectModifiers) => void;
  onSelectPaths: (paths: string[]) => void;
  onOpen: (entry: FileEntry) => void;
  onContext: (e: React.MouseEvent, entry: FileEntry | null, columnPath: string) => void;
  onDragStart: (e: React.DragEvent, entry: FileEntry, col: ColumnData) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
}

export function TraditionalView(p: Props) {
  const { lang, t, tagLabel, formatFileKind } = useI18n();
  const headers: [SortKey, string][] = [
    ["name", t("colName")],
    ["size", t("colSize")],
    ["kind", t("colKind")],
    ["modified", t("colModified")],
  ];
  const root = useRef<HTMLDivElement>(null);
  const header = useRef<HTMLDivElement>(null);
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const isVirtualCol = p.column.path.startsWith("cascade://");

  const { marqueeRect, handlePointerDown, handleClickCapture } = useMarqueeSelection({
    itemSelector: p.mode === "list" ? ".list-row" : ".grid-card",
    getInitialSelected: () => p.column.selectedPaths,
    onSelectPaths: p.onSelectPaths,
  });

  useEffect(() => {
    const clear = () => setDropTarget(null);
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

  const zoom = zoomMetrics(p.iconScale);
  // Quantos cartões cabem numa linha, e a altura dela: dependem da janela e da fonte.
  const [cards, setCards] = useState({ perLine: 1, pitch: zoom.gridBox + 60 });
  const layout =
    p.mode === "list"
      ? { count: p.entries.length, pitch: zoom.listRowHeight, perLine: 1, offset: 0 }
      : { count: p.entries.length, ...cards, offset: GRID_PADDING };
  const grid = useWindowed(() => root.current, layout);
  const { gridRef } = p;

  useLayoutEffect(() => {
    const el = gridRef.current;
    if (p.mode !== "grid" || !grid.active || !el) return;
    const measure = () => {
      const next = measureCards(el);
      if (!next) return;
      setCards((prev) => (prev.perLine === next.perLine && prev.pitch === next.pitch ? prev : next));
    };
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(el);
    return () => resized.disconnect();
  }, [p.mode, p.iconScale, grid.active, gridRef]);

  // As medidas da grade podem mudar sem que a seleção mude: aí não é hora de rolar.
  const latest = useRef({ layout, entries: p.entries });
  latest.current = { layout, entries: p.entries };
  useEffect(() => {
    const el = root.current;
    const index = latest.current.entries.findIndex((e) => e.path === p.column.selected);
    if (!el || index < 0) return;
    if (!grid.active) {
      const target = el.querySelector(".selected.primary") ?? el.querySelector(".selected");
      target?.scrollIntoView({ block: "nearest" });
      return;
    }
    const { scrollTop, clientHeight } = el;
    // Ao entrar na grade, o que está em `cards` ainda pode ser só uma estimativa.
    const now = p.mode === "grid" && gridRef.current ? measureCards(gridRef.current) : null;
    const next = revealPosition({ ...latest.current.layout, ...now }, index, scrollTop, clientHeight);
    if (next !== scrollTop) el.scrollTop = next;
  }, [p.column.selected, p.mode, grid.active, gridRef]);

  // The header stays out of the area that scrolls, so no row passes under it (frosted
  // glass would show it). It follows the rows sideways and leaves the scrollbar's space.
  useLayoutEffect(() => {
    const list = root.current;
    const bar = header.current;
    if (!list || !bar) return;
    const follow = () => {
      bar.style.marginRight = `${list.offsetWidth - list.clientWidth}px`;
      (bar.firstElementChild as HTMLElement).style.transform = `translateX(${-list.scrollLeft}px)`;
    };
    follow();
    const resized = new ResizeObserver(follow);
    resized.observe(list);
    list.addEventListener("scroll", follow, { passive: true });
    return () => {
      resized.disconnect();
      list.removeEventListener("scroll", follow);
    };
  }, [p.mode]);

  const itemProps = (e: FileEntry) => ({
    draggable: true,
    "data-entry-path": e.path,
    onClick: (ev: React.MouseEvent) =>
      p.onSelect(e, { ctrl: ev.ctrlKey || ev.metaKey, shift: ev.shiftKey }),
    onDoubleClick: () => p.onOpen(e),
    onContextMenu: (ev: React.MouseEvent) => {
      ev.stopPropagation();
      p.onContext(ev, e, p.column.path);
    },
    onDragStart: (ev: React.DragEvent) => p.onDragStart(ev, e, p.column),
    onDragEnd: () => setDropTarget(null),
    onDragOver: (ev: React.DragEvent) => {
      if (!e.isDir) return;
      ev.preventDefault();
      ev.stopPropagation();
      ev.dataTransfer.dropEffect = ev.ctrlKey ? "copy" : "move";
      setDropTarget(e.path);
    },
    onDragLeave: (ev: React.DragEvent) => {
      if (!e.isDir) return;
      const rel = ev.relatedTarget as Node | null;
      if (rel && ev.currentTarget.contains(rel)) return;
      setDropTarget((t) => (t === e.path ? null : t));
    },
    onDrop: (ev: React.DragEvent) => {
      if (!e.isDir) return;
      ev.preventDefault();
      ev.stopPropagation();
      setDropTarget(null);
      p.onDropOnPath(e.path, ev.ctrlKey, ev.dataTransfer, ev.shiftKey);
    },
  });

  const itemClass = (base: string, e: FileEntry) => {
    const sel = p.column.selectedPaths.includes(e.path) || p.column.selected === e.path;
    const primary = p.column.selected === e.path;
    return (
      base +
      (sel ? " selected" : "") +
      (primary ? " primary" : "") +
      (p.cutPaths.has(e.path) ? " is-cut" : "") +
      (dropTarget === e.path ? " drop-target" : "")
    );
  };

  const listIconSize = zoom.rowIcon;
  const gridImgSize = zoom.gridImage;
  const gridFileSize = zoom.gridFileIcon;

  return (
    <div
      className="entries-pane"
      onContextMenu={(ev) => p.onContext(ev, null, p.column.path)}
      onDragOver={(ev) => {
        if (isVirtualCol) return;
        ev.preventDefault();
        ev.dataTransfer.dropEffect = ev.ctrlKey ? "copy" : "move";
        setDropTarget(p.column.path);
      }}
      onDragLeave={(ev) => {
        const rel = ev.relatedTarget as Node | null;
        if (rel && ev.currentTarget.contains(rel)) return;
        setDropTarget((t) => (t === p.column.path ? null : t));
      }}
      onDrop={(ev) => {
        ev.preventDefault();
        setDropTarget(null);
        if (!isVirtualCol) p.onDropOnPath(p.column.path, ev.ctrlKey, ev.dataTransfer, ev.shiftKey);
      }}
    >
      {p.mode === "list" && (
        <div
          className="list-header"
          ref={header}
          onWheel={(ev) => root.current?.scrollBy(ev.deltaX, ev.deltaY)}
        >
          <div className="list-header-cells">
            {headers.map(([key, label]) => (
              <button key={key} onClick={() => p.onSort(key)}>
                {label}
                {p.sort.key === key &&
                  (p.sort.asc ? <ChevronUp size={12} /> : <ChevronDown size={12} />)}
              </button>
            ))}
          </div>
        </div>
      )}
      <div
        className={
          (p.mode === "list" ? "list-view" : "grid-view") +
          (dropTarget === p.column.path ? " drop-target" : "") +
          (marqueeRect ? " marquee-active" : "")
        }
        data-icon-scale={p.iconScale}
        style={zoomStyle(p.iconScale) as React.CSSProperties}
        ref={root}
        onPointerDown={handlePointerDown}
        onClickCapture={handleClickCapture}
      >
        {p.entries.length === 0 && (
          <div className="col-empty">{p.searching ? t("nothingFound") : t("emptyFolder")}</div>
        )}
        {p.mode === "list" ? (
          <WindowedRows entries={p.entries} rowHeight={zoom.listRowHeight}>
            {(e, i) => (
            <div
              key={e.path}
              className={itemClass(i % 2 ? "list-row" : "list-row zebra", e)}
              {...itemProps(e)}
            >
              <span className="list-name">
                <FileIcon
                  entry={e}
                  size={listIconSize}
                  thumb
                  folderColor={e.isDir ? p.folderColors[e.path] : undefined}
                  cacheBust={p.cacheBust}
                />
                <span className="row-name">{e.name}</span>
                {(p.tagAssignments[e.path]?.length ?? 0) > 0 && (
                  <span className="tag-dots">
                    {p.tagAssignments[e.path].slice(0, 3).map((tid) => {
                      const tag = p.tagsById[tid];
                      return tag ? (
                        <span
                          key={tid}
                          className="tag-dot"
                          style={{ background: tag.color }}
                          title={tagLabel(tag)}
                        />
                      ) : null;
                    })}
                  </span>
                )}
              </span>
              <span className="num">{e.isDir ? "—" : formatBytes(e.size, lang)}</span>
              <span className="dim">{formatFileKind(e)}</span>
              <span className="num">{formatDate(e.modified, lang, t("today"), t("yesterday"))}</span>
            </div>
            )}
          </WindowedRows>
        ) : (
          <div
            className={grid.active ? "grid-container uniform" : "grid-container"}
            style={
              grid.active
                ? {
                    paddingTop: GRID_PADDING + grid.before,
                    paddingBottom: GRID_PADDING + grid.after,
                  }
                : undefined
            }
            ref={p.gridRef}
          >
            {p.entries.slice(grid.start, grid.end).map((e) => (
              <div key={e.path} className={itemClass("grid-card", e)} {...itemProps(e)}>
                <div className="grid-thumb-box">
                  <FileIcon
                    entry={e}
                    size={e.category === "image" ? gridImgSize : gridFileSize}
                    thumb
                    folderColor={e.isDir ? p.folderColors[e.path] : undefined}
                    cacheBust={p.cacheBust}
                  />
                </div>
                <span className="grid-label">{e.name}</span>
                {(p.tagAssignments[e.path]?.length ?? 0) > 0 && (
                  <span className="tag-dots">
                    {p.tagAssignments[e.path].slice(0, 3).map((tid) => {
                      const tag = p.tagsById[tid];
                      return tag ? (
                        <span
                          key={tid}
                          className="tag-dot"
                          style={{ background: tag.color }}
                          title={tagLabel(tag)}
                        />
                      ) : null;
                    })}
                  </span>
                )}
              </div>
            ))}
          </div>
        )}
        {marqueeRect && <div className="marquee-box" style={marqueeRect} />}
      </div>
    </div>
  );
}
