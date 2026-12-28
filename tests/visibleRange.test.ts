import assert from "node:assert/strict";
import { test } from "node:test";
import { hiddenSpace, revealPosition, visibleRange } from "../src/utils/visibleRange.ts";

const list = { count: 10_000, pitch: 30, perLine: 1, offset: 4 };
const grid = { count: 10_001, pitch: 120, perLine: 7, offset: 12 };

test("em qualquer posição, a tela fica coberta e a altura total não muda", () => {
  for (const layout of [list, grid]) {
    const lines = Math.ceil(layout.count / layout.perLine);
    const total = lines * layout.pitch;
    for (let position = 0; position <= total; position += 977) {
      const range = visibleRange(layout, position, 700);
      const { before, after } = hiddenSpace(layout, range);
      const shown = Math.ceil((range.end - range.start) / layout.perLine) * layout.pitch;
      assert.equal(before + shown + after, total);
      const seen = Math.min(position, total - 700);
      assert.equal(before + layout.offset <= Math.max(seen, layout.offset), true);
      assert.equal(before + shown >= Math.min(total, seen + 700 - layout.offset), true);
      assert.equal(range.start % layout.perLine, 0);
      assert.equal(range.end - range.start <= 4 * Math.ceil(700 / layout.pitch) * layout.perLine, true);
    }
  }
});

test("rolar um pouco não troca os itens", () => {
  assert.deepEqual(visibleRange(list, 3000, 700), visibleRange(list, 3030, 700));
});

test("um item fora da tela é trazido pelo lado mais próximo", () => {
  assert.equal(revealPosition(list, 100, 0, 700), 4 + 101 * 30 + 4 - 700);
  assert.equal(revealPosition(list, 100, 5000, 700), 3000);
  assert.equal(revealPosition(list, 100, 2700, 700), 2700);
  assert.equal(revealPosition(list, 0, 500, 700), 0);
  assert.equal(revealPosition(grid, 15, 5000, 700), 12 + 2 * 120 - 4);
});
