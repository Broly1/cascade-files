import type { TranslationKey } from "../i18n/translations";
import type { I18nApi } from "../i18n";
import type { FsIssue, IssueKind } from "../types/files";

const reasons: Record<IssueKind, TranslationKey> = {
  auth: "issueAuth",
  elevation: "issueElevation",
  permission: "issuePermission",
  missing: "issueMissing",
  busy: "issueBusy",
  readOnly: "issueReadOnly",
  symlink: "issueSymlink",
  noSelection: "issueNoSelection",
  unknownCategory: "issueUnknownCategory",
  needsRoot: "issueNeedsRoot",
  otherDevice: "issueOtherDevice",
  linkedTrash: "issueLinkedTrash",
  silent: "issueSilent",
  ambiguousName: "issueAmbiguousName",
  notice: "issueNotice",
  other: "issueOther",
};

// Sem causa certa, o texto do sistema é a única pista. Na senha, ele diz se foi ela
// ou a falta de um programa para pedi-la.
const TECHNICAL = new Set<IssueKind>(["other", "notice", "elevation", "auth"]);

// `reading`: o erro veio da análise, então o texto não pode falar em apagar.
export const reasonKey = (kind: IssueKind, reading = false): TranslationKey =>
  reading && kind === "other" ? "issueReadOther" : reasons[kind];

/** Caminho e motivo traduzido; o texto do sistema só acompanha o que não tem causa certa. */
export function describeIssue(
  { kind, path, detail }: FsIssue,
  t: I18nApi["t"],
  reading = false,
) {
  const reason = t(reasonKey(kind, reading));
  const technical = detail && TECHNICAL.has(kind) ? ` (${detail})` : "";
  return [path, reason + technical].filter(Boolean).join(": ");
}
