import type { CornerPreference } from "../types/files";

export function parseCornerPref(stored: string | null): CornerPreference {
  return stored === "round" || stored === "square" ? stored : "auto";
}

/**
 * Corner radius of the window, in pixels; null = the one of Cascade's style.
 *
 * A window with another radius than the border drawn around it leaves a gap inside that
 * border. COSMIC says the radius it uses, also for tiled windows. Other tiling window
 * managers don't, and draw square borders.
 */
export function windowRadius(
  pref: CornerPreference,
  tiled: boolean,
  desktopRadius: number | null,
): number | null {
  if (pref === "square") return 0;
  if (pref === "round") return null;
  return desktopRadius ?? (tiled ? 0 : null);
}
