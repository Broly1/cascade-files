import { RefreshCw, Sparkles } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { useCleanerSelection } from "../hooks/useCleanerSelection";
import { useI18n } from "../i18n";
import type { CleanerCategory } from "../types/files";
import { badgeOf, type CleanerOutcome } from "../utils/cleanerOutcome";
import {
  readErrorsOf,
  type CleanerRequest,
  type CleanerSummary,
  type PickedKeys,
} from "../utils/cleanerSelection";
import { describeSize } from "../utils/cleanerSize";
import { CleanerConfirmDialog } from "./CleanerConfirmDialog";
import { CleanerResultPanel } from "./CleanerResultPanel";
import { CategoryRow } from "./CleanerRows";
import { IssuesDialog } from "./IssuesDialog";

interface Props {
  items: CleanerCategory[] | null;
  scanning: boolean;
  cleaning: boolean;
  outcome: CleanerOutcome | null;
  /** Por que a última análise falhou, se falhou. */
  scanError: string | null;
  onScan: () => Promise<CleanerCategory[] | null>;
  /** Analisa de novo e descarta o resultado anterior. */
  onRescan: () => void;
  onClean: (summary: CleanerSummary) => void;
}

export function CleanerView({
  items,
  scanning,
  cleaning,
  outcome,
  scanError,
  onScan,
  onRescan,
  onClean,
}: Props) {
  const i18n = useI18n();
  const { t } = i18n;
  const { selected, seen, summary, change, requestFor } = useCleanerSelection(items);
  const [confirming, setConfirming] = useState<CleanerRequest | null>(null);
  const [readErrorsFrom, setReadErrorsFrom] = useState<CleanerCategory | null>(null);

  // Desabilitado durante a análise, o botão perde o foco: ao cancelar, ele volta.
  const cleanRef = useRef<HTMLButtonElement>(null);

  // A nova análise pode mostrar que já não há nada marcado para apagar.
  const [nothingLeft, setNothingLeft] = useState(false);

  const readErrors = readErrorsFrom ? readErrorsOf(readErrorsFrom) : [];
  const protectedOnly = readErrors.every((e) => e.protective && e.kind !== "silent");

  const rescan = () => {
    setNothingLeft(false);
    onRescan();
  };

  const userItems = useMemo(() => (items ?? []).filter((i) => !i.requiresRoot), [items]);
  const rootItems = useMemo(() => (items ?? []).filter((i) => i.requiresRoot), [items]);

  // Analisa de novo antes de perguntar: a lista confirmada é a de agora.
  const askToClean = async () => {
    setNothingLeft(false);
    // Guardado antes da espera: a análise nova muda o que está marcado.
    const before = seen;
    const fresh = await onScan();
    if (!fresh) return;
    const next = requestFor(before, fresh);
    if (next.ids.length) setConfirming(next);
    else setNothingLeft(true);
  };

  const confirmClean = () => {
    if (!confirming) return;
    setConfirming(null);
    onClean(confirming);
  };

  const busy = scanning || cleaning;
  const pick = (cat: CleanerCategory, keys: PickedKeys, value: boolean) => {
    setNothingLeft(false);
    change(cat, keys, value);
  };

  const renderRow = (cat: CleanerCategory) => (
    <CategoryRow
      key={cat.id}
      cat={cat}
      selected={selected}
      busy={busy}
      badge={badgeOf(outcome, cat.id)}
      onChange={pick}
      onShowReadErrors={setReadErrorsFrom}
    />
  );

  return (
    <div className="cleaner-view" tabIndex={-1}>
      <div className="cleaner-layout">
        <div className="cleaner-hero">
          <div className={"cleaner-emblem" + (busy ? " spinning" : "")}>
            <Sparkles size={34} strokeWidth={1.6} />
          </div>
          <h2>{t("cleanerTitle")}</h2>
          <p className="cleaner-hero-desc">{t("cleanerDesc")}</p>

          <div className="cleaner-total-box">
            <span className="cleaner-total-label">{t("selectedSpaceToFree")}</span>
            <strong className="cleaner-total-val">
              {scanning ? t("analyzing") : describeSize(summary.bytes, summary.bound, i18n)}
            </strong>
          </div>

          <div className="cleaner-hero-actions">
            <button
              ref={cleanRef}
              type="button"
              className="btn primary"
              disabled={busy || summary.ids.length === 0}
              onClick={() => void askToClean()}
            >
              {cleaning ? t("cleaning") : t("cleanSelected", { count: summary.count })}
            </button>
            <button type="button" className="btn" disabled={busy} onClick={rescan}>
              <RefreshCw size={14} /> {scanning ? t("analyzing") : t("rescan")}
            </button>
          </div>

          {nothingLeft && (
            <p className="cleaner-hero-desc" role="status">
              {t("cleanerNothingLeft")}
            </p>
          )}

          {scanError && (
            <div className="cleaner-problem" role="alert">
              {t("cleanerScanFailed")}
              <details>
                <summary>{t("cleanerMoreDetails")}</summary>
                <code>{scanError}</code>
              </details>
            </div>
          )}

          {outcome && <CleanerResultPanel result={outcome.result} interrupted={outcome.interrupted} />}
        </div>

        <div className="cleaner-list">
          <div className="cleaner-group">
            <div className="cleaner-group-title">{t("userCleanGroup")}</div>
            {scanning && !items ? (
              <div className="cleaner-empty">{t("calculatingCaches")}</div>
            ) : (
              userItems.map(renderRow)
            )}
          </div>

          <div className="cleaner-group">
            <div className="cleaner-group-title">{t("rootCleanGroup")}</div>
            {rootItems.map(renderRow)}
          </div>
        </div>
      </div>
      {confirming && (
        <CleanerConfirmDialog
          request={confirming}
          returnFocus={cleanRef}
          onConfirm={confirmClean}
          onCancel={() => setConfirming(null)}
        />
      )}
      {readErrorsFrom && (
        <IssuesDialog
          title={t(protectedOnly ? "cleanerProtectedTitle" : "cleanerReadTitle")}
          messages={readErrors}
          variant={protectedOnly ? "notice" : "reading"}
          onClose={() => setReadErrorsFrom(null)}
        />
      )}
    </div>
  );
}
