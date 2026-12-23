export const DEFAULT_WIDTH = 250;
export const MIN_WIDTH = 160;
export const MAX_WIDTH = 520;

const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);

/** Se todas as colunas cabem com a largura escolhida. */
export function allFit(preferred: number[], viewWidth: number): boolean {
  return viewWidth <= 0 || sum(preferred) <= viewWidth;
}

/**
 * A largura de cada coluna. Se todas cabem, é a escolhida. Se não, elas dividem o
 * espaço para que um número inteiro de colunas o preencha: qualquer grupo de `n`
 * vizinhas soma exatamente `viewWidth`, e nenhuma aparece cortada.
 */
export function layoutColumns(preferred: number[], viewWidth: number): number[] {
  if (allFit(preferred, viewWidth)) return preferred;
  const view = Math.floor(viewWidth);
  const average = sum(preferred) / preferred.length;
  const most = Math.max(1, Math.min(preferred.length, Math.floor(view / MIN_WIDTH)));
  const n = Math.max(1, Math.min(most, Math.round(view / average)));
  return preferred.map((_, i) => {
    const slot = i % n;
    return Math.floor(((slot + 1) * view) / n) - Math.floor((slot * view) / n);
  });
}

/** Onde cada coluna começa. */
export function columnStarts(widths: number[]): number[] {
  let left = 0;
  return widths.map((width) => {
    const start = left;
    left += width;
    return start;
  });
}

/** A coluna que começa mais perto desta posição. */
export function nearestColumn(starts: number[], left: number): number {
  let best = 0;
  starts.forEach((start, i) => {
    if (Math.abs(start - left) < Math.abs(starts[best] - left)) best = i;
  });
  return best;
}
