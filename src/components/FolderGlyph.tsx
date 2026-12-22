import { Folder } from "lucide-react";
import { createContext, useContext, useEffect, useId, useState, type ReactNode } from "react";
import { getAssetUrl } from "../api/tauri";
import type { FolderIcon } from "../types/files";

// Mesmo contorno do ícone "Folder" do lucide.
const FOLDER_PATH =
  "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z";

/** Área que a imagem precisa cobrir no recorte (zoom 1), em unidades do viewBox. */
const CROP = { x: 2, y: 3, w: 20, h: 17 };
/** Corpo da pasta, abaixo da aba. */
const BODY_HEIGHT = 14;
/** Área onde a imagem inteira cabe sem ser cortada pelo contorno. */
const FIT = { w: 18, h: 12 };

function sizeAtZoomOne(aspect: number) {
  const height = aspect > CROP.w / CROP.h ? CROP.h : CROP.w / aspect;
  return { width: height * aspect, height };
}

/** Zoom em que a imagem inteira aparece dentro da pasta. */
export function fitZoom(icon: FolderIcon) {
  const base = sizeAtZoomOne(icon.aspect > 0 ? icon.aspect : 1);
  return Math.min(FIT.w / base.width, FIT.h / base.height);
}

/** Posição e tamanho da imagem dentro do recorte. */
export function cropRect(icon: FolderIcon) {
  const base = sizeAtZoomOne(icon.aspect > 0 ? icon.aspect : 1);
  const width = base.width * icon.zoom;
  const height = base.height * icon.zoom;
  // Imagem reduzida se apoia no corpo da pasta, para a aba não cortar o topo.
  const top = CROP.y + Math.min(CROP.h - BODY_HEIGHT, Math.max(0, CROP.h - height));
  return {
    x: CROP.x + (CROP.w - width) * icon.x,
    y: top + (CROP.y + CROP.h - top - height) * icon.y,
    width,
    height,
  };
}

/** Caminho da pasta -> imagem usada como ícone e o formato dela. */
export const FolderIconsContext = createContext<Record<string, FolderIcon>>({});

export function FolderArt({
  icon,
  size,
  color,
  ghost,
  onError,
}: {
  icon: FolderIcon;
  size: number;
  color?: string;
  /** Mostra, esmaecido, o que fica fora do recorte. */
  ghost?: boolean;
  onError?: () => void;
}) {
  const clipId = "folder-clip-" + useId().replace(/:/g, "");
  const src = getAssetUrl(icon.image);

  if (icon.style === "original") {
    return (
      <img
        className="folder-img"
        style={{ width: size, height: size }}
        src={src}
        decoding="async"
        draggable={false}
        alt=""
        onError={onError}
      />
    );
  }

  const rect = cropRect(icon);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      className={"ic-folder" + (color ? " custom-color" : "")}
      style={color ? { color } : undefined}
      aria-hidden="true"
    >
      {icon.style === "shape" ? (
        <>
          <clipPath id={clipId}>
            <path d={FOLDER_PATH} />
          </clipPath>
          {/* Fundo para o espaço que sobra quando a imagem é menor que a pasta. */}
          <path d={FOLDER_PATH} fill="currentColor" />
          {ghost && <image href={src} {...rect} preserveAspectRatio="none" opacity="0.25" />}
          {/* O recorte fica no grupo: assim ele não se move junto com a imagem. */}
          <g clipPath={`url(#${clipId})`}>
            <image href={src} {...rect} preserveAspectRatio="none" onError={onError} />
          </g>
          <path d={FOLDER_PATH} fill="none" stroke="currentColor" strokeWidth="1.4" />
        </>
      ) : (
        <>
          <path d={FOLDER_PATH} fill="currentColor" stroke="currentColor" strokeWidth="1.2" />
          <image
            href={src}
            x="5"
            y="7.5"
            width="14"
            height="11"
            preserveAspectRatio="xMidYMid meet"
            onError={onError}
          />
        </>
      )}
    </svg>
  );
}

export function FolderGlyph({
  path,
  size,
  color,
  strokeWidth = 1.2,
  fallback,
}: {
  path: string;
  size: number;
  color?: string;
  strokeWidth?: number;
  fallback?: ReactNode;
}) {
  const icon = useContext(FolderIconsContext)[path];
  const image = icon?.image;
  const [failed, setFailed] = useState(false);

  useEffect(() => setFailed(false), [image]);

  if (icon && !failed) {
    return <FolderArt icon={icon} size={size} color={color} onError={() => setFailed(true)} />;
  }
  if (fallback !== undefined) return <>{fallback}</>;
  return (
    <Folder
      size={size}
      className={"ic-folder" + (color ? " custom-color" : "")}
      style={color ? { color } : undefined}
      fill="currentColor"
      strokeWidth={strokeWidth}
    />
  );
}
