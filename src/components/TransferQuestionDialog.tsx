import { AlertTriangle } from "lucide-react";
import { useRef, useState, type ReactNode } from "react";
import { useI18n } from "../i18n";
import type { TransferAnswer, TransferChoice, TransferQuestion, TransferSide } from "../types/files";
import { formatBytes, formatDate } from "../utils/format";
import { describeUserError } from "../utils/userError";
import { ModalDialog } from "./ModalDialog";

interface Props {
  asked: TransferQuestion;
  onAnswer: (answer: TransferAnswer) => void;
}

type Conflict = Extract<TransferQuestion["question"], { about: "conflict" }>;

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

  const describeConflict = (conflict: Conflict): Content => {
    const { source, existing, canReplace, canMerge, multiple } = conflict;
    const newer = (a: TransferSide, b: TransferSide) =>
      !a.isDir && !b.isDir && (a.modified ?? 0) > (b.modified ?? 0);
    const side = (label: string, item: TransferSide, isNewer: boolean) => (
      <div className="transfer-side">
        <strong>{label}</strong>
        <span>{item.isDir ? t("kindFolder") : formatBytes(item.size, lang)}</span>
        <span>{formatDate(item.modified, lang, t("today"), t("yesterday"))}</span>
        {isNewer && <em>{t("conflictNewer")}</em>}
      </div>
    );
    const why = canMerge
      ? t("conflictMerge")
      : canReplace
        ? t("conflictReplace")
        : source.isDir !== existing.isDir && t("conflictMixed");
    return {
      title: t("conflictTitle", { name: conflict.name }),
      body: (
        <>
          <div className="transfer-sides">
            {side(t("conflictExisting"), existing, newer(existing, source))}
            {side(
              t(kind === "move" ? "conflictMoving" : "conflictCopying"),
              source,
              newer(source, existing),
            )}
          </div>
          {why && <p className="dlg-desc">{why}</p>}
        </>
      ),
      actions: [
        ...(multiple ? [{ choice: "skip", label: t("transferSkip") } as const] : []),
        { choice: "keepBoth", label: t("transferKeepBoth") },
        ...(canMerge
          ? [{ choice: "merge", label: t("transferMerge"), className: "primary" } as const]
          : []),
        ...(canReplace
          ? [{ choice: "replace", label: t("transferReplace"), className: "danger" } as const]
          : []),
      ],
      all: multiple ? t("transferSameForAll") : undefined,
    };
  };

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
    if (question.about === "conflict") return describeConflict(question);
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
