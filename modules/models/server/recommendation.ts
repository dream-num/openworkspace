import { createHash } from "node:crypto";
import type { LearningCapture } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { isRestrictedLabel } from "./learning-policy.ts";

type Proposal = LearningProposalRecord;
type MethodResult = { verifiedDays: number; adverseDays: number };
export interface WorkEvidence {
  cleanDays: number;
  editedDays: number;
  fewerRequests: number;
  verifiedSources: number;
  recovered?: boolean;
}

const day = 86_400_000;
export const preferencePrefix = "proposal-signal:";

// A series of personal choices may transfer between comparable methods.
// Never retain a declined route, title, document or project name in a signal.
// Older proposals without a recorded scope get no personalized adjustment.
export function preferenceGroup(p: Proposal) {
  const d = p.draftPayload;
  if (
    p.targetScope !== "personal" ||
    !p.targetUserId ||
    d.observedDepartment === undefined ||
    d.observedRole === undefined ||
    !d.app ||
    (!d.approvalRoute && d.observedProject === undefined)
  )
    return;
  const mode = d.approvalRoute ? "approval" : d.preserveSteps ? "scheduled" : "manual";
  const scope = [
    p.workspace,
    p.targetUserId,
    d.observedDepartment,
    d.observedRole,
    d.observedDuties,
    d.observedProject,
    p.kind,
    mode,
    d.app,
    !!d.documentStamp,
  ];
  // The same file set can support unrelated decisions. Never transfer
  // document feedback between different sources or business purposes.
  if (d.documentStamp) scope.push(p.patternKey, d.documentStamp);
  if (d.approvalRoute) scope.push(p.patternKey);
  if (typeof d.recurringDay === "number") scope.push(d.recurringDay);
  if (d.preserveSteps) scope.push(d.weekday, d.timeZone);
  return preferencePrefix + createHash("sha256").update(JSON.stringify(scope)).digest("hex");
}

export function workEvidence(
  history: LearningCapture[],
  localDay: (time: number) => string,
  fewerRequests: number,
  verifiedSources: number,
): WorkEvidence {
  const clean = new Map<string, number>(),
    edited = new Set<string>();
  let lastEdit = -Infinity;
  for (const c of history) {
    if (c.outcome === "edited") {
      edited.add(localDay(c.createdAt));
      lastEdit = Math.max(lastEdit, c.createdAt);
    } else if (c.outcome === "approved" || c.outcome === "accepted") {
      const date = localDay(c.createdAt);
      clean.set(date, Math.max(clean.get(date) ?? -Infinity, c.createdAt));
    }
  }
  for (const date of edited) clean.delete(date);
  // A correction stays in the reliability score. Restore eligibility for
  // related evidence only after two later, independent clean days.
  const recovered = edited.size === 1 && [...clean.values()].filter((at) => at > lastEdit).length >= 2;
  return {
    cleanDays: clean.size,
    editedDays: edited.size,
    fewerRequests,
    verifiedSources,
    ...(recovered && { recovered }),
  };
}

type MethodVote = { proposal: Proposal; value: number };

// Only manual skills can inherit a related routine's track record. The
// caller supplies work evidence after verifying the current read-only path.
// Allow one extra final check, never a reordered or substituted operation.
function comparableSteps(a: Proposal, b: Proposal) {
  const left = a.draftPayload.capabilityIds;
  const right = b.draftPayload.capabilityIds;
  if (!Array.isArray(left) || !Array.isArray(right)) return;
  const common = Math.min(left.length, right.length);
  if (!common || Math.abs(left.length - right.length) > 1) return;
  for (let i = 0; i < common; i++) {
    if (typeof left[i] !== "string" || !left[i] || left[i] !== right[i]) return;
  }
  if (left.length === right.length && a.patternKey === b.patternKey) return "exact";
  if (a.kind !== "skill" || a.draftPayload.documentStamp || a.draftPayload.recurringDay !== undefined) return;
  if (a.draftPayload.approvalRoute || a.draftPayload.preserveSteps) return;
  if (common === 1) return left.length === right.length ? "single" : undefined;
  const longer = left.length > right.length ? left : right;
  if (!longer.every((id) => typeof id === "string" && id) || new Set(longer).size !== longer.length) return;
  return "routine";
}

function deliveryAdjustment(proposal: Proposal, votes: MethodVote[], work?: WorkEvidence) {
  let exact = 0;
  let matched = false;
  const routines = new Map<string, number>();
  let single = 0;
  for (const { proposal: past, value } of votes) {
    const match = comparableSteps(proposal, past);
    if (match === "exact") {
      matched = true;
      exact += value;
    } else if (match === "single") {
      single += value;
    } else if (match === "routine") {
      // Re-saving the same pattern cannot amplify it. Contradictory
      // outcomes from its revisions cancel rather than depending on order.
      routines.set(past.patternKey, (routines.get(past.patternKey) ?? 0) + value);
    }
  }
  const bounded = (value: number) => Math.max(-2, Math.min(2, value)) * 5;
  if (matched) return bounded(exact);
  if (!work || work.cleanDays < 2 || (work.editedDays > 0 && !work.recovered)) return 0;
  if (!routines.size) return Math.sign(single) * 3;
  let related = 0;
  for (const value of routines.values()) related += Math.sign(value);
  return bounded(related);
}

// No global popularity prior. Two or more separate decisions are needed
// for a weak preference. Each previous method has a bounded vote, regardless
// of how many times a worker retried it. Missing outcomes stay neutral.
export function rankOffers(
  proposals: Proposal[],
  evidence: Map<string, WorkEvidence>,
  owner: string,
  at: number,
  captures: LearningCapture[],
  accepted: Proposal[],
  outcomes: Map<string, MethodResult>,
): Proposal[] {
  const history = new Map<
    string,
    { choices: number; balance: number; recentDeclines: number; methods: MethodVote[] }
  >();
  function feedbackFor(id: string) {
    let g = history.get(id);
    if (!g) {
      g = { choices: 0, balance: 0, recentDeclines: 0, methods: [] };
      history.set(id, g);
    }
    return g;
  }
  const seen = new Set<string>();
  for (const c of captures) {
    if (
      c.userId !== owner ||
      c.workspace !== proposals[0]?.workspace ||
      c.kind !== "ai_outcome" ||
      c.app !== "models" ||
      c.audience !== "private" ||
      c.deletedSinceCapture ||
      c.sensitivityLabels.some(isRestrictedLabel) ||
      c.createdAt < at - 90 * day ||
      c.createdAt > at ||
      !c.capabilityIds.includes("models.learning.proposals.decide") ||
      (c.outcome !== "accepted" && c.outcome !== "rejected") ||
      seen.has(c.id)
    )
      continue;
    const key = c.objectTypes.find((t) => t.startsWith(preferencePrefix));
    if (!key) continue;
    seen.add(c.id);
    const g = feedbackFor(key);
    g.choices++;
    const weight = c.createdAt < at - 30 * day ? 0.5 : 1;
    g.balance += c.outcome === "accepted" ? weight : -weight;
    if (weight === 1 && c.outcome === "rejected") g.recentDeclines++;
  }
  const counted = new Set<string>();
  for (const p of accepted) {
    const id = p.draftPayload.assetId;
    if (
      p.status !== "accepted" ||
      p.targetUserId !== owner ||
      p.decidedBy !== owner ||
      !p.decidedAt ||
      p.decidedAt > at ||
      p.workspace !== proposals[0]?.workspace ||
      typeof id !== "string" ||
      counted.has(id)
    )
      continue;
    const key = preferenceGroup(p);
    const result = outcomes.get(id);
    if (!key || !result) continue;
    counted.add(id);
    const g = feedbackFor(key);
    if (result.adverseDays >= 2) g.methods.push({ proposal: p, value: -1 });
    else if (result.verifiedDays >= 2 && !result.adverseDays) g.methods.push({ proposal: p, value: 1 });
  }
  // A weekly proposal already covers the same work. Prefer a different
  // job while both are pending. A manual alternative remains selectable.
  const paired = new Set(
    proposals
      .filter(
        (p) => p.targetScope === "personal" && p.targetUserId === owner && p.kind === "flow" && p.status === "proposed",
      )
      .map((p) => p.draftPayload.companionSkillId),
  );
  const ranked = proposals.map((p) => {
    if (p.status !== "proposed" || p.targetScope !== "personal" || p.targetUserId !== owner) return;
    const group = history.get(preferenceGroup(p) ?? "");
    let preference = group && group.choices >= 2 ? Math.round((6 * group.balance) / (group.choices + 2)) : 0;
    // Consistent recent refusals can offset one extra clean day. A single
    // verified method still carries more weight than two refusals.
    if (group && group.recentDeclines >= 2 && group.balance <= -2) preference = Math.min(preference, -4);
    const work = evidence.get(p.id);
    const results = group ? deliveryAdjustment(p, group.methods, work) : 0;
    // Saving a draft is not proof it works. Do not let willingness to
    // try a method erase repeated adverse delivery evidence.
    if (results < 0 || (work?.editedDays && !work.recovered)) preference = Math.min(preference, 0);
    // Cap observations and effort separately. A long procedure cannot
    // outweigh repeated corrections just by adding more calls.
    const reliability = work
      ? 4 * Math.min(work.cleanDays, 5) - 2 * Math.min(work.editedDays, 3)
      : Math.min(p.evidenceCount, 5);
    const effort = work && work.cleanDays >= 2 ? 3 * Math.min(work.fewerRequests, 3) : 0;
    const grounding = work && work.verifiedSources > 1 ? 2 : 0;
    const overlap = p.kind === "skill" && paired.has(p.id) ? -8 : 0;
    const score = reliability + effort + grounding + preference + results + overlap;
    const recommendation = { score, reliability, effort, grounding, preference, results, overlap, ...work };
    return { score, item: { ...p, draftPayload: { ...p.draftPayload, recommendation } } };
  });
  // Keep the original slots for historical decisions, other owners and
  // unrelated kinds. A tie preserves the order supplied by the repository.
  const kinds = new Map<string, NonNullable<(typeof ranked)[number]>[]>();
  for (const r of ranked)
    if (r) {
      const items = kinds.get(r.item.kind) ?? [];
      items.push(r);
      kinds.set(r.item.kind, items);
    }
  for (const [kind, items] of kinds) kinds.set(kind, items.toSorted((a, b) => b.score - a.score).reverse());
  return proposals.map((p, i) => (ranked[i] ? kinds.get(p.kind)!.pop()!.item : p));
}
