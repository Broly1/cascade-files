import type { CleanerCategory, CleanerCategoryId, CleanerPart, FsIssue } from "../types/files";
import { boundOf, type Bound } from "./cleanerSize.ts";

export const partKey = (categoryId: string, partId: string) => `${categoryId}/${partId}`;

/** Chaves marcáveis: uma por parte liberada, ou o próprio id se não for por partes. */
export const keysOf = (cat: CleanerCategory) =>
  cat.byParts
    ? cat.parts.filter((p) => !p.locked).map((p) => partKey(cat.id, p.id))
    : [cat.id];

export const readErrorsOf = (cat: CleanerCategory): FsIssue[] => [
  ...cat.errors,
  // Na Lixeira os erros dos itens já estão na categoria.
  ...(cat.byParts ? cat.parts.flatMap((p) => p.errors) : []),
];

// Sem tamanho ainda pode haver o que limpar: arquivos vazios, ou uma pasta que não deu para ler.
export const hasNothingToClean = (cat: CleanerCategory) =>
  keysOf(cat).length === 0 ||
  // A Lixeira só apaga itens listados: sem nenhum, não há o que pedir.
  (cat.id === "trash" && cat.parts.length === 0) ||
  (!cat.byParts && !cat.bytes && !cat.itemCount && cat.errors.every((e) => e.protective));

export interface ChosenCategory {
  cat: CleanerCategory;
  bytes: number;
  itemCount: number;
  /** Nomes das partes marcadas, se a categoria for por partes. */
  names: string[];
  bound: Bound;
}

const total = (parts: CleanerPart[], field: "bytes" | "itemCount") =>
  parts.reduce((sum, part) => sum + part[field], 0);

/** O que será pedido ao backend e o que mostrar antes de confirmar. */
export function summarize(items: CleanerCategory[], selected: Set<string>) {
  const ids: CleanerCategoryId[] = [];
  const parts: Record<string, string[]> = {};
  const partial: CleanerCategoryId[] = [];
  const chosen: ChosenCategory[] = [];
  for (const cat of items) {
    if (!keysOf(cat).some((key) => selected.has(key))) continue;
    ids.push(cat.id);
    if (!cat.byParts) {
      // Na Lixeira, o pedido diz quais itens foram vistos: só eles são apagados.
      if (cat.parts.length) parts[cat.id] = cat.parts.map((p) => p.id);
      const { bytes, itemCount } = cat;
      chosen.push({ cat, bytes, itemCount, names: [], bound: boundOf(cat, cat.errors) });
      continue;
    }
    const picked = cat.parts.filter((p) => selected.has(partKey(cat.id, p.id)));
    const whole = picked.length === keysOf(cat).length;
    parts[cat.id] = picked.map((p) => p.id);
    if (picked.length < cat.parts.length) partial.push(cat.id);
    chosen.push({
      cat,
      // Com todas marcadas, vale o total: ele inclui o que duas partes compartilham.
      bytes: whole ? cat.bytes : total(picked, "bytes"),
      itemCount: total(picked, "itemCount"),
      names: picked.map((p) => p.name),
      bound: boundOf(cat, picked.flatMap((p) => p.errors)),
    });
  }
  return {
    ids,
    parts,
    partial,
    chosen,
    /** Quantas caixas estão marcadas: cada parte conta uma. */
    count: chosen.reduce((sum, { cat, names }) => sum + (cat.byParts ? names.length : 1), 0),
    bytes: chosen.reduce((sum, c) => sum + c.bytes, 0),
    bound: {
      upTo: chosen.some((c) => c.bound.upTo),
      incomplete: chosen.some((c) => c.bound.incomplete),
    },
  };
}

export type CleanerSummary = ReturnType<typeof summarize>;

/** O que estava na tela quando a pessoa pediu a limpeza. */
export interface Seen {
  items: CleanerCategory[];
  selected: Set<string>;
}

/** A categoria só com os itens que já apareciam na tela. */
function onlySeen(cat: CleanerCategory, seen: Seen): CleanerCategory {
  if (cat.byParts) return cat;
  const before = seen.items.find(({ id }) => id === cat.id)?.parts ?? [];
  const known = new Set(before.map(({ id }) => id));
  const parts = cat.parts.filter(({ id }) => known.has(id));
  if (parts.length === cat.parts.length) return cat;
  return {
    ...cat,
    parts,
    bytes: total(parts, "bytes"),
    itemCount: total(parts, "itemCount"),
    errors: parts.flatMap((p) => p.errors),
  };
}

/**
 * O que confirmar depois de analisar de novo: só o que já estava marcado na tela.
 * O que surgiu nesse meio-tempo fica de fora, porque a pessoa ainda não o viu.
 */
export function confirmable(seen: Seen, fresh: CleanerCategory[], freshSelection: Set<string>) {
  const items = fresh.map((cat) => onlySeen(cat, seen));
  const kept = new Set([...freshSelection].filter((key) => seen.selected.has(key)));
  let leftOut = freshSelection.size - kept.size;
  fresh.forEach((cat, i) => {
    if (!kept.has(cat.id)) return;
    leftOut += cat.parts.length - items[i].parts.length;
    // Tudo o que a pessoa viu já saiu de lá: restou só o que é novo.
    if (cat.parts.length && !items[i].parts.length) kept.delete(cat.id);
  });
  return { ...summarize(items, kept), leftOut };
}

export type CleanerRequest = ReturnType<typeof confirmable>;

/** As chaves mexidas, ou "all" para a caixa da categoria inteira. */
export type PickedKeys = string[] | "all";

type Store = Pick<Storage, "getItem" | "setItem">;
const STORE_KEY = "cascade.cleanerSelection";

/** Lembra as escolhas do usuário entre análises e entre aberturas do app. */
export function createSelectionMemory(store?: Store) {
  // O que o usuário marcou (true) ou desmarcou (false). Vale mais que o padrão.
  let choices = new Map<string, boolean>();
  // Categorias desmarcadas por inteiro: partes novas delas nascem desmarcadas.
  let unchecked = new Set<string>();
  try {
    const saved = JSON.parse(store?.getItem(STORE_KEY) ?? "null");
    if (saved) {
      choices = new Map(saved.choices);
      unchecked = new Set(saved.unchecked);
    }
  } catch {
    // Valor corrompido: começa do padrão.
  }

  const save = () => {
    try {
      store?.setItem(STORE_KEY, JSON.stringify({ choices: [...choices], unchecked: [...unchecked] }));
    } catch {
      // Sem espaço para gravar: as escolhas valem só nesta sessão.
    }
  };

  return {
    initial(items: CleanerCategory[]): Set<string> {
      const selected = new Set<string>();
      for (const cat of items) {
        if (hasNothingToClean(cat)) continue;
        const byDefault = cat.defaultSelected && !unchecked.has(cat.id);
        for (const key of keysOf(cat)) {
          if (choices.get(key) ?? byDefault) selected.add(key);
        }
      }
      return selected;
    },

    change(
      selected: Set<string>,
      cat: CleanerCategory,
      picked: PickedKeys,
      value: boolean,
    ): Set<string> {
      const next = new Set(selected);
      const all = keysOf(cat);
      for (const key of picked === "all" ? all : picked) {
        choices.set(key, value);
        if (value) next.add(key);
        else next.delete(key);
      }
      if (!all.some((key) => next.has(key))) unchecked.add(cat.id);
      // Só o "marcar tudo" da categoria volta a incluir partes novas.
      else if (value && picked === "all") unchecked.delete(cat.id);
      save();
      return next;
    },
  };
}
