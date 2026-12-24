import {
  ExternalLink,
  Files,
  Maximize2,
  MoreHorizontal,
  Pin,
  PinOff,
  Play,
  RotateCcw,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { getAssetUrl } from "../api/tauri";
import { useI18n } from "../i18n";
import { DocBlocksView } from "./DocBlocksView";
import { FileIcon } from "./FileIcon";
import { Picture } from "./Picture";
import { ResizeHandle } from "./ResizeHandle";
import type { FilePreview, TagDef } from "../types/files";
import { formatBytes, formatDate } from "../utils/format";

const DEFAULT_WIDTH = 300;

interface Props {
  preview: FilePreview | null;
  pinned: boolean;
  selectedCount: number;
  selectedTotalBytes: number;
  inTrash: boolean;
  folderColor?: string;
  allTags: TagDef[];
  entryTagIds: string[];
  galleryMode?: boolean;
  /** Goes up each time the layout is reset. */
  layoutReset?: number;
  canRotate?: boolean;
  rotating?: boolean;
  cacheBust: number;
  onToggleTag: (tagId: string) => void;
  onRotateLeft?: () => void;
  onMoreActions?: (ev: React.MouseEvent) => void;
  onClose: () => void;
  onQuickLook: () => void;
  onOpen: () => void;
  onOpenWith: () => void;
  onTogglePin: () => void;
  onCopy: () => void;
  onCut: () => void;
  onTrash: () => void;
  onRestore: () => void;
  onDeletePermanently: () => void;
}

export function PreviewPanel({
  preview,
  pinned,
  selectedCount,
  selectedTotalBytes,
  inTrash,
  folderColor,
  allTags,
  entryTagIds,
  galleryMode = false,
  layoutReset = 0,
  canRotate = false,
  rotating = false,
  cacheBust,
  onToggleTag,
  onRotateLeft,
  onMoreActions,
  onClose,
  onQuickLook,
  onOpen,
  onOpenWith,
  onTogglePin,
  onCopy,
  onCut,
  onTrash,
  onRestore,
  onDeletePermanently,
}: Props) {
  const { lang, t, tagLabel, formatFileKind } = useI18n();
  const [width, setWidth] = useState<number>(() => {
    const n = Number(localStorage.getItem("cascade-preview-width"));
    return Number.isFinite(n) && n >= 240 && n <= 720 ? n : DEFAULT_WIDTH;
  });

  const [videoFailed, setVideoFailed] = useState(false);
  const [videoPlaying, setVideoPlaying] = useState(false);
  const [audioPlaying, setAudioPlaying] = useState(false);
  const [audioFailed, setAudioFailed] = useState(false);

  useEffect(() => {
    setVideoFailed(false);
    setVideoPlaying(false);
    setAudioPlaying(false);
    setAudioFailed(false);
  }, [preview?.entry.path, preview?.mediaUrl]);

  useEffect(() => {
    localStorage.setItem("cascade-preview-width", String(width));
  }, [width]);

  // Not on mount: that keeps the saved width.
  const lastReset = useRef(layoutReset);
  useEffect(() => {
    if (lastReset.current === layoutReset) return;
    lastReset.current = layoutReset;
    setWidth(DEFAULT_WIDTH);
  }, [layoutReset]);

  const startResize = (startX: number) => {
    const initial = width;
    const onMove = (ev: PointerEvent) => {
      setWidth(Math.max(240, Math.min(720, initial + (startX - ev.clientX))));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  return (
    <aside className="preview" style={{ width }}>
      <ResizeHandle className="preview-resizer" onStart={startResize} onReset={() => setWidth(DEFAULT_WIDTH)} />
      <div className="preview-head">
        <span>{t("previewTitle")}</span>
        <div>
          <button
            className="icon-btn sm"
            onClick={onQuickLook}
            title={t("quickLookSpace")}
            disabled={!preview || selectedCount > 1}
          >
            <Maximize2 size={13} />
          </button>
          <button className="icon-btn sm" onClick={onClose} title={t("closePanel")}>
            <X size={14} />
          </button>
        </div>
      </div>

      {selectedCount > 1 ? (
        <>
          <div className="preview-body">
            <div className="multi-summary">
              <Files size={56} strokeWidth={1.3} />
              <strong>{t("itemsSelectedCount", { count: selectedCount })}</strong>
              <span>{formatBytes(selectedTotalBytes, lang)}</span>
            </div>
          </div>
          <div className="preview-actions">
            {inTrash ? (
              <>
                <button className="btn primary" onClick={onRestore}>
                  <RotateCcw size={14} /> {t("restoreAction")}
                </button>
                <button className="btn danger" onClick={onDeletePermanently}>
                  <Trash2 size={14} /> {t("deleteAction")}
                </button>
              </>
            ) : (
              <>
                <button className="btn" onClick={onCopy}>{t("copy")}</button>
                <button className="btn" onClick={onCut}>{t("cut")}</button>
                <button className="btn danger" onClick={onTrash} title={t("moveToTrashTitle")}>
                  <Trash2 size={14} />
                </button>
              </>
            )}
          </div>
        </>
      ) : !preview ? (
        <div className="preview-empty">{t("selectItemToPreview")}</div>
      ) : (
        <>
          <div className="preview-body">
            {(() => {
              const ver = `${preview.entry.modified ?? 0}-${preview.entry.size}-${cacheBust}`;
              if (galleryMode) {
                return (
                  <div className="preview-compact-head">
                    <FileIcon
                      entry={preview.entry}
                      size={44}
                      thumb
                      folderColor={folderColor}
                      cacheBust={cacheBust}
                    />
                    <div className="preview-compact-meta">
                      <div className="preview-name compact">{preview.entry.name}</div>
                      <div className="preview-compact-sub">
                        {formatFileKind(preview.entry)}
                        {!preview.entry.isDir ? ` • ${formatBytes(preview.entry.size, lang)}` : ""}
                      </div>
                    </div>
                  </div>
                );
              }
              return (
                <>
                  {preview.entry.category === "image" && (
                    <Picture
                      key={preview.entry.path + ver}
                      className="preview-img"
                      src={getAssetUrl(preview.entry.path, ver)}
                      alt=""
                      onClick={onQuickLook}
                    />
                  )}
                  {preview.entry.category === "psd" && preview.previewImagePath && (
                    <Picture
                      key={preview.previewImagePath + ver}
                      className="preview-img preview-alpha"
                      src={getAssetUrl(preview.previewImagePath, ver)}
                      alt={preview.entry.name}
                      onClick={onQuickLook}
                    />
                  )}
                  {preview.entry.category === "video" &&
                    (videoFailed ? (
                      <div className="preview-video-fallback">
                        {preview.previewImagePath && (
                          <Picture
                            className="preview-img"
                            src={getAssetUrl(preview.previewImagePath, ver)}
                            alt={preview.entry.name}
                            onClick={onQuickLook}
                          />
                        )}
                        <button type="button" className="btn sm" onClick={onOpen}>
                          <ExternalLink size={13} /> {t("openInPlayer")}
                        </button>
                      </div>
                    ) : !videoPlaying ? (
                      preview.previewImagePath ? (
                        <div className="preview-media-poster" onClick={() => setVideoPlaying(true)}>
                          <Picture
                            className="preview-img"
                            src={getAssetUrl(preview.previewImagePath, ver)}
                            alt={preview.entry.name}
                          />
                          <button
                            type="button"
                            className="preview-play-overlay"
                            title={t("playPreview")}
                            aria-label={t("playPreview")}
                          >
                            <Play size={22} fill="currentColor" />
                          </button>
                        </div>
                      ) : (
                        <div className="preview-audio-box">
                          <FileIcon entry={preview.entry} size={64} cacheBust={cacheBust} />
                          <button
                            type="button"
                            className="btn sm primary"
                            onClick={() => setVideoPlaying(true)}
                          >
                            <Play size={13} /> {t("playPreview")}
                          </button>
                        </div>
                      )
                    ) : (
                      <video
                        key={preview.entry.path + ver}
                        className="preview-video"
                        src={preview.mediaUrl ?? getAssetUrl(preview.entry.path, ver)}
                        poster={
                          preview.previewImagePath
                            ? getAssetUrl(preview.previewImagePath, ver)
                            : undefined
                        }
                        controls
                        autoPlay
                        playsInline
                        onError={() => setVideoFailed(true)}
                      />
                    ))}
                  {preview.entry.category === "audio" && (
                    <div className="preview-audio-box">
                      <FileIcon entry={preview.entry} size={64} cacheBust={cacheBust} />
                      {audioFailed ? (
                        <button type="button" className="btn sm" onClick={onOpen}>
                          <ExternalLink size={13} /> {t("openInPlayer")}
                        </button>
                      ) : !audioPlaying ? (
                        <button
                          type="button"
                          className="btn sm primary"
                          onClick={() => setAudioPlaying(true)}
                        >
                          <Play size={13} /> {t("playPreview")}
                        </button>
                      ) : (
                        <audio
                          key={preview.entry.path + ver}
                          className="preview-audio"
                          src={preview.mediaUrl ?? getAssetUrl(preview.entry.path, ver)}
                          controls
                          autoPlay
                          preload="auto"
                          onError={() => setAudioFailed(true)}
                        />
                      )}
                    </div>
                  )}
                  {preview.pdfPreviewPath && (
                    <Picture
                      key={preview.pdfPreviewPath + ver}
                      className="preview-img preview-page"
                      src={getAssetUrl(preview.pdfPreviewPath, ver)}
                      alt=""
                      onClick={onQuickLook}
                    />
                  )}
                  {preview.docBlocks && preview.docBlocks.length > 0 && (
                    <div className="preview-doc" onClick={onQuickLook}>
                      <DocBlocksView blocks={preview.docBlocks} compact />
                    </div>
                  )}
                  {preview.entry.isDir && (
                    <div className="preview-folder">
                      <FileIcon entry={preview.entry} size={72} folderColor={folderColor} />
                      <span>{preview.childCount ?? 0} {preview.childCount === 1 ? t("itemOne") : t("itemMany")}</span>
                    </div>
                  )}
                  {preview.textContent != null && (
                    <pre className="preview-text">{preview.textContent.slice(0, 4000)}</pre>
                  )}
                  {!preview.entry.isDir &&
                    preview.entry.category !== "image" &&
                    preview.entry.category !== "video" &&
                    preview.entry.category !== "audio" &&
                    !(preview.entry.category === "psd" && preview.previewImagePath) &&
                    !preview.pdfPreviewPath &&
                    !(preview.docBlocks && preview.docBlocks.length > 0) &&
                    preview.textContent == null && (
                      <div className="preview-file-icon" onClick={onQuickLook}>
                        <FileIcon entry={preview.entry} size={84} cacheBust={cacheBust} />
                      </div>
                    )}
                  <div className="preview-name">{preview.entry.name}</div>
                </>
              );
            })()}
            <div className="details">
              <div className="details-title">{t("detailsTitle")}</div>
              <dl>
                <dt>{t("detailKind")}</dt>
                <dd>{formatFileKind(preview.entry)}</dd>
                {!preview.entry.isDir && (
                  <>
                    <dt>{t("detailSize")}</dt>
                    <dd>{formatBytes(preview.entry.size, lang)}</dd>
                  </>
                )}
                {preview.pdfPageCount != null && (
                  <>
                    <dt>{t("detailPages")}</dt>
                    <dd>{preview.pdfPageCount}</dd>
                  </>
                )}
                {preview.imageWidth && (
                  <>
                    <dt>{t("detailDimensions")}</dt>
                    <dd>
                      {preview.imageWidth} × {preview.imageHeight} px
                    </dd>
                  </>
                )}
                <dt>{t("detailFormat")}</dt>
                <dd>{preview.mimeGuess}</dd>
                <dt>{t("detailModified")}</dt>
                <dd>{formatDate(preview.entry.modified, lang, t("today"), t("yesterday"))}</dd>
              </dl>
            </div>
            {!inTrash && allTags.length > 0 && (
              <div className="details preview-tags">
                <div className="details-title">{t("sideTags")}</div>
                {entryTagIds.length > 0 && (
                  <div className="preview-tag-chips">
                    {entryTagIds.map((tid) => {
                      const tag = allTags.find((x) => x.id === tid);
                      if (!tag) return null;
                      return (
                        <button
                          key={tid}
                          type="button"
                          className="preview-tag-chip"
                          onClick={() => onToggleTag(tid)}
                          title={t("clickToRemoveTag")}
                        >
                          <span className="tag-dot" style={{ background: tag.color }} />
                          <span>{tagLabel(tag)}</span>
                          <X size={11} />
                        </button>
                      );
                    })}
                  </div>
                )}
                <div className="ctx-swatches">
                  {allTags.map((tag) => {
                    const active = entryTagIds.includes(tag.id);
                    const name = tagLabel(tag);
                    return (
                      <button
                        key={tag.id}
                        type="button"
                        className={"ctx-swatch" + (active ? " active" : "")}
                        style={{ background: tag.color }}
                        title={
                          active
                            ? t("removeTagNamed", { name })
                            : t("addTagNamed", { name })
                        }
                        onClick={() => onToggleTag(tag.id)}
                      />
                    );
                  })}
                </div>
              </div>
            )}
          </div>
          {galleryMode && !inTrash ? (
            <div className="gallery-quick-actions">
              <button
                type="button"
                className="gallery-qa-btn"
                disabled={!canRotate || rotating}
                onClick={onRotateLeft}
                title={t("rotateLeftTitle")}
              >
                <RotateCcw size={16} />
                <span>{rotating ? t("rotating") : t("rotate")}</span>
              </button>
              <button
                type="button"
                className="gallery-qa-btn"
                onClick={onOpen}
                title={t("openDefaultAppTitle")}
              >
                <ExternalLink size={16} />
                <span>{t("open")}</span>
              </button>
              <button
                type="button"
                className="gallery-qa-btn"
                onClick={(ev) => onMoreActions?.(ev)}
                title={t("moreActions")}
              >
                <MoreHorizontal size={16} />
                <span>{t("moreDots")}</span>
              </button>
            </div>
          ) : (
            <div className="preview-actions">
              {inTrash ? (
                <>
                  <button className="btn primary" onClick={onRestore}>
                    <RotateCcw size={14} /> {t("restoreAction")}
                  </button>
                  <button className="btn danger" onClick={onDeletePermanently}>
                    <Trash2 size={14} /> {t("deleteAction")}
                  </button>
                </>
              ) : (
                <>
                  <button className="btn primary" onClick={onOpen}>
                    {t("open")}
                  </button>
                  <button className="btn" onClick={onOpenWith}>
                    {t("openWith")}
                  </button>
                  {preview.entry.isDir && (
                    <button
                      className="btn icon-only"
                      onClick={onTogglePin}
                      title={pinned ? t("unpin") : t("pin")}
                    >
                      {pinned ? <PinOff size={14} /> : <Pin size={14} />}
                    </button>
                  )}
                </>
              )}
            </div>
          )}
        </>
      )}
    </aside>
  );
}
