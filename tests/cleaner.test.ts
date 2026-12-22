import assert from "node:assert/strict";
import { test } from "node:test";
import { createI18n } from "../src/i18n/index.tsx";
import { badgeOf, endingOf } from "../src/utils/cleanerOutcome.ts";
import {
  confirmable,
  createSelectionMemory,
  hasNothingToClean,
  keysOf,
  summarize,
} from "../src/utils/cleanerSelection.ts";
import { describeSize } from "../src/utils/cleanerSize.ts";
import { formatBytes } from "../src/utils/format.ts";
import { describeIssue, reasonKey } from "../src/utils/issueReasons.ts";
import { itemsCount } from "../src/utils/itemsCount.ts";
import { singleFlight } from "../src/utils/singleFlight.ts";
import { caches, category, issue, part, result, trash } from "./fixtures.ts";

const memoryStore = () => {
  const data = new Map<string, string>();
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
  };
};

test("uma lista que não pôde ser lida não fica marcável", () => {
  const failed = category({ id: "user_cache", byParts: true, errors: [issue("permission")] });
  assert.deepEqual(keysOf(failed), []);
  assert.equal(hasNothingToClean(failed), true);
  assert.equal(createSelectionMemory().initial([failed]).size, 0);
});

test("o resumo soma só o marcado e ignora partes travadas", () => {
  const locked = part("c", { bytes: 400, locked: true });
  const items = [
    category({}),
    caches(part("a", { bytes: 100 }), part("b", { bytes: 200 }), locked),
  ];
  const memory = createSelectionMemory();
  const selected = memory.change(memory.initial(items), items[1], ["user_cache/b"], false);
  const summary = summarize(items, selected);
  assert.deepEqual(summary.ids, ["thumbnails", "user_cache"]);
  assert.deepEqual(summary.parts, { user_cache: ["a"] });
  assert.deepEqual(summary.partial, ["user_cache"]);
  assert.equal(summary.bytes, 105);
  assert.equal(summary.bound.upTo, false);
});

test("o botão conta cada parte marcada", () => {
  const items = [category({}), caches(part("a"), part("b"), part("c"))];
  assert.equal(summarize(items, createSelectionMemory().initial(items)).count, 4);
});

test("com todas as partes marcadas vale o total da categoria", () => {
  // Um arquivo com um nome em cada parte só é liberado quando as duas saem.
  const shared = { ...caches(part("a"), part("b")), bytes: 1000 };
  const all = summarize([shared], new Set(["user_cache/a", "user_cache/b"]));
  assert.equal(all.bytes, 1000);
  assert.equal(summarize([shared], new Set(["user_cache/a"])).bytes, 10);
});

test("desmarcações sobrevivem a reabrir o app", () => {
  const store = memoryStore();
  const items = [category({}), caches(part("a"))];
  const first = createSelectionMemory(store);
  let selected = first.change(first.initial(items), items[0], ["thumbnails"], false);
  selected = first.change(selected, items[1], ["user_cache/a"], false);

  const reopened = createSelectionMemory(store);
  // Uma parte nova de categoria desmarcada também nasce desmarcada.
  const next = [items[0], caches(part("a"), part("new"))];
  assert.equal(reopened.initial(next).size, 0);
});

test("um valor gravado corrompido volta ao padrão", () => {
  const store = memoryStore();
  store.setItem("cascade.cleanerSelection", "{");
  assert.deepEqual([...createSelectionMemory(store).initial([category({})])], ["thumbnails"]);
});

test("um tamanho só é afirmado quando se sabe", () => {
  const i18n = createI18n("pt-BR");
  const describe = (bytes: number, upTo: boolean, incomplete: boolean) =>
    describeSize(bytes, { upTo, incomplete }, i18n);
  assert.equal(describe(2048, false, false), "2,0 KiB");
  assert.equal(describe(2048, true, false), "até 2,0 KiB");
  assert.equal(describe(2048, false, true), "pelo menos 2,0 KiB");
  assert.equal(describe(2048, true, true), "cerca de 2,0 KiB");
  assert.equal(describe(0, true, true), "tamanho desconhecido");
  assert.equal(describe(0, false, false), "0 B");
});

test("só o erro de uma parte marcada deixa o tamanho em dúvida", () => {
  const items = [caches(part("ok"), part("bad", { errors: [issue("permission")] }))];
  assert.equal(summarize(items, new Set(["user_cache/ok"])).bound.incomplete, false);
  assert.equal(summarize(items, new Set(["user_cache/bad"])).bound.incomplete, true);
  // Um link não entra na soma porque não será apagado.
  const linked = [caches(part("link", { errors: [issue("symlink")] }))];
  assert.equal(summarize(linked, new Set(["user_cache/link"])).bound.incomplete, false);
});

test("erro desconhecido na análise não fala em apagar", () => {
  assert.equal(reasonKey("other", true), "issueReadOther");
  assert.equal(reasonKey("other"), "issueOther");
});

test("tamanhos arredondam para a unidade seguinte", () => {
  assert.equal(formatBytes(1023), "1023 B");
  assert.equal(formatBytes(1048575), "1.0 MiB");
  assert.equal(formatBytes(1536, "pt-BR"), "1,5 KiB");
});

test("plural de itens", () => {
  assert.equal(itemsCount(1, "pt-BR").key, "cleanItemsCountOne");
  assert.equal(itemsCount(2, "pt-BR").key, "cleanItemsCount");
  assert.equal(itemsCount(2, "ru").key, "cleanItemsCountFew");
  assert.equal(itemsCount(5, "ru").key, "cleanItemsCount");
});

test("depois de limpar, a análise em andamento não é reaproveitada", async () => {
  let disk = 1000;
  const releases: (() => void)[] = [];
  const scanner = singleFlight(() => {
    const seen = disk;
    return new Promise<number>((resolve) => releases.push(() => resolve(seen)));
  });

  const duringClean = scanner.run();
  assert.equal(scanner.run() === duringClean, true);
  disk = 0;
  const after = scanner.fresh();
  releases[0]();
  await duringClean;
  await new Promise<void>((resolve) => setTimeout(resolve, 0));
  releases[1]();
  assert.equal(await after, 0);
});

test("uma análise que falha não trava a próxima", async () => {
  let fail = true;
  const scanner = singleFlight(async () => {
    if (fail) throw new Error("falhou");
    return 1;
  });
  await assert.rejects(scanner.run());
  fail = false;
  assert.equal(await scanner.run(), 1);
});

test("proteção por link não conta como algo a limpar", () => {
  const linked = category({ bytes: 0, itemCount: 0, errors: [issue("symlink", "/c")] });
  assert.equal(hasNothingToClean(linked), true);
  const unread = category({ bytes: 0, itemCount: 0, errors: [issue("permission", "/c")] });
  assert.equal(hasNothingToClean(unread), false);
});

test("uma Lixeira que não pôde ser lida não fica marcável", () => {
  assert.equal(hasNothingToClean({ ...trash(), errors: [issue("permission", "/t")] }), true);
});

test("a falha da Lixeira usa o motivo traduzido", () => {
  const t = (key: string) => `<${key}>`;
  assert.equal(describeIssue(issue("linkedTrash", "/t"), t), "/t: <issueLinkedTrash>");
});

test("a falha da senha mostra o que o sistema disse", () => {
  const t = (key: string) => `<${key}>`;
  const failed = issue("auth", "", "No authentication agent found.");
  assert.equal(describeIssue(failed, t), "<issueAuth> (No authentication agent found.)");
});

test("o que surge na nova análise fica fora da confirmação", () => {
  const memory = createSelectionMemory();
  const items = [caches(part("keep"), part("drop"))];
  const selected = memory.change(memory.initial(items), items[0], ["user_cache/keep"], false);

  const fresh = [caches(part("keep"), part("drop"), part("new", { bytes: 9999 }))];
  const request = confirmable({ items, selected }, fresh, memory.initial(fresh));
  assert.deepEqual(request.parts, { user_cache: ["drop"] });
  assert.equal(request.bytes, 10);
  assert.equal(request.leftOut, 1);
  // Na tela ela aparece marcada, e entra na próxima limpeza se continuar assim.
  assert.equal(memory.initial(fresh).has("user_cache/new"), true);
});

test("um item que chega à Lixeira durante a análise não é apagado", () => {
  const memory = createSelectionMemory();
  const items = [trash(part("0/old"))];
  const fresh = [trash(part("0/old"), part("0/new", { bytes: 9999 }))];
  const seen = { items, selected: memory.initial(items) };
  const request = confirmable(seen, fresh, memory.initial(fresh));
  assert.deepEqual(request.parts, { trash: ["0/old"] });
  assert.equal(request.bytes, 10);
  assert.equal(request.chosen[0].itemCount, 1);
  assert.equal(request.leftOut, 1);
});

test("se só restou o que é novo na Lixeira, ela não é pedida", () => {
  const memory = createSelectionMemory();
  const items = [trash(part("0/old"))];
  const fresh = [trash(part("0/new"))];
  const seen = { items, selected: memory.initial(items) };
  const request = confirmable(seen, fresh, memory.initial(fresh));
  assert.deepEqual(request.ids, []);
  assert.deepEqual(request.parts, {});
});

test("o pedido da Lixeira sempre diz quais itens foram vistos", () => {
  const items = [trash(part("0/a"), part("0/b"))];
  assert.deepEqual(summarize(items, new Set(["trash"])).parts, { trash: ["0/a", "0/b"] });
});

test("marcar a única parte não é marcar a categoria inteira", () => {
  const memory = createSelectionMemory();
  const only = caches(part("a"));
  const grown = [caches(part("a"), part("new"))];
  let selected = memory.change(memory.initial([only]), only, ["user_cache/a"], false);
  selected = memory.change(selected, only, ["user_cache/a"], true);
  assert.deepEqual([...memory.initial(grown)], ["user_cache/a"]);

  memory.change(selected, only, "all", true);
  assert.deepEqual([...memory.initial(grown)], ["user_cache/a", "user_cache/new"]);
});

test("o desfecho da limpeza diz o que aconteceu", () => {
  const errors = [issue("permission", "/c/a")];
  const notices = [issue("symlink", "/c")];
  assert.equal(endingOf(result({ freedBytes: 1, cleanedIds: ["trash"] })), "done");
  assert.equal(endingOf(result({ freedBytes: 1, errors })), "partial");
  assert.equal(endingOf(result({ partialIds: ["trash"], errors })), "partial");
  assert.equal(endingOf(result({ errors })), "failed");
  assert.equal(endingOf(result({ notices })), "protected");
  assert.equal(endingOf(result({ freedBytes: 1, notices })), "done");
  assert.equal(endingOf(result({ stopped: true, errors: [issue("auth")] })), "stopped");
});

test("o selo separa o limpo do limpo em parte", () => {
  const outcome = {
    result: result({ cleanedIds: ["thumbnails", "user_cache"], partialIds: ["trash"] }),
    requestedPartialIds: ["user_cache" as const],
  };
  assert.equal(badgeOf(outcome, "thumbnails"), "cleaned");
  // Pedida só em parte, ou apagada só em parte: nos dois casos sobrou algo.
  assert.equal(badgeOf(outcome, "user_cache"), "partial");
  assert.equal(badgeOf(outcome, "trash"), "partial");
  assert.equal(badgeOf(outcome, "user_tmp"), null);
  assert.equal(badgeOf(null, "trash"), null);
});
