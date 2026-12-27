import assert from "node:assert/strict";
import { test } from "node:test";
import { cornersCut, parseCornerPref, windowRadius } from "../src/utils/corners";

test("no automático, só a janela em tiling fica com cantos retos", () => {
  assert.equal(windowRadius("auto", true, null, false), 0);
  assert.equal(windowRadius("auto", false, null, false), null);
});

test("no automático, o raio do desktop vale também em tiling", () => {
  assert.equal(windowRadius("auto", true, 12, false), 12);
  assert.equal(windowRadius("auto", false, 2, false), 2);
  assert.equal(windowRadius("auto", false, 0, false), 0);
});

test("a escolha da pessoa vale mais que o desktop", () => {
  assert.equal(windowRadius("square", false, 12, false), 0);
  assert.equal(windowRadius("round", true, 2, false), null);
});

test("uma preferência desconhecida vira automática", () => {
  assert.equal(parseCornerPref(null), "auto");
  assert.equal(parseCornerPref("x"), "auto");
  assert.equal(parseCornerPref("square"), "square");
});

test("quando o compositor corta os cantos, a janela os preenche", () => {
  for (const pref of ["auto", "round", "square"] as const) {
    assert.equal(windowRadius(pref, false, 12, true), 0);
  }
});

test("o corte depende da opção do COSMIC e de uma versão que saiba cortar", () => {
  const clip = { floating: true, tiled: false };
  assert.equal(cornersCut(clip, false, true), true);
  assert.equal(cornersCut(clip, true, true), false);
  assert.equal(cornersCut(clip, false, false), false);
  assert.equal(cornersCut(null, false, true), false);
});
