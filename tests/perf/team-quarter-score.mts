import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { assetValue, flowActivity, idleWeeklyDraft } from "../../modules/copilot/server/asset-value.ts";
import type { Observation } from "../../modules/copilot/server/asset-value.ts";
import { rankOffers, preferenceGroup, workEvidence } from "../../modules/models/server/recommendation.ts";
import type { WorkEvidence } from "../../modules/models/server/recommendation.ts";
import type { LearningCapture } from "../../platform/core/src/learning.ts";
import type { LearningProposalRecord as Offer } from "../../platform/core/src/process-ops.ts";
import {
  directory,
  funnel,
  months,
  people,
  quiet,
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
const models = ["gpt-6.3-astra", "qwen-plus"];
const rounds = [1, 2, 3, 4, 5];
const arms = funnel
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
const samples = await Promise.all(
  months.map(async (month) => {
    const cards = await read<Card[]>("apply-discovery-" + month);
    assert.equal(cards.length, 50);
    const preferenceCards = quiet ? cards : await read<Card[]>("memory-discovery-" + month);
    assert.equal(preferenceCards.length, 50);
    const preFixChecks: number[] = [];
    const initialCitations: number[][] = [];
    const attempts = await Promise.all(
      [24, 28].map(async (d) => {
        const uses = await read<Trial[]>("trials-" + month + "-" + d);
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
    }>((quiet ? "apply-work-" : "work-") + month);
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
        assert.ok(earlier.weekly && earlier.varying === s.rotating);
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
const votes = new Map<string, Ballot>();
let matched = 0;
for (const model of models)
  for (const round of [...rounds, 6])
    for (const month of months)
      for (const user of people) {
        if (round === 6 && user % 10 !== month) continue;
        const { choices, hash } = request(scenario(user, month));
        const key = [model, month, round, user].join("-");
        const b = await read<Ballot>(model + "/" + [month, round, user].join("-"));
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
function choice(p: Offer, at: number, accepted: boolean): LearningCapture {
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
    objectTypes: ["proposal:skill", preferenceGroup(p)!],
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
  signatures: number;
};
function replay(model: string, round: number, arm: Arm) {
  const rows: Row[] = [];
  for (const user of people) {
    const owner = "staff" + user;
    const captures: LearningCapture[] = [];
    const saved: Offer[] = [];
    const deliveries: Observation[] = [];
    for (const month of months) {
      const data = samples[month - 1];
      const s = scenario(user, month);
      const transferred = month > 1 && s.department !== scenario(user, month - 1).department;
      const at = time(month, 23) + 5 * 3600000;
      const b = votes.get([model, month, round, user].join("-"))!;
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
      const priorSchedule = funnel && (arm === "previous" || arm === "priorOff");
      const noHistory = arm === "off" || arm === "priorOff";
      const sorter = funnel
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
      const skipWeekly = funnel && !priorSchedule && !card.weekly;
      const top = ranking.slice(0, 4 + Number(omitMemory) + Number(skipWeekly));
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
      assert.equal(new Set(offered).size, 8);
      for (const key of offered) {
        const decision = b.votes[key === "w" ? (preview ? "wPreview" : "w" + route) : key];
        const p = top.find((p) => p.title === key);
        const task = s.tasks.find((t) => t.key === key);
        const rank = p?.draftPayload.recommendation as { preference: number; results: number } | undefined;
        const misplaced = (!!task && task.family === s.excluded) || (key === "m" && !s.consent);
        const deferred = key === "w" && preview && card.varying;
        const incompatible = key === "w" && !deferred && (s.rotating || s.shift !== slot);
        let signatures = 0;
        // Unknown to ranking. Incompatible schedules can still be saved as
        // drafts. A model never overrides a person's explicit veto.
        const veto = misplaced || (incompatible && decision === "ENABLE");
        const accepted = !veto && (decision === "ENABLE" || decision === "SAVE");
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
        if (p && (accepted || decision === "DECLINE")) captures.push(choice(p, at, accepted));
        if (key === "w") {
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
              decidedAt: at,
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
          replacement: omitMemory && p === top[4],
          ...(funnel && { enabled, sustained, deferredSlot: skipWeekly && p === top.at(-1) }),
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
          preference: rank?.preference ?? 0,
          results: rank?.results ?? 0,
          history: history.length,
          unavailable,
        });
      }
    }
  }
  assert.equal(rows.length, 1200);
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
    weeklySaved: eligible / n,
    weeklyStarted: started / n,
    firstRate: percent(started, funnel ? activated : eligible),
    ...(funnel && {
      weeklyDrafts: count(weekly, (r) => r.accepted && !r.enabled) / n,
      weeklyEnabled: activated / n,
      weeklyFailedToEnable: count(weekly, (r) => r.accepted && r.decision === "ENABLE" && !r.enabled) / n,
      weeklySustained: count(weekly, (r) => !!r.sustained) / n,
      weeklyDeferred: count(items, (r) => !!r.deferredSlot) / n,
      deferredEffective: count(items, (r) => !!r.deferredSlot && r.effective) / n,
      deferredWrong: count(items, (r) => !!r.deferredSlot && r.misplaced) / n,
      approvalSaved: approved.length / n,
      approvalDrafts: count(approved, (r) => !r.enabled) / n,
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
const kinds = ["knowledge", "memory", "skill", "weekly", "approval"];
const monthly = models.flatMap((model) =>
  months.map((month) => {
    const sheet = rows.filter((r) => r.month === month && r.model === model);
    const armRows = (arm: Arm) => sheet.filter((r) => r.arm === arm);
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
              r.accepted &&
              r.decision === "SAVE" &&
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
    if (month === 1) {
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
const technical = samples.map(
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
    i,
  ) => {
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
const report = { matched, technical, monthly, replayChecks, weeklyControl };
await writeFile(directory + "summary.json", JSON.stringify(report, null, 2));
const columns = Array.from(new Set(rows.flatMap(Object.keys))) as (keyof Row)[];
await writeFile(
  directory + "rows.csv",
  [columns.join(","), ...rows.map((r) => columns.map((k) => r[k] ?? "").join(","))].join("\n") + "\n",
);
console.log("Verified ballots", matched, "identical replays", replayChecks.length);
for (const { model, month, parts, personal } of monthly)
  console.log(model, month, parts.map((m) => m.effective).join("/"), personal.delta.values.join(","));
