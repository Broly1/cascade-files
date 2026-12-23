import { useState, type ImgHTMLAttributes } from "react";

/**
 * Um `<img>` que não pisca. O fundo branco das prévias, que serve às partes
 * transparentes da imagem, só entra junto com ela: antes, aparecia um quadro branco.
 */
export function Picture({ src, onLoad, ...rest }: ImgHTMLAttributes<HTMLImageElement>) {
  const [loaded, setLoaded] = useState<string>();
  return (
    <img
      {...rest}
      src={src}
      // Sem isto, o fundo ainda apareceria sozinho enquanto a imagem é decodificada.
      decoding="sync"
      data-loading={loaded !== src || undefined}
      onLoad={(e) => {
        setLoaded(src);
        onLoad?.(e);
      }}
    />
  );
}
