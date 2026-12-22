/** Junta pedidos simultâneos de uma mesma tarefa em uma só execução. */
export function singleFlight<T>(task: () => Promise<T>) {
  let pending: Promise<T> | null = null;
  const run = () => {
    pending ??= task().finally(() => {
      pending = null;
    });
    return pending;
  };
  return {
    run,
    /** Para depois de uma mudança: o que já estava em andamento pode estar velho. */
    async fresh() {
      await pending?.catch(() => {});
      return run();
    },
  };
}
