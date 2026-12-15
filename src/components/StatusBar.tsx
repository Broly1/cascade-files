import { ArrowUpCircle, X } from "lucide-react";
import { useI18n } from "../i18n";
import { formatBytes } from "../utils/format";
import { ZOOM_MAX, ZOOM_MIN, zoomMetrics } from "../utils/zoom";
import type { ClipboardState, FileEntry, SpaceInfo, UpdateInfo } from "../types/files";

interface Props {
  count: number;
  selectedEntries: FileEntry[];
  clipboard: ClipboardState;
  space: SpaceInfo | null;
  availableUpdate?: UpdateInfo | null;
  zoom: number;
  onZoom: (level: number) => void;
  onOpenUpdate?: () => void;
  onDismissUpdate?: () => void;
}

export function StatusBar({
  count,
  selectedEntries,
  clipboard,
  space,
  availableUpdate,
  zoom,
  onZoom,
  onOpenUpdate,
  onDismissUpdate,
}: Props) {
  const { lang, t } = useI18n();
  const selCount = selectedEntries.length;
  const selBytes = selectedEntries.reduce((acc, e) => acc + (e.isDir ? 0 : e.size), 0);
  const clipLabel =
    clipboard.paths.length > 0
      ? clipboard.mode === "cut"
        ? t("cutCount", { count: clipboard.paths.length })
        : t("copiedCount", { count: clipboard.paths.length })
      : null;

  return (
    <footer className="statusbar">
      <span>
        {count} {count === 1 ? t("itemOne") : t("itemMany")}
        {selCount === 1 &&
          ` • ${t("selectedOne")}${selectedEntries[0].isDir ? "" : ` • ${formatBytes(selBytes, lang)}`}`}
        {selCount > 1 &&
          ` • ${t("selectedMany", { count: selCount })} • ${formatBytes(selBytes, lang)}`}
      </span>
      {clipLabel && <span>{clipLabel}</span>}
      <div className="statusbar-right">
        {availableUpdate?.hasUpdate && (
          <div className="update-pill">
            <button
              type="button"
              className="update-pill-btn"
              onClick={onOpenUpdate}
              title={t("updateOpenTitle", { version: availableUpdate.latestVersion })}
            >
              <ArrowUpCircle size={12} />
              <span>{t("updateAvailableShort", { version: availableUpdate.latestVersion })}</span>
            </button>
            <button
              type="button"
              className="update-pill-dismiss"
              onClick={onDismissUpdate}
              title={t("updateDismissTitle")}
              aria-label={t("updateDismissTitle")}
            >
              <X size={11} />
            </button>
          </div>
        )}
        <span>{space ? t("freeSpace", { size: formatBytes(space.availBytes, lang) }) : ""}</span>
        <input
          type="range"
          className="zoom-slider"
          min={ZOOM_MIN}
          max={ZOOM_MAX}
          step={1}
          value={zoom}
          onChange={(e) => onZoom(Number(e.target.value))}
          aria-label={t("iconSize")}
          title={`${t("iconSize")}: ${zoomMetrics(zoom).percent}% (Ctrl + / Ctrl −)`}
        />
      </div>
    </footer>
  );
}
