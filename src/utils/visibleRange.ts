export interface Layout {
  count: number;
  /** De uma linha à seguinte, em pixels. Todas têm o mesmo tamanho. */
  pitch: number;
  /** Itens por linha, na grade. */
  perLine: number;
  /** O que há antes da primeira linha, como a margem interna da lista. */
  offset: number;
}

export interface Range {
  start: number;
  end: number;
}

/**
 * Os itens que precisam existir para preencher a tela, com uma tela de folga para cada
 * lado. Anda em saltos do tamanho da folga: rolar um pouco não muda nada.
 */
export function visibleRange(layout: Layout, position: number, size: number): Range {
  const { count, pitch, perLine, offset } = layout;
  const spare = Math.max(5, Math.ceil(size / pitch));
  const lines = Math.ceil(count / perLine);
  // Com menos itens que antes, a posição pode ter passado do fim.
  const last = Math.max(0, lines - Math.ceil(size / pitch));
  const top = Math.min(last, Math.max(0, Math.floor((position - offset) / pitch)));
  const first = Math.max(0, Math.floor(top / spare) * spare - spare);
  return {
    start: first * perLine,
    end: Math.min(count, (first + 4 * spare) * perLine),
  };
}

/** O espaço, em pixels, das linhas que não existem antes e depois de `range`. */
export function hiddenSpace(layout: Layout, range: Range): { before: number; after: number } {
  const { count, pitch, perLine } = layout;
  return {
    before: Math.floor(range.start / perLine) * pitch,
    after: (Math.ceil(count / perLine) - Math.ceil(range.end / perLine)) * pitch,
  };
}

/** Para onde rolar para o item aparecer inteiro; a mesma posição se ele já aparece. */
export function revealPosition(
  layout: Layout,
  index: number,
  position: number,
  size: number,
  margin = 4,
): number {
  const top = layout.offset + Math.floor(index / layout.perLine) * layout.pitch;
  const bottom = top + layout.pitch;
  if (top - margin < position) return Math.max(0, top - margin);
  if (bottom + margin > position + size) return bottom + margin - size;
  return position;
}
