/** É uma tela do próprio app, e não uma pasta no disco? */
export const isVirtual = (path: string) => path.startsWith("cascade://");
