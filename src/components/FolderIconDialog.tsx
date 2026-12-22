import { useEffect, useRef, useState } from "react";
import { getAssetUrl } from "../api/tauri";
import { useI18n } from "../i18n";
import type { FolderIcon, FolderIconStyle } from "../types/files";
import { cropRect, fitZoom, FolderArt } from "./FolderGlyph";

const PREVIEW_SIZE = 192;
const MAX_ZOOM = 4;
const KEY_STEP = 0.5; // unidades do viewBox (0–24)

const STYLES: { id: FolderIconStyle; key: "iconStyleInside" | "iconStyleShape" | "iconStyleOriginal" }[] = [
  { id: "shape", key: "iconStyleShape" },
  { id: "inside", key: "iconStyleInside" },
  { id: "original", key: "iconStyleOriginal" },
];

const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** Desloca o recorte em unidades do viewBox. */
function pan(icon: FolderIcon, dx: number, dy: number): FolderIcon {
  const rect = cropRect(icon);
  // Folga negativa: a imagem passa do recorte. Positiva: sobra espaço em volta dela.
  const zero = cropRect({ ...icon, x: 0, y: 0 });
  const one = cropRect({ ...icon, x: 1, y: 1 });
  const slackX = one.x - zero.x;
  const slackY = one.y - zero.y;
  return {
    ...icon,
    x: Math.abs(slackX) > 0.001 ? clamp((rect.x + dx - zero.x) / slackX) : icon.x,
    y: Math.abs(slackY) > 0.001 ? clamp((rect.y + dy - zero.y) / slackY) : icon.y,
  };
}

export function FolderIconDialog({
  initial,
  color,
  onCancel,
  onSave,
}: {
  initial: FolderIcon;
  /** Cor personalizada da pasta, se houver. */
  color?: string;
  onCancel: () => void;
  onSave: (icon: FolderIcon) => void;
}) {
  const { t } = useI18n();
  const [icon, setIcon] = useState(initial);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const isCrop = icon.style === "shape";
  const fit = fitZoom(icon);

  useEffect(() => {
    const img = new Image();
    img.onload = () => {
      if (!img.naturalWidth || !img.naturalHeight) return;
      setIcon((cur) => ({ ...cur, aspect: img.naturalWidth / img.naturalHeight }));
    };
    img.src = getAssetUrl(initial.image);
    return () => {
      img.onload = null;
    };
  }, [initial.image]);

  return (
    <div className="dlg-backdrop" onMouseDown={onCancel}>
      <div className="dlg" onMouseDown={(e) => e.stopPropagation()}>
        <h3>{t("folderIconStyleTitle")}</h3>
        <div className="icon-styles">
          {STYLES.map((st) => (
            <button
              key={st.id}
              type="button"
              className={"icon-style" + (icon.style === st.id ? " active" : "")}
              aria-pressed={icon.style === st.id}
              onClick={() => setIcon({ ...icon, style: st.id })}
            >
              <FolderArt icon={{ ...icon, style: st.id }} size={44} color={color} />
              <span>{t(st.key)}</span>
            </button>
          ))}
        </div>
        <div
          className={"icon-preview" + (isCrop ? " draggable" : "")}
          tabIndex={isCrop ? 0 : -1}
          aria-label={isCrop ? t("iconCropHint") : undefined}
          onPointerDown={(e) => {
            if (!isCrop) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            drag.current = { x: e.clientX, y: e.clientY };
          }}
          onPointerMove={(e) => {
            const from = drag.current;
            if (!from) return;
            const unit = 24 / PREVIEW_SIZE;
            const dx = (e.clientX - from.x) * unit;
            const dy = (e.clientY - from.y) * unit;
            drag.current = { x: e.clientX, y: e.clientY };
            setIcon((cur) => pan(cur, dx, dy));
          }}
          onPointerUp={() => (drag.current = null)}
          onPointerCancel={() => (drag.current = null)}
          onKeyDown={(e) => {
            const moves: Record<string, [number, number]> = {
              ArrowLeft: [-KEY_STEP, 0],
              ArrowRight: [KEY_STEP, 0],
              ArrowUp: [0, -KEY_STEP],
              ArrowDown: [0, KEY_STEP],
            };
            const move = isCrop ? moves[e.key] : undefined;
            if (!move) return;
            e.preventDefault();
            setIcon((cur) => pan(cur, ...move));
          }}
        >
          <FolderArt icon={icon} size={PREVIEW_SIZE} color={color} ghost />
        </div>
        {isCrop && (
          <>
            <p className="dlg-desc icon-hint">{t("iconCropHint")}</p>
            <label className="icon-zoom">
              <span>{t("iconZoom")}</span>
              <input
                type="range"
                min={fit * 0.6}
                max={MAX_ZOOM}
                step={0.01}
                value={icon.zoom}
                onChange={(e) => setIcon({ ...icon, zoom: Number(e.target.value) })}
              />
              <button
                type="button"
                className="btn sm"
                onClick={() => setIcon({ ...icon, zoom: fit, x: 0.5, y: 0.5 })}
              >
                {t("iconFit")}
              </button>
            </label>
          </>
        )}
        <div className="dlg-actions">
          <button className="btn" onClick={onCancel}>
            {t("cancel")}
          </button>
          <button className="btn primary" autoFocus onClick={() => onSave(icon)}>
            {t("applyAction")}
          </button>
        </div>
      </div>
    </div>
  );
}
