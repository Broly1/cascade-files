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

/** O texto de um erro do backend: traduzido se veio como "error:<código>". */
export function describeUserError(error: unknown, t: I18nApi["t"]): string {
  const text = String(error);
  const code = text.startsWith("error:") ? text.slice("error:".length) : "";
  return Object.keys(KEYS).includes(code) ? t(KEYS[code as UserErrorCode]) : text;
}
