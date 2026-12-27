import type { CornerPreference, SystemPreferences } from "../types/files";

export function parseCornerPref(stored: string | null): CornerPreference {
  return stored === "round" || stored === "square" ? stored : "auto";
}

/**
 * Corner radius of the window, in pixels; null = the one of Cascade's style.
 *
 * A window with another radius than the border drawn around it leaves a gap inside that
 * border. COSMIC says the radius it uses, also for tiled windows. Other tiling window
 * managers don't, and draw square borders.
 *
 * Where the compositor cuts the window to its own corners, the window fills them: that
 * way it never lags behind when the desktop's style changes.
 */
export function windowRadius(
  pref: CornerPreference,
  tiled: boolean,
  desktopRadius: number | null,
  cut: boolean,
): number | null {
  if (cut) return 0;
  if (pref === "square") return 0;
  if (pref === "round") return null;
  return desktopRadius ?? (tiled ? 0 : null);
}

/**
 * True when the compositor cuts this window's corners. COSMIC learned to cut them before
 * it learned to blur, so one that can't blur may be too old to do it.
 */
export function cornersCut(
  clip: SystemPreferences["windowClip"],
  tiled: boolean,
  blurs: boolean,
): boolean {
  return blurs && clip !== null && (tiled ? clip.tiled : clip.floating);
}
