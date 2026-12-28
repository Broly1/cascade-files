import { useCallback, useLayoutEffect, useState } from "react";
import { hiddenSpace, visibleRange, type Layout, type Range } from "../utils/visibleRange";

/** A partir de quantos itens só os que estão perto da tela são criados. */
export const WINDOW_FROM = 200;

/**
 * Numa pasta com milhares de itens, uma linha de verdade para cada um gasta centenas de
 * megabytes. Aqui existem só as que aparecem; o resto é espaço vazio do mesmo tamanho.
 */
export function useWindowed(
  scroller: () => HTMLElement | null,
  layout: Layout,
  horizontal = false,
): Range & { active: boolean; before: number; after: number } {
  const { count, pitch, perLine, offset } = layout;
  const active = count > WINDOW_FROM;
  const [range, setRange] = useState<Range>(() => visibleRange(layout, 0, window.innerHeight));

  const update = useCallback(() => {
    const el = scroller();
    if (!el) return;
    const position = horizontal ? el.scrollLeft : el.scrollTop;
    const size = horizontal ? el.clientWidth : el.clientHeight;
    const next = visibleRange({ count, pitch, perLine, offset }, position, size);
    setRange((prev) => (prev.start === next.start && prev.end === next.end ? prev : next));
    // `scroller` só lê uma ref: pode mudar a cada desenho.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [count, pitch, perLine, offset, horizontal]);

  useLayoutEffect(() => {
    const el = scroller();
    if (!active || !el) return;
    update();
    el.addEventListener("scroll", update, { passive: true });
    const resized = new ResizeObserver(update);
    resized.observe(el);
    return () => {
      el.removeEventListener("scroll", update);
      resized.disconnect();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active, update]);

  if (!active) return { active, start: 0, end: count, before: 0, after: 0 };
  // Até a próxima medida, o intervalo pode ser o de uma lista maior.
  const end = Math.min(range.end, count);
  const shown = { start: Math.min(range.start, end), end };
  return { active, ...shown, ...hiddenSpace(layout, shown) };
}
