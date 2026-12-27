import {
  AppWindow,
  Archive,
  Clock,
  Download,
  File,
  FileCode,
  FileSpreadsheet,
  FileText,
  Film,
  Folder,
  Home,
  Image as ImageIcon,
  Music,
  Package,
  Presentation,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api, getAssetUrl, getEntryUrl } from "../api/tauri";
import type { FileEntry } from "../types/files";
import { SystemIcon, placeIconName, systemIconUrl, useSystemIcons } from "../utils/systemIcons";
import { useThemeFileIcon } from "../utils/iconCache";
import { FolderGlyph } from "./FolderGlyph";

const MAX_DIRECT_THUMB_BYTES = 512 * 1024;
const MAX_CACHED_THUMB_BYTES = 60 * 1024 * 1024;
const MAX_THUMB_CONCURRENCY = 4;

const thumbCache = new Map<string, string>();
const thumbInFlight = new Map<string, Promise<string | null>>();
const thumbQueue: Array<() => void> = [];
let activeThumbs = 0;

/** Esquece as miniaturas em memória: a Limpeza apagou as do disco. */
export function clearThumbCache() {
  thumbCache.clear();
}

function pumpThumbQueue() {
  while (activeThumbs < MAX_THUMB_CONCURRENCY && thumbQueue.length > 0) {
    const next = thumbQueue.shift();
    if (next) next();
  }
}

function fetchThumbCached(path: string, maxDim: number, cacheKey: string): Promise<string | null> {
  const hit = thumbCache.get(cacheKey);
  if (hit) return Promise.resolve(hit);
  const existing = thumbInFlight.get(cacheKey);
  if (existing) return existing;

  const p = new Promise<string | null>((resolve) => {
    const start = () => {
      activeThumbs++;
      api
        .getImageThumbnail(path, maxDim)
        .then((out) => {
          if (thumbCache.size >= 500) {
            const firstKey = thumbCache.keys().next().value;
            if (firstKey) thumbCache.delete(firstKey);
          }
          thumbCache.set(cacheKey, out);
          resolve(out);
        })
        .catch(() => resolve(null))
        .finally(() => {
          activeThumbs = Math.max(0, activeThumbs - 1);
          thumbInFlight.delete(cacheKey);
          pumpThumbQueue();
        });
    };
    thumbQueue.push(start);
    pumpThumbQueue();
  });

  thumbInFlight.set(cacheKey, p);
  return p;
}

export function PlaceIcon({ name, size = 16 }: { name: string; size?: number }) {
  const map: Record<string, typeof Home> = {
    home: Home,
    clock: Clock,
    "file-text": FileText,
    download: Download,
    image: ImageIcon,
    music: Music,
    film: Film,
    trash: Trash2,
  };
  const Icon = map[name] ?? Folder;
  return <Icon size={size} strokeWidth={1.8} />;
}

/** Sidebar place icon: the icon theme's, else Cascade's line icon. */
export function ThemedPlaceIcon({
  placeId,
  icon,
  size = 16,
}: {
  placeId: string;
  icon: string;
  size?: number;
}) {
  return (
    <SystemIcon
      name={placeIconName(placeId)}
      size={size}
      fallback={<PlaceIcon name={icon} size={size} />}
    />
  );
}

export function FileIcon({
  entry,
  size = 18,
  thumb = false,
  folderColor,
  cacheBust,
}: {
  entry: FileEntry;
  size?: number;
  thumb?: boolean;
  folderColor?: string;
  cacheBust?: string | number;
}) {
  const [thumbFailed, setThumbFailed] = useState(false);
  const [themeFailed, setThemeFailed] = useState(false);

  const isRasterThumbCandidate =
    thumb && entry.category === "image" && entry.extension !== "svg" && !thumbFailed;
  const needsCachedThumb =
    isRasterThumbCandidate &&
    entry.size > MAX_DIRECT_THUMB_BYTES &&
    entry.size <= MAX_CACHED_THUMB_BYTES;
  const thumbDim = size >= 48 ? 192 : 96;
  const ver = `${entry.modified ?? 0}-${entry.size}${cacheBust ? `-${cacheBust}` : ""}`;
  const cacheKey = `${entry.path}|${ver}|${thumbDim}`;
  const [cachedThumbPath, setCachedThumbPath] = useState<string | null>(() =>
    needsCachedThumb ? (thumbCache.get(cacheKey) ?? null) : null,
  );

  useEffect(() => {
    setThumbFailed(false);
    setThemeFailed(false);
  }, [entry.path, entry.modified, entry.size, cacheBust]);

  useEffect(() => {
    if (!needsCachedThumb) {
      setCachedThumbPath(null);
      return;
    }
    const hit = thumbCache.get(cacheKey);
    if (hit) {
      setCachedThumbPath(hit);
      return;
    }
    let alive = true;
    setCachedThumbPath(null);
    void fetchThumbCached(entry.path, thumbDim, cacheKey).then((res) => {
      if (alive && res) setCachedThumbPath(res);
    });
    return () => {
      alive = false;
    };
  }, [needsCachedThumb, entry.path, thumbDim, cacheKey]);

  const directThumb = isRasterThumbCandidate && entry.size <= MAX_DIRECT_THUMB_BYTES;
  const thumbSrc = directThumb
    ? getEntryUrl(entry, ver)
    : needsCachedThumb && cachedThumbPath
      ? getAssetUrl(cachedThumbPath)
      : null;
  const showThumb = !!thumbSrc;
  const sysIcons = useSystemIcons();
  const themeUrl = useThemeFileIcon(
    entry.name,
    entry.category !== "folder" && !showThumb && !sysIcons.cascadeIcons,
  );

  if (entry.category === "folder") {
    // Custom folder image > folder color > desktop icon theme > built-in folder icon.
    const themedFolder = folderColor
      ? null
      : systemIconUrl(sysIcons, sysIcons.specialFolders[entry.path] ?? "folder") ??
        systemIconUrl(sysIcons, "folder");
    const fallback = themedFolder ? (
      <img
        className="sys-icon"
        src={themedFolder}
        width={size}
        height={size}
        draggable={false}
        alt=""
      />
    ) : (
      <Folder
        size={size}
        className={"ic-folder" + (folderColor ? " custom-color" : "")}
        style={folderColor ? { color: folderColor } : undefined}
        fill="currentColor"
        strokeWidth={1.2}
      />
    );
    return <FolderGlyph path={entry.path} size={size} color={folderColor} fallback={fallback} />;
  }
  if (thumbSrc) {
    return (
      <img
        className="thumb"
        style={{ width: size, height: size }}
        src={thumbSrc}
        loading="lazy"
        decoding="async"
        draggable={false}
        alt=""
        onError={() => setThumbFailed(true)}
      />
    );
  }
  if (themeUrl && !themeFailed) {
    return (
      <img
        className="mime-icon"
        style={{ width: size, height: size }}
        src={themeUrl}
        decoding="async"
        draggable={false}
        alt=""
        onError={() => setThemeFailed(true)}
      />
    );
  }
  switch (entry.category) {
    case "image":
    case "psd":
      return <ImageIcon size={size} className="ic-image" strokeWidth={1.8} />;
    case "video":
      return <Film size={size} className="ic-video" strokeWidth={1.8} />;
    case "audio":
      return <Music size={size} className="ic-audio" strokeWidth={1.8} />;
    case "archive":
      return <Archive size={size} className="ic-archive" strokeWidth={1.8} />;
    case "pdf":
      return <FileText size={size} className="ic-pdf" strokeWidth={1.8} />;
    case "docx":
      return <FileText size={size} className="ic-docx" strokeWidth={1.8} />;
    case "package":
      return <Package size={size} className="ic-package" strokeWidth={1.8} />;
    case "executable":
      return <AppWindow size={size} className="ic-executable" strokeWidth={1.8} />;
    case "spreadsheet":
      return <FileSpreadsheet size={size} className="ic-spreadsheet" strokeWidth={1.8} />;
    case "presentation":
      return <Presentation size={size} className="ic-presentation" strokeWidth={1.8} />;
    case "text":
      return <FileCode size={size} className="ic-text" strokeWidth={1.8} />;
    default:
      return <File size={size} className="ic-other" strokeWidth={1.8} />;
  }
}
