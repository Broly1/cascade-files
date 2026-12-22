import type { I18nApi } from "../i18n";
import type { TranslationKey } from "../i18n/translations";
import type { UserErrorCode } from "../types/files";

const KEYS: Record<UserErrorCode, TranslationKey> = {
  notInTrash: "errorNotInTrash",
  noRestoreInfo: "errorNoRestoreInfo",
  badRestoreInfo: "errorBadRestoreInfo",
  ambiguousName: "issueAmbiguousName",
};

/** O texto de um erro do backend: traduzido se veio como "error:<código>". */
export function describeUserError(error: unknown, t: I18nApi["t"]): string {
  const text = String(error);
  const code = text.startsWith("error:") ? text.slice("error:".length) : "";
  return Object.keys(KEYS).includes(code) ? t(KEYS[code as UserErrorCode]) : text;
}
