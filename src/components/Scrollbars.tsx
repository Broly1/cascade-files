import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { thumbOf } from "../utils/scrollbar";

type Axis = "y" | "x";

interface Area {
  el: HTMLElement;
  axis: Axis;
}

/** O espaço que o CSS reserva para a barra; as áreas sem barra não têm nenhum. */
const GUTTER = 12;

/** As áreas que rolam em volta de um elemento. */
function areasAround(target: Element | null): Area[] {
  const found: Area[] = [];
  for (let el = target; el; el = el.parentElement) {
    if (!(el instanceof HTMLElement) || el.clientWidth === 0) continue;
    // As bordas têm no máximo 2px, então só uma barra ocupa isto.
    if (el.scrollHeight > el.clientHeight + 1 && el.offsetWidth - el.clientWidth >= GUTTER) {
      found.push({ el, axis: "y" });
    }
    if (el.scrollWidth > el.clientWidth + 1 && el.offsetHeight - el.clientHeight >= GUTTER) {
      found.push({ el, axis: "x" });
    }
  }
  return found;
}

const sameAreas = (a: Area[], b: Area[]) =>
  a.length === b.length && a.every((area, i) => area.el === b[i].el && area.axis === b[i].axis);

interface DragEvents {
  onDrag: () => void;
  /** Recebe o que está sob o ponteiro ao soltar. */
  onDrop: (under: Element | null) => void;
}

function Scrollbar({ el, axis, onDrag, onDrop }: Area & DragEvents) {
  const track = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);
  const stopDrag = useRef<(() => void) | null>(null);
  const [dragging, setDragging] = useState(false);
  const vertical = axis === "y";

  const measure = () =>
    vertical
      ? thumbOf(el.clientHeight, el.scrollHeight, el.scrollTop)
      : thumbOf(el.clientWidth, el.scrollWidth, el.scrollLeft);
  const scrollTo = (offset: number) => {
    if (vertical) el.scrollTop = offset;
    else el.scrollLeft = offset;
  };

  useLayoutEffect(() => {
    const place = () => {
      const bar = track.current;
      const knob = thumb.current;
      if (!bar || !knob) return;
      const now = el.isConnected ? measure() : null;
      bar.hidden = !now;
      if (!now) return;
      const box = el.getBoundingClientRect();
      const left = box.left + el.clientLeft + (vertical ? el.clientWidth : 0);
      const top = box.top + el.clientTop + (vertical ? 0 : el.clientHeight);
      bar.style.left = `${left}px`;
      bar.style.top = `${top}px`;
      bar.style[vertical ? "height" : "width"] = `${vertical ? el.clientHeight : el.clientWidth}px`;
      knob.style[vertical ? "height" : "width"] = `${now.length}px`;
      knob.style.transform = `translate${vertical ? "Y" : "X"}(${now.start}px)`;
    };
    place();
    const resized = new ResizeObserver(place);
    resized.observe(el);
    const changed = new MutationObserver(place);
    changed.observe(el, { childList: true, subtree: true });
    // Na captura: rolar uma área em volta também muda esta de lugar.
    document.addEventListener("scroll", place, { capture: true, passive: true });
    window.addEventListener("resize", place);
    return () => {
      resized.disconnect();
      changed.disconnect();
      document.removeEventListener("scroll", place, { capture: true });
      window.removeEventListener("resize", place);
    };
  }, [el, axis]);

  useEffect(() => () => stopDrag.current?.(), []);

  const startDrag = (ev: React.PointerEvent) => {
    if (ev.button !== 0) return;
    ev.stopPropagation();
    const now = measure();
    const bar = track.current;
    if (!now || !bar) return;
    const point = (e: { clientX: number; clientY: number }) => (vertical ? e.clientY : e.clientX);
    const box = bar.getBoundingClientRect();
    const at = point(ev) - (vertical ? box.top : box.left);
    let from = vertical ? el.scrollTop : el.scrollLeft;
    // Fora da barra, ela vem para onde foi o clique.
    if (at < now.start || at > now.start + now.length) {
      from += (at - now.start - now.length / 2) * now.ratio;
      scrollTo(from);
    }
    const origin = point(ev);
    const move = (e: PointerEvent) => scrollTo(from + (point(e) - origin) * now.ratio);
    const stop = (e?: Event) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      window.removeEventListener("blur", stop);
      stopDrag.current = null;
      setDragging(false);
      onDrop(e instanceof PointerEvent ? document.elementFromPoint(e.clientX, e.clientY) : null);
    };
    stopDrag.current = stop;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
    window.addEventListener("blur", stop);
    setDragging(true);
    onDrag();
  };

  return createPortal(
    <div
      ref={track}
      className={`scrollbar ${axis}${dragging ? " dragging" : ""}`}
      aria-hidden="true"
      onPointerDown={startDrag}
      // Sem isto, arrastar seleciona texto e tira o foco da lista.
      onMouseDown={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onWheel={(e) => el.scrollBy(e.deltaX, e.deltaY)}
    >
      <div ref={thumb} className="scrollbar-thumb" />
    </div>,
    // Uma janela modal fica acima de tudo, então a barra dela tem de estar dentro.
    el.closest("dialog") ?? document.body,
  );
}

/**
 * As barras de rolagem do app, só na área onde está o ponteiro. O navegador não deixa
 * limitar o comprimento das dele, que ficam transparentes e só guardam o lugar.
 */
export function Scrollbars() {
  const [areas, setAreas] = useState<Area[]>([]);
  const dragging = useRef(false);

  const show = (next: Area[]) => setAreas((now) => (sameAreas(now, next) ? now : next));

  useEffect(() => {
    const onOver = (ev: PointerEvent) => {
      const target = ev.target instanceof Element ? ev.target : null;
      if (dragging.current || target?.closest(".scrollbar")) return;
      show(areasAround(target));
    };
    const onLeave = () => {
      if (!dragging.current) show([]);
    };
    document.addEventListener("pointerover", onOver, { passive: true });
    document.documentElement.addEventListener("pointerleave", onLeave);
    return () => {
      document.removeEventListener("pointerover", onOver);
      document.documentElement.removeEventListener("pointerleave", onLeave);
    };
  }, []);

  const onDrag = () => {
    dragging.current = true;
  };
  // Se o ponteiro já saiu da área, a barra some. O :hover ainda não mudou aqui.
  const onDrop = (under: Element | null) => {
    dragging.current = false;
    if (!under?.closest(".scrollbar")) show(areasAround(under));
  };

  return areas.map(({ el, axis }, i) => (
    <Scrollbar key={`${axis}${i}`} el={el} axis={axis} onDrag={onDrag} onDrop={onDrop} />
  ));
}
