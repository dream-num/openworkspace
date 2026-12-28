/*
 * A value the server keeps, shown at once with the changes still on their way to it. Each change is sent after the one
 * before it, because the server adds a single choice to what it holds. One that is refused leaves again, and what was
 * chosen after it stays. Several components may show one value: they share the instance and its listeners.
 */
export interface ServerValue<View, Change> {
  /** What to show: the server's last answer with the changes on their way applied. */
  shown(): View | undefined;
  /** Asks the server again. Calls of one moment, such as two components hearing the same event, ask once. */
  refresh(): Promise<void>;
  /** Applies a change here and sends it. Rejects with the server's reason once it was taken back. */
  change(change: Change): Promise<void>;
  listen(listener: () => void): () => void;
}

export function serverValue<View, Change>({
  first,
  load,
  send,
  apply,
  keep,
}: {
  first?: View;
  load(): Promise<View>;
  send(change: Change): Promise<View>;
  apply(view: View, change: Change): View;
  keep?(view: View): void;
}): ServerValue<View, Change> {
  let confirmed = first;
  let shown = first;
  let waiting: { change: Change }[] = [];
  let line: Promise<unknown> = Promise.resolve();
  let asking: Promise<void> | undefined;
  // An answer counts only when nothing was asked or changed after its question left.
  let turn = 0;
  let stale = false;
  const listeners = new Set<() => void>();
  function show() {
    shown =
      confirmed === undefined ? undefined : waiting.reduce<View>((view, entry) => apply(view, entry.change), confirmed);
    for (const listener of listeners) listener();
  }
  function confirm(view: View) {
    confirmed = view;
    keep?.(view);
  }
  async function ask() {
    asking = undefined;
    if (waiting.length) {
      stale = true;
      return;
    }
    stale = false;
    const mine = ++turn;
    const view = await load();
    if (mine !== turn) return;
    confirm(view);
    show();
  }
  const refresh = () => (asking ??= Promise.resolve().then(ask));
  return {
    shown: () => shown,
    refresh,
    change(change) {
      const entry = { change };
      turn++;
      waiting = [...waiting, entry];
      show();
      const sent = line.then(async () => {
        try {
          confirm(await send(change));
        } catch (failure) {
          // The refusal may mean that someone decided otherwise meanwhile.
          stale = true;
          throw failure;
        } finally {
          waiting = waiting.filter((other) => other !== entry);
          show();
          if (stale && !waiting.length) void refresh().catch(() => {});
        }
      });
      line = sent.catch(() => {});
      return sent;
    },
    listen(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
