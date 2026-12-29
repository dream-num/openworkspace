interface CollaborationCache {
  readonly saveTaskMap: ReadonlyMap<string, number>;
  exhaustSavingTask(): Promise<void>;
}

/** The SDK takes a snapshot of its scheduled and active writes at each drain. Changes made while it
 * writes may schedule another one for this user and unit. A blocked browser store must not hang a save. */
export async function flushCollaborationCache(cache: CollaborationCache, key: string, deadline: number): Promise<void> {
  const timedOut = () => new Error("The browser did not finish saving this document's collaboration state in time.");
  while (cache.saveTaskMap.has(key)) {
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw timedOut();
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      await Promise.race([
        cache.exhaustSavingTask(),
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => reject(timedOut()), remaining);
        }),
      ]);
    } finally {
      clearTimeout(timer);
    }
  }
}

export interface CollaborationFlushTarget {
  status(): string;
  pending(): boolean;
  cache: CollaborationCache;
  cacheKey: string;
}

/**
 * Waits for a collaborated document to finish syncing and draining its local cache.
 * When collaboration is offline (e.g. network drop or stopped by license), drains the local cache
 * and returns immediately when no writes are pending or when `allowOffline` is set (navigation/unmount),
 * so leaving an editor is never blocked for the full timeout.
 */
export async function waitForCollaborationFlush(
  target: CollaborationFlushTarget,
  options?: { allowOffline?: boolean; timeoutMs?: number; pollMs?: number },
): Promise<void> {
  const deadline = Date.now() + (options?.timeoutMs ?? 30_000);
  const pollMs = options?.pollMs ?? 50;
  for (;;) {
    const now = target.status();
    if (now === "not_collab") return;
    if (now === "offline") {
      await flushCollaborationCache(target.cache, target.cacheKey, deadline);
      if (!target.pending() || options?.allowOffline) return;
    }
    if (now === "synced" && !target.pending()) {
      await flushCollaborationCache(target.cache, target.cacheKey, deadline);
      // An edit can arrive while the cache is writing. A navigation or export must include it too.
      if (target.status() === "synced" && !target.pending()) return;
    }
    if (now === "conflict") throw new Error("This document's changes conflict with the server's. Reload it.");
    if (Date.now() > deadline) throw new Error("The edits could not be handed to the workspace server in time.");
    await new Promise((resolve) => setTimeout(resolve, pollMs));
  }
}

/** How long closing a document waits for its last changes to be sent, where they can be. */
const SENDS = 3000;
/**
 * Whether a document may be closed with changes that only the client has. At once without a network. With one they are
 * sent first, so that the others see them now, unless that takes long.
 */
export function leaving(isOffline: () => boolean) {
  let asked = 0,
    last = 0;
  return (now = Date.now()) => {
    // It is asked again and again while somebody waits. After a pause it is about another time of leaving.
    if (now - last > 1000) asked = now;
    last = now;
    return isOffline() || now - asked > SENDS;
  };
}
