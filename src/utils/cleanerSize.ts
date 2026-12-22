import type { I18nApi } from "../i18n";
import type { CleanerCategory, FsIssue } from "../types/files";
import { formatBytes } from "./format.ts";

/** Quanto se sabe de um tamanho: o que o sistema guarda e o que não se conseguiu ler. */
export interface Bound {
  /** Parte pode ficar: o tamanho é o máximo. */
  upTo: boolean;
  /** Algo não pôde ser lido: o tamanho pode ser maior. */
  incomplete: boolean;
}

export const boundOf = (cat: CleanerCategory, errors: FsIssue[]): Bound => ({
  upTo: cat.upperBound,
  // O que está protegido não será apagado, então não faz falta na soma.
  incomplete: errors.some((issue) => !issue.protective),
});

/** "1 GiB", "até", "pelo menos" ou, sem limite para nenhum lado, "cerca de". */
export function describeSize(
  bytes: number,
  { upTo, incomplete }: Bound,
  { lang, t }: Pick<I18nApi, "lang" | "t">,
) {
  const size = formatBytes(bytes, lang);
  if (bytes === 0) return incomplete ? t("cleanerSizeUnknown") : size;
  if (upTo && incomplete) return t("cleanerAbout", { size });
  if (upTo) return t("cleanerUpTo", { size });
  return incomplete ? t("cleanerAtLeast", { size }) : size;
}
