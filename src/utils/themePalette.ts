import type { ThemePalette } from "../types/files";

/**
 * "Match desktop" paints with the user's own theme colors (read by the backend
 * from kdeglobals, COSMIC's theme files or the GTK theme). Each color the theme
 * gives replaces the built-in GNOME/Plasma one; the few it doesn't give are
 * mixed from its own background and text, so a custom theme stays consistent.
 * Colors a theme can't express (hover, shadows, toasts) keep the style's own.
 */

/** Every CSS variable a palette may set, so they can all be cleared again. */
export const PALETTE_VARS = [
  "--bg",
  "--panel",
  "--bg-side",
  "--bg-top",
  "--surface-float",
  "--text",
  "--text-dim",
  "--text-dim-strong",
  "--sel-fg",
  "--border",
  "--storage-track",
  "--bg-zebra",
  "--btn-bg",
  "--switch-active-bg",
  "--accent-fg",
] as const;

const STORAGE_KEY = "cascade-palette-vars";

const mix = (a: string, pct: number, b: string) => `color-mix(in srgb, ${a} ${pct}%, ${b})`;

/** CSS variables for a palette; empty when it lacks a background or text color. */
export function paletteCssVars(p: ThemePalette | null | undefined, dark = false): Record<string, string> {
  if (!p) return {};
  const window = p.windowBg ?? p.viewBg;
  const view = p.viewBg ?? p.windowBg;
  const fg = p.viewFg ?? p.windowFg;
  if (!window || !view || !fg) return {};
  const card = p.cardBg ?? view;
  const vars: Record<string, string> = {
    "--bg": view,
    "--panel": window,
    "--bg-side": p.sidebarBg ?? window,
    "--bg-top": p.headerBg ?? window,
    "--surface-float": card,
    // Toolbar buttons that are on. A dark card is too close to the toolbar to stand out.
    "--switch-active-bg": dark ? mix(fg, 14, card) : card,
    "--text": fg,
    "--text-dim": p.dimFg ?? mix(fg, 62, view),
    "--text-dim-strong": mix(fg, 80, view),
    "--sel-fg": fg,
    "--border": p.border ?? mix(fg, 14, window),
    "--storage-track": mix(fg, 14, window),
  };
  if (p.viewAltBg) vars["--bg-zebra"] = p.viewAltBg;
  if (p.buttonBg) vars["--btn-bg"] = p.buttonBg;
  // Text on the accent only when the accent itself is the theme's.
  if (p.accentFg && p.accent) vars["--accent-fg"] = p.accentFg;
  return vars;
}

/**
 * The accent to paint with. The desktop reports only the one in use now; COSMIC's
 * light and dark themes each have their own, and Cascade may show the other one.
 */
export function desktopAccent(p: ThemePalette | null, reported: string | null): string | null {
  if (p?.source === "cosmic" && p.accent) return p.accent;
  return reported ?? p?.accent ?? null;
}

/** Sets the palette's variables on the page (and clears the others). */
export function applyPaletteVars(root: HTMLElement, vars: Record<string, string>) {
  for (const name of PALETTE_VARS) {
    const v = vars[name];
    if (v) root.style.setProperty(name, v);
    else root.style.removeProperty(name);
  }
  try {
    if (Object.keys(vars).length) localStorage.setItem(STORAGE_KEY, JSON.stringify(vars));
    else localStorage.removeItem(STORAGE_KEY);
  } catch {
    // Storage full or blocked: only the first paint of the next start is affected.
  }
}

/** Before the first paint: the last palette, so the window doesn't flash the built-in colors. */
export function applyStoredPaletteVars(root: HTMLElement) {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return;
    const vars = JSON.parse(raw) as Record<string, string>;
    for (const name of PALETTE_VARS) {
      if (typeof vars[name] === "string") root.style.setProperty(name, vars[name]);
    }
  } catch {
    // Unreadable: start with the built-in colors.
  }
}
