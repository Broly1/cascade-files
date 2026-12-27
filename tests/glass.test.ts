import assert from "node:assert/strict";
import { test } from "node:test";
import { glassOpacity } from "../src/utils/glass";

test("a janela usa a opacidade do tema, ou a padrão do COSMIC", () => {
  assert.equal(glassOpacity(255).window, 1);
  assert.equal(glassOpacity(0).window, 0);
  assert.equal(glassOpacity(null).window, 0.76);
});

test("cartões e botões acompanham o modo: mais transparentes no Glassy que no Frosty", () => {
  const frosty = glassOpacity(194);
  const glassy = glassOpacity(0x71);
  assert.equal(glassy.surface < frosty.surface, true);
  assert.equal(glassy.accent < frosty.accent, true);
  assert.equal(frosty.surface < frosty.window, true);
});

test("a cor de destaque nunca fica transparente demais para o texto", () => {
  assert.equal(glassOpacity(0).accent, 0.7);
});
