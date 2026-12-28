import type { AttentionNextCardResponse, AttentionResumeWindow } from "@open-workspace/core/attention";

export type ResumeWindow = AttentionResumeWindow | "quiet" | undefined;
export const SHORT_SNOOZE_MINUTES = 15;

type Delivery = Pick<
  AttentionNextCardResponse,
  "pausedUntil" | "focusUntil" | "busy" | "waitingCount" | "evaluatedAt"
> & { item?: { id: string } };

/** Track the first post-pause cutoff and space only its backlog. Polls must not extend the interval. */
export function resumedCard(previous: ResumeWindow, next: Delivery): ResumeWindow {
  if (next.pausedUntil || next.focusUntil) return "quiet";
  if (!previous) return;
  if (!next.item || next.evaluatedAt === undefined) return next.busy || next.waitingCount ? previous : undefined;
  if (previous !== "quiet" && next.item.id === previous.lastId) return previous;
  return {
    resumedAt: previous === "quiet" ? next.evaluatedAt : previous.resumedAt,
    lastId: next.item.id,
    nextAt: next.evaluatedAt + SHORT_SNOOZE_MINUTES * 60_000,
  };
}
