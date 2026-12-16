import { Folder } from "lucide-react";
import { createContext, useContext, useEffect, useId, useState, type ReactNode } from "react";
import { getAssetUrl } from "../api/tauri";
import type { FolderIcon } from "../types/files";

// Mesmo contorno do ícone "Folder" do lucide.
const FOLDER_PATH =
  "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z";

/** Área que a imagem precisa cobrir no recorte, em unidades do viewBox. */
const CROP = { x: 2, y: 3, w: 20, h: 17 };

/** Posição e tamanho da imagem dentro do recorte. */
export function cropRect(icon: FolderIcon) {
  const aspect = icon.aspect > 0 ? icon.aspect : 1;
  const wide = aspect > CROP.w / CROP.h;
  const height = (wide ? CROP.h : CROP.w / aspect) * icon.zoom;
  const width = height * aspect;
  return {
    x: CROP.x + (CROP.w - width) * icon.x,
    y: CROP.y + (CROP.h - height) * icon.y,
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
