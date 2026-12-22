import { AlertTriangle, ChevronDown, ChevronUp, Info } from "lucide-react";
import { useRef, useState, type RefObject } from "react";
import { useI18n } from "../i18n";
import type { FsIssue } from "../types/files";
import { describeIssue, reasonKey } from "../utils/issueReasons";
import { ModalDialog } from "./ModalDialog";

// Quantas linhas de detalhe entram de cada vez, para a janela não travar.
const PAGE = 200;

interface Props {
  title: string;
  messages: FsIssue[];
  /** "reading": falhas da análise. "notice": avisos, sem nada ter falhado. */
  variant: "error" | "reading" | "notice";
  returnFocus?: RefObject<HTMLElement | null>;
  onClose: () => void;
}

/** O que falhou ou foi avisado, na Limpeza e na Lixeira: motivos e, sob demanda, cada item. */
export function IssuesDialog({ title, messages, variant, returnFocus, onClose }: Props) {
  const { t } = useI18n();
  const closeRef = useRef<HTMLButtonElement>(null);
  const [showDetails, setShowDetails] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const kinds = [...new Set(messages.map((m) => m.kind))];
  const reading = variant === "reading";
  const Icon = variant === "notice" ? Info : AlertTriangle;

  return (
    <ModalDialog
      titleId="issues-title"
      initialFocus={closeRef}
      returnFocus={returnFocus}
      onClose={onClose}
    >
      <Icon size={30} className="modal-icon" />
      <h3 id="issues-title">{title}</h3>
      {kinds.map((kind) => (
        <p key={kind} className="dlg-desc">
          {t(reasonKey(kind, reading))}
        </p>
      ))}
      <button
        type="button"
        className="modal-toggle"
        aria-expanded={showDetails}
        onClick={() => setShowDetails((v) => !v)}
      >
        {showDetails ? t("cleanerHideDetails") : t("cleanerMoreDetails")}
        {showDetails ? <ChevronUp size={18} /> : <ChevronDown size={18} />}
      </button>
      {showDetails && (
        <ul className="modal-list">
          {messages.slice(0, limit).map((message, i) => (
            <li key={i}>{describeIssue(message, t, reading)}</li>
          ))}
          {messages.length > limit && (
            <li>
              <button type="button" className="modal-more" onClick={() => setLimit(limit + PAGE)}>
                {t("cleanerShowMore", { count: messages.length - limit })}
              </button>
            </li>
          )}
        </ul>
      )}
      <div className="dlg-actions">
        <button ref={closeRef} type="button" className="btn primary" onClick={onClose}>
          {t("close")}
        </button>
      </div>
    </ModalDialog>
  );
}
