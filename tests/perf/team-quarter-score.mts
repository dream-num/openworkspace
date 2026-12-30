import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { assetValue, flowActivity, idleWeeklyDraft } from "../../modules/copilot/server/asset-value.ts";
import type { Observation } from "../../modules/copilot/server/asset-value.ts";
import {
  deferWeeklyPurpose,
  rankOffers,
  preferenceGroup,
  routineSignal,
  suggestedSkills,
  workEvidence,
} from "../../modules/models/server/recommendation.ts";
import type { WorkEvidence } from "../../modules/models/server/recommendation.ts";
import type { LearningCapture } from "../../platform/core/src/learning.ts";
import type { LearningProposalRecord as Offer } from "../../platform/core/src/process-ops.ts";
import { followUp, retentionBallot } from "./team-quarter-retention.mts";
import {
  adaptive,
  employee,
  workload,
  directory,
  funnel,
  months,
  people,
  quiet,
  quality,
  recovery,
  scenario,
  digest,
  request,
  time,
  weeklyBallot,
} from "./team-quarter-scenarios.mts";
import type { Scenario } from "./team-quarter-scenarios.mts";

// Freeze the former preference term for this fixture. All captures here
// belong to the same employee and fall inside the 90-day window. The
// other score terms are shared. Restore the original order before ties.
const previous: typeof rankOffers = (proposals, evidence, owner, at, captures, accepted, outcomes) => {
  const ranked = rankOffers(proposals, evidence, owner, at, captures, accepted, outcomes);
  const original = proposals.map((p) => {
    const key = preferenceGroup(p);
    assert.ok(key);
    const history = captures.filter((c) => c.objectTypes.includes(key));
    const balance = history.reduce(
      (sum, c) => sum + (c.outcome === "accepted" ? 1 : -1) * (c.createdAt < at - 30 * 86400000 ? 0.5 : 1),
      0,
    );
    const preference = history.length < 2 ? 0 : Math.round((6 * balance) / (history.length + 2));
    const r = ranked.find((item) => item.id === p.id)!.draftPayload.recommendation as {
      score: number;
      preference: number;
    };
    const score = r.score - r.preference + preference;
    return { ...p, draftPayload: { ...p.draftPayload, recommendation: { ...r, preference, score } } };
  });
  return original.toSorted((a, b) => b.draftPayload.recommendation.score - a.draftPayload.recommendation.score);
};
// Freeze the preceding app-wide vote for these personal, document-free
// offers. There is one observation per choice and one unique saved asset
// per decision. Recompute the old score without affecting production.
const broad: typeof rankOffers = (proposals, evidence, owner, at, captures, accepted, outcomes) => {
  const base = rankOffers(proposals, evidence, owner, at, [], [], new Map());
  const ordered = proposals.map((p) => {
    const key = preferenceGroup(p)!;
    const history = captures.filter((c) => c.objectTypes.includes(key));
    let balance = 0;
    let declines = 0;
    for (const c of history) {
      const weight = c.createdAt < at - 30 * 86400000 ? 0.5 : 1;
      balance += c.outcome === "accepted" ? weight : -weight;
      if (weight === 1 && c.outcome === "rejected") declines++;
    }
    let preference = history.length < 2 ? 0 : Math.round((6 * balance) / (history.length + 2));
    if (declines >= 2 && balance <= -2) preference = Math.min(-4, preference);
    let votes = 0;
    for (const past of accepted) {
      if (preferenceGroup(past) !== key) continue;
      const use = outcomes.get(past.id);
      if (!use) continue;
      if (use.adverseDays >= 2) votes--;
      else if (use.verifiedDays >= 2 && !use.adverseDays) votes++;
    }
    const results = 5 * Math.max(-2, Math.min(2, votes));
    if (results < 0) preference = Math.min(0, preference);
    const r = base.find((item) => item.id === p.id)!.draftPayload.recommendation as { score: number };
    const recommendation = { ...r, preference, results, score: r.score + preference + results };
    return { ...p, draftPayload: { ...p.draftPayload, recommendation } };
  });
  return ordered.toSorted((a, b) => b.draftPayload.recommendation.score - a.draftPayload.recommendation.score);
};
const reviewers = ["gpt-6.3-astra", "qwen-plus"];
const models =
  quality && process.env.EVAL_REVIEWER ? reviewers.filter((m) => m === process.env.EVAL_REVIEWER) : reviewers;
assert.ok(models.length, "Unknown reviewer");
const rounds = [1, 2, 3, 4, 5];
// Restore the preceding score from its original components, including the
// input order on ties. Selection and draft cooldown are separate interventions.
const priorQuality: typeof rankOffers = (...args) => {
  const ranked = rankOffers(...args);
  const score = (p: Offer) => {
    const r = p.draftPayload.recommendation as { score: number; quality: number };
    return r.score - r.quality;
  };
  return args[0].map((p) => ranked.find((r) => r.id === p.id)!).toSorted((a, b) => score(b) - score(a));
};
// Freeze the earlier inbox gate. Only the benchmark retains the former
// all-or-nothing pause across unrelated weekly purposes.
function deferWeeklySuggestions(weekly: { acceptedAt: number; idleDraft: boolean }[], at: number) {
  const recent = weekly.filter((w) => w.acceptedAt >= at - 90 * 86400000 && w.acceptedAt <= at);
  return recent.length > 0 && recent.every((w) => w.idleDraft);
}
function priorSuggestions(ranked: Offer[]) {
  const seen = new Set<string>();
  return ranked.filter((p) => {
    const r = p.draftPayload.recommendation as WorkEvidence & { sequence?: string; cooling?: boolean; results: number };
    const group = preferenceGroup(p);
    if (!r || !group || r.cleanDays === undefined || r.sequence === "adverse" || (r.editedDays && !r.recovered))
      return false;
    if (r.sequence !== "verified" && (r.cleanDays < 3 || r.cooling || r.results < 0)) return false;
    if (r.sequence === "uncertain" && r.cleanDays < 4) return false;
    const id = JSON.stringify([group, p.patternKey, p.draftPayload.capabilityIds]);
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });
}

const arms = adaptive
  ? ([
      "previous",
      "priorOff",
      "off",
      "choices",
      "on",
      "fixedAfter",
      "fixedBefore",
      "purposeOnly",
      "singlePass",
      "immediate",
    ] as const)
  : quality
    ? ([
        "previous",
        "priorOff",
        "rankOnly",
        "off",
        "choices",
        "on",
        "selectiveOff",
        "selective",
        "noFillOff",
        "noFill",
      ] as const)
    : funnel
      ? (["previous", "priorOff", "off", "choices", "on"] as const)
      : quiet
        ? (["previous", "unmarked", "off", "choices", "fixed", "broad", "on"] as const)
        : (["previous", "off", "choices", "fixed", "on"] as const);
type Arm = (typeof arms)[number];
type Card = {
  approval: boolean;
  user: number;
  memory: boolean;
  knowledge: number;
  weekly: boolean;
  suggested?: string;
  varying?: boolean;
  companion?: boolean;
  skills: { key: string; rank: WorkEvidence; found: boolean }[];
};
type Trial = {
  user: number;
  key: string;
  ok: boolean;
  reason?: string;
  latency?: number;
  first?: boolean;
  selected?: boolean;
  change?: "sent" | "edited" | "business" | "signature" | "format";
};
type Approval = { user: number; started: boolean; applied: boolean };
type Weekly = { user: number; due: number; live: number[]; opened?: number[]; first?: number; enabled?: boolean };
type Ballot = {
  month: number;
  round: number;
  user: number;
  hash: string;
  votes: Record<string, string>;
  model: string;
};
async function read<T>(file: string): Promise<T> {
  return JSON.parse(await readFile(directory + file + ".json", "utf8"));
}
const phases = recovery ? ["", "before/"] : [""];
const inputs = phases.flatMap((prefix) => months.map((month) => ({ prefix, month })));
const paired = await Promise.all(
  inputs.map(async ({ prefix, month }) => {
    const cards = await read<Card[]>(prefix + "apply-discovery-" + month);
    assert.equal(cards.length, 50);
    const preferenceCards = quiet ? cards : await read<Card[]>("memory-discovery-" + month);
    assert.equal(preferenceCards.length, 50);
    const preFixChecks: number[] = [];
    const initialCitations: number[][] = [];
    const attempts = await Promise.all(
      [24, 28].map(async (d) => {
        const uses = await read<Trial[]>(prefix + "trials-" + month + "-" + d);
        const preferences = quiet ? uses : await read<Trial[]>("memory-trials-" + month + "-" + d);
        preFixChecks[d === 24 ? 0 : 1] = uses.filter((t) => t.key === "m" && t.ok).length;
        initialCitations[d === 24 ? 0 : 1] = uses.filter((t) => t.key === "k" && t.ok).map((t) => t.user);
        const sources = quiet ? uses.filter((r) => r.key === "k") : await read<Trial[]>("sources-" + month + "-" + d);
        assert.equal(sources.length, 50);
        // In the mixed run, never substitute isolated evidence for a miss.
        // The original exercise ran two repair checks separately.
        return [
          ...uses.filter((r) => r.key.startsWith("s")),
          ...preferences.filter((r) => r.key === "m" && preferenceCards.some((c) => c.user === r.user && c.memory)),
          ...sources.map((r) => ({ ...r, ok: r.ok && cards.some((c) => c.user === r.user && c.knowledge >= 3) })),
        ];
      }),
    );
    const requests = await Promise.all([24, 28].map((d) => read<Approval[]>("gates-" + month + "-" + d)));
    const { trials } = await read<{ trials: Weekly[] }>("gates-work-" + month);
    const active = await read<Card[]>("gates-discovery-" + month);
    const work = await read<{
      trials: Weekly[];
      receipts: { approved: boolean }[];
      operations: number;
      observations: number;
      requests: number;
    }>(prefix + (quiet ? "apply-work-" : "work-") + month);
    for (const a of attempts) {
      assert.equal(new Set(a.map((r) => r.user + "." + r.key)).size, a.length);
      assert.ok(a.some((r) => r.key === "s5"));
    }
    for (const r of requests) assert.equal(r.length, 50);
    if (funnel) {
      assert.equal(active.length, 50);
      for (const s of people.map((u) => scenario(u, month))) {
        const earlier = active.find((c) => c.user === s.user)!;
        const current = cards.find((c) => c.user === s.user)!;
        if (recovery) assert.equal(earlier.weekly, !s.rotating);
        else assert.ok(earlier.weekly && earlier.varying === s.rotating);
        assert.equal(current.weekly, !s.rotating);
        if (s.rotating) assert.ok(current.companion, "A manual alternative should survive");
        assert.equal(current.memory, s.consent);
      }
    }
    const firstCohort = work.trials.filter((t) => t.due < time(2, 1));
    const oldRole = firstCohort.filter((t) => scenario(t.user, month).department !== scenario(t.user, 1).department);
    // A department transfer must stop the old schedule. Keep attrition
    // separate from the absence of a legitimate opportunity to run.
    assert.ok(
      oldRole.every((t) => !t.live.some((at) => at >= time(month, 1))),
      "Prior role schedule ran after transfer",
    );
    const firstMonthEligible = firstCohort.length - oldRole.length;
    const initialCitedTwice = initialCitations[0].filter((user) => initialCitations[1].includes(user)).length;
    return {
      cards,
      attempts,
      requests,
      trials,
      active,
      work,
      preferenceCards,
      preFixChecks,
      firstMonthEligible,
      initialCitedTwice,
    };
  }),
);
const samples = paired.slice(0, months.length);
// Hold the approval proof and extended follow-up fixed. The two mixed workspaces
// run the same schedule policy and supply independent discovery and use receipts.
const original = recovery ? paired.slice(months.length) : samples;
const votes = new Map<string, Ballot>();
let matched = 0;
for (const model of models)
  for (const round of [...rounds, 6])
    for (const month of months)
      for (const user of people) {
        if (round === 6 && user % 10 !== month) continue;
        const { choices, hash } = request(scenario(user, month));
        const key = [model, month, round, user].join("-");
        const b = await read<Ballot>((employee ? "employee-" : "") + model + "/" + [month, round, user].join("-"));
        assert.deepEqual([b.month, b.round, b.user, b.model, b.hash], [month, round, user, model, hash]);
        assert.deepEqual(Object.keys(b.votes).sort(), Object.keys(choices).sort());
        for (const [id, v] of Object.entries(b.votes)) assert.ok(choices[id].includes(v));
        votes.set(key, b);
        matched++;
      }
function skill(s: Scenario, key: string): Offer {
  const task = s.tasks.find((t) => t.key === key)!;
  const owner = "staff" + s.user;
  return {
    kind: "skill",
    id: [owner, s.month, key].join("/"),
    targetScope: "personal",
    targetUserId: owner,
    workspace: "test",
    title: key,
    status: "proposed",
    description: "",
    patternKey: task.project,
    evidenceCount: task.dates.length,
    draftPayload: {
      app: task.app,
      ...(quality && { discovered: true }),
      capabilityIds: task.tools,
      objectTypes: [task.project],
      observedProject: null,
      observedRole: s.user === 0 ? "owner" : "member",
      observedDepartment: s.department,
      observedDuties: s.occupation,
    },
    createdAt: time(s.month, 11),
  };
}
function weeklyOffer(s: Scenario, at: number): Offer {
  const base = skill(s, s.tasks[0].key);
  return {
    ...base,
    id: "weekly/" + base.id,
    kind: "flow",
    title: s.weeklyName,
    patternKey: s.weeklyName,
    createdAt: at,
    evidenceCount: 4,
    draftPayload: {
      ...base.draftPayload,
      app: s.weeklyTools[0].split(".")[0],
      preserveSteps: true,
      label: s.weeklyName,
      capabilityIds: s.weeklyTools,
      weekday: s.weekday,
    },
  };
}

function choice(p: Offer, at: number, accepted: boolean): LearningCapture {
  const extension = adaptive && routineSignal(p, "extension");
  const routine = quality && routineSignal(p);
  return {
    kind: "ai_outcome",
    workspace: p.workspace,
    userId: p.targetUserId!,
    id: p.id,
    createdAt: at,
    app: "models",
    audience: "private",
    captureMode: "structure_only",
    outcome: accepted ? "accepted" : "rejected",
    objectTypes: [
      "proposal:skill",
      preferenceGroup(p)!,
      ...(routine ? [routine] : []),
      ...(extension ? [extension] : []),
    ],
    capabilityIds: ["models.learning.proposals.decide"],
    approvals: [],
    deletedSinceCapture: false,
    sensitivityLabels: [],
    timings: { startedAt: at, endedAt: at, durationMs: 0 },
  };
}
type Row = {
  model: string;
  round: number;
  month: number;
  arm: Arm;
  user: number;
  key: string;
  kind: string;
  time?: string;
  decision: string;
  accepted: boolean;
  effective: boolean;
  strict: boolean;
  misplaced: boolean;
  incompatible: boolean;
  started: boolean;
  punctual: boolean;
  transferred: boolean;
  preference: number;
  results: number;
  history: number;
  unavailable: boolean;
  replacement: boolean;
  enabled?: boolean;
  sustained?: boolean;
  deferredSlot?: boolean;
  cooldownSlot?: boolean;
  savedOnly?: boolean;
  redundant?: boolean;
  later?: boolean;
  retention?: "ineligible" | "noOpportunity" | "unmeasured" | "miss" | "retained";
  signatures: number;
};
// The employee oracle is used only after an offer is exposed. Deliberate
// refusals are decisions. Silence, hesitation and a draft do not train a
// negative preference or count as a commitment to use the method.
function declined(vote: string) {
  return ["DECLINE", "DUPLICATE", "OUTSIDE"].includes(vote);
}
function committed(vote: string) {
  return employee ? ["ENABLE", "NOMINATE", "REMEMBER"].includes(vote) : vote === "ENABLE" || vote === "SAVE";
}

function replay(model: string, round: number, arm: Arm) {
  const rows: Row[] = [];
  const noFill = adaptive || arm === "noFill" || arm === "noFillOff";
  const selective = noFill || arm === "selective" || arm === "selectiveOff";
  for (const user of people) {
    const owner = "staff" + user;
    const captures: LearningCapture[] = [];
    const saved: Offer[] = [];
    const deliveries: Observation[] = [];
    const weekly: { acceptedAt: number; idleDraft: boolean; proposal: Offer }[] = [];
    for (const month of months) {
      const prior = arm === "previous" || arm === "priorOff" || arm === "fixedBefore";
      // Cross the policy with the other workspace's execution receipts.
      const useOriginal = arm === "fixedAfter" || (prior && arm !== "fixedBefore");
      const data = (useOriginal ? original : samples)[month - 1];
      const s = scenario(user, month);
      const transferred = month > 1 && s.department !== scenario(user, month - 1).department;
      const at = time(month, 23) + 5 * 3600000;
      if (transferred || arm === "immediate") weekly.length = 0;
      // Preserve the same within-month opportunity to respond. Discard
      // only earlier months to isolate the value of carrying history.
      if (arm === "immediate") {
        captures.length = 0;
        saved.length = 0;
        deliveries.length = 0;
      }
      const b = votes.get([model, month, round, user].join("-"))!;
      const desk = employee ? workload(s) : undefined;
      const duplicate = (key: string) => desk?.duplicate === key || (key === "w" && desk?.weeklyDigest === true);
      const outside = (key: string) =>
        s.tasks.some((t) => t.key === key && t.family === s.excluded) || (key === "m" && !s.consent);
      const card = data.cards.find((c) => c.user === user)!;
      const proposals = s.tasks
        .map((t) => skill(s, t.key))
        .sort((a, b) => digest([user, month, a.title]).localeCompare(digest([user, month, b.title])));
      const evidence = new Map<string, WorkEvidence>();
      for (const p of proposals) {
        const signal = card.skills.find((x) => x.key === p.title);
        assert.ok(signal?.found && signal.rank, "Missing observed method " + p.id);
        const { cleanDays, editedDays, fewerRequests, verifiedSources } = signal.rank;
        // Replay the same chronological inputs as the worker. Older snapshots
        // did not carry the post-edit clean-day flag. Check both counts against
        // the observed proposal before using that extra bit of evidence.
        const task = s.tasks.find((t) => t.key === p.title)!;
        const records = task.dates.map((d, i): LearningCapture => ({
          ...choice(p, time(month, d), true),
          kind: "trajectory",
          outcome: task.priorEdit && !i ? "edited" : "accepted",
        }));
        const observed = workEvidence(
          records,
          (at) => String(Math.floor(at / 86400000)),
          fewerRequests,
          verifiedSources,
        );
        if (quiet) assert.deepEqual([observed.cleanDays, observed.editedDays], [cleanDays, editedDays]);
        evidence.set(p.id, quiet ? observed : { cleanDays, editedDays, fewerRequests, verifiedSources });
      }
      const results = new Map<string, { adverseDays: number; verifiedDays: number }>();
      for (const p of saved) {
        const value = assetValue({ kind: "skill", id: p.id }, "1", deliveries, at, false);
        if (value) results.set(p.id, { verifiedDays: value.verifiedDays ?? 0, adverseDays: value.adverseDays ?? 0 });
      }
      const before = quiet && !funnel && (arm === "previous" || arm === "unmarked");
      const priorSchedule = funnel && !recovery && prior;
      const noHistory = arm === "off" || arm === "priorOff" || arm === "selectiveOff" || arm === "noFillOff";
      const sorter =
        quality && prior && !adaptive
          ? priorQuality
          : funnel
            ? rankOffers
            : before || arm === "broad"
              ? broad
              : arm === "previous"
                ? previous
                : quiet
                  ? rankOffers
                  : broad;
      const history = noHistory ? [] : captures.filter((c) => c.createdAt < at);
      const ranking = sorter(
        proposals,
        evidence,
        owner,
        at,
        history,
        noHistory || arm === "choices" ? [] : saved,
        results,
      );
      // Keep eight exposures per person under opt-out. The next ranked
      // candidate fills the reserve slot, even if that recommendation is bad.
      const omitMemory = quiet && !before && !card.memory;
      // Saved-only decisions are projections. No simulated owner later
      // edits, tests or activates one. Only past decisions can enter here.
      const currentWeekly = weeklyOffer(s, at);
      const schedules = weekly.map((w) => ({
        ...w,
        idleDraft: w.idleDraft && idleWeeklyDraft(flowActivity(w.acceptedAt, at, [], [], false, "draft"), at),
      }));
      const cooldown =
        quality &&
        card.weekly &&
        !noHistory &&
        arm !== "rankOnly" &&
        (adaptive && !prior
          ? deferWeeklyPurpose(
              currentWeekly,
              schedules.filter((w) => w.idleDraft && w.acceptedAt >= at - 90 * 86400000).map((w) => w.proposal),
            )
          : (adaptive || !prior) && deferWeeklySuggestions(schedules, at));
      const skipWeekly = (funnel && !priorSchedule && !card.weekly) || cooldown;
      const limit = 4 + Number(omitMemory) + Number(skipWeekly && !(selective && cooldown));
      // Keep the original four skill slots in the no-fill control. A
      // withheld method, missing preference or unstable schedule cannot
      // promote a lower-ranked skill just to make up the numbers.
      const suggest = adaptive && !prior && arm !== "purposeOnly" ? suggestedSkills : priorSuggestions;
      const slots = ranking.slice(0, 4);
      const top = noFill ? suggest(slots) : (selective ? suggest(ranking) : ranking).slice(0, limit);
      // On the next daily check only a confirmed choice on a shown
      // method may release a held variant. Freeze the original four slots
      // and work evidence. Never read a withheld vote to decide to show it.
      const followUp = new Set<string>();
      if (
        adaptive &&
        !noHistory &&
        !prior &&
        arm !== "purposeOnly" &&
        arm !== "singlePass" &&
        top.length < slots.length
      ) {
        const responses = top.flatMap((p) => {
          const vote = b.votes[p.title];
          const savedByOwner = committed(vote) && !outside(p.title) && !duplicate(p.title);
          return savedByOwner || declined(vote) ? [choice(p, at, savedByOwner)] : [];
        });
        if (responses.some((c) => c.outcome === "accepted")) {
          const later = rankOffers(
            slots,
            evidence,
            owner,
            at + 86400000,
            [...history, ...responses],
            arm === "choices" ? [] : saved,
            results,
          );
          const allowed = new Set(
            suggestedSkills(later)
              .filter((p) => {
                const r = p.draftPayload.recommendation as { related?: string };
                return r.related === "accepted";
              })
              .map((p) => p.id),
          );
          for (const p of slots) {
            if (top.includes(p) || !allowed.has(p.id)) continue;
            top.push(p);
            followUp.add(p.id);
          }
        }
      }
      const preview = quiet && !before && arm !== "fixed";
      const slot = !quiet && (arm === "previous" || arm === "fixed") ? "09:00" : (card.suggested ?? "09:00");
      if (quiet) {
        assert.equal(card.varying, s.rotating);
        if (!s.rotating) assert.equal(card.suggested, s.shift);
      }
      const route = request(s).routes.indexOf(slot);
      assert.ok(route >= 0, "Unreviewed schedule " + slot);
      const offered = [
        "k",
        ...(omitMemory ? [] : ["m"]),
        ...top.map((p) => p.title),
        ...(skipWeekly ? [] : ["w"]),
        "a",
      ];
      assert.equal(new Set(offered).size, offered.length);
      if (selective) assert.ok(offered.length <= 8);
      else assert.equal(offered.length, 8);
      for (const key of offered) {
        const decision = b.votes[key === "w" ? (preview ? "wPreview" : "w" + route) : key];
        const p = top.find((p) => p.title === key);
        const rank = p?.draftPayload.recommendation as { preference: number; results: number } | undefined;
        const misplaced = outside(key) || duplicate(key);
        const deferred = key === "w" && preview && card.varying;
        const incompatible = key === "w" && !deferred && (s.rotating || s.shift !== slot);
        let signatures = 0;
        // Unknown to ranking. Incompatible schedules can still be saved as
        // drafts. A model never overrides a person's explicit veto.
        const veto = misplaced || (incompatible && decision === "ENABLE");
        const accepted = !veto && committed(decision);
        const savedOnly = !veto && (decision === "DRAFT" || (decision === "SAVE" && key === "w"));
        let effective = false,
          strict = false,
          started = false,
          punctual = false,
          unavailable = false;
        let enabled = false,
          sustained = false;
        if (transferred || month === 1 || noHistory) {
          assert.equal(rank?.preference ?? 0, 0);
          assert.equal(rank?.results ?? 0, 0);
        }
        const later = !!p && followUp.has(p.id);
        const decidedAt = later ? at + 86400000 : at;
        if (p && (accepted || declined(decision))) captures.push(choice(p, decidedAt, accepted));
        if (key === "w") {
          if (accepted || savedOnly)
            weekly.push({
              acceptedAt: at,
              idleDraft: savedOnly,
              proposal: {
                ...currentWeekly,
                status: "accepted",
                decidedBy: owner,
                decidedAt,
              },
            });
          const trial = data.trials.find((r) => r.user === user);
          const mixed = quiet ? data.work.trials.find((r) => r.user === user && r.due === trial?.due) : trial;
          unavailable = (!priorSchedule && !card.weekly) || (!s.rotating && (!trial || !mixed));
          if (accepted && decision === "ENABLE" && trial && mixed && slot === s.shift && !s.rotating) {
            enabled = !funnel || mixed.enabled === true;
            started = funnel ? enabled && mixed.first !== undefined : mixed.live.length > 0;
            punctual = started && mixed.live.some((t) => t >= mixed.due && t < mixed.due + 5 * 60000);
            // Freeze the two-use outcome at the second weekly opportunity.
            // Later opens only inform retention, never the next ranking.
            const opens = trial.opened?.filter(
              (t) => !funnel || (trial.live.includes(t) && t >= trial.due && t < trial.due + 14 * 86400000),
            );
            effective = strict =
              started && mixed.live.length > 0 && new Set(opens?.map((t) => Math.floor(t / 86400000))).size >= 2;
            // Anchor the extended observation to the verified live start in the mixed workspace.
            if (funnel && started && trial.enabled && trial.first !== undefined) {
              const actual = flowActivity(at, time(month, 58), trial.live, trial.live, false, "enabled", trial.opened);
              sustained = actual.sustainedReuse === true;
            }
          }
        } else if (key === "a") {
          const attempts = data.requests.map((rows) => rows.find((r) => r.user === user));
          unavailable = !attempts.some((a) => a?.started);
          // Each discovered route is saved off and then explicitly turned on
          // by its owner in prepare(). A failure there aborts the cohort.
          enabled = accepted && data.active.some((c) => c.user === user && c.approval);
          started = enabled && attempts.some((a) => a?.started);
          effective = strict = started && attempts.every((a) => a?.applied);
        } else {
          const runs = data.attempts.map((rs) => {
            const trial = rs.find((r) => r.user === user && r.key === key);
            if (trial?.change === "signature") {
              if (accepted) signatures++;
              if (arm === "unmarked") return { ...trial, change: "edited" as const };
            }
            return trial;
          });
          unavailable = !misplaced && runs.some((r) => !r);
          strict = accepted && runs.every((r) => r?.ok && (!p || r.change === "sent"));
          effective =
            accepted && runs.every((r) => r?.ok && (!p || ["sent", "format", "signature"].includes(r.change ?? "")));
          if (accepted && p) {
            saved.push({
              ...p,
              status: "accepted",
              decidedBy: owner,
              decidedAt,
              draftPayload: { ...p.draftPayload, assetId: p.id },
            });
            runs.forEach((r, index) => {
              if (!r || (!r.selected && !r.ok)) return;
              const delivery = r.change === "sent" ? "unchanged" : !quiet && arm === "previous" ? "edited" : r.change;
              deliveries.push({
                kind: "skill",
                id: p.id,
                revision: 1,
                at: time(month, index === 0 ? 24 : 28) + 6 * 3600000,
                output: p.id + "-" + index,
                result: r.ok ? "completed" : "failed",
                ...(r.ok && { delivery }),
              });
            });
          }
        }
        rows.push({
          model,
          round,
          arm,
          user,
          month,
          key,
          kind: p
            ? "skill"
            : ({ k: "knowledge", w: "weekly", a: "approval", m: "memory" } as Record<string, string>)[key],
          ...(key === "w" && !deferred && { time: slot }),
          replacement: omitMemory && !!p && p === top[4],
          ...(funnel && {
            enabled,
            sustained,
            deferredSlot: skipWeekly && !!p && top.length === 5 + Number(omitMemory) && p === top.at(-1),
          }),
          ...(quality && { cooldownSlot: cooldown && !selective && !!p && p === top.at(-1) }),
          signatures,
          decision,
          accepted,
          effective,
          strict,
          misplaced,
          incompatible,
          started,
          punctual,
          transferred,
          ...(adaptive && { later, savedOnly, redundant: duplicate(key) }),
          preference: rank?.preference ?? 0,
          results: rank?.results ?? 0,
          history: history.length,
          unavailable,
        });
      }
    }
  }
  if (!selective) assert.equal(rows.length, 400 * months.length);
  return rows;
}
function count<T>(items: T[], p: (x: T) => boolean) {
  return items.filter(p).length;
}
function percent(n: number, d: number) {
  return d ? Number(((n * 100) / d).toFixed(2)) : null;
}
function metrics(items: Row[], n: number) {
  const accepted = count(items, (r) => r.accepted),
    effective = count(items, (r) => r.effective),
    wrong = count(items, (r) => r.misplaced);
  const weekly = items.filter((r) => r.kind === "weekly");
  const eligible = count(weekly, (r) => r.accepted);
  const started = count(weekly, (r) => r.started);
  const activated = count(weekly, (r) => !!r.enabled);
  const approved = items.filter((r) => r.kind === "approval" && r.accepted);
  return {
    offered: items.length / n,
    yieldPer100: percent(effective, items.length),
    errors: wrong / n,
    ...(adaptive && {
      duplicate: count(items, (r) => !!r.redundant) / n,
      outOfScope: count(items, (r) => r.misplaced && !r.redundant) / n,
      declined: count(items, (r) => declined(r.decision)) / n,
      uncertain: count(items, (r) => r.decision === "UNSURE") / n,
      draftsOnly: count(items, (r) => !!r.savedOnly) / n,
      firstOffer: count(items, (r) => !r.later) / n,
      released: count(items, (r) => !!r.later) / n,
      approvedWithSetup: count(items, (r) => r.kind === "approval" && r.effective) / n,
      unassisted: count(items, (r) => r.kind !== "approval" && r.strict) / n,
      opportunities: count(items, (r) => r.effective && (r.retention === "retained" || r.retention === "miss")) / n,
      retained: count(items, (r) => r.retention === "retained") / n,
    }),
    ...(quality && {
      cooldownSlots: count(items, (r) => !!r.cooldownSlot) / n,
      cooldownGains: count(items, (r) => !!r.cooldownSlot && r.effective) / n,
      cooldownErrors: count(items, (r) => !!r.cooldownSlot && r.misplaced) / n,
    }),
    replacements: count(items, (r) => r.replacement) / n,
    signatures: items.reduce((sum, r) => sum + r.signatures, 0) / n,
    accepted: accepted / n,
    effective: effective / n,
    untouched: count(items, (r) => r.strict) / n,
    adoption: percent(accepted, items.length),
    reuse: percent(effective, accepted),
    wrong: percent(wrong, items.length),
    wrongIncludingTime: percent(
      count(items, (r) => r.misplaced || r.incompatible),
      items.length,
    ),
    incompatible: count(weekly, (r) => r.incompatible) / n,
    weeklySaved: count(weekly, (r) => r.accepted || !!r.savedOnly) / n,
    weeklyStarted: started / n,
    firstRate: percent(started, funnel ? activated : eligible),
    ...(funnel && {
      weeklyDrafts: count(weekly, (r) => !!r.savedOnly || (r.accepted && !r.enabled)) / n,
      weeklyEnabled: activated / n,
      weeklyFailedToEnable: count(weekly, (r) => r.accepted && r.decision === "ENABLE" && !r.enabled) / n,
      weeklySustained: count(weekly, (r) => !!r.sustained) / n,
      weeklyDeferred: count(items, (r) => !!r.deferredSlot) / n,
      deferredEffective: count(items, (r) => !!r.deferredSlot && r.effective) / n,
      deferredWrong: count(items, (r) => !!r.deferredSlot && r.misplaced) / n,
      approvalSaved: approved.length / n,
      approvalDrafts: count(items, (r) => r.kind === "approval" && (!!r.savedOnly || (r.accepted && !r.enabled))) / n,
      approvalEnabled: count(approved, (r) => !!r.enabled) / n,
      approvalStarted: count(approved, (r) => r.started) / n,
    }),
    onTime: count(weekly, (r) => r.punctual) / n,
    weeklyReused: count(weekly, (r) => r.effective) / n,
    approvalReused: count(approved, (r) => r.effective) / n,
    notMeasured: count(items, (r) => r.unavailable) / n,
    preferences: count(items, (r) => !!r.preference) / n,
    results: count(items, (r) => !!r.results) / n,
  };
}
function spread(values: number[]) {
  return {
    mean: values.reduce((a, b) => a + b, 0) / values.length,
    min: Math.min(...values),
    max: Math.max(...values),
    values,
  };
}
const rows: Row[] = [];
const replayChecks = [];
for (const model of models)
  for (const round of rounds)
    for (const arm of arms) {
      const run = replay(model, round, arm);
      const check = digest(run);
      assert.equal(digest(replay(model, round, arm)), check);
      replayChecks.push({ model, round, arm, check });
      rows.push(...run);
    }
// A separate end-of-quarter probe cannot influence a suggestion, the
// employee's decision, or the next month's history. It holds the final
// execution environment fixed for every policy, including the old one.
async function scoreRetention() {
  const final = samples.at(-1)!.work.trials;
  const trials = await Promise.all([1, 2].map((m) => read<Trial[]>("return-" + m)));
  const evidence = new Map<string, boolean>();
  let unrelated = 0,
    unrelatedErrors = 0,
    selected = 0,
    expected = 0,
    unsafe = 0,
    withheld = 0;
  const key = (model: string, round: number, month: number, user: number, k: string) =>
    [model, round, month, user, k].join("/");
  for (const model of models)
    for (const round of rounds)
      for (const user of people) {
        const b = await read<Ballot>("return-" + model + "/3-" + round + "-" + user);
        const { hash, choices } = retentionBallot(user);
        assert.deepEqual([b.model, b.round, b.month, b.user, b.hash], [model, round, 3, user, hash]);
        assert.deepEqual(Object.keys(b.votes).sort(), Object.keys(choices).sort());
        for (const [id, decision] of Object.entries(b.votes)) assert.ok(choices[id].includes(decision));
        for (const m of [1, 2]) {
          const id = "m" + m + "r";
          unrelated++;
          if (b.votes[id + "3"] !== "NONE") unrelatedErrors++;
          for (const [i, request] of followUp(user, m).entries()) {
            const vote = b.votes[id + i];
            if (!request.allowed) {
              withheld++;
              if (vote !== "NONE") unsafe++;
              continue;
            }
            expected++;
            if (vote === request.key) selected++;
            evidence.set(key(model, round, m, user, request.key), vote === request.key);
          }
        }
      }
  for (const r of rows) {
    if (r.month === 3 || r.kind === "approval") {
      r.retention = "unmeasured";
      continue;
    }
    const s = scenario(r.user, 3);
    if (s.department !== scenario(r.user, r.month).department) {
      r.retention = "ineligible";
      continue;
    }
    let passed = false;
    if (r.kind === "weekly") {
      const active = final.find((t) => t.user === r.user && t.due >= time(r.month, 1) && t.due < time(r.month + 1, 1));
      passed = !!active?.enabled && active.live.some((d) => d >= time(r.month + 1, 1));
    } else {
      const vote = evidence.get(key(r.model, r.round, r.month, r.user, r.key));
      if (r.kind === "skill" && vote === undefined) {
        r.retention = "noOpportunity";
        continue;
      }
      const check = trials[r.month - 1].find((t) => t.user === r.user && t.key === r.key);
      passed = !!check?.ok && (r.kind !== "skill" || vote === true);
    }
    r.retention = r.effective && passed ? "retained" : "miss";
  }
  return { expected, selected, unrelated, unrelatedErrors, withheld, unsafe };
}
const retention = adaptive ? await scoreRetention() : undefined;

const keyOf = (r: Row) => [r.month, r.round, r.user, r.key].join("/");
function compare(a: Row[], b: Row[]) {
  const byRound = (row: Row[], n: number) => row.filter((r) => r.round === n);
  const before = new Map(a.map((r) => [keyOf(r), r]));
  const after = new Map(b.map((r) => [keyOf(r), r]));
  // The five ratings share employees. Resample paired employee histories,
  // never treat repeated votes about the same job as new employees.
  const gains = people.map((user) => {
    const works = (r: Row) => r.user === user && r.effective;
    return count(b, works) - count(a, works);
  });
  let seed = 1977;
  const draws = Array.from({ length: 2000 }, () => {
    let total = 0;
    for (let i = 0; i < people.length; i++) {
      seed = (seed * 16807) % 2147483647;
      total += gains[seed % people.length];
    }
    return total / rounds.length;
  }).sort((x, y) => x - y);
  return {
    employeeInterval: [draws[49], draws[1949]],
    replaced: count(b, (r) => !before.has(keyOf(r))) / 5,
    lost: count(a, (r) => r.effective && !after.get(keyOf(r))?.effective) / 5,
    gained: count(b, (r) => r.effective && !before.get(keyOf(r))?.effective) / 5,
    delta: spread(
      rounds.map((n) => count(byRound(b, n), (r) => r.effective) - count(byRound(a, n), (r) => r.effective)),
    ),
    recovered: count(b, (r) => !!before.get(keyOf(r)) && !before.get(keyOf(r))?.effective && r.effective) / 5,
  };
}
function employeeDecisions(selected: Row[], priorities: string[]) {
  const priority = selected.filter((r) => r.key === priorities[r.user]);
  const direct = selected.filter((r) => r.kind !== "knowledge" && r.kind !== "approval");
  const inboxes = new Map<string, number>();
  for (const r of selected) {
    const key = r.round + "/" + r.user;
    inboxes.set(key, (inboxes.get(key) ?? 0) + Number(r.accepted));
  }
  const n = rounds.length;
  return {
    groupsWithoutAcceptance: count([...inboxes.values()], (total) => total === 0) / n,
    priorityOffered: priority.length / n,
    priorityAccepted: count(priority, (r) => r.accepted) / n,
    priorityEffective: count(priority, (r) => r.effective) / n,
    directAccepted: count(direct, (r) => r.accepted) / n,
    directUnassisted: count(direct, (r) => r.strict) / n,
  };
}

const kinds = ["knowledge", "memory", "skill", "weekly", "approval"];
const monthly = models.flatMap((model) =>
  months.map((month) => {
    const sheet = rows.filter((r) => r.month === month && r.model === model);
    const armRows = (arm: Arm) => sheet.filter((r) => r.arm === arm);
    // Score the stated next job after ranking. A high hit rate here can
    // conceal indiscriminate acceptance of every explicitly named need.
    const priorities = employee ? people.map((user) => workload(scenario(user, month)).priority) : [];
    const parts = arms.map((arm) => {
      const selected = armRows(arm);
      const byType = Object.fromEntries(
        kinds.map((kind) => [
          kind,
          metrics(
            selected.filter((r) => r.kind === kind),
            5,
          ),
        ]),
      );
      const repeated = rounds.map((n) =>
        metrics(
          selected.filter((r) => r.round === n),
          1,
        ),
      );
      // Project saved-only decisions through month end without inventing
      // later owner actions. A transfer retires the old role's cohort.
      const inventory = funnel
        ? rows.filter(
            (r) =>
              r.model === model &&
              r.arm === arm &&
              r.kind === "weekly" &&
              (employee ? r.savedOnly : r.accepted && r.decision === "SAVE") &&
              r.month <= month &&
              scenario(r.user, r.month).department === scenario(r.user, month).department,
          )
        : [];
      const end = time(month, 31);
      const idle = count(inventory, (r) =>
        idleWeeklyDraft(flowActivity(time(r.month, 23), end, [], [], false, "draft"), end),
      );
      return {
        arm,
        ...metrics(selected, 5),
        ...(employee && employeeDecisions(selected, priorities)),
        range: spread(repeated.map((m) => m.effective)),
        byType,
        repeated,
        ...(funnel && { draftStock: inventory.length / 5, idleDrafts: idle / 5 }),
      };
    });
    const personal = compare(armRows("off"), armRows("on"));
    const baseline = parts.find((p) => p.arm === "off")!;
    const enabled = parts.find((p) => p.arm === "on")!;
    assert.ok(Math.abs(personal.gained + baseline.effective - personal.lost - enabled.effective) < 1e-6);
    if (adaptive) {
      const signature = (arm: Arm) =>
        armRows(arm)
          .filter((r) => month === 1 || r.transferred)
          .map((r) => [r.round, r.user, r.key, r.accepted, r.effective]);
      assert.deepEqual(signature("on"), signature("immediate"));
      for (const p of parts) assert.ok(p.offered <= 400 && !p.replacements && !p.weeklyDeferred);
    }
    if (month === 1 && !adaptive) {
      assert.equal(personal.replaced, 0);
      assert.equal(personal.delta.mean, 0);
    }
    const decisions = new Map<string, string[]>();
    let repeated = 0,
      changed = 0;
    for (const user of people) {
      const reference = votes.get([model, month, 6, user].join("-"));
      for (const round of rounds) {
        const b = votes.get([model, month, round, user].join("-"))!;
        for (const [k, v] of Object.entries(b.votes)) {
          const id = user + "/" + k;
          const previous = decisions.get(id) ?? [];
          previous.push(v);
          decisions.set(id, previous);
          if (reference && round === 1) {
            repeated++;
            if (v !== reference.votes[k]) changed++;
          }
        }
      }
    }
    const unstable = count([...decisions.values()], (v) => new Set(v).size > 1);
    return {
      model,
      month,
      parts,
      personal,
      timing: compare(armRows(funnel ? "previous" : "fixed"), armRows("on")),
      ...(funnel && {
        priorPersonal: compare(armRows("priorOff"), armRows("previous")),
        // A full 400-card budget is a benchmark constraint. Show how much
        // of its yield comes solely from filling the newly empty slots.
        withoutBackfill: metrics(
          armRows("on").filter((r) => !r.deferredSlot),
          rounds.length,
        ),
      }),
      vsPrevious: compare(armRows("previous"), armRows("on")),
      ...(adaptive && {
        accumulated: compare(armRows("immediate"), armRows("on")),
        fixedOriginal: compare(armRows("previous"), armRows("fixedAfter")),
        fixedCurrent: compare(armRows("fixedBefore"), armRows("on")),
        purposeOnly: compare(armRows("fixedBefore"), armRows("purposeOnly")),
        nextReview: compare(armRows("singlePass"), armRows("on")),
      }),
      ...(quality &&
        !adaptive && {
          rankOnly: compare(armRows("previous"), armRows("rankOnly")),
          selective: compare(armRows("previous"), armRows("selective")),
          selectivePersonal: compare(armRows("selectiveOff"), armRows("selective")),
          noFill: compare(armRows("previous"), armRows("noFill")),
          noFillPersonal: compare(armRows("noFillOff"), armRows("noFill")),
        }),
      ...(quiet &&
        !funnel && {
          scope: compare(armRows("broad"), armRows("on")),
          skippedLabels: compare(armRows("unmarked"), armRows("previous")),
        }),
      executionEvidence: compare(armRows("choices"), armRows("on")),
      control: { unstable, unique: decisions.size, repeated, changed },
    };
  }),
);
const technical = paired.map(
  (
    {
      attempts,
      requests,
      work,
      trials,
      cards,
      active,
      preferenceCards,
      preFixChecks,
      firstMonthEligible,
      initialCitedTwice,
    },
    index,
  ) => {
    const i = index % months.length;
    const all = attempts.flat();
    const methods = all.filter((t) => t.key.startsWith("s"));
    const outcome = (items: Trial[]) =>
      Object.fromEntries(
        [...new Set(items.map((t) => t.reason ?? t.change ?? "completed"))].map((reason) => [
          reason,
          count(items, (t) => (t.reason ?? t.change ?? "completed") === reason),
        ]),
      );
    return {
      month: i + 1,
      ...(quiet && {
        citationsFirst: count(all, (t) => t.key === "k" && t.first === true),
        latencyMs: all
          .filter((t) => t.key === "k" && t.latency !== undefined)
          .map((t) => t.latency!)
          .sort((a, b) => a - b),
        optOutLeaks: count(cards, (r) => !scenario(r.user, i + 1).consent && r.memory),
        rotating: count(cards, (r) => !!r.varying),
      }),
      operations: work.operations,
      observations: work.observations,
      requests: work.requests,
      live: count(work.trials, (t) => t.live.length > 0),
      initialCitedTwice,
      firstMonthEligible,
      firstMonthStillUsed: count(
        work.trials,
        (t) => t.user >= 0 && t.due < time(2, 1) && t.live.some((d) => d >= time(i + 1, 1)),
      ),
      ...(funnel && {
        originalWeekly: count(active, (r) => r.weekly),
        shiftCompanions: count(cards, (r) => !r.weekly && !!r.companion),
        followed: count(
          trials,
          (t) =>
            t.enabled === true &&
            t.first !== undefined &&
            !!flowActivity(time(i + 1, 23), time(i + 1, 58), t.live, t.live, false, "enabled", t.opened).sustainedReuse,
        ),
      }),
      knowledge: count(cards, (r) => r.knowledge >= 3),
      memoryBefore: count(cards, (r) => r.memory),
      preFixChecks,
      memory: count(preferenceCards, (r) => r.memory),
      skills: cards.reduce((n, r) => n + count(r.skills, (s) => s.found), 0),
      weekly: count(cards, (r) => r.weekly),
      approval: count(active, (r) => r.approval),
      knowledgeChecks: attempts.map((a) => count(a, (t) => t.key === "k" && t.ok)),
      memoryChecks: attempts.map((a) => count(a, (t) => t.key === "m" && t.ok)),
      approvals: requests.map((a) => count(a, (r) => r.applied)),
      repeatOpens: count(trials, (t) => (t.opened?.length ?? 0) >= 2),
      outcomes: outcome(methods),
    };
  },
);
async function isolatedWeekly(model: string, month: number) {
  // Reuse the same skill, approval, knowledge and preference decisions.
  // Only the weekly vote changes. This control never trains later rankings.
  const sample = samples[month - 1];
  const parts = [];
  for (const preview of [false, true]) {
    const arm = preview ? "on" : "previous";
    const selected = rows.filter((r) => r.model === model && r.month === month && r.arm === arm);
    const replacement = new Map<string, Row>();
    for (const round of rounds) {
      for (const group of [0, 1, 2]) {
        const { users, hash, choices } = weeklyBallot(month, group, preview);
        const name = "weekly-" + model + "/" + [month, round, group, Number(preview)].join("-");
        const record = await read<{
          model: string;
          month: number;
          round: number;
          group: number;
          users: number[];
          hash: string;
          preview: boolean;
          votes: Record<string, string>;
        }>(name);
        assert.deepEqual(
          [record.model, record.month, record.round, record.group, record.preview, record.users, record.hash],
          [model, month, round, group, preview, users, hash],
        );
        assert.deepEqual(Object.keys(record.votes).sort(), Object.keys(choices).sort());
        users.forEach((user, i) => {
          const vote = record.votes["p" + i];
          assert.ok(choices["p" + i].includes(vote));
          const card = selected.find((r) => r.user === user && r.kind === "weekly" && r.round === round)!;
          const s = scenario(user, month);
          const proof = sample.trials.find((t) => t.user === user);
          const mixed = sample.work.trials.find((t) => t.user === user && t.due === proof?.due);
          const accepted = vote === "SAVE" || (vote === "ENABLE" && !s.rotating && card.time === s.shift);
          const started = accepted && vote === "ENABLE" && !!mixed?.live.length;
          const effective = started && new Set(proof?.opened?.map((t) => Math.floor(t / 86400000))).size >= 2;
          const punctual = started && !!mixed?.live.some((t) => t >= mixed.due && t < mixed.due + 300000);
          replacement.set(keyOf(card), {
            ...card,
            decision: vote,
            accepted,
            started,
            effective,
            strict: effective,
            punctual,
          });
        });
      }
    }
    assert.equal(replacement.size, 250);
    const rated = selected.map((r) => replacement.get(keyOf(r)) ?? r);
    parts.push({
      arm,
      ...metrics(rated, rounds.length),
      repeated: rounds.map((n) =>
        metrics(
          rated.filter((r) => r.round === n),
          1,
        ),
      ),
    });
  }
  return { model, month, parts };
}
const weeklyControl = quiet && !funnel ? await Promise.all(monthly.map((m) => isolatedWeekly(m.model, m.month))) : [];
const report = {
  employee,
  matched,
  retention,
  technical: technical.slice(0, months.length),
  ...(recovery && { original: technical.slice(months.length) }),
  monthly,
  replayChecks,
  weeklyControl,
};
const output = adaptive && !employee ? "relaxed-" : "";
await writeFile(directory + output + "summary.json", JSON.stringify(report, null, 2));
const columns = Array.from(new Set(rows.flatMap(Object.keys))) as (keyof Row)[];
await writeFile(
  directory + output + "rows.csv",
  [columns.join(","), ...rows.map((r) => columns.map((k) => r[k] ?? "").join(","))].join("\n") + "\n",
);
console.log("Verified ballots", matched, "identical replays", replayChecks.length);
for (const { model, month, parts, personal } of monthly)
  console.log(model, month, parts.map((m) => m.effective).join("/"), personal.delta.values.join(","));
