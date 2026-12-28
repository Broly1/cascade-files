import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api } from "../api/tauri";
import type { TransferAnswer, TransferProgress, TransferQuestion } from "../types/files";

/** As perguntas das cópias em andamento, uma de cada vez. */
export function useTransferQuestions() {
  const [questions, setQuestions] = useState<TransferQuestion[]>([]);

  useEffect(() => {
    const tauriInternals = (
      window as unknown as { __TAURI_INTERNALS__?: { transformCallback?: unknown } }
    ).__TAURI_INTERNALS__;
    if (typeof tauriInternals?.transformCallback !== "function") return;
    const listening = [
      listen<TransferQuestion>("transfer-question", ({ payload }) =>
        setQuestions((prev) => [...prev, payload]),
      ),
      // Cancelada pelo cartão do andamento, a pergunta dela não faz mais sentido.
      listen<TransferProgress>("transfer-progress", ({ payload }) => {
        if (payload.done) setQuestions((prev) => prev.filter((q) => q.id !== payload.id));
      }),
    ];
    return () => {
      for (const stop of listening) void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  const answer = useCallback((asked: TransferQuestion, reply: TransferAnswer) => {
    setQuestions((prev) => prev.filter((q) => q !== asked));
    if (reply.choice === "cancel") void api.cancelTransfer(asked.id);
    else void api.answerTransfer(asked.id, asked.number, reply);
  }, []);

  return { question: questions[0] ?? null, answer };
}
