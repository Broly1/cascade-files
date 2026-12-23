/** Folga entre a barra e as pontas da área. */
const GAP = 2;
const MIN_LENGTH = 36;
const MAX_LENGTH = 120;

export interface Thumb {
  start: number;
  length: number;
  /** Quanto o conteúdo rola para cada pixel que a barra anda. */
  ratio: number;
}

/**
 * Tamanho e posição da barra, ou `null` se não há o que rolar. O tamanho mostra quanto
 * do conteúdo está à vista, mas só até um limite: uma barra enorme chama atenção demais.
 */
export function thumbOf(view: number, content: number, offset: number): Thumb | null {
  const hidden = content - view;
  const track = view - 2 * GAP;
  if (hidden <= 1 || track <= 0) return null;
  const length = Math.min(track, Math.max(MIN_LENGTH, Math.min(MAX_LENGTH, (track * view) / content)));
  const travel = track - length;
  const progress = Math.max(0, Math.min(1, offset / hidden));
  return { start: GAP + travel * progress, length, ratio: travel > 0 ? hidden / travel : 0 };
}
