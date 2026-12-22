import { useEffect, useMemo, useState } from "react";
import type { CleanerCategory } from "../types/files";
import {
  confirmable,
  createSelectionMemory,
  summarize,
  type PickedKeys,
  type Seen,
} from "../utils/cleanerSelection";

export function useCleanerSelection(items: CleanerCategory[] | null) {
  const [memory] = useState(() => createSelectionMemory(window.localStorage));
  const [selected, setSelected] = useState<Set<string>>(new Set());

  useEffect(() => {
    if (items) setSelected(memory.initial(items));
  }, [items, memory]);

  const summary = useMemo(() => summarize(items ?? [], selected), [items, selected]);

  const change = (cat: CleanerCategory, keys: PickedKeys, value: boolean) => {
    setSelected(memory.change(selected, cat, keys, value));
  };

  /** O que está na tela agora: guarde antes de analisar de novo. */
  const seen: Seen = { items: items ?? [], selected };

  /** O pedido depois de uma nova análise, limitado ao que a pessoa tinha visto. */
  const requestFor = (before: Seen, fresh: CleanerCategory[]) =>
    confirmable(before, fresh, memory.initial(fresh));

  return { selected, seen, summary, change, requestFor };
}
