import { createHash } from "node:crypto";
import type { AgendaActionItem } from "@open-workspace/core/call-agenda";
import type { MeetingSummary, SummaryItem, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import type { PeopleSearchResult } from "@open-workspace/core/people";
import type { MeetingActionProposal } from "@open-workspace/server-core/call-permissions";
import type { MeetingSummaryRecord } from "./repository.ts";

export type QuotedName = { phrase: string; segmentId: string };

// Some providers return a pronoun in the owner field even when asked for a name.
function firstPerson(name: string) {
  return /^(?:\u6211|\u672c\u4eba|\u6211\u81ea\u5df1|i|me|myself)$/iu.test(name);
}

/** A model supplies words, never a user ID. Searching must include all exact matches to disambiguate a name. */
export async function suggestedOwner(
  quote: QuotedName,
  cited: TranscriptSegment[],
  find: (name: string) => Promise<PeopleSearchResult>,
): Promise<SummaryItem["suggestedOwner"]> {
  const name = quote.phrase.trim();
  const passage = cited.find((segment) => segment.segmentId === quote.segmentId);
  if (!name || !passage || firstPerson(name)) return;
  // Latin names must be whole words even when the surrounding sentence uses another script.
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const latin = "[\\p{Script=Latin}\\p{N}_]";
  const before = /^\p{Script=Latin}/u.test(name) ? `(?<!${latin})` : "";
  const after = /\p{Script=Latin}$/u.test(name) ? `(?!${latin})` : "";
  if (!new RegExp(before + escaped + after, "u").test(passage.text)) return;
  const matches = await find(name);
  const normalize = (value: string) => value.trim().normalize("NFKC").toLowerCase();
  const label = normalize(name);
  const exact = matches.results.filter((person) => {
    if (person.kind !== "person") return false;
    const full = normalize(person.name);
    return full === label || full.split(/\s+/u)[0] === label || (person.email && normalize(person.email) === label);
  });
  return {
    name,
    segmentId: quote.segmentId,
    ...(!matches.more && exact.length === 1 && !exact[0].guest && { user: exact[0].id }),
  };
}

// A promise is a suggestion to the editor, never input to automatic delivery.
// Only consider a direct first-person clause that names this deliverable.
function promises(words: string, title: string) {
  if (
    /["\u201c\u201d\u300c\u300d\u300e\u300f?\uff1f]|\u5982\u679c|\u5047\u5982|\u53ef\u80fd|\u6bd4\u5982|\u4f8b\u5982|\u4e3e\u4f8b|\u8f6c\u8ff0|\u4ed6\u8bf4|\u5979\u8bf4|\u4e0d|\u53d6\u6d88|\u6539\u4e3a|\u6539\u7531|\u6362\u6210|\u6539\u6210|\u8f6c\u4ea4|\u53e6\u7531/u.test(
      words,
    )
  )
    return false;
  if (
    /\b(?:if|said|says|example|maybe|might|unless|not|never|no|won['\u2019]t|instead|actually|reassign|cancel)\b/iu.test(
      words,
    )
  )
    return false;

  // Require the whole deliverable in the same clause. Sharing a noun like "report"
  // with a subsequent speaker's task is insufficient.
  const normalize = (text: string) =>
    text
      .toLowerCase()
      .replace(/\b(?:the|an|a)\s+/gu, "")
      .replace(/[.\u3002!\uff01]+$/u, "")
      .trim();
  const task = normalize(title);
  const chinese = /\p{Script=Han}/u.test(task);
  if (chinese ? task.length < 4 : task.split(/\s+/u).length < 2) return false;
  for (const part of words.split(/[.\u3002\uff01!\uff1b;\uff0c,\n]/u)) {
    const clause = part.trim();
    const pledge = chinese
      ? clause.match(
          /^(?:\u7531\u6211|\u6211\u6765|\u6211\u4f1a|\u6211\u8d1f\u8d23|\u6211\u5c06|\u6211\u627f\u8bfa|(?:\u5468[\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u65e5]|\u4eca\u5929|\u660e\u5929|\u540e\u5929)(?:\u4e0a\u5348|\u4e0b\u5348|\u4e0b\u73ed\u524d)?\u7531\u6211)(.+)$/u,
        )
      : clause.match(/^i(?:['\u2019]ll| will| shall)\s+(.+)$/iu);
    if (!pledge) continue;
    const work = normalize(pledge[1]);
    if (
      /^(?:\u8ba9|\u8bf7|\u95ee|\u5efa\u8bae|\u8003\u8651|\u5c1d\u8bd5|\u8bd5\u8bd5|ask\b|try\b|consider\b|suggest\b)/u.test(
        work,
      )
    )
      continue;
    if (work === task || (!chinese && work.startsWith(task + " by "))) return true;
  }
  return false;
}

export function commitmentSegment(item: SummaryItem, byId: ReadonlyMap<string, TranscriptSegment>) {
  if (item.kind !== "action" || item.assigneeId || item.ownerCleared || item.evidence.length !== 1) return;
  if (item.suggestedOwner && (item.suggestedOwner.user || !firstPerson(item.suggestedOwner.name))) return;
  const segment = byId.get(item.evidence[0].segmentId);
  if (!segment || (segment.speaker.label && !segment.speaker.confirmedUserId)) return;
  if (promises(segment.text, item.text)) return segment.segmentId;
}

export function indexAgendaActions(agenda: AgendaActionItem[], items: SummaryItem[]) {
  // A title alone cannot disambiguate two assignments. Never let the last speaker
  // assign both actions or transfer acceptance between unrelated commitments.
  const agendaActions = new Map<string, AgendaActionItem>();
  const ambiguous = new Set<string>();
  for (const action of agenda) {
    const key = action.text.trim().toLowerCase();
    if (agendaActions.has(key)) ambiguous.add(key);
    agendaActions.set(key, action);
  }
  const seen = new Set<string>();
  for (const item of items) {
    if (item.kind !== "action") continue;
    const key = item.text.trim().toLowerCase();
    if (seen.has(key)) ambiguous.add(key);
    seen.add(key);
  }
  for (const key of ambiguous) agendaActions.delete(key);
  return agendaActions;
}

function actions(items: SummaryItem[]) {
  const positions = new Map<string, number>();
  return items.flatMap((point, item) => {
    if (point.kind !== "action" || !point.evidence.length) return [];
    const evidence = JSON.stringify(point.evidence.map((cite) => cite.segmentId).sort());
    const occurrence = positions.get(evidence) ?? 0;
    positions.set(evidence, occurrence + 1);
    return [{ point, item, evidence, slot: point.actionSlot ?? occurrence }];
  });
}

/** Exact earlier labels survive reordering. Remaining active slots follow edits; left-out slots stay reserved. */
export function anchorActions(
  items: SummaryItem[],
  previous?: Pick<MeetingSummaryRecord, "actionHistory" | "structuredResult">,
) {
  const prior = actions(previous?.structuredResult ?? []);
  const history = [...(previous?.actionHistory ?? [])];
  // Group once by evidence. A long meeting can have hundreds of unrelated actions,
  // and each label can have several historical slots, including retired ones.
  type Group = {
    labels: Map<string, Set<number>>;
    active: number[];
    points: SummaryItem[];
    next: number;
  };
  const groups = new Map<string, Group>();
  function groupFor(evidence: string) {
    let group = groups.get(evidence);
    if (!group) {
      group = { labels: new Map(), active: [], points: [], next: 0 };
      groups.set(evidence, group);
    }
    return group;
  }
  function remember(evidence: string, title: string, slot: number, saved = false) {
    const group = groupFor(evidence);
    let slots = group.labels.get(title);
    if (!slots) {
      slots = new Set();
      group.labels.set(title, slots);
    }
    if (!saved && !slots.has(slot)) history.push({ evidence, title, slot });
    slots.add(slot);
    group.next = Math.max(group.next, slot + 1);
  }
  for (const old of history) remember(old.evidence, old.title, old.slot, true);
  for (const { evidence, point, slot } of prior) {
    remember(evidence, point.text, slot);
    groupFor(evidence).active.push(slot);
  }
  const ordered = new Set<string>();
  for (const { evidence, point } of actions(items)) {
    ordered.add(evidence);
    groupFor(evidence).points.push(point);
  }
  for (const evidence of ordered) {
    const group = groupFor(evidence);
    const used = new Set<number>();
    // Only carried items have a slot before matching. A renamed action may
    // now share a label with a sibling, but it must keep its original task.
    for (const point of group.points) {
      if (point.actionSlot !== undefined) used.add(point.actionSlot);
    }
    const candidates = new Map<string, IterableIterator<number>>();
    for (const point of group.points) {
      if (point.actionSlot !== undefined) continue;
      const slots = group.labels.get(point.text);
      if (!slots) continue;
      let remaining = candidates.get(point.text);
      if (!remaining) {
        remaining = slots.values();
        candidates.set(point.text, remaining);
      }
      let candidate = remaining.next();
      while (!candidate.done && used.has(candidate.value)) candidate = remaining.next();
      if (!candidate.done) {
        point.actionSlot = candidate.value;
        used.add(candidate.value);
      }
    }
    let cursor = 0;
    for (const point of group.points) {
      while (cursor < group.active.length && used.has(group.active[cursor])) cursor++;
      point.actionSlot ??= group.active[cursor++] ?? group.next++;
      remember(evidence, point.text, point.actionSlot);
    }
  }
  return history;
}

/** A person's owner correction follows the same action through proofreading of other passages. */
export function retainOwners(
  items: SummaryItem[],
  previous: SummaryItem[],
  before: TranscriptSegment[],
  after: TranscriptSegment[],
) {
  const unchanged = new Set<string>();
  const original = new Map(before.map((segment) => [segment.segmentId, segment]));
  for (const segment of after) {
    const old = original.get(segment.segmentId);
    if (old && old.text === segment.text && old.speaker.confirmedUserId === segment.speaker.confirmedUserId)
      unchanged.add(segment.segmentId);
  }
  function unique(points: SummaryItem[]) {
    const result = new Map<string, SummaryItem | undefined>();
    for (const { point, evidence } of actions(points)) {
      const key = JSON.stringify([evidence, point.text]);
      result.set(key, result.has(key) ? undefined : point);
    }
    return result;
  }
  const earlier = unique(previous);
  for (const [key, point] of unique(items)) {
    const prior = earlier.get(key);
    if (!point || !prior || !point.evidence.every((cite) => unchanged.has(cite.segmentId))) continue;
    if (prior.ownerCleared) point.ownerCleared = true;
    else if (prior.assigneeId) point.assigneeId = prior.assigneeId;
  }
}

export function actionProposals(summary: MeetingSummary): MeetingActionProposal[] {
  return actions(summary.structuredResult).map(({ item, point, evidence, slot }) => {
    const id =
      "minutes-" +
      createHash("sha256")
        .update(JSON.stringify([summary.transcriptRef.id, evidence, slot]))
        .digest("hex");
    return {
      id,
      item,
      at: point.evidence[0].startMs,
      title: point.text,
      owner: point.assigneeId ?? point.suggestedOwner?.user,
      due: point.dueDate ?? (point.dueCleared ? undefined : point.suggestedDue?.date),
      ...(point.acceptedInMeeting ? { acceptedInMeeting: true } : {}),
    };
  });
}
