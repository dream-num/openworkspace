import type { MeetingSummary, SummaryItem } from "@open-workspace/core/call-artifacts";
import { WorkspaceError } from "@open-workspace/core/errors";
import { modelBatches } from "@open-workspace/server-core/models";

type Overview = NonNullable<MeetingSummary["overview"]>;

/** Old minutes and corrected points need no provider request. Prefer the latest conclusions over earlier proposals. */
export function overviewFromPoints(items: SummaryItem[]): Overview | undefined {
  if (items.length < 2) return;
  const decisions = items.filter((item) => item.kind === "decision");
  const actions = items.filter((item) => item.kind === "action");
  const selected = decisions.length ? [...decisions.slice(-2), ...actions.slice(0, 1)] : items.slice(0, 3);
  const unique = [...new Map(selected.map((point) => [point.text.trim(), point])).values()];
  if (unique.length < 2) return;
  const evidence = unique.flatMap((point) => point.evidence.slice(0, 1));
  if (!evidence.length) return;
  const text = unique
    .map((point) => {
      const split = point.text.indexOf("\n\n");
      if (split <= 0) return point.text.trim();
      if (point.kind === "action") return point.text.slice(0, split).trim();
      return point.text.slice(split + 2).trim();
    })
    .join(" ");
  return { text, evidence: [...new Map(evidence.map((cite) => [cite.segmentId, cite])).values()] };
}

/** Mixed model versions can omit an introduction for just the section that corrected an earlier decision. */
export function overviewInputs<T extends { kind: string }>(sections: T[][]): T[] {
  if (!sections.some((section) => section.some((item) => item.kind === "overview"))) return [];
  return sections.flatMap((section) => {
    const introductions = section.filter((item) => item.kind === "overview");
    return introductions.length ? introductions : section;
  });
}

/** Reduce bounded batches of introductions. Only the original, verified passages can supply timestamps. */
export async function combineOverviews(
  parts: Overview[],
  summarize: (entries: { id: string; text: string }[]) => Promise<{ text: string; sources: string[] }>,
): Promise<Overview | undefined> {
  let level = parts;
  while (level.length > 1) {
    const groups = modelBatches(level, 6000, (part) => JSON.stringify({ id: String(level.length), text: part.text }));
    if (groups.length === level.length) return;
    const next: Overview[] = [];
    for (const group of groups) {
      if (group.length === 1) {
        next.push(group[0]);
        continue;
      }
      const entries = group.map(({ text }, i) => ({ id: String(i), text }));
      const byId = new Map(entries.map(({ id }, i) => [id, group[i]]));
      const answer = await summarize(entries);
      const citations = answer.sources.flatMap((id) => {
        const part = byId.get(id);
        if (!part) throw new WorkspaceError("invalid_input", "The overview cited an unknown meeting section.");
        return part.evidence;
      });
      if (!answer.text.trim() || !citations.length) return;
      next.push({
        text: answer.text.trim(),
        evidence: [...new Map(citations.map((cite) => [cite.segmentId, cite])).values()],
      });
    }
    level = next;
  }
  return level[0];
}
