import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n";
import type { CleanerResult } from "../types/files";
import { endingOf } from "../utils/cleanerOutcome";
import { formatBytes } from "../utils/format";
import { IssuesDialog } from "./IssuesDialog";

/** Quanto foi liberado, com os erros e avisos da última limpeza. */
export function CleanerResultPanel({
  result,
  interrupted = false,
}: {
  result: CleanerResult;
  interrupted?: boolean;
}) {
  const { lang, t } = useI18n();
  const [open, setOpen] = useState<"errors" | "notices" | null>(null);

  const errorsRef = useRef<HTMLButtonElement>(null);
  const ending = endingOf(result);
  const failureTitle = {
    stopped: "cleanerStoppedTitle",
    failed: "cleanerNothingDeleted",
    partial: "cleanerDialogTitle",
    protected: "cleanerOnlyProtected",
    done: "cleanerDone",
  } as const;
  const title = interrupted ? "cleanerInterrupted" : failureTitle[ending];
  const headline =
    !interrupted && (ending === "partial" || ending === "done")
      ? t("freedBytes", { size: formatBytes(result.freedBytes, lang) })
      : t(title);

  // Abre o aviso quando uma limpeza termina com erros.
  useEffect(() => {
    setOpen(result.errors.length > 0 ? "errors" : null);
  }, [result]);

  return (
    <>
      <div className={"cleaner-result" + (ending === "done" ? "" : " attention")}>
        <strong>{headline}</strong>
        {result.errors.length > 0 && (
          <button
            ref={errorsRef}
            type="button"
            className="cleaner-err"
            onClick={() => setOpen("errors")}
          >
            {ending === "stopped"
              ? t("cleanerMoreDetails")
              : t("cleanerFailureCount", { count: result.errors.length })}
          </button>
        )}
        {result.notices.length > 0 && (
          <button type="button" className="cleaner-notice" onClick={() => setOpen("notices")}>
            {t("cleanerNoticeCount", { count: result.notices.length })}
          </button>
        )}
      </div>
      {open && (
        <IssuesDialog
          title={t(open === "notices" ? "cleanerNoticeTitle" : title)}
          messages={open === "errors" ? result.errors : result.notices}
          variant={open === "errors" ? "error" : "notice"}
          returnFocus={open === "errors" ? errorsRef : undefined}
          onClose={() => setOpen(null)}
        />
      )}
    </>
  );
}
