import { AlertTriangle } from "lucide-react";
import { useRef, type ReactNode, type RefObject } from "react";
import { useI18n } from "../i18n";
import { ModalDialog } from "./ModalDialog";

interface Props {
  title: string;
  description: string;
  action: string;
  returnFocus?: RefObject<HTMLElement | null>;
  onConfirm: () => void;
  onClose: () => void;
  /** O que mais a pessoa precisa saber, entre a descrição e os botões. */
  children?: ReactNode;
}

/** Confirma algo sem volta. O foco começa em "Cancelar". */
export function ConfirmDialog({
  title,
  description,
  action,
  returnFocus,
  onConfirm,
  onClose,
  children,
}: Props) {
  const { t } = useI18n();
  const cancelRef = useRef<HTMLButtonElement>(null);
  return (
    <ModalDialog
      titleId="confirm-title"
      describedBy="confirm-desc"
      initialFocus={cancelRef}
      returnFocus={returnFocus}
      onClose={onClose}
    >
      <AlertTriangle size={30} className="modal-icon" />
      <h3 id="confirm-title">{title}</h3>
      <p id="confirm-desc" className="dlg-desc">
        {description}
      </p>
      {children}
      <div className="dlg-actions">
        <button ref={cancelRef} type="button" className="btn" onClick={onClose}>
          {t("cancel")}
        </button>
        <button
          type="button"
          className="btn danger"
          onClick={(e) => {
            // Um duplo clique em quem abriu a janela não pode confirmar sem leitura.
            if (e.detail > 1) return;
            onClose();
            onConfirm();
          }}
        >
          {action}
        </button>
      </div>
    </ModalDialog>
  );
}
