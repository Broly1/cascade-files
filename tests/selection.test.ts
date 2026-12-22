import assert from "node:assert/strict";
import { test } from "node:test";
import type { FileEntry } from "../src/types/files.ts";
import { visibleSelection } from "../src/utils/visibleSelection.ts";

const file = (path: string) => ({ path }) as FileEntry;
const entries = [file("/a"), file("/b"), file("/c")];
const col = { entries, selected: "/a", selectedPaths: ["/a", "/b"] };
const paths = (list: FileEntry[]) => list.map((e) => e.path);

test("o que a busca escondeu sai da seleção", () => {
  assert.deepEqual(paths(visibleSelection(col, [entries[1], entries[2]])), ["/b"]);
  assert.deepEqual(paths(visibleSelection(col, [])), []);
});

test("sem filtro, a seleção fica inteira", () => {
  assert.deepEqual(paths(visibleSelection(col, entries)), ["/a", "/b"]);
});
