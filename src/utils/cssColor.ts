/** Vermelho, verde, azul e opacidade, de 0 a 255. */
export type Rgba = [number, number, number, number];

/** A cor que uma variável do CSS tem agora, seja qual for a forma em que foi escrita. */
export function cssVarColor(name: string, opacity = 1): Rgba {
  const probe = document.createElement("div");
  probe.style.backgroundColor = `var(${name})`;
  document.body.append(probe);
  const color = getComputedStyle(probe).backgroundColor;
  probe.remove();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const context = canvas.getContext("2d");
  if (!context) return [0, 0, 0, 0];
  context.fillStyle = color;
  context.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
  return [r, g, b, Math.round(a * opacity)];
}
