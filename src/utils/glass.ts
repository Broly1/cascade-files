/** COSMIC's default, for desktops that don't say how solid a frosted window is. */
const DEFAULT_OPACITY = 0.76;

/** Below this, text on an accent-colored button gets hard to read. */
const MIN_ACCENT_OPACITY = 0.7;

export interface GlassOpacity {
  /** The window itself: exactly what the desktop says. */
  window: number;
  /** Cards, fields and buttons. They lie on the window's own layer, so they need
      less color than it to stand out, and at its opacity would look solid. */
  surface: number;
  /** Accent fills: halfway from the window to solid. */
  accent: number;
}

/** How solid each part of a frosted window is, from the theme's 0–255 opacity. */
export function glassOpacity(alpha: number | null | undefined): GlassOpacity {
  const window = alpha == null ? DEFAULT_OPACITY : alpha / 255;
  return {
    window,
    surface: window * 0.6,
    accent: Math.max(MIN_ACCENT_OPACITY, (1 + window) / 2),
  };
}
