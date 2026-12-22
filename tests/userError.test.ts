import assert from "node:assert/strict";
import { test } from "node:test";
import { createI18n } from "../src/i18n/index.tsx";
import { describeUserError } from "../src/utils/userError.ts";

const { t } = createI18n("pt-BR");

test("um código do backend vira texto no idioma da pessoa", () => {
  assert.equal(describeUserError("error:notInTrash", t), createI18n("pt-BR").t("errorNotInTrash"));
});

test("o que não é um código conhecido aparece como veio", () => {
  assert.equal(describeUserError("disco cheio", t), "disco cheio");
  assert.equal(describeUserError("error:toString", t), "error:toString");
  assert.equal(describeUserError(new Error("quebrou"), t), "Error: quebrou");
});
