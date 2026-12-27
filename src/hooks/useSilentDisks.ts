import { useEffect, useRef, useState } from "react";
import { api } from "../api/tauri";

const RETRY_MS = 5000;

/**
 * Com a Lixeira aberta, espera os discos de rede que não responderam a tempo. Quando um
 * responde, recarrega a lista; os que continuam calados são devolvidos pelo nome.
 */
export function useSilentDisks(inTrash: boolean, reload: () => Promise<void>): string[] {
  const [silent, setSilent] = useState<string[]>([]);
  const latestReload = useRef(reload);
  latestReload.current = reload;

  useEffect(() => {
    if (!inTrash) return;
    let open = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const wait = async () => {
      const disks = await api.waitTrashDisks().catch(() => null);
      if (!open || !disks) return;
      setSilent(disks.silent);
      if (disks.arrived) await latestReload.current();
      // Continua mesmo sem nenhum calado: um disco pode parar de responder depois.
      if (open) timer = setTimeout(() => void wait(), RETRY_MS);
    };
    void wait();
    return () => {
      open = false;
      clearTimeout(timer);
      setSilent([]);
    };
  }, [inTrash]);

  return silent;
}
