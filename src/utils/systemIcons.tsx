import { createContext, useContext, type ReactNode } from "react";

/**
 * Icons from the user's icon theme (Papirus, Breeze, Cosmic, Mint-Y, ...) for
 * folders, places and drives, resolved by name through GTK. Falls back to
 * Cascade's built-in icons when off or when the theme lacks a name.
 */

/** Standard freedesktop icon names Cascade asks the theme for. */
export const SYSTEM_ICON_NAMES = [
  "folder",
  "user-home",
  "user-desktop",
  "folder-documents",
  "folder-download",
  "folder-music",
  "folder-pictures",
  "folder-videos",
  "folder-templates",
  "folder-publicshare",
  "user-trash",
  "document-open-recent",
  "drive-harddisk",
  "drive-removable-media",
  "folder-remote",
] as const;

/** Sidebar place id → icon name. */
const PLACE_ICONS: Record<string, string> = {
  home: "user-home",
  recent: "document-open-recent",
  documents: "folder-documents",
  pictures: "folder-pictures",
  music: "folder-music",
  videos: "folder-videos",
  downloads: "folder-download",
  trash: "user-trash",
};

const SVG_URL = "data:image/svg+xml;base64,";

/**
 * Gives an icon the color of the text. Breeze and Papirus draw their line icons
 * in a color the app is meant to replace: theirs may not show on the window.
 */
export function withTextColor(url: string, color: string): string {
  if (!color || !url.startsWith(SVG_URL)) return url;
  const svg = atob(url.slice(SVG_URL.length));
  const colored = svg.replace(
    /(\.ColorScheme-Text\s*\{[^}]*?\bcolor\s*:\s*)[^;}]+/,
    (_, rule: string) => rule + color,
  );
  return colored === svg ? url : SVG_URL + btoa(colored);
}

export interface SystemIcons {
  enabled: boolean;
  /** Cascade style: Cascade's own icons everywhere, file types included. */
  cascadeIcons: boolean;
  urls: Record<string, string>;
  /** Folder path → icon name, for special folders (Home, Documents, ...). */
  specialFolders: Record<string, string>;
}

const Ctx = createContext<SystemIcons>({
  enabled: false,
  cascadeIcons: false,
  urls: {},
  specialFolders: {},
});

export function SystemIconsProvider({ value, children }: { value: SystemIcons; children: ReactNode }) {
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useSystemIcons(): SystemIcons {
  return useContext(Ctx);
}

/** Builds the special-folder map from the sidebar places. */
export function specialFoldersFromPlaces(places: { id: string; path: string }[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const pl of places) {
    const name = PLACE_ICONS[pl.id];
    if (name && pl.path.startsWith("/")) out[pl.path] = name;
  }
  return out;
}

/** URL of a themed icon, or null when off / missing. */
export function systemIconUrl(icons: SystemIcons, name: string | undefined): string | null {
  if (!icons.enabled || !name) return null;
  return icons.urls[name] ?? null;
}

export function placeIconName(placeId: string): string | undefined {
  return PLACE_ICONS[placeId];
}

/** A themed icon image, or `fallback` when the theme does not provide it. */
export function SystemIcon({
  name,
  size,
  fallback,
  className,
}: {
  name: string | undefined;
  size: number;
  fallback: ReactNode;
  className?: string;
}) {
  const icons = useSystemIcons();
  const url = systemIconUrl(icons, name);
  if (!url) return <>{fallback}</>;
  return (
    <img
      className={"sys-icon" + (className ? " " + className : "")}
      src={url}
      width={size}
      height={size}
      draggable={false}
      alt=""
    />
  );
}
