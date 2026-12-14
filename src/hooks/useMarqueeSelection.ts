import { useCallback, useEffect, useRef, useState } from "react";

export interface MarqueeRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

interface UseMarqueeOptions {
  itemSelector: string;
  getInitialSelected: () => string[];
  onSelectPaths: (paths: string[]) => void;
}

function samePathList(a: string[], b: string[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

export function useMarqueeSelection({
  itemSelector,
  getInitialSelected,
  onSelectPaths,
}: UseMarqueeOptions) {
  const [marqueeRect, setMarqueeRect] = useState<MarqueeRect | null>(null);
  const cleanupRef = useRef<(() => void) | null>(null);
  const suppressClickRef = useRef(false);

  const optsRef = useRef({ itemSelector, getInitialSelected, onSelectPaths });
  optsRef.current = { itemSelector, getInitialSelected, onSelectPaths };

  useEffect(() => {
    return () => {
      cleanupRef.current?.();
    };
  }, []);

  const handlePointerDown = useCallback((ev: React.PointerEvent<HTMLElement>) => {
    if (ev.button !== 0) return;
    const target = ev.target as HTMLElement | null;
    if (
      target?.closest(
        ".list-row, .grid-card, .row, .list-header, .col-resizer, button, input, a",
      )
    ) {
      return;
    }

    const container = ev.currentTarget;
    const initialRect = container.getBoundingClientRect();
    const startContentX = ev.clientX - initialRect.left + container.scrollLeft;
    const startContentY = ev.clientY - initialRect.top + container.scrollTop;
    const origClientX = ev.clientX;
    const origClientY = ev.clientY;
    const additive = ev.ctrlKey || ev.metaKey;
    const basePaths = additive ? optsRef.current.getInitialSelected() : [];
    let lastEmitted = basePaths;
    let active = false;

    cleanupRef.current?.();

    const finish = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("blur", onUp);
      cleanupRef.current = null;
      setMarqueeRect(null);
      if (active) {
        window.requestAnimationFrame(() => {
          suppressClickRef.current = false;
        });
      } else if (!additive && basePaths.length === 0) {
        const cur = optsRef.current.getInitialSelected();
        if (cur.length > 0) {
          optsRef.current.onSelectPaths([]);
        }
      }
    };

    const onMove = (moveEv: PointerEvent) => {
      if (!active) {
        if (Math.hypot(moveEv.clientX - origClientX, moveEv.clientY - origClientY) < 5) {
          return;
        }
        active = true;
        suppressClickRef.current = true;
      }

      const cRect = container.getBoundingClientRect();
      const startClientX = cRect.left - container.scrollLeft + startContentX;
      const startClientY = cRect.top - container.scrollTop + startContentY;

      const clampedStartX = Math.max(cRect.left, Math.min(cRect.right, startClientX));
      const clampedStartY = Math.max(cRect.top, Math.min(cRect.bottom, startClientY));
      const clampedCurX = Math.max(cRect.left, Math.min(cRect.right, moveEv.clientX));
      const clampedCurY = Math.max(cRect.top, Math.min(cRect.bottom, moveEv.clientY));

      const left = Math.min(clampedStartX, clampedCurX);
      const top = Math.min(clampedStartY, clampedCurY);
      const right = Math.max(clampedStartX, clampedCurX);
      const bottom = Math.max(clampedStartY, clampedCurY);

      setMarqueeRect({
        left,
        top,
        width: right - left,
        height: bottom - top,
      });

      const hitPaths: string[] = [];
      const items = container.querySelectorAll<HTMLElement>(optsRef.current.itemSelector);
      items.forEach((el) => {
        const p = el.dataset.entryPath;
        if (!p) return;
        const r = el.getBoundingClientRect();
        if (r.right >= left && r.left <= right && r.bottom >= top && r.top <= bottom) {
          hitPaths.push(p);
        }
      });

      const merged = additive ? [...basePaths] : [];
      const seen = new Set(merged);
      for (const p of hitPaths) {
        if (!seen.has(p)) {
          seen.add(p);
          merged.push(p);
        }
      }

      if (!samePathList(merged, lastEmitted)) {
        lastEmitted = merged;
        optsRef.current.onSelectPaths(merged);
      }
    };

    const onUp = () => finish();

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("blur", onUp);
    cleanupRef.current = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("blur", onUp);
    };
  }, []);

  const handleClickCapture = useCallback((ev: React.MouseEvent<HTMLElement>) => {
    if (suppressClickRef.current) {
      ev.stopPropagation();
      ev.preventDefault();
      suppressClickRef.current = false;
    }
  }, []);

  return {
    marqueeRect,
    handlePointerDown,
    handleClickCapture,
  };
}
