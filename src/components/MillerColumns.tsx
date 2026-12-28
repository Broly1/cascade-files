import { ChevronRight } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useMarqueeSelection } from "../hooks/useMarqueeSelection";
import { useI18n } from "../i18n";
import type { ColumnData, FileEntry, SelectModifiers, SortState, TagDef } from "../types/files";
import {
  allFit,
  columnStarts,
  DEFAULT_WIDTH,
  layoutColumns,
  MAX_WIDTH,
  MIN_WIDTH,
  nearestColumn,
} from "../utils/columnLayout";
import { sortEntries } from "../utils/format";
import { revealPosition } from "../utils/visibleRange";
import { zoomMetrics, zoomStyle } from "../utils/zoom";
import { FileIcon } from "./FileIcon";
import { ResizeHandle } from "./ResizeHandle";
import { WindowedRows } from "./WindowedRows";

/** O mesmo que o padding de .column em App.css. */
const COLUMN_PADDING = 4;

interface Props {
  tabId?: string;
  columns: ColumnData[];
  activeIndex: number;
  search: string;
  iconScale: number;
  sort: SortState;
  cutPaths: Set<string>;
  folderColors: Record<string, string>;
  tagsById: Record<string, TagDef>;
  tagAssignments: Record<string, string[]>;
  cacheBust: number;
  /** Goes up each time the layout is reset. */
  layoutReset: number;
  onSelect: (colIndex: number, entry: FileEntry, mods?: SelectModifiers) => void;
  onSelectPaths: (colIndex: number, paths: string[]) => void;
  onOpen: (entry: FileEntry) => void;
  onContext: (e: React.MouseEvent, entry: FileEntry | null, columnPath: string) => void;
  onFocusColumn: (colIndex: number) => void;
  onDragStart: (e: React.DragEvent, entry: FileEntry, col: ColumnData) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
}

export function MillerColumns({
  tabId,
  columns,
  activeIndex,
  search,
  iconScale,
  sort,
  cutPaths,
  folderColors,
  tagsById,
  tagAssignments,
  cacheBust,
  layoutReset,
  onSelect,
  onSelectPaths,
  onOpen,
  onContext,
  onFocusColumn,
  onDragStart,
  onDropOnPath,
}: Props) {
  const { t, tagLabel } = useI18n();
  const scroller = useRef<HTMLDivElement>(null);
  const navSnapshotRef = useRef<{
    tabId?: string;
    paths: string[];
    activeIndex: number;
    selected: string | null;
  }>({
    tabId: undefined,
    paths: [],
    activeIndex: 0,
    selected: null,
  });
  const columnsRef = useRef(columns);
  const activeIndexRef = useRef(activeIndex);
  /** Os itens de cada coluna na ordem em que aparecem. */
  const visibleRef = useRef<FileEntry[][]>([]);
  const { rowIcon: rowIconSize, columnsRowHeight: rowHeight } = zoomMetrics(iconScale);
  columnsRef.current = columns;
  activeIndexRef.current = activeIndex;

  const [colWidths, setColWidths] = useState<Record<number, number>>({});
  useEffect(() => setColWidths({}), [layoutReset]);
  const [viewWidth, setViewWidth] = useState(0);
  const preferred = columns.map((_, i) => colWidths[i] ?? DEFAULT_WIDTH);
  const widths = layoutColumns(preferred, viewWidth);
  const layoutKey = `${viewWidth}|${widths.join()}`;
  const prevLayoutRef = useRef({ starts: [] as number[], viewWidth: 0 });
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const marqueeColRef = useRef<number>(0);

  const { marqueeRect, handlePointerDown, handleClickCapture } = useMarqueeSelection({
    itemSelector: ".row",
    getInitialSelected: () => columnsRef.current[marqueeColRef.current]?.selectedPaths ?? [],
    onSelectPaths: (paths) => onSelectPaths(marqueeColRef.current, paths),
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

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;

    const curPaths = columns.map((c) => c.path);
    const curSelected = columns[activeIndex]?.selected ?? null;
    const prev = navSnapshotRef.current;

    const tabChanged = tabId !== prev.tabId;
    const pathsChanged =
      curPaths.length !== prev.paths.length ||
      curPaths.some((p, idx) => p !== prev.paths[idx]);
    const activeChanged = activeIndex !== prev.activeIndex;
    const selectedChanged = curSelected !== prev.selected;

    const childIdx = activeIndex + 1;
    const hasChild = childIdx < columns.length;
    const sameTab = tabId !== undefined && tabId === prev.tabId;
    const isNavigatingLeft = sameTab && !pathsChanged && activeIndex < prev.activeIndex;
    const childJustOpened =
      hasChild &&
      (tabChanged ||
        childIdx >= prev.paths.length ||
        curPaths[childIdx] !== prev.paths[childIdx] ||
        (activeChanged && !isNavigatingLeft));

    navSnapshotRef.current = { tabId, paths: curPaths, activeIndex, selected: curSelected };

    if (!tabChanged && !pathsChanged && !activeChanged && !selectedChanged) {
      return;
    }

    const activeWrapEl = el.children[activeIndex] as HTMLElement | undefined;
    const activeColEl = activeWrapEl?.querySelector<HTMLElement>(".column");
    const list = visibleRef.current[activeIndex] ?? [];
    // Pela conta, e não pelo elemento: numa pasta grande a linha pode ainda não existir.
    const index = curSelected ? list.findIndex((entry) => entry.path === curSelected) : -1;
    if (activeColEl && index >= 0) {
      const layout = { count: list.length, pitch: rowHeight, perLine: 1, offset: COLUMN_PADDING };
      const { scrollTop, clientHeight } = activeColEl;
      const next = revealPosition(layout, index, scrollTop, clientHeight);
      if (next !== scrollTop) activeColEl.scrollTop = next;
    }

    const targetIdx = childJustOpened ? childIdx : activeIndex;
    const raf = window.requestAnimationFrame(() => {
      const container = scroller.current;
      const targetCol = container?.children[targetIdx] as HTMLElement | undefined;
      if (!container || !targetCol) return;

      const cRect = container.getBoundingClientRect();
      const tRect = targetCol.getBoundingClientRect();
      const currentLeft = container.scrollLeft;
      const viewWidth = container.clientWidth;
      const colLeft = currentLeft + (tRect.left - cRect.left) - container.clientLeft;
      const colRight = currentLeft + (tRect.right - cRect.left) - container.clientLeft;

      let leftBound = colLeft;
      if (childJustOpened) {
        const activeCol = container.children[activeIndex] as HTMLElement | undefined;
        if (activeCol) {
          const aRect = activeCol.getBoundingClientRect();
          leftBound = currentLeft + (aRect.left - cRect.left) - container.clientLeft;
        }
      }

      let nextLeft: number | null = null;
      if (colRight > currentLeft + viewWidth + 0.5) {
        nextLeft = Math.min(colLeft, colRight - viewWidth);
      } else if (leftBound < currentLeft - 0.5) {
        nextLeft = Math.min(colLeft, Math.max(leftBound, colRight - viewWidth));
      }
      if (nextLeft === null) return;

      const maxScroll = Math.max(0, container.scrollWidth - viewWidth);
      const clamped = Math.max(0, Math.min(maxScroll, nextLeft));
      if (Math.abs(clamped - currentLeft) > 0.5) {
        const behavior = window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches
          ? "auto"
          : "smooth";
        container.scrollTo({ left: clamped, behavior });
      }
    });

    return () => window.cancelAnimationFrame(raf);
  }, [tabId, columns, activeIndex]);

  // Antes de pintar, para a janela nunca mostrar as larguras antigas.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    setViewWidth(el.clientWidth);
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => flushSync(() => setViewWidth(el.clientWidth)));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Com outras larguras, a mesma coluna continua na borda esquerda, e a que estava
  // em uso continua à vista.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const prev = prevLayoutRef.current;
    const starts = columnStarts(widths);
    prevLayoutRef.current = { starts, viewWidth };
    if (prev.viewWidth === 0 || prev.starts.length === 0) return;

    let first = Math.min(nearestColumn(prev.starts, el.scrollLeft), starts.length - 1);
    if (prev.viewWidth !== viewWidth) {
      const ai = activeIndexRef.current;
      const target = Math.min(ai + 1, starts.length - 1);
      while (first < target && starts[target] + widths[target] > starts[first] + viewWidth) first++;
    }
    if (Math.abs(el.scrollLeft - starts[first]) > 0.5) {
      el.scrollTo({ left: starts[first], behavior: "auto" });
    }
  }, [layoutKey]);

  const startResize = (colIdx: number, startX: number) => {
    const initial = widths[colIdx];
    const fits = allFit(preferred, viewWidth);
    // Cabendo todas, a coluna cresce só até o espaço livre. Não cabendo, elas têm a
    // mesma largura, e arrastar uma muda quantas aparecem.
    const others = preferred.reduce((total, w, i) => (i === colIdx ? total : total + w), 0);
    const max = fits ? Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, viewWidth - others)) : MAX_WIDTH;
    const onMove = (ev: PointerEvent) => {
      const next = Math.max(MIN_WIDTH, Math.min(max, initial + (ev.clientX - startX)));
      setColWidths((w) =>
        fits ? { ...w, [colIdx]: next } : Object.fromEntries(preferred.map((_, i) => [i, next])),
      );
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const q = search.trim().toLowerCase();
  visibleRef.current = [];

  return (
    <div
      className="columns"
      data-icon-scale={iconScale}
      style={zoomStyle(iconScale) as React.CSSProperties}
      ref={scroller}
    >
      {columns.map((col, i) => {
        const filtered =
          i === activeIndex && q
            ? col.entries.filter((e) => e.name.toLowerCase().includes(q))
            : col.entries;
        const visible = sortEntries(filtered, sort);
        visibleRef.current[i] = visible;
        const isVirtualCol = col.path.startsWith("cascade://");

        return (
          <div key={col.path + i} className="col-wrap" style={{ width: widths[i] }}>
            <div
              className={
                "column" +
                (i === activeIndex ? " active" : "") +
                (dropTarget === col.path ? " drop-target" : "") +
                (marqueeRect && marqueeColRef.current === i ? " marquee-active" : "")
              }
              onPointerDown={(e) => {
                marqueeColRef.current = i;
                onFocusColumn(i);
                handlePointerDown(e);
              }}
              onClickCapture={handleClickCapture}
              onContextMenu={(e) => onContext(e, null, col.path)}
              onDragOver={(e) => {
                if (isVirtualCol) return;
                e.preventDefault();
                e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                setDropTarget(col.path);
              }}
              onDragLeave={(e) => {
                const rel = e.relatedTarget as Node | null;
                if (rel && e.currentTarget.contains(rel)) return;
                setDropTarget((t) => (t === col.path ? null : t));
              }}
              onDrop={(e) => {
                e.preventDefault();
                setDropTarget(null);
                if (!isVirtualCol) onDropOnPath(col.path, e.ctrlKey, e.dataTransfer, e.shiftKey);
              }}
            >
            {visible.length === 0 && (
              <div className="col-empty">{q ? t("nothingFound") : t("emptyFolder")}</div>
            )}
            <WindowedRows entries={visible} rowHeight={rowHeight} offset={COLUMN_PADDING}>
              {(entry) => {
              const isSelected = col.selectedPaths.includes(entry.path) || col.selected === entry.path;
              const isPrimary = col.selected === entry.path;
              const isCut = cutPaths.has(entry.path);
              const isDropRow = dropTarget === entry.path;

              return (
                <div
                  key={entry.path}
                  draggable
                  data-entry-path={entry.path}
                  className={
                    "row" +
                    (entry.isDir ? "" : " is-file") +
                    (isSelected ? " selected" : "") +
                    (isPrimary ? " primary" : "") +
                    (isCut ? " is-cut" : "") +
                    (isDropRow ? " drop-target" : "")
                  }
                  onClick={(e) =>
                    onSelect(i, entry, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey })
                  }
                  onDoubleClick={() => onOpen(entry)}
                  onContextMenu={(e) => {
                    e.stopPropagation();
                    onContext(e, entry, col.path);
                  }}
                  onDragStart={(e) => onDragStart(e, entry, col)}
                  onDragEnd={() => setDropTarget(null)}
                  onDragOver={(e) => {
                    if (!entry.isDir) return;
                    e.preventDefault();
                    e.stopPropagation();
                    e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                    setDropTarget(entry.path);
                  }}
                  onDragLeave={(e) => {
                    if (!entry.isDir) return;
                    const rel = e.relatedTarget as Node | null;
                    if (rel && e.currentTarget.contains(rel)) return;
                    setDropTarget((t) => (t === entry.path ? null : t));
                  }}
                  onDrop={(e) => {
                    if (!entry.isDir) return;
                    e.preventDefault();
                    e.stopPropagation();
                    setDropTarget(null);
                    onDropOnPath(entry.path, e.ctrlKey, e.dataTransfer, e.shiftKey);
                  }}
                >
                  <FileIcon
                    entry={entry}
                    size={rowIconSize}
                    thumb
                    folderColor={entry.isDir ? folderColors[entry.path] : undefined}
                    cacheBust={cacheBust}
                  />
                  <span className="row-name">{entry.name}</span>
                  {(tagAssignments[entry.path]?.length ?? 0) > 0 && (
                    <span className="tag-dots">
                      {tagAssignments[entry.path].slice(0, 3).map((tid) => {
                        const tag = tagsById[tid];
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
                  {entry.isDir && <ChevronRight size={14} className="chev" />}
                </div>
              );
            }}
            </WindowedRows>
            </div>
            <ResizeHandle
              className="col-resizer"
              onStart={(x) => startResize(i, x)}
              onReset={() =>
                setColWidths((w) =>
                  allFit(preferred, viewWidth) ? { ...w, [i]: DEFAULT_WIDTH } : {},
                )
              }
            />
          </div>
        );
      })}
      {marqueeRect && <div className="marquee-box" style={marqueeRect} />}
    </div>
  );
}
