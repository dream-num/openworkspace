import { createHash } from "node:crypto";
import type { LearningCapture } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { isRestrictedLabel } from "./learning-policy.ts";

type Proposal = LearningProposalRecord;
type MethodResult = { verifiedDays: number; adverseDays: number };
export interface WorkEvidence {
  cleanDays: number;
  sustained?: boolean;
  continued?: boolean;
  repeatedAfterTransfer?: boolean;
  editedDays: number;
  fewerRequests: number;
  verifiedSources: number;
  recovered?: boolean;
}

const day = 86_400_000;
// Monthly jobs recur on either side of an exact 30-day duration. Taper
// personal feedback over the whole retention window, including its end.
export function feedbackWeight(decidedAt: number, at: number) {
  if (!Number.isFinite(decidedAt) || decidedAt > at) return 0;
  const age = (at - decidedAt) / (90 * day);
  return Math.max(0, 1 - age * age);
}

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

// Keep the short-lived cooldown narrower than an application preference.
// Match every ordered operation. A refusal about a source, approval or
// schedule never transfers to a different job.
const routinePrefix = preferencePrefix + "routine:";
const extensionPrefix = preferencePrefix + "extension:";
const subjectPrefix = preferencePrefix + "subject:";

// Distinguish a refusal of this specific job from a refusal to reuse
// the same tools elsewhere. Store no subject labels in personal feedback.
export function subjectSignal(p: Proposal) {
  const subjects = subjectKey(p);
  if (!subjects) return;
  const key = routineSignal(p);
  if (!key) return;
  return (
    subjectPrefix +
    createHash("sha256")
      .update(JSON.stringify([key, subjects]))
      .digest("hex")
  );
}
export function routineSignal(p: Proposal, match: "direct" | "shorter" | "longer" | "extension" = "direct") {
  const d = p.draftPayload;
  const ids = d.capabilityIds;
  if (
    p.kind !== "skill" ||
    d.documentStamp ||
    d.recurringDay !== undefined ||
    d.approvalRoute ||
    d.preserveSteps ||
    !Array.isArray(ids) ||
    ids.length < 2 ||
    !ids.every((id) => typeof id === "string" && id) ||
    new Set(ids).size !== ids.length
  )
    return;
  const key = preferenceGroup(p);
  if (!key) return;
  // A shorter method can look up extensions of its own checks. Two
  // extensions with different last checks never inherit each other's vote.
  const shorten = match === "shorter" || match === "extension";
  if (shorten && ids.length < 3) return;
  const prefix = match === "extension" || match === "longer" ? extensionPrefix : routinePrefix;
  return (
    prefix +
    createHash("sha256")
      .update(JSON.stringify([key, shorten ? ids.slice(0, -1) : ids]))
      .digest("hex")
  );
}

// Compare a confirmed job with the same ordered, live calls. Changing
// cadence does not authorize another copy or an edit of the active flow.
export function weeklyJob(p: Proposal) {
  const d = p.draftPayload;
  if (!preferenceGroup(p) || d.approvalRoute || d.documentStamp || !d.timeZone) return;
  const label =
    p.kind === "flow" && d.preserveSteps
      ? d.label
      : p.kind === "skill" && d.discovered && Array.isArray(d.objectTypes) && d.objectTypes.length === 1
        ? d.objectTypes[0]
        : undefined;
  if (typeof label !== "string" || !label.trim()) return;
  if (!Array.isArray(d.capabilityIds) || !d.capabilityIds.length) return;
  return JSON.stringify([
    p.workspace,
    p.targetUserId,
    d.observedDepartment,
    d.observedRole,
    d.observedDuties,
    d.observedProject,
    d.app,
    d.timeZone,
    label.normalize("NFKC").trim().toLowerCase().replace(/\s+/gu, " "),
    d.capabilityIds,
  ]);
}

// A change of hour or a different ordering of the same checks is weak
// evidence for another weekly job. Independent sources or both a new
// business object and changed operations can justify a new suggestion.
export function deferWeeklyPurpose(candidate: Proposal, idle: Proposal[], fourWeeksSince?: (at: number) => boolean) {
  const d = candidate.draftPayload;
  if (candidate.kind !== "flow" || !d.preserveSteps || d.approvalRoute || !candidate.targetUserId) return false;
  const scope = idle.filter((p) => {
    const prior = p.draftPayload;
    return (
      p.workspace === candidate.workspace &&
      p.targetScope === "personal" &&
      p.status === "accepted" &&
      p.targetUserId === candidate.targetUserId &&
      p.decidedBy === candidate.targetUserId &&
      p.kind === "flow" &&
      prior.preserveSteps &&
      !prior.approvalRoute &&
      prior.observedDepartment === d.observedDepartment &&
      prior.observedRole === d.observedRole &&
      prior.observedDuties === d.observedDuties &&
      prior.observedProject === d.observedProject
    );
  });
  if (!scope.length) return false;
  const operations = (data: Proposal["draftPayload"]) =>
    Array.isArray(data.capabilityIds) ? JSON.stringify([...new Set(data.capabilityIds)].toSorted()) : undefined;
  const label = (value: unknown) => (typeof value === "string" ? value.normalize("NFKC").trim().toLowerCase() : "");
  let overlap = false;
  for (const p of scope) {
    const prior = p.draftPayload;
    if (d.weeklyPurpose && prior.weeklyPurpose) {
      if (d.weeklyPurpose === prior.weeklyPurpose) return true;
      continue;
    }
    if (!label(d.label) || !label(prior.label) || label(d.label) === label(prior.label)) return true;
    if (!operations(d) || !operations(prior) || operations(d) === operations(prior)) return true;
    const next = d.capabilityIds as string[];
    const earlier = prior.capabilityIds as string[];
    // Sharing a supporting read need not mean repeating the job. Require
    // a new lead, a different final check and four weeks after this draft.
    const independentLead =
      p.decidedAt !== undefined &&
      !earlier.includes(next[0]) &&
      next.at(-1) !== earlier.at(-1) &&
      fourWeeksSince?.(p.decidedAt);
    if (next.length < 2 || earlier.length < 2 || (!independentLead && next.some((id) => earlier.includes(id))))
      overlap = true;
  }
  // An independently established job can keep its own cadence.
  const independent = !overlap && !!d.suggestedLocalTime && candidate.evidenceCount >= 4;
  return !d.weeklyPurpose && !independent && candidate.evidenceCount < 5;
}

export function workEvidence(
  history: LearningCapture[],
  localDay: (time: number) => string,
  fewerRequests: number,
  verifiedSources: number,
  prior: LearningCapture[] = [],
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
  const first = Math.min(...clean.values());
  const followUps = [...clean.values()].filter((at) => at - first >= 14 * day);
  // A temporary assignment can look permanent for a few days. Count the
  // previous period only as corroboration, never as fresh effort or votes.
  const repeatedAfterTransfer =
    clean.size >= 3 &&
    !edited.size &&
    prior.length >= 3 &&
    prior.every((c) => c.outcome === "accepted" || c.outcome === "approved") &&
    new Set(prior.map((c) => localDay(c.createdAt))).size >= 3 &&
    Math.max(...clean.values()) - Math.min(...prior.map((c) => c.createdAt)) >= 30 * day;
  return {
    cleanDays: clean.size,
    ...(repeatedAfterTransfer && { repeatedAfterTransfer }),
    // A single late return can still be the closing day of a handover.
    sustained: followUps.length > 0,
    continued: followUps.length >= 2,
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
    if (!value) continue;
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

// A related routine can supply context, but its success cannot clear a
// correction on the exact sequence. A single adverse day removes borrowed
// credit without blacklisting the method. Counts never include raw edits.
function sequenceQuality(item: Proposal, methods: MethodVote[], work: WorkEvidence) {
  if (work.cleanDays < 2 || (work.editedDays && !work.recovered)) return;
  const votes = new Map<string, number>();
  let caution = false;
  for (const { proposal, value } of methods) {
    const match = comparableSteps(item, proposal);
    if (!match || match === "single") continue;
    if (
      match === "routine" &&
      (item.draftPayload.capabilityIds as string[]).length !== (proposal.draftPayload.capabilityIds as string[]).length
    )
      continue;
    if (!value) caution = true;
    else votes.set(proposal.patternKey, (votes.get(proposal.patternKey) ?? 0) + value);
  }
  let balance = 0;
  for (const value of votes.values()) balance += Math.sign(value);
  if (balance < 0) return "adverse";
  if (caution || (votes.size && !balance)) return "uncertain";
  if (balance > 0) return "verified";
}

type SkillRank = WorkEvidence & {
  results: number;
  preference: number;
  sequence?: ReturnType<typeof sequenceQuality>;
  cooling?: boolean;
  reconsider?: boolean;
  related?: "accepted" | "declined";
};

// The same lookups can support two different decisions. Only collapse
// variants when the business objects agree or the subject is unknown.
function subjectKey(p: Proposal) {
  const types = p.draftPayload.objectTypes;
  if (!Array.isArray(types) || !types.length || !types.every((t) => typeof t === "string" && t.trim())) return;
  return JSON.stringify(types.map((t) => t.normalize("NFKC").trim().toLowerCase()).toSorted());
}

// Keep the full sequence and business scope. A matching title, tool set
// or project alone cannot establish that another asset does the same job.
// Document-backed jobs and approval routes retain their own exact keys.
export function equivalentMethodKey(p: Proposal) {
  const d = p.draftPayload;
  if (d.approvalRoute || d.documentStamp || (!d.discovered && !d.preserveSteps)) return;
  const group = preferenceGroup(p);
  const operations = d.capabilityIds;
  const subjects = p.kind === "flow" ? [d.label] : d.objectTypes;
  if (
    !group ||
    !Array.isArray(operations) ||
    !operations.length ||
    !operations.every((id) => typeof id === "string" && id.length) ||
    !Array.isArray(subjects) ||
    !subjects.length ||
    !subjects.every((s) => typeof s === "string" && s.trim())
  )
    return;
  const purpose = subjects.map((s: string) => s.normalize("NFKC").trim().toLowerCase().replace(/\s+/gu, " "));
  return JSON.stringify([
    group,
    purpose,
    operations,
    d.timeZone,
    d.suggestedLocalTime,
    d.timeUndetermined,
    d.weeklyPurpose,
  ]);
}

function sameSubject(a: Proposal, b: Proposal) {
  const left = subjectKey(a),
    right = subjectKey(b);
  return !left || !right || left === right;
}

// A short and an extended version can independently confirm ongoing work.
// Only the final, optional operation may differ. A related job can never
// lend its corrections, approval, execution result or days to this one.
function continuingRoutines(ranked: Proposal[]) {
  const supporting = new Set<string>();
  for (const p of ranked) {
    if (p.status !== "proposed" || !p.draftPayload.discovered || !p.draftPayload.afterTransfer) continue;
    const evidence = p.draftPayload.recommendation as SkillRank | undefined;
    if (
      !evidence?.continued ||
      evidence.cleanDays < 4 ||
      evidence.results < 0 ||
      evidence.sequence === "adverse" ||
      (evidence.cooling && !evidence.reconsider) ||
      (evidence.editedDays && !evidence.recovered)
    )
      continue;
    const subject = subjectKey(p);
    if (!subject) continue;
    const direct = routineSignal(p);
    const extension = routineSignal(p, "extension");
    if (direct) supporting.add(subject + direct);
    if (extension) supporting.add(subject + extension);
  }
  return supporting;
}

// Only narrow unsolicited offers. Listing a candidate directly still gives
// the owner the full set of available methods. An extra operation or a
// different purpose can materially change what the work achieves.
export function suggestedSkills(ranked: Proposal[], at?: number) {
  const retained = new Map<string, Proposal[]>();
  const continuing = continuingRoutines(ranked);
  return ranked.filter((p) => {
    if (p.kind !== "skill" || p.status !== "proposed" || p.targetScope !== "personal") return true;
    // Explicit discovery is already a request to inspect these methods.
    // Keep its results and legacy records available in the same drawer.
    if (!p.draftPayload.discovered) return true;
    // Silence is not a refusal. Age only the unsolicited card, leaving
    // direct review and the employee's saved methods untouched.
    if (at !== undefined && at - p.createdAt >= 30 * day) return false;
    const rank = p.draftPayload.recommendation as SkillRank | undefined;
    const group = preferenceGroup(p);
    if (!rank || !group || rank.cleanDays === undefined) return false;
    if (rank.sequence === "adverse" || (rank.editedDays && !rank.recovered)) return false;
    const proven = rank.sequence === "verified";
    if (!proven && (rank.cleanDays < 3 || (rank.cooling && !rank.reconsider) || rank.results < 0)) return false;
    if (rank.sequence === "uncertain" && rank.cleanDays < 4) return false;
    // Temporary cover can look just like a new responsibility. Wait for
    // confirmation on another day unless a current project, a rechecked
    // source or a verified delivery identifies the new assignment.
    if (
      p.draftPayload.afterTransfer &&
      !proven &&
      !rank.verifiedSources &&
      !p.draftPayload.observedProject &&
      !rank.repeatedAfterTransfer &&
      !rank.continued
    ) {
      if (rank.cleanDays < 4 || !rank.sustained) return false;
      const shorter = routineSignal(p, "shorter");
      const longer = routineSignal(p, "longer");
      const subject = subjectKey(p);
      if (
        !subject ||
        (!(shorter && continuing.has(subject + shorter)) && !(longer && continuing.has(subject + longer)))
      )
        return false;
    }
    const siblings = retained.get(group) ?? [];
    const key = equivalentMethodKey(p);
    if (siblings.some((other) => comparableSteps(p, other) === "exact" || (key && key === equivalentMethodKey(other))))
      return false;
    // In an unfamiliar job, start with the best supported variant. An
    // explicit choice or proven use can qualify the extra check later.
    // Direct review, distinct sources and unrelated tools stay independent.
    if (!proven && rank.related !== "accepted" && rank.results <= 0) {
      if (rank.related === "declined" && rank.cleanDays < 4) return false;
      if (
        siblings.some(
          (other) =>
            sameSubject(p, other) &&
            comparableSteps(p, other) === "routine" &&
            (p.draftPayload.capabilityIds as string[]).length !== (other.draftPayload.capabilityIds as string[]).length,
        )
      )
        return false;
    }
    siblings.push(p);
    retained.set(group, siblings);
    return true;
  });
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
  const history = new Map<string, { choices: number; balance: number; methods: MethodVote[] }>();
  function feedbackFor(id: string) {
    let g = history.get(id);
    if (!g) {
      g = { choices: 0, balance: 0, methods: [] };
      history.set(id, g);
    }
    return g;
  }
  const starts = new Map<string, number>();
  for (const p of proposals) {
    if (p.targetUserId !== owner || p.status !== "proposed" || p.workspace !== proposals[0]?.workspace) continue;
    const start = p.draftPayload.evidenceAfter;
    const group = preferenceGroup(p);
    if (group && typeof start === "number" && start <= at) starts.set(group, Math.max(starts.get(group) ?? 0, start));
  }
  const seen = new Set<string>();
  const unscopedRefusals = new Set<string>();
  for (const c of captures) {
    const weight = feedbackWeight(c.createdAt, at);
    if (
      c.userId !== owner ||
      c.workspace !== proposals[0]?.workspace ||
      c.kind !== "ai_outcome" ||
      c.app !== "models" ||
      c.audience !== "private" ||
      c.deletedSinceCapture ||
      c.sensitivityLabels.some(isRestrictedLabel) ||
      !weight ||
      !c.capabilityIds.includes("models.learning.proposals.decide") ||
      (c.outcome !== "accepted" && c.outcome !== "rejected") ||
      seen.has(c.id)
    )
      continue;
    const key = c.objectTypes.find(
      (t) =>
        t.startsWith(preferencePrefix) &&
        !t.startsWith(routinePrefix) &&
        !t.startsWith(extensionPrefix) &&
        !t.startsWith(subjectPrefix),
    );
    if (!key || c.createdAt <= (starts.get(key) ?? -Infinity)) continue;
    seen.add(c.id);
    const routine = c.objectTypes.find((t) => t.startsWith(routinePrefix));
    const extension = c.objectTypes.find((t) => t.startsWith(extensionPrefix));
    const subject = c.objectTypes.find((t) => t.startsWith(subjectPrefix));
    if (routine && !subject && c.outcome === "rejected") unscopedRefusals.add(routine);
    for (const signal of [key, routine, extension, subject]) {
      if (!signal) continue;
      const g = feedbackFor(signal);
      g.choices++;
      g.balance += c.outcome === "accepted" ? weight : -weight;
    }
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
    if (!key || !result || p.decidedAt <= (starts.get(key) ?? -Infinity)) continue;
    counted.add(id);
    const g = feedbackFor(key);
    if (result.adverseDays >= 2) g.methods.push({ proposal: p, value: -1 });
    else if (result.verifiedDays >= 2 && !result.adverseDays) g.methods.push({ proposal: p, value: 1 });
    else if (result.adverseDays === 1) g.methods.push({ proposal: p, value: 0 });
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
    if (group && group.balance <= -2) preference = Math.min(preference, -4);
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
    const sequence = p.kind === "skill" && group && work ? sequenceQuality(p, group.methods, work) : undefined;
    // Two independent delivery days can outweigh one extra observation
    // and one extra saved action. Keep the total bounded. Mixed results
    // can retain only the small contextual credit of a related routine.
    let quality = 0;
    const routineProof = work && p.kind === "skill" && results >= 5;
    if (sequence === "adverse") quality = Math.min(0, -5 - results - Math.max(0, preference));
    else if (sequence === "uncertain") quality = -Math.max(0, results - 3) - Math.max(0, preference);
    else if (sequence === "verified" || routineProof) quality = Math.max(0, 8 - results);
    // A recent refusal carries at most one day's weight on its own. It
    // cannot veto the next suggestion or become a standing preference.
    const routineKey = routineSignal(p);
    const routine = work && history.get(routineKey ?? "");
    // One refusal never hides other jobs using the same tools. For this
    // exact purpose wait for sustained new work, not just another burst.
    const subject = subjectSignal(p);
    const declined = subject && history.get(subject);
    const sameJob = !!declined && declined.balance < 0 && !work?.continued && !work?.verifiedSources;
    const cooling = sameJob || (!!routine && routine.balance < -1);
    if (routine && routine.balance < 0 && sequence !== "verified")
      quality -= Math.min(8, Math.round(-4 * routine.balance));
    // A new job starts without a personal prior. A scoped affirmative
    // decision only releases a hold. It never counts as successful reuse.
    const adjacent = ["shorter", "longer"] as const;
    const neighbors = adjacent.map((size) => history.get(routineSignal(p, size) ?? ""));
    // One refusal may corroborate a more recent one inside the 90-day
    // history. Requiring both in the same month would forget the earlier
    // decision precisely when its variant had been deferred.
    const confirmed = (routine?.balance ?? 0) > 0 || neighbors.some((g) => g && g.balance > 0);
    const corroborated =
      routine && routine.balance < 0 && neighbors.some((g) => g && g.balance < 0 && g.balance + routine.balance < -1);
    const related = confirmed ? "accepted" : corroborated ? "declined" : undefined;
    // Tool-level refusals still lower placement. A new, sustained purpose
    // may re-enter the existing inbox but never erase its own refusal or
    // negative execution results.
    const reconsider =
      cooling &&
      subject &&
      routineKey &&
      !unscopedRefusals.has(routineKey) &&
      !history.has(subject) &&
      (work?.continued || (work?.sustained && work.cleanDays >= 5 && work.fewerRequests >= 2)) &&
      work.cleanDays >= 4 &&
      work.fewerRequests > 0 &&
      (!work.editedDays || work.recovered);
    const score = reliability + effort + grounding + preference + results + overlap + quality;
    const recommendation = {
      score,
      reliability,
      effort,
      grounding,
      preference,
      results,
      overlap,
      quality,
      ...(cooling && { cooling }),
      ...(reconsider && { reconsider }),
      ...(related && { related }),
      ...(sequence && { sequence }),
      ...work,
    };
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
