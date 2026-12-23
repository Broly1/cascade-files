import assert from "node:assert/strict";
import { test } from "node:test";
import { columnStarts, layoutColumns, MIN_WIDTH, nearestColumn } from "../src/utils/columnLayout";

test("colunas que cabem ficam com a largura escolhida", () => {
  assert.deepEqual(layoutColumns([250, 300], 600), [250, 300]);
  assert.deepEqual(layoutColumns([250, 250], 0), [250, 250]);
});

test("quando não cabem, nenhuma coluna fica cortada em nenhuma parada", () => {
  for (let view = 170; view <= 2200; view += 7) {
    for (const width of [160, 250, 333, 520]) {
      for (let count = 1; count <= 12; count++) {
        const widths = layoutColumns(Array(count).fill(width), view);
        const total = widths.reduce((a, b) => a + b, 0);
        if (total <= view) continue;
        const starts = columnStarts(widths);
        const edges = [...starts, total];
        for (const start of starts) {
          const left = Math.min(start, total - view);
          assert.equal(edges.includes(left) ? "" : `esquerda ${view}/${width}/${count}`, "");
          assert.equal(edges.includes(left + view) ? "" : `direita ${view}/${width}/${count}`, "");
        }
        assert.equal(Math.min(...widths) >= MIN_WIDTH ? "" : `estreita ${view}/${width}/${count}`, "");
      }
    }
  }
});

test("a posição volta para a coluna mais próxima", () => {
  assert.equal(nearestColumn([0, 200, 400], 290), 1);
  assert.equal(nearestColumn([0, 200, 400], 310), 2);
});
