import assert from "node:assert/strict";
import { test } from "node:test";
import type { ThemePalette } from "../src/types/files";
import { applyPaletteVars, desktopAccent, paletteCssVars } from "../src/utils/themePalette";

const palette = (over: Partial<ThemePalette> = {}): ThemePalette => ({
  source: "cosmic",
  windowBg: "#d8c8a8",
  windowFg: "#201808",
  viewBg: "#e4d8bc",
  viewFg: "#201808",
  viewAltBg: null,
  sidebarBg: null,
  headerBg: null,
  cardBg: "#eee6d4",
  buttonBg: null,
  border: null,
  dimFg: null,
  accent: null,
  accentFg: null,
  glassAlpha: null,
  windowRadius: null,
  ...over,
});

test("o botão ligado da barra usa a cor dos cartões do tema", () => {
  assert.equal(paletteCssVars(palette())["--switch-active-bg"], "#eee6d4");
  assert.equal(paletteCssVars(palette({ cardBg: null }))["--switch-active-bg"], "#e4d8bc");
});

test("no tema escuro o botão ligado se destaca do cartão", () => {
  const vars = paletteCssVars(palette({ viewFg: "#ffffff", cardBg: "#303030" }), true);
  assert.equal(vars["--switch-active-bg"], "color-mix(in srgb, #ffffff 14%, #303030)");
  assert.equal(vars["--surface-float"], "#303030");
});

test("sem paleta, a cor do botão ligado volta para a do estilo", () => {
  const set = new Map<string, string>();
  const root = {
    style: {
      setProperty: (k: string, v: string) => void set.set(k, v),
      removeProperty: (k: string) => void set.delete(k),
    },
  } as unknown as HTMLElement;
  applyPaletteVars(root, paletteCssVars(palette()));
  assert.equal(set.get("--switch-active-bg"), "#eee6d4");
  applyPaletteVars(root, paletteCssVars(null));
  assert.equal(set.size, 0);
});

test("no COSMIC, cada tema usa a própria cor de destaque", () => {
  const dark = palette({ accent: "#8fb4dc", accentFg: "#000000" });
  assert.equal(desktopAccent(dark, "#2a5086"), "#8fb4dc");
  assert.equal(desktopAccent(palette(), "#2a5086"), "#2a5086");
  assert.equal(desktopAccent({ ...dark, source: "kde" }, "#2a5086"), "#2a5086");
  assert.equal(desktopAccent(null, null), null);
});
