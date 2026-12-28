import { ChevronLeft, ChevronRight, ExternalLink, Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { getAssetUrl, getEntryUrl } from "../api/tauri";
import { useWindowed } from "../hooks/useWindowed";
import { useI18n } from "../i18n";
import type {
  ColumnData,
  FileEntry,
  FilePreview,
  SelectModifiers,
  TagDef,
} from "../types/files";
import { DocBlocksView } from "./DocBlocksView";
import { FileIcon } from "./FileIcon";
import { Picture } from "./Picture";

/** O mesmo que .gallery-tile e .gallery-strip em App.css. */
const TILE_WIDTH = 74;
const TILE_GAP = 8;
const TILES = { pitch: TILE_WIDTH + TILE_GAP, perLine: 1, offset: 14 };

/** O lugar dos itens que não estão na tela. O espaço até o vizinho já conta nele. */
const TileSpace = ({ width }: { width: number }) => (
  <div style={{ width: width - TILE_GAP, flexShrink: 0 }} />
);

interface Props {
  entries: FileEntry[];
  column: ColumnData;
  preview: FilePreview | null;
  searching: boolean;
  cutPaths: Set<string>;
  folderColors: Record<string, string>;
  tagsById: Record<string, TagDef>;
  tagAssignments: Record<string, string[]>;
  cacheBust: number;
  onSelect: (entry: FileEntry, mods?: SelectModifiers) => void;
  onOpen: (entry: FileEntry) => void;
  onContext: (e: React.MouseEvent, entry: FileEntry | null, columnPath: string) => void;
  onQuickLook: () => void;
  onDragStart: (e: React.DragEvent, entry: FileEntry, col: ColumnData) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
  onStep: (delta: number) => void;
}

export function GalleryView(p: Props) {
  const { t } = useI18n();
  const stripRef = useRef<HTMLDivElement>(null);
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const [mediaPlaying, setMediaPlaying] = useState(false);
  const [mediaFailed, setMediaFailed] = useState(false);
  const isVirtualCol = p.column.path.startsWith("cascade://");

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

  const selected =
    p.entries.find((e) => e.path === p.column.selected) ?? p.entries[0] ?? null;
  const tiles = useWindowed(() => stripRef.current, { count: p.entries.length, ...TILES }, true);
  const activePreview =
    p.preview && selected && p.preview.entry.path === selected.path ? p.preview : null;

  useEffect(() => {
    setMediaPlaying(false);
    setMediaFailed(false);
    if (!selected || !stripRef.current) return;
    const strip = stripRef.current;
    const index = p.entries.indexOf(selected);
    const middle = TILES.offset + index * TILES.pitch + TILE_WIDTH / 2;
    const left = Math.max(0, middle - strip.clientWidth / 2);
    // Muito longe, a animação passaria por milhares de itens.
    const far = Math.abs(left - strip.scrollLeft) > 5 * strip.clientWidth;
    strip.scrollTo({ left, behavior: far ? "auto" : "smooth" });
  }, [selected?.path]);

  const ver = selected
    ? `${selected.modified ?? 0}-${selected.size}-${p.cacheBust}`
    : String(p.cacheBust);

  const isAlphaImage =
    !!selected &&
    selected.category === "image" &&
    ["png", "webp", "svg", "gif", "ico"].includes(selected.extension?.toLowerCase() ?? "");

  return (
    <div
      className={"gallery-view" + (dropTarget === p.column.path ? " drop-target" : "")}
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
      <div className="gallery-stage">
        {p.entries.length > 1 && (
          <button
            type="button"
            className="ql-nav left"
            onClick={() => p.onStep(-1)}
            title={t("prevArrow")}
          >
            <ChevronLeft size={18} />
          </button>
        )}

        {!selected ? (
          <div className="col-empty">{p.searching ? t("nothingFound") : t("emptyFolder")}</div>
        ) : selected.category === "image" ? (
          <Picture
            key={selected.path + ver}
            src={getEntryUrl(selected, ver)}
            alt={selected.name}
            className={"gallery-media" + (isAlphaImage ? " preview-alpha" : "")}
            onClick={p.onQuickLook}
            onDoubleClick={() => p.onOpen(selected)}
          />
        ) : selected.category === "psd" && activePreview?.previewImagePath ? (
          <Picture
            src={getAssetUrl(activePreview.previewImagePath, ver)}
            alt={selected.name}
            className="gallery-media preview-alpha"
            onClick={p.onQuickLook}
          />
        ) : selected.category === "video" ? (
          mediaFailed ? (
            <div className="gallery-fallback">
              {activePreview?.previewImagePath && (
                <Picture
                  src={getAssetUrl(activePreview.previewImagePath, ver)}
                  alt={selected.name}
                  className="gallery-media"
                  onClick={p.onQuickLook}
                />
              )}
              <button type="button" className="btn sm" onClick={() => p.onOpen(selected)}>
                <ExternalLink size={13} /> {t("openInPlayer")}
              </button>
            </div>
          ) : !mediaPlaying ? (
            activePreview?.previewImagePath ? (
              <div className="gallery-video-poster" onClick={() => setMediaPlaying(true)}>
                <Picture
                  src={getAssetUrl(activePreview.previewImagePath, ver)}
                  alt={selected.name}
                  className="gallery-media"
                />
                <button
                  type="button"
                  className="preview-play-overlay"
                  title={t("playPreview")}
                  aria-label={t("playPreview")}
                >
                  <Play size={26} fill="currentColor" />
                </button>
              </div>
            ) : (
              <div className="gallery-fallback">
                <FileIcon entry={selected} size={96} cacheBust={p.cacheBust} />
                <button
                  type="button"
                  className="btn sm primary"
                  onClick={() => setMediaPlaying(true)}
                >
                  <Play size={13} /> {t("playPreview")}
                </button>
              </div>
            )
          ) : (
            <video
              key={selected.path + ver}
              src={activePreview?.mediaUrl ?? getEntryUrl(selected, ver)}
              poster={
                activePreview?.previewImagePath
                  ? getAssetUrl(activePreview.previewImagePath, ver)
                  : undefined
              }
              controls
              autoPlay
              playsInline
              className="gallery-media"
              onError={() => setMediaFailed(true)}
            />
          )
        ) : selected.category === "audio" ? (
          <div className="gallery-fallback">
            <FileIcon entry={selected} size={96} cacheBust={p.cacheBust} />
            {mediaFailed ? (
              <button type="button" className="btn sm" onClick={() => p.onOpen(selected)}>
                <ExternalLink size={13} /> {t("openInPlayer")}
              </button>
            ) : !mediaPlaying ? (
              <button
                type="button"
                className="btn sm primary"
                onClick={() => setMediaPlaying(true)}
              >
                <Play size={13} /> {t("playPreview")}
              </button>
            ) : (
              <audio
                key={selected.path + ver}
                src={activePreview?.mediaUrl ?? getEntryUrl(selected, ver)}
                controls
                autoPlay
                preload="auto"
                onError={() => setMediaFailed(true)}
              />
            )}
          </div>
        ) : activePreview?.pdfPreviewPath ? (
          <Picture
            src={getAssetUrl(activePreview.pdfPreviewPath, ver)}
            alt={selected.name}
            className="gallery-media preview-page"
            onClick={p.onQuickLook}
          />
        ) : activePreview?.docBlocks && activePreview.docBlocks.length > 0 ? (
          <div className="gallery-doc" onClick={p.onQuickLook}>
            <DocBlocksView blocks={activePreview.docBlocks} />
          </div>
        ) : activePreview?.textContent != null ? (
          <pre className="gallery-text" onClick={p.onQuickLook}>
            {activePreview.textContent.slice(0, 6000)}
          </pre>
        ) : selected.isDir ? (
          <div className="gallery-fallback" onDoubleClick={() => p.onOpen(selected)}>
            <FileIcon entry={selected} size={112} folderColor={p.folderColors[selected.path]} />
            <span>{selected.name}</span>
          </div>
        ) : (
          <div className="gallery-fallback" onClick={p.onQuickLook}>
            <FileIcon entry={selected} size={104} cacheBust={p.cacheBust} />
            <span>{selected.name}</span>
          </div>
        )}

        {p.entries.length > 1 && (
          <button
            type="button"
            className="ql-nav right"
            onClick={() => p.onStep(1)}
            title={t("nextArrow")}
          >
            <ChevronRight size={18} />
          </button>
        )}
      </div>

      <div className="gallery-strip" ref={stripRef}>
        {tiles.before > 0 && <TileSpace width={tiles.before} />}
        {p.entries.slice(tiles.start, tiles.end).map((e) => {
          const isSel =
            p.column.selectedPaths.includes(e.path) || selected?.path === e.path;
          const isCut = p.cutPaths.has(e.path);
          const isDrop = dropTarget === e.path;
          const tagIds = p.tagAssignments[e.path] ?? [];
          return (
            <div
              key={e.path}
              draggable
              className={
                "gallery-tile" +
                (isSel ? " selected" : "") +
                (isCut ? " is-cut" : "") +
                (isDrop ? " drop-target" : "")
              }
              title={e.name}
              onClick={(ev) =>
                p.onSelect(e, { ctrl: ev.ctrlKey || ev.metaKey, shift: ev.shiftKey })
              }
              onDoubleClick={() => p.onOpen(e)}
              onContextMenu={(ev) => {
                ev.stopPropagation();
                p.onContext(ev, e, p.column.path);
              }}
              onDragStart={(ev) => p.onDragStart(ev, e, p.column)}
              onDragEnd={() => setDropTarget(null)}
              onDragOver={(ev) => {
                if (!e.isDir) return;
                ev.preventDefault();
                ev.stopPropagation();
                ev.dataTransfer.dropEffect = ev.ctrlKey ? "copy" : "move";
                setDropTarget(e.path);
              }}
              onDragLeave={(ev) => {
                if (!e.isDir) return;
                const rel = ev.relatedTarget as Node | null;
                if (rel && ev.currentTarget.contains(rel)) return;
                setDropTarget((t) => (t === e.path ? null : t));
              }}
              onDrop={(ev) => {
                if (!e.isDir) return;
                ev.preventDefault();
                ev.stopPropagation();
                setDropTarget(null);
                p.onDropOnPath(e.path, ev.ctrlKey, ev.dataTransfer, ev.shiftKey);
              }}
            >
              <div className="gallery-tile-thumb">
                <FileIcon
                  entry={e}
                  size={48}
                  thumb
                  folderColor={e.isDir ? p.folderColors[e.path] : undefined}
                  cacheBust={p.cacheBust}
                />
                {tagIds.length > 0 && (
                  <span className="tag-dots gallery-tile-tags">
                    {tagIds.slice(0, 3).map((tid) => {
                      const t = p.tagsById[tid];
                      return t ? (
                        <span
                          key={tid}
                          className="tag-dot"
                          style={{ background: t.color }}
                        />
                      ) : null;
                    })}
                  </span>
                )}
              </div>
              <span className="gallery-tile-name">{e.name}</span>
            </div>
          );
        })}
        {tiles.after > 0 && <TileSpace width={tiles.after} />}
      </div>
    </div>
  );
}
