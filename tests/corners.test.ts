import assert from "node:assert/strict";
import { test } from "node:test";
import { parseCornerPref, windowRadius } from "../src/utils/corners";

test("no automático, só a janela em tiling fica com cantos retos", () => {
  assert.equal(windowRadius("auto", true, null), 0);
  assert.equal(windowRadius("auto", false, null), null);
});

test("no automático, o raio do desktop vale também em tiling", () => {
  assert.equal(windowRadius("auto", true, 12), 12);
  assert.equal(windowRadius("auto", false, 2), 2);
  assert.equal(windowRadius("auto", false, 0), 0);
});

test("a escolha da pessoa vale mais que o desktop", () => {
  assert.equal(windowRadius("square", false, 12), 0);
  assert.equal(windowRadius("round", true, 2), null);
});

test("uma preferência desconhecida vira automática", () => {
  assert.equal(parseCornerPref(null), "auto");
  assert.equal(parseCornerPref("x"), "auto");
  assert.equal(parseCornerPref("square"), "square");
});
