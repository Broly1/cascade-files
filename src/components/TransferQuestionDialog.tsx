import { AlertTriangle } from "lucide-react";
import { useRef, useState, type ReactNode } from "react";
import { useI18n } from "../i18n";
import type { TransferAnswer, TransferChoice, TransferQuestion } from "../types/files";
import { formatBytes } from "../utils/format";
import { describeUserError } from "../utils/userError";
import { ModalDialog } from "./ModalDialog";

interface Props {
  asked: TransferQuestion;
  onAnswer: (answer: TransferAnswer) => void;
}

interface Action {
  choice: TransferChoice;
  label: string;
  className?: string;
}

interface Content {
  title: string;
  body: ReactNode;
  /** Sem "Cancelar", que sempre está lá. O foco começa na primeira. */
  actions: Action[];
  /** O texto de "fazer o mesmo com os próximos", se houver próximos. */
  all?: string;
}

/** O que uma cópia em andamento só pode decidir com a pessoa. Ela espera a resposta. */
export function TransferQuestionDialog({ asked, onAnswer }: Props) {
  const { lang, t } = useI18n();
  const first = useRef<HTMLButtonElement>(null);
  const [all, setAll] = useState(false);
  const { question, kind } = asked;

  const describe = (): Content => {
    if (question.about === "noSpace") {
      const needed = formatBytes(question.needed, lang);
      const available = formatBytes(question.available, lang);
      return {
        title: t("noSpaceTitle"),
        body: <p className="dlg-desc">{t("noSpaceDesc", { needed, available })}</p>,
        actions: [{ choice: "proceed", label: t("transferProceed") }],
      };
    }
    const skip: Action[] = question.multiple ? [{ choice: "skip", label: t("transferSkip") }] : [];
    return {
      title: t(kind === "move" ? "moveFailedTitle" : "copyFailedTitle"),
      body: <p className="dlg-desc transfer-reason">{describeUserError(question.error, t)}</p>,
      actions: question.canRetry
        ? [...skip, { choice: "retry", label: t("transferRetry"), className: "primary" }]
        : skip,
      all: question.multiple ? t("transferSkipAll") : undefined,
    };
  };

  const { title, body, actions, all: allLabel } = describe();
  const cancel = () => onAnswer({ choice: "cancel", all: false });

  // Seguir sem espaço não pode ser a resposta de um Enter distraído.
  const focused = question.about === "noSpace" ? -1 : 0;

  return (
    <ModalDialog
      titleId="transfer-title"
      initialFocus={first}
      keepOpen
      onAbort={cancel}
      onClose={cancel}
    >
      <AlertTriangle size={30} className="modal-icon" />
      <h3 id="transfer-title">{title}</h3>
      {body}
      {allLabel && (
        <label className="transfer-all">
          <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} />
          {allLabel}
        </label>
      )}
      <div className="dlg-actions transfer-actions">
        <button ref={actions[focused] ? undefined : first} type="button" className="btn" onClick={cancel}>
          {t("cancel")}
        </button>
        {actions.map((action, i) => (
          <button
            key={action.choice}
            ref={i === focused ? first : undefined}
            type="button"
            className={`btn ${action.className ?? ""}`}
            onClick={(e) => {
              // O segundo clique de um duplo clique é da pergunta anterior.
              if (e.detail <= 1) onAnswer({ choice: action.choice, all });
            }}
          >
            {action.label}
          </button>
        ))}
      </div>
    </ModalDialog>
  );
}
