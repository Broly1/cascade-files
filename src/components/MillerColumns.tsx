import { ChevronRight } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useMarqueeSelection } from "../hooks/useMarqueeSelection";
import { useI18n } from "../i18n";
import type { ColumnData, FileEntry, SelectModifiers, SortState, TagDef } from "../types/files";
import { sortEntries } from "../utils/format";
import { zoomMetrics, zoomStyle } from "../utils/zoom";
import { FileIcon } from "./FileIcon";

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
  onSelect: (colIndex: number, entry: FileEntry, mods?: SelectModifiers) => void;
  onSelectPaths: (colIndex: number, paths: string[]) => void;
  onOpen: (entry: FileEntry) => void;
  onContext: (e: React.MouseEvent, entry: FileEntry | null, columnPath: string) => void;
  onFocusColumn: (colIndex: number) => void;
  onDragStart: (e: React.DragEvent, entry: FileEntry, col: ColumnData) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
}

const DEFAULT_WIDTH = 250;
const MIN_WIDTH = 160;
const MAX_WIDTH = 520;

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
  const prevWidthRef = useRef(0);
  columnsRef.current = columns;
  activeIndexRef.current = activeIndex;

  const [colWidths, setColWidths] = useState<Record<number, number>>({});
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
    const activeColEl = activeWrapEl?.querySelector<HTMLElement>(".column") ?? undefined;
    const selectedRow =
      activeColEl?.querySelector<HTMLElement>(".row.selected.primary") ??
      activeColEl?.querySelector<HTMLElement>(".row.selected");
    if (activeColEl && selectedRow) {
      const colRect = activeColEl.getBoundingClientRect();
      const rowRect = selectedRow.getBoundingClientRect();
      const rowTop = activeColEl.scrollTop + (rowRect.top - colRect.top) - activeColEl.clientTop;
      const rowBottom = rowTop + rowRect.height;
      const pad = 4;
      if (rowTop < activeColEl.scrollTop + pad) {
        activeColEl.scrollTop = Math.max(0, rowTop - pad);
      } else if (rowBottom > activeColEl.scrollTop + activeColEl.clientHeight - pad) {
        activeColEl.scrollTop = rowBottom - activeColEl.clientHeight + pad;
      }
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

  useEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    prevWidthRef.current = el.clientWidth;

    const observer = new ResizeObserver(() => {
      const prevWidth = prevWidthRef.current;
      const nextWidth = el.clientWidth;
      prevWidthRef.current = nextWidth;
      if (nextWidth >= prevWidth || prevWidth === 0) return;

      const cols = columnsRef.current;
      const ai = activeIndexRef.current;
      const targetIdx = ai + 1 < cols.length ? ai + 1 : ai;
      const targetCol = el.children[targetIdx] as HTMLElement | undefined;
      if (!targetCol) return;

      const cRect = el.getBoundingClientRect();
      const tRect = targetCol.getBoundingClientRect();
      const currentLeft = el.scrollLeft;
      const colLeft = currentLeft + (tRect.left - cRect.left) - el.clientLeft;
      const colRight = currentLeft + (tRect.right - cRect.left) - el.clientLeft;

      const wasVisible =
        colLeft >= currentLeft - 0.5 && colRight <= currentLeft + prevWidth + 0.5;
      if (!wasVisible) return;

      if (colRight > currentLeft + nextWidth + 0.5) {
        const maxScroll = Math.max(0, el.scrollWidth - nextWidth);
        const clamped = Math.max(
          0,
          Math.min(maxScroll, Math.min(colLeft, colRight - nextWidth)),
        );
        if (Math.abs(clamped - currentLeft) > 0.5) {
          el.scrollTo({ left: clamped, behavior: "auto" });
        }
      }
    });

    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const startResize = (colIdx: number, startX: number) => {
    const initial = colWidths[colIdx] ?? DEFAULT_WIDTH;
    const onMove = (ev: PointerEvent) => {
      const next = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, initial + (ev.clientX - startX)));
      setColWidths((w) => ({ ...w, [colIdx]: next }));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const q = search.trim().toLowerCase();
  const rowIconSize = zoomMetrics(iconScale).rowIcon;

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
        const width = colWidths[i] ?? DEFAULT_WIDTH;
        const isVirtualCol = col.path.startsWith("cascade://");

        return (
          <div key={col.path + i} className="col-wrap" style={{ width }}>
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
            {visible.map((entry) => {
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
            })}
            </div>
            <div
              className="col-resizer"
              title="Arraste para redimensionar (duplo clique reseta)"
              onMouseDown={(e) => {
                e.stopPropagation();
                // Sem isto, arrastar seleciona o texto da prévia.
                e.preventDefault();
              }}
              onPointerDown={(e) => {
                e.stopPropagation();
                startResize(i, e.clientX);
              }}
              onDoubleClick={(e) => {
                e.stopPropagation();
                setColWidths((w) => ({ ...w, [i]: DEFAULT_WIDTH }));
              }}
            />
          </div>
        );
      })}
      {marqueeRect && <div className="marquee-box" style={marqueeRect} />}
    </div>
  );
}
