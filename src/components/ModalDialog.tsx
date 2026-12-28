import { useEffect, useRef, type MouseEvent, type ReactNode, type RefObject } from "react";

interface Props {
  titleId: string;
  describedBy?: string;
  /** "alertdialog" para avisos e confirmações; "dialog" para formulários. */
  role?: "alertdialog" | "dialog";
  /** Onde o foco começa: showModal focaria o primeiro botão. */
  initialFocus: RefObject<HTMLElement | null>;
  /** Para onde o foco volta; por padrão, o que estava focado ao abrir. */
  returnFocus?: RefObject<HTMLElement | null>;
  /** Um pedido está em andamento: a janela não pode ser fechada. */
  busy?: boolean;
  /** Com um pedido em andamento, Esc desiste dele. */
  onAbort?: () => void;
  /** Só fecha por um botão ou por Esc: há o que decidir, e um clique fora não decide. */
  keepOpen?: boolean;
  onClose: () => void;
  children: ReactNode;
}

let closedAt = -Infinity;

/**
 * Uma janela acabou de fechar? O segundo Enter de quem apertou duas vezes não pode
 * cair no que está atrás dela.
 */
export const modalJustClosed = () => performance.now() - closedAt < 400;

/** Foca o primeiro elemento que aceitar: um botão desabilitado não recebe o foco. */
function focusFirst(targets: (Element | null | undefined)[]) {
  for (const target of targets) {
    if (!(target instanceof HTMLElement)) continue;
    target.focus();
    if (document.activeElement === target) return;
  }
}

const isOutside = ({ clientX, clientY }: MouseEvent, box: DOMRect) =>
  clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom;

/** Janela modal: prende o foco, bloqueia o fundo, fecha com Esc e devolve o foco. */
export function ModalDialog({
  titleId,
  describedBy,
  role = "alertdialog",
  initialFocus,
  returnFocus,
  busy = false,
  keepOpen = false,
  onAbort,
  onClose,
  children,
}: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const opener = useRef<Element | null>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (dialog && !dialog.open) {
      opener.current = document.activeElement;
      dialog.showModal();
    }
    initialFocus.current?.focus();
    return () => {
      closedAt = performance.now();
      const back = returnFocus?.current ?? opener.current;
      // Se o botão ficou desabilitado, o foco vai para a tela em volta dele.
      focusFirst([back, opener.current, back?.closest("[tabindex='-1']")]);
    };
  }, [initialFocus, returnFocus]);

  return (
    <dialog
      ref={ref}
      className="dlg modal-dlg"
      role={role}
      aria-labelledby={titleId}
      aria-describedby={describedBy}
      aria-busy={busy}
      onClose={onClose}
      onCancel={(e) => {
        if (!busy && !keepOpen) return;
        e.preventDefault();
        onAbort?.();
      }}
      onKeyDown={(e) => {
        // Uma tecla mantida apertada não pode acionar o botão que acabou de aparecer.
        if (e.repeat && (e.key === "Enter" || e.key === " ")) {
          const typing = e.target instanceof HTMLInputElement && e.key === " ";
          if (!typing) e.preventDefault();
        }
      }}
      onMouseDown={(e) => {
        const self = e.currentTarget;
        // O segundo clique de um duplo clique não fecha o que o primeiro abriu.
        if (busy || keepOpen || e.detail > 1 || e.target !== self || !isOutside(e, self.getBoundingClientRect())) return;
        // Sem isto, o clique tiraria o foco de quem acabou de recebê-lo de volta.
        e.preventDefault();
        onClose();
      }}
    >
      {children}
    </dialog>
  );
}
