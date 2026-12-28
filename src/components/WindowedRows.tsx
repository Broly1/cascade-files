import { useRef, type ReactNode } from "react";
import { useWindowed } from "../hooks/useWindowed";
import type { FileEntry } from "../types/files";

interface Props {
  entries: FileEntry[];
  rowHeight: number;
  /** A margem interna da área que rola, que é o elemento em volta. */
  offset?: number;
  children: (entry: FileEntry, index: number) => ReactNode;
}

/** As linhas de uma lista, só as que estão perto da tela se forem muitas. */
export function WindowedRows({ entries, rowHeight, offset = 0, children }: Props) {
  const top = useRef<HTMLDivElement>(null);
  const layout = { count: entries.length, pitch: rowHeight, perLine: 1, offset };
  const rows = useWindowed(() => top.current?.parentElement ?? null, layout);
  return (
    <>
      <div ref={top} style={{ height: rows.before }} />
      {entries.slice(rows.start, rows.end).map((entry, i) => children(entry, rows.start + i))}
      <div style={{ height: rows.after }} />
    </>
  );
}
