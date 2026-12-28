/**
 * A tecla de um atalho, em minúscula. Num teclado cirílico ou grego, Ctrl+V chega como
 * "м" ou "ω": aí vale a posição da tecla, como nos demais programas.
 */
export function shortcutKey(ev: { key: string; code: string }): string {
  const key = ev.key.toLowerCase();
  const latin = /^Key([A-Z])$/.exec(ev.code)?.[1];
  return latin && key.length === 1 && key > "\x7f" && !/\p{Script=Latin}/u.test(key)
    ? latin.toLowerCase()
    : key;
}
