import assert from "node:assert/strict";
import { test } from "node:test";
import { thumbOf } from "../src/utils/scrollbar.ts";

test("sem nada para rolar, não há barra", () => {
  assert.equal(thumbOf(500, 500, 0), null);
  assert.equal(thumbOf(0, 500, 0), null);
});

test("a barra nunca é comprida nem pequena demais", () => {
  assert.equal(thumbOf(600, 700, 0)?.length, 120);
  assert.equal(thumbOf(600, 60000, 0)?.length, 36);
  assert.equal(thumbOf(30, 700, 0)?.length, 26);
});

test("a barra vai de uma ponta à outra e acompanha o conteúdo", () => {
  assert.equal(thumbOf(600, 700, 0)?.start, 2);
  assert.equal(thumbOf(600, 700, 100)?.start, 600 - 2 - 120);
  const thumb = thumbOf(600, 1076, 0);
  // Arrastar todo o caminho livre rola todo o conteúdo escondido.
  assert.equal((thumb?.ratio ?? 0) * (600 - 4 - 120), 1076 - 600);
});
