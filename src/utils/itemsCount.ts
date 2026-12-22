import type { TranslationKey } from "../i18n/translations";
import type { ResolvedLanguage } from "../types/files";
import { INTL_LOCALE } from "./format.ts";

/** Chave e número para "1 item", "2 itens" e os plurais do russo. */
export function itemsCount(
  count: number,
  lang: ResolvedLanguage,
): { key: TranslationKey; count: string } {
  const rule = new Intl.PluralRules(INTL_LOCALE[lang]).select(count);
  const key =
    rule === "one"
      ? "cleanItemsCountOne"
      : rule === "few"
        ? "cleanItemsCountFew"
        : "cleanItemsCount";
  return { key, count: count.toLocaleString(INTL_LOCALE[lang]) };
}
