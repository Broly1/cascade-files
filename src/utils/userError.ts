import type { I18nApi } from "../i18n";
import type { TranslationKey } from "../i18n/translations";
import type { UserErrorCode } from "../types/files";

const KEYS: Record<UserErrorCode, TranslationKey> = {
  invalidName: "errorInvalidName",
  nameTaken: "errorNameTaken",
  nameTooLong: "errorNameTooLong",
  invalidPath: "errorInvalidPath",
  invalidDestination: "errorInvalidDestination",
  intoItself: "errorIntoItself",
  transferCancelled: "errorTransferCancelled",
  sourceKept: "errorSourceKept",
  notFlushed: "errorNotFlushed",
  trashFailed: "errorTrashFailed",
  notInTrash: "errorNotInTrash",
  noRestoreInfo: "errorNoRestoreInfo",
  badRestoreInfo: "errorBadRestoreInfo",
  ambiguousName: "issueAmbiguousName",
  missing: "errorMissing",
  noPermission: "errorNoPermission",
  readOnlyDisk: "errorReadOnlyDisk",
  diskFull: "errorDiskFull",
  specialFile: "errorSpecialFile",
  ejectFailed: "errorEjectFailed",
  noTerminal: "errorNoTerminal",
  launchFailed: "errorLaunchFailed",
  badFormat: "errorBadFormat",
  nothingSelected: "errorNothingSelected",
  fileeMissing: "errorFileeMissing",
  fileeFailed: "errorFileeFailed",
  conversionCancelled: "errorConversionCancelled",
  unsupportedImage: "errorUnsupportedImage",
  rotateFailed: "errorRotateFailed",
  unknownFileType: "errorUnknownFileType",
  clipboardFailed: "errorClipboardFailed",
  diskInfoFailed: "errorDiskInfoFailed",
};

/**
 * O texto de um erro do backend: traduzido se veio como "error:<código>", ou como
 * "error:<código>:<item>" quando se sabe em qual item foi. Na Lixeira, no lugar do item
 * vem o motivo que o sistema deu.
 */
export function describeUserError(error: unknown, t: I18nApi["t"]): string {
  const text = String(error);
  const [, code, detail] = /^error:([A-Za-z]+)(?::(.+))?$/s.exec(text) ?? [];
  if (!code || !Object.keys(KEYS).includes(code)) return text;
  const reason = t(KEYS[code as UserErrorCode]);
  if (!detail) return reason;
  return code === "trashFailed" ? `${reason} (${detail})` : `${detail}: ${reason}`;
}
