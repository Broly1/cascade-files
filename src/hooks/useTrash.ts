import { useRef, useState } from "react";
import { api } from "../api/tauri";
import type { I18nApi } from "../i18n";
import type { FileEntry, FsIssue } from "../types/files";
import { describeUserError } from "../utils/userError";

interface Options {
  notify: (message: string) => void;
  t: I18nApi["t"];
  /** Recarrega as pastas à vista. */
  reload: () => Promise<void>;
  /** Onde não há Lixeira, pergunta se é para apagar de vez. */
  askDelete: (entries: FileEntry[]) => void;
}

export interface TrashFailure {
  title: "trashEmptyFailed" | "trashDeleteFailed";
  issues: FsIssue[];
}

const pathsOf = (entries: FileEntry[]) => entries.map((entry) => entry.path);

/** Mandar para a Lixeira, restaurar, excluir e esvaziar. */
export function useTrash({ notify, t, reload, askDelete }: Options) {
  // As falhas ficam numa janela: num aviso que some não daria tempo de ler.
  const [failure, setFailure] = useState<TrashFailure | null>(null);
  const [emptying, setEmptying] = useState(false);
  const [busy, setBusy] = useState(false);
  const running = useRef(false);

  /** Um pedido por vez: o segundo disputaria os mesmos itens e acusaria erro à toa. */
  const exclusive = async (task: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await task();
    } finally {
      // Mesmo quando falha, parte pode ter saído ou voltado.
      await reload();
      running.current = false;
      setBusy(false);
    }
  };

  const moveToTrash = (entries: FileEntry[]) =>
    exclusive(async () => {
      try {
        const left = new Set(await api.moveToTrash(pathsOf(entries)));
        if (left.size) {
          askDelete(entries.filter((entry) => left.has(entry.path)));
          return;
        }
        notify(
          entries.length === 1
            ? t("movedOneToTrash", { name: entries[0].name })
            : t("movedManyToTrash", { count: entries.length }),
        );
      } catch (e) {
        notify(describeUserError(e, t));
      }
    });

  const restore = (entries: FileEntry[]) =>
    exclusive(async () => {
      try {
        await api.restoreFromTrash(pathsOf(entries), t("copyLabel"));
        notify(
          entries.length === 1
            ? t("restoredOne", { name: entries[0].name })
            : t("restoredMany", { count: entries.length }),
        );
      } catch (e) {
        notify(describeUserError(e, t));
      }
    });

  /** Mostra o que não saiu ou avisa que terminou; o resto saiu nos dois casos. */
  const remove = async (
    task: Promise<FsIssue[]>,
    title: TrashFailure["title"],
    done: "deletedPermanentlyToast" | "trashEmptiedToast",
  ) => {
    try {
      const issues = await task;
      if (issues.length) setFailure({ title, issues });
      else notify(t(done));
    } catch (e) {
      notify(describeUserError(e, t));
    }
  };

  const deleteWith = async (
    request: (paths: string[]) => Promise<FsIssue[]>,
    entries: FileEntry[],
  ) => {
    if (!entries.length) return;
    await exclusive(async () => {
      notify(t("deletingPermanently"));
      await remove(
        request(pathsOf(entries)),
        "trashDeleteFailed",
        "deletedPermanentlyToast",
      );
    });
  };

  const deletePermanently = (entries: FileEntry[]) => deleteWith(api.deletePermanently, entries);
  const deleteWithoutTrash = (entries: FileEntry[]) => deleteWith(api.deleteWithoutTrash, entries);

  const empty = () =>
    exclusive(async () => {
      setEmptying(true);
      await remove(api.emptyTrash(), "trashEmptyFailed", "trashEmptiedToast");
      setEmptying(false);
    });

  return {
    moveToTrash,
    restore,
    deletePermanently,
    deleteWithoutTrash,
    empty,
    emptying,
    busy,
    failure,
    dismissFailure: () => setFailure(null),
  };
}
