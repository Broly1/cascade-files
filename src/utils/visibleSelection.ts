import type { FileEntry } from "../types/files";

interface ColumnSelection {
  entries: FileEntry[];
  selected: string | null;
  selectedPaths: string[];
}

/** Os itens marcados que também estão na tela; uma ação nunca alcança os demais. */
export function visibleSelection(col: ColumnSelection, visible: FileEntry[]): FileEntry[] {
  const marked = new Set(col.selectedPaths);
  if (col.selected) marked.add(col.selected);
  const shown = new Set(visible.map((e) => e.path));
  return col.entries.filter((e) => marked.has(e.path) && shown.has(e.path));
}
