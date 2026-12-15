/**
 * Icon zoom, Dolphin-style: one level drives icon size, row height and grid
 * tile size in every view. Changed with Ctrl +/-, Ctrl+wheel, Ctrl+0 (reset)
 * and the status bar slider.
 */
export const ZOOM_MIN = 0;
export const ZOOM_MAX = 7;
export const ZOOM_DEFAULT = 2;

/** Icon size (px) in the columns and list views. */
const ROW_ICON = [14, 16, 18, 22, 26, 32, 40, 48];
/** Thumbnail box (px) in the icon grid. */
const GRID_BOX = [48, 58, 74, 94, 118, 148, 184, 224];

export interface ZoomMetrics {
  rowIcon: number;
  columnsRowHeight: number;
  listRowHeight: number;
  gridBox: number;
  gridImage: number;
  gridFileIcon: number;
  gridColumnMin: number;
  /** Relative to the default level, for labels. */
  percent: number;
}

export function clampZoom(level: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(level)));
}

export function zoomMetrics(level: number): ZoomMetrics {
  const z = clampZoom(level);
  const rowIcon = ROW_ICON[z];
  const gridBox = GRID_BOX[z];
  return {
    rowIcon,
    columnsRowHeight: Math.max(24, rowIcon + 12),
    listRowHeight: Math.max(28, rowIcon + 14),
    gridBox,
    gridImage: gridBox - 6,
    gridFileIcon: Math.round(gridBox * 0.65),
    gridColumnMin: Math.round(gridBox * 1.2 + 28),
    percent: Math.round((gridBox / GRID_BOX[ZOOM_DEFAULT]) * 100),
  };
}

/** CSS variables consumed by the `[data-icon-scale]` rules in App.css. */
export function zoomStyle(level: number): Record<string, string> {
  const m = zoomMetrics(level);
  return {
    "--zoom-row-h": `${m.columnsRowHeight}px`,
    "--zoom-list-row-h": `${m.listRowHeight}px`,
    "--zoom-grid-box": `${m.gridBox}px`,
    "--zoom-grid-col": `${m.gridColumnMin}px`,
  };
}

/** Reads the saved level, migrating the old 4-step "cascade-icon-scale". */
export function readStoredZoom(): number {
  const raw = localStorage.getItem("cascade-zoom");
  if (raw !== null) {
    const n = Number(raw);
    if (Number.isFinite(n)) return clampZoom(n);
  }
  const old = Number(localStorage.getItem("cascade-icon-scale"));
  if (localStorage.getItem("cascade-icon-scale") !== null && Number.isFinite(old) && old >= 0 && old <= 3) {
    return old + 1;
  }
  return ZOOM_DEFAULT;
}
