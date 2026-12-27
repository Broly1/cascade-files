import assert from "node:assert/strict";
import { test } from "node:test";
import { cornersCut, windowRadius } from "../src/utils/corners";

test("só a janela em tiling fica com cantos retos", () => {
  assert.equal(windowRadius(true, null, false), 0);
  assert.equal(windowRadius(false, null, false), null);
});

test("o raio do desktop vale também em tiling", () => {
  assert.equal(windowRadius(true, 12, false), 12);
  assert.equal(windowRadius(false, 2, false), 2);
  assert.equal(windowRadius(false, 0, false), 0);
});

test("quando o compositor corta os cantos, a janela os preenche", () => {
  assert.equal(windowRadius(false, 12, true), 0);
  assert.equal(windowRadius(true, null, true), 0);
});

test("o corte depende da opção do COSMIC e de uma versão que saiba cortar", () => {
  const clip = { floating: true, tiled: false };
  assert.equal(cornersCut(clip, false, true), true);
  assert.equal(cornersCut(clip, true, true), false);
  assert.equal(cornersCut(clip, false, false), false);
  assert.equal(cornersCut(null, false, true), false);
});
