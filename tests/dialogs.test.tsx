import assert from "node:assert/strict";
import { test } from "node:test";
import type { ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { CleanerConfirmDialog } from "../src/components/CleanerConfirmDialog.tsx";
import { CleanerResultPanel } from "../src/components/CleanerResultPanel.tsx";
import { Dialogs } from "../src/components/Dialogs.tsx";
import { Sidebar } from "../src/components/Sidebar.tsx";
import { TransferQuestionDialog } from "../src/components/TransferQuestionDialog.tsx";
import { I18nProvider } from "../src/i18n/index.tsx";
import { TRANSLATIONS } from "../src/i18n/translations.ts";
import type { CleanerCategory, CleanerResult, DialogState, TransferQuestion } from "../src/types/files.ts";
import { confirmable } from "../src/utils/cleanerSelection.ts";
import { caches, category, issue, part, result, trash } from "./fixtures.ts";

const htmlOf = (content: ReactNode) =>
  renderToStaticMarkup(<I18nProvider lang="pt-BR">{content}</I18nProvider>);

/** O texto que aparece na tela, em português. */
const textOf = (content: ReactNode) =>
  htmlOf(content)
    .replace(/<[^>]+>/g, " ")
    .replace(/\s+/g, " ");

const nothing = () => {};

const asking = (question: TransferQuestion["question"]) =>
  textOf(
    <TransferQuestionDialog asked={{ id: "tr-1", number: 1, kind: "copy", question }} onAnswer={nothing} />,
  );

test("um nome em uso oferece só o que serve para os dois itens", () => {
  const file = { isDir: false, size: 2048, modified: 1000 };
  const folder = { isDir: true, size: 0, modified: 2000 };
  const base = { about: "conflict", name: "x", multiple: true } as const;
  const no = { canReplace: false, canMerge: false };
  const files = asking({
    ...base, ...no, source: { ...file, modified: 5000 }, existing: file, canReplace: true,
  });
  assert.match(files, /“x” já existe aqui/);
  assert.match(files, /Sendo copiado 2,0 KiB [^S]*mais recente/);
  assert.match(files, /Ignorar.*Manter os dois.*Substituir/);
  assert.doesNotMatch(files, /Mesclar/);
  const folders = asking({ ...base, ...no, source: folder, existing: folder, canMerge: true });
  assert.match(folders, /Nada dela é apagado.*Mesclar/);
  assert.doesNotMatch(folders, /Substituir|mais recente/);
  const mixed = asking({ ...base, ...no, source: file, existing: folder });
  assert.match(mixed, /um não pode substituir o outro/);
  assert.doesNotMatch(mixed, /Mesclar|Substituir /);
});

test("a falta de espaço diz quanto falta antes de copiar", () => {
  const text = asking({ about: "noSpace", needed: 3 * 1024 ** 3, available: 1024 ** 3 });
  assert.match(text, /São necessários 3,0 GiB, e o disco tem 1,0 GiB livres/);
  assert.match(text, /Cancelar.*Continuar assim mesmo/);
});

test("uma falha só oferece seguir se houver outros itens", () => {
  const failed = { about: "failed", error: "error:noPermission:a.txt", canRetry: true } as const;
  const many = asking({ ...failed, multiple: true });
  assert.match(many, /a\.txt: Você não tem permissão/);
  assert.match(many, /Cancelar.*Ignorar.*Tentar de novo/);
  assert.doesNotMatch(asking({ ...failed, multiple: false }), /Ignorar/);
  assert.doesNotMatch(asking({ ...failed, canRetry: false, multiple: true }), /Tentar/);
});

/** A confirmação de tudo o que está em `items`, dado o que a pessoa tinha marcado. */
const confirmation = (items: CleanerCategory[], selected: string[], before = items) => {
  const keys = items.flatMap((cat) =>
    cat.byParts ? cat.parts.map((p) => `${cat.id}/${p.id}`) : [cat.id],
  );
  const seen = { items: before, selected: new Set(selected) };
  const request = confirmable(seen, items, new Set(keys));
  return textOf(
    <CleanerConfirmDialog request={request} onConfirm={nothing} onCancel={nothing} />,
  );
};

test("a confirmação nunca fala em 0 B", () => {
  const logs = category({
    id: "system_logs",
    upperBound: true,
    bytes: 0,
    itemCount: 0,
    errors: [issue("needsRoot", "/var")],
  });
  const tmp = category({ id: "user_tmp", bytes: 0, itemCount: 2 });
  const text = confirmation([logs, tmp], ["system_logs", "user_tmp"]);
  assert.match(text, /Apagar definitivamente os itens marcados\?/);
  assert.match(text, /tamanho desconhecido/);
  assert.match(text, /: 2 itens/);
  assert.doesNotMatch(text, /0 B/);
});

test("a confirmação avisa o que ficou de fora", () => {
  const items = [trash(part("0/a", { bytes: 2048 })), category({ id: "user_tmp" })];
  const text = confirmation(items, ["trash"]);
  assert.match(text, /Apagar 2,0 KiB definitivamente\?/);
  assert.match(text, /ficaram de fora: 1/);
});

test("a confirmação diz os nomes do que será apagado", () => {
  const keys = (names: string[]) => names.map((name) => `user_cache/${name}`);
  const few = ["firefox", "spotify"];
  const text = confirmation([caches(...few.map((n) => part(n)))], keys(few));
  assert.match(text, /firefox, spotify/);
  assert.doesNotMatch(text, /Ver detalhes/);

  const many = ["a1", "a2", "a3", "a4", "a5"];
  const long = confirmation([caches(...many.map((n) => part(n)))], keys(many));
  assert.match(long, /Ver detalhes \(5\)/);
  assert.match(long, /a1, a2, a3, a4, a5/);
});

test("cada aviso da confirmação só aparece quando vale", () => {
  const all = confirmation([trash(part("0/a")), category({ id: "user_tmp" })], ["trash", "user_tmp"]);
  assert.match(all, /A Lixeira será esvaziada/);
  assert.match(all, /nem sempre dá para saber se um programa ainda precisa/);
  assert.doesNotMatch(all, /senha|apps abertos/);

  const cache = confirmation([caches(part("a"))], ["user_cache/a"]);
  assert.match(cache, /apps abertos/);
  assert.doesNotMatch(cache, /Lixeira será esvaziada|Temporários:/);
});

const panel = (over: Partial<CleanerResult>) =>
  textOf(<CleanerResultPanel result={result(over)} />);

test("sem a senha, o resultado não diz que apagou só uma parte", () => {
  const text = panel({ stopped: true, errors: [issue("auth")] });
  assert.match(text, /A limpeza foi interrompida/);
  assert.doesNotMatch(text, /0 B|erros/);
});

test("um sucesso parcial diz quanto saiu e que algo ficou", () => {
  const text = panel({ freedBytes: 2048, errors: [issue("permission", "/c/a")] });
  assert.match(text, /2,0 KiB liberados/);
  assert.match(text, /erros: 1/);
  assert.match(panel({ errors: [issue("permission", "/c/a")] }), /Nada foi apagado/);
});

test("quando só havia itens protegidos, o resultado explica", () => {
  const text = panel({ notices: [issue("symlink", "/c")] });
  assert.match(text, /tudo o que você marcou está protegido/);
  assert.doesNotMatch(text, /0 B/);
});

const dialogs = (dialog: DialogState) => {
  const later = async () => {};
  return htmlOf(
    <Dialogs
      dialog={dialog}
      onClose={nothing}
      onCreateFolder={later}
      onCreateFile={later}
      onRename={later}
      onEmptyTrash={nothing}
      onDeletePermanently={nothing}
      onDeleteWithoutTrash={nothing}
      onConvertFilee={later}
      onCreateTag={nothing}
      onDeleteTag={nothing}
      tagNames={[]}
    />,
  );
};

test("um nome vazio é explicado e não pode ser enviado", () => {
  const entry = {
    name: "",
    path: "/x",
    isDir: false,
    isHidden: false,
    isSymlink: false,
    size: 0,
    modified: 0,
  };
  const html = dialogs({ type: "rename", entry: entry as never });
  assert.match(html, /Digite um nome\./);
  assert.match(html, /<button type="submit" class="btn primary" disabled="">/);
});

test("uma pasta nova já vem com um nome que pode ser aceito", () => {
  const html = dialogs({ type: "newFolder", parent: "/" });
  assert.doesNotMatch(html, /Digite um nome\.|disabled=""/);
});

test("a barra lateral é feita de botões, sem um dentro do outro", () => {
  const tag = { id: "tag-1", name: "Trabalho", color: "#fff" };
  const html = htmlOf(
    <Sidebar
      places={[{ id: "home", name: "Home", path: "/h", icon: "home", kind: "standard" }]}
      pinned={["/h/fixada"]}
      drives={[]}
      network={[]}
      tags={[tag]}
      tagCounts={{}}
      folderColors={{}}
      activePath="/h"
      onNavigate={nothing}
      onUnpin={nothing}
      onEject={nothing}
      onDropOnPath={nothing}
      onDropToTrash={nothing}
      onDropToPin={nothing}
      onSelectTag={nothing}
      onDropToTag={nothing}
      onNewTag={nothing}
      onDeleteTag={nothing}
    />,
  );
  assert.equal(html.match(/class="side-item/g)?.length, html.match(/class="side-main"/g)?.length);
  assert.doesNotMatch(html, /<button(?:(?!<\/button>).)*<button/);
  assert.match(html, /class="side-main" aria-current="page"/);
});

test("todos os idiomas têm as mesmas chaves e os mesmos campos", () => {
  const fields = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
  const shape = (texts: Record<string, string>) =>
    Object.keys(texts)
      .sort()
      .map((key) => [key, fields(texts[key])]);
  const english = shape(TRANSLATIONS.en);
  for (const texts of Object.values(TRANSLATIONS)) assert.deepEqual(shape(texts), english);
});
