import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api/tauri";
import type { I18nApi } from "../i18n";
import type { CleanerCategory, CleanerResult } from "../types/files";
import { endingOf, type CleanerOutcome } from "../utils/cleanerOutcome";
import type { CleanerSummary } from "../utils/cleanerSelection";
import { formatBytes } from "../utils/format";
import { singleFlight } from "../utils/singleFlight";

interface Options {
  /** A tela de Limpeza está à vista. */
  active: boolean;
  notify: (message: string) => void;
  i18n: Pick<I18nApi, "lang" | "t">;
  /** O disco mudou: atualizar o que mais depende dele. */
  onCleaned: (result: CleanerResult) => void;
}

/** O aviso cita a Limpeza: ele pode aparecer com a pessoa já em outra tela. */
function announce(result: CleanerResult, { lang, t }: Options["i18n"]) {
  const count = result.errors.length;
  switch (endingOf(result)) {
    case "stopped":
      return t("cleanerStoppedTitle");
    case "failed":
      return t("cleanerToastFailed", { count });
    case "partial":
      return t("cleanerToastPartial", { size: formatBytes(result.freedBytes, lang), count });
    case "protected":
      return t("cleanerOnlyProtected");
    case "done":
      return t("cleanerDone");
  }
}

/** A chamada quebrou no meio: fica no painel, além do aviso temporário. */
const brokenResult = (error: unknown): CleanerResult => ({
  freedBytes: 0,
  cleanedIds: [],
  partialIds: [],
  errors: [{ kind: "other", path: "", detail: String(error), protective: false }],
  notices: [],
  cancelled: false,
  stopped: false,
});

export function useCleaner({ active, notify, i18n, onCleaned }: Options) {
  const [items, setItems] = useState<CleanerCategory[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [outcome, setOutcome] = useState<CleanerOutcome | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);
  const running = useRef(false);

  const scanner = useMemo(
    () =>
      singleFlight(async () => {
        setScanning(true);
        setScanError(null);
        try {
          const found = await api.scanCleaner();
          setItems(found);
          return found;
        } catch (e) {
          // Fica na tela até a próxima análise, e não só num aviso que some.
          setScanError(String(e));
          return null;
        } finally {
          setScanning(false);
        }
      }),
    [],
  );

  const scan = useCallback(() => scanner.run(), [scanner]);

  /** Analisa de novo e descarta o resultado anterior; durante a limpeza, não faz nada. */
  const rescan = useCallback(() => {
    if (running.current) return;
    setOutcome(null);
    void scanner.run();
  }, [scanner]);

  // Analisa de novo a cada entrada na tela; ao sair, o resultado já visto é descartado.
  useEffect(() => {
    if (!active) return;
    void scanner.run();
    return () => setOutcome(null);
  }, [active, scanner]);

  const run = async ({ ids, parts, partial }: CleanerSummary) => {
    if (!ids.length || running.current) return;
    running.current = true;
    setCleaning(true);
    // O resultado da limpeza anterior não vale para esta.
    setOutcome(null);
    try {
      let interrupted = false;
      const result = await api.runCleaner(ids, parts).catch((e) => {
        interrupted = true;
        return brokenResult(e);
      });
      if (result.cancelled) {
        notify(i18n.t("cleanerCancelled"));
        return;
      }
      setOutcome({ result, requestedPartialIds: partial, interrupted });
      notify(interrupted ? i18n.t("cleanerInterrupted") : announce(result, i18n));
      // Mesmo com falhas, parte pode ter saído.
      await scanner.fresh();
      onCleaned(result);
    } finally {
      running.current = false;
      setCleaning(false);
    }
  };

  return { items, scanning, cleaning, outcome, scanError, scan, rescan, run };
}
