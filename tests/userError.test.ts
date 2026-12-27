import assert from "node:assert/strict";
import { test } from "node:test";
import { createI18n } from "../src/i18n/index.tsx";
import { describeUserError } from "../src/utils/userError.ts";

const { t } = createI18n("pt-BR");

test("um código do backend vira texto no idioma da pessoa", () => {
  assert.equal(describeUserError("error:nameTaken", t), "Já existe um item com este nome aqui.");
});

test("um erro de um item começa pelo nome dele, mesmo com dois-pontos", () => {
  const reason = t("errorNoPermission");
  assert.equal(describeUserError("error:noPermission:a.txt", t), `a.txt: ${reason}`);
  assert.equal(describeUserError("error:noPermission:10:30.txt", t), `10:30.txt: ${reason}`);
});

test("a falha da Lixeira mostra o motivo do sistema", () => {
  const reason = t("errorTrashFailed");
  assert.equal(describeUserError("error:trashFailed", t), reason);
  assert.equal(describeUserError("error:trashFailed:a.txt: motivo", t), `${reason} (a.txt: motivo)`);
});

test("o que não é um código conhecido aparece como veio", () => {
  assert.equal(describeUserError("disco cheio", t), "disco cheio");
  assert.equal(describeUserError("error:toString", t), "error:toString");
  assert.equal(describeUserError(new Error("quebrou"), t), "Error: quebrou");
});
