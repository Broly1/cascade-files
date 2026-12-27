import { ChevronLeft, ChevronRight, Minus, Plus, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api, getAssetUrl, getEntryUrl } from "../api/tauri";
import { useI18n } from "../i18n";
import { DocBlocksView } from "./DocBlocksView";
import type { FilePreview } from "../types/files";
import { formatBytes, formatDate } from "../utils/format";
import { FileIcon } from "./FileIcon";
import { Picture } from "./Picture";

interface Props {
  preview: FilePreview;
  cacheBust: number;
  canPrev: boolean;
  canNext: boolean;
  onPrev: () => void;
  onNext: () => void;
  onClose: () => void;
  onOpen: () => void;
  onOpenWith: () => void;
}

export function QuickLookModal({
  preview,
  cacheBust,
  canPrev,
  canNext,
  onPrev,
  onNext,
  onClose,
  onOpen,
  onOpenWith,
}: Props) {
  const { lang, t, formatFileKind } = useI18n();
  const [zoomScale, setZoomScale] = useState<number | null>(null);
  const [pdfPage, setPdfPage] = useState(1);
  const [pdfImgPath, setPdfImgPath] = useState<string | null>(null);
  const [pdfLoading, setPdfLoading] = useState(false);
  const [pdfError, setPdfError] = useState<string | null>(null);
  const e = preview.entry;
  const ver = `${e.modified ?? 0}-${e.size}-${cacheBust}`;
  const url = getEntryUrl(e, ver);
  const isImage = e.category === "image";
  const isPsd = e.category === "psd" && !!preview.previewImagePath;
  const isPdf = e.category === "pdf";
  const pageCount = preview.pdfPageCount ?? 1;
  const zoomable = isImage || isPsd || (isPdf && !!pdfImgPath);

  useEffect(() => {
    setZoomScale(null);
    setPdfPage(1);
    setPdfImgPath(null);
    setPdfError(null);
  }, [e.path]);

  useEffect(() => {
    if (!isPdf) return;
    let cancelled = false;
    setPdfLoading(true);
    setPdfError(null);
    api
      .renderPdfPage(e.path, pdfPage, 1800)
      .then((p) => {
        if (!cancelled) setPdfImgPath(p);
      })
      .catch((err) => {
        if (!cancelled) setPdfError(String(err));
      })
      .finally(() => {
        if (!cancelled) setPdfLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [isPdf, e.path, pdfPage]);

  useEffect(() => {
    if (!isPdf) return;
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "PageDown") {
        ev.preventDefault();
        setPdfPage((p) => Math.min(pageCount, p + 1));
      } else if (ev.key === "PageUp") {
        ev.preventDefault();
        setPdfPage((p) => Math.max(1, p - 1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isPdf, pageCount]);

  useEffect(() => {
    if (!zoomable) return;
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "+" || ev.key === "=") {
        ev.preventDefault();
        setZoomScale((s) => Math.min(4, Number(((s ?? 1) + 0.25).toFixed(2))));
      } else if (ev.key === "-") {
        ev.preventDefault();
        setZoomScale((s) => Math.max(0.5, Number(((s ?? 1) - 0.25).toFixed(2))));
      } else if (ev.key === "0") {
        ev.preventDefault();
        setZoomScale(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [zoomable]);

  const meta = [
    formatFileKind(e),
    e.isDir
      ? `${preview.childCount ?? 0} ${preview.childCount === 1 ? t("itemOne") : t("itemMany")}`
      : formatBytes(e.size, lang),
    preview.imageWidth ? `${preview.imageWidth} × ${preview.imageHeight} px` : null,
    formatDate(e.modified, lang, t("today"), t("yesterday")),
  ]
    .filter(Boolean)
    .join(" • ");

  return (
    <div className="ql-backdrop" onMouseDown={onClose}>
      <div className="ql-window" onMouseDown={(ev) => ev.stopPropagation()}>
        <div className="ql-head">
          <div className="ql-title">
            <strong>{e.name}</strong>
            <span>{meta}</span>
          </div>
          <div className="ql-actions">
            {isPdf && pageCount > 1 && (
              <div className="ql-pdf-pager">
                <button
                  className="icon-btn sm"
                  title={t("prevPageTitle")}
                  disabled={pdfPage <= 1}
                  onClick={() => setPdfPage((p) => Math.max(1, p - 1))}
                >
                  <ChevronLeft size={14} />
                </button>
                <span>
                  {pdfPage} / {pageCount}
                </span>
                <button
                  className="icon-btn sm"
                  title={t("nextPageTitle")}
                  disabled={pdfPage >= pageCount}
                  onClick={() => setPdfPage((p) => Math.min(pageCount, p + 1))}
                >
                  <ChevronRight size={14} />
                </button>
              </div>
            )}
            {zoomable && (
              <div className="ql-zoom">
                <button
                  className="icon-btn sm"
                  title={t("zoomOutTitle")}
                  onClick={() =>
                    setZoomScale((s) => Math.max(0.5, Number(((s ?? 1) - 0.25).toFixed(2))))
                  }
                >
                  <Minus size={13} />
                </button>
                <button
                  className="ql-zoom-label"
                  title={t("zoomFitToggleTitle")}
                  onClick={() => setZoomScale((s) => (s == null ? 1 : null))}
                >
                  {zoomScale == null ? t("fitLabel") : `${Math.round(zoomScale * 100)}%`}
                </button>
                <button
                  className="icon-btn sm"
                  title={t("zoomInTitle")}
                  onClick={() =>
                    setZoomScale((s) => Math.min(4, Number(((s ?? 1) + 0.25).toFixed(2))))
                  }
                >
                  <Plus size={13} />
                </button>
              </div>
            )}
            <button className="btn" onClick={onOpen}>
              {t("open")}
            </button>
            <button className="btn" onClick={onOpenWith}>
              {t("openWith")}
            </button>
            <button className="icon-btn" onClick={onClose} title={t("closeEscTitle")}>
              <X size={16} />
            </button>
          </div>
        </div>
        <div className={"ql-content" + (zoomScale != null ? " zoomed" : "")}>
          {canPrev && (
            <button className="ql-nav left" onClick={onPrev} title={t("prevQuickLook")}>
              <ChevronLeft size={22} />
            </button>
          )}
          {canNext && (
            <button className="ql-nav right" onClick={onNext} title={t("nextQuickLook")}>
              <ChevronRight size={22} />
            </button>
          )}
          {preview.docBlocks && preview.docBlocks.length > 0 ? (
            <div className="ql-doc-wrap">
              <div className="ql-doc-sheet">
                <DocBlocksView blocks={preview.docBlocks} />
                {preview.docTruncated && (
                  <div className="ql-trunc">{t("docTruncated")}</div>
                )}
              </div>
            </div>
          ) : preview.textContent != null ? (
            <pre className="ql-text">
              {preview.textContent.split("\n").map((line, i) => (
                <div key={i}>
                  <span className="ln">{i + 1}</span>
                  {line}
                </div>
              ))}
              {preview.textTruncated && <div className="ql-trunc">{t("fileTruncated")}</div>}
            </pre>
          ) : (
            <div className="ql-stage">
              {isImage || isPsd ? (
                <Picture
                  src={isPsd ? getAssetUrl(preview.previewImagePath!, ver) : url}
                  alt={e.name}
                  className={
                    (isPsd ? "preview-alpha " : "") + (zoomScale != null ? "zoom" : "")
                  }
                  style={
                    zoomScale != null
                      ? { transform: `scale(${zoomScale})`, transformOrigin: "top left" }
                      : undefined
                  }
                  onClick={() => setZoomScale((s) => (s == null ? 1 : null))}
                />
              ) : isPdf ? (
                pdfImgPath ? (
                  <Picture
                    src={getAssetUrl(pdfImgPath, ver)}
                    alt={t("pdfPageAlt", { name: e.name, page: pdfPage })}
                    className={
                      "ql-pdf-page" +
                      (zoomScale != null ? " zoom" : "") +
                      (pdfLoading ? " loading" : "")
                    }
                    style={
                      zoomScale != null
                        ? { transform: `scale(${zoomScale})`, transformOrigin: "top left" }
                        : undefined
                    }
                    onClick={() => setZoomScale((s) => (s == null ? 1 : null))}
                  />
                ) : (
                  <div className="ql-loading">
                    {pdfError ? t("pdfRenderError") : t("pdfRendering")}
                  </div>
                )
              ) : e.category === "video" ? (
                <video
                  key={e.path}
                  src={preview.mediaUrl ?? url}
                  poster={preview.previewImagePath ? getAssetUrl(preview.previewImagePath, ver) : undefined}
                  controls
                  autoPlay
                  className="ql-media"
                />
              ) : e.category === "audio" ? (
                <audio key={e.path} src={preview.mediaUrl ?? url} controls autoPlay />
              ) : (
                <div className="ql-generic">
                  <FileIcon entry={e} size={96} />
                  <p>{e.name}</p>
                </div>
              )}
            </div>
          )}
        </div>
        <div className="ql-foot">
          {t("quickLookFooter")}
        </div>
      </div>
    </div>
  );
}
