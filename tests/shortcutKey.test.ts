import assert from "node:assert/strict";
import { test } from "node:test";
import { shortcutKey } from "../src/utils/shortcutKey.ts";

test("um atalho vale em teclados com outro alfabeto", () => {
  assert.equal(shortcutKey({ key: "м", code: "KeyV" }), "v");
  assert.equal(shortcutKey({ key: "М", code: "KeyV" }), "v");
  assert.equal(shortcutKey({ key: "ψ", code: "KeyC" }), "c");
});

test("num teclado latino vale a letra, e não a posição dela", () => {
  // Dvorak e AZERTY.
  assert.equal(shortcutKey({ key: "v", code: "Period" }), "v");
  assert.equal(shortcutKey({ key: "a", code: "KeyQ" }), "a");
  assert.equal(shortcutKey({ key: "V", code: "KeyV" }), "v");
  assert.equal(shortcutKey({ key: "ç", code: "KeyC" }), "ç");
  assert.equal(shortcutKey({ key: "Enter", code: "Enter" }), "enter");
});
