import assert from "node:assert/strict";
import { test } from "node:test";
import { withTextColor } from "../src/utils/systemIcons";

const url = (svg: string) => "data:image/svg+xml;base64," + btoa(svg);

test("a line icon takes the color of the text", () => {
  const icon = (text: string) =>
    url(
      `<svg><style>.ColorScheme-Text {\n color:${text};\n } .ColorScheme-Accent { color:#3daee9; }</style>` +
        `<path class="ColorScheme-Text" fill="currentColor"/></svg>`,
    );
  assert.equal(withTextColor(icon("#31363b"), "#fcfcfc"), icon("#fcfcfc"));
  assert.equal(withTextColor(icon("#31363b"), ""), icon("#31363b"));
});

test("other icons keep their colors", () => {
  const plain = url(`<svg><path fill="#5294e2"/></svg>`);
  assert.equal(withTextColor(plain, "#fcfcfc"), plain);
  const png = "data:image/png;base64,iVBORw0KGgo=";
  assert.equal(withTextColor(png, "#fcfcfc"), png);
});
