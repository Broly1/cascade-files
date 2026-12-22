import type { CleanerCategoryId, CleanerResult } from "../types/files";

/** O resultado de uma limpeza e o que foi pedido só em parte. */
export interface CleanerOutcome {
  result: CleanerResult;
  requestedPartialIds: CleanerCategoryId[];
  /** A chamada quebrou: não se sabe o que saiu. */
  interrupted?: boolean;
}

/**
 * Como a limpeza terminou, para o aviso e o painel contarem a mesma história.
 * "protected": tudo o que foi pedido é um link ou uma montagem, e ficou no lugar.
 */
export function endingOf(result: CleanerResult) {
  if (result.stopped) return "stopped";
  const deleted =
    result.freedBytes > 0 || result.cleanedIds.length > 0 || result.partialIds.length > 0;
  if (result.errors.length > 0) return deleted ? "partial" : "failed";
  if (!deleted && result.notices.some((notice) => notice.protective)) return "protected";
  return "done";
}

/** O selo de uma categoria depois da limpeza. */
export function badgeOf(outcome: CleanerOutcome | null, id: CleanerCategoryId) {
  if (!outcome) return null;
  if (outcome.result.partialIds.includes(id)) return "partial";
  if (!outcome.result.cleanedIds.includes(id)) return null;
  return outcome.requestedPartialIds.includes(id) ? "partial" : "cleaned";
}
