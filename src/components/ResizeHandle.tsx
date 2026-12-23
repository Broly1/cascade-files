import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { useI18n } from "../i18n";

/** O bastante para a dica não piscar quando o ponteiro só passa por cima. */
const HINT_DELAY = 250;
const MARGIN = 8;

interface Props {
  className: string;
  onStart: (clientX: number) => void;
  onReset: () => void;
}

/**
 * A borda que se arrasta para mudar a largura. A dica é do próprio app: a do sistema
 * (`title`) às vezes não aparece na primeira vez que o ponteiro para aqui.
 */
export function ResizeHandle({ className, onStart, onReset }: Props) {
  const { t } = useI18n();
  const [shown, setShown] = useState(false);
  const pointer = useRef({ x: 0, y: 0 });
  const timer = useRef<number | undefined>(undefined);
  const hint = useRef<HTMLDivElement>(null);

  const hide = () => {
    window.clearTimeout(timer.current);
    setShown(false);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const track = (e: PointerEvent) => {
    pointer.current = { x: e.clientX, y: e.clientY };
  };

  // Abaixo do ponteiro, sem sair da janela.
  useLayoutEffect(() => {
    const el = hint.current;
    if (!shown || !el) return;
    const { x, y } = pointer.current;
    const left = Math.min(x - el.offsetWidth / 2, window.innerWidth - el.offsetWidth - MARGIN);
    const below = y + 20;
    const fits = below + el.offsetHeight + MARGIN <= window.innerHeight;
    el.style.left = `${Math.max(MARGIN, left)}px`;
    el.style.top = `${fits ? below : y - el.offsetHeight - 14}px`;
  }, [shown]);

  return (
    <>
      <div
        className={className}
        onPointerEnter={(e) => {
          track(e);
          // Com um botão apertado, algo está sendo arrastado.
          if (e.buttons) return;
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => setShown(true), HINT_DELAY);
        }}
        onPointerMove={track}
        onPointerLeave={hide}
        onMouseDown={(e) => {
          e.stopPropagation();
          // Sem isto, arrastar seleciona o texto da prévia.
          e.preventDefault();
        }}
        onPointerDown={(e) => {
          e.stopPropagation();
          hide();
          onStart(e.clientX);
        }}
        onDoubleClick={(e) => {
          e.stopPropagation();
          onReset();
        }}
      />
      {shown &&
        createPortal(
          <div ref={hint} className="hint" role="tooltip">
            {t("resizePreviewTitle")}
          </div>,
          document.body,
        )}
    </>
  );
}
