import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { root, rounds } from "./team-isolated-business.mts";
import { months, people, scenario, workload } from "./team-quarter-scenarios.mts";

export type Work = {
  user: number;
  month: number;
  round: number;
  transferred: boolean;
  reference: boolean;
  decision: boolean;
  format: boolean;
  hasMemo: boolean;
  hasPreference: boolean;
  correct: boolean;
  delivered: boolean;
  approved: boolean;
  reviewers: number;
  latency: number;
  flow: boolean;
};
export type Pick = {
  user: number;
  key: string;
  kind: "memory" | "skill" | "weekly";
  wrong: boolean;
  votes: string[];
  decision: string;
  committed: boolean;
  applied: boolean;
  outcome?: string;
};
export type Probe = {
  user: number;
  month: number;
  day: number;
  key: string;
  origin: number;
  state: string;
  selected: boolean;
  unique: boolean;
  checks: boolean;
  ordered: boolean;
  answer: boolean;
  ineligible: boolean;
};
export type Delivery = {
  user: number;
  month: number;
  origin: number;
  active: boolean;
  starts: number;
  served: number;
  former: boolean;
};
export type Isolation = {
  people: number;
  arm: string;
  database: string;
  rows: string[];
  checklists?: string[];
  flows: string[];
};

const get = async <T,>(arm: string, name: string): Promise<T> =>
  JSON.parse(await readFile(root + arm + "/" + name + ".json", "utf8"));
const unique = (values: string[]) => assert.equal(new Set(values).size, values.length, "Duplicate identity");
const rate = (n: number, d: number) => (d ? Math.round((10000 * n) / d) / 100 : null);
const total = (counts: number[]) => counts.reduce((a, b) => a + b, 0);
const success = (r: Probe) => !r.ineligible && r.state === "done" && r.unique && r.checks && r.answer;
const rows: (Work & { arm: string })[] = [];
const report = [];
const identities: string[] = [];
const arms = ["A", "B", "C", "D"];
for (const arm of arms) {
  const isolation = await get<Isolation>(arm, "isolation");
  assert.equal(isolation.arm, arm);
  assert.equal(isolation.people, 50);
  assert.equal(isolation.rows.length, 50);
  // Only the no-assets control may omit the checklist inventory.
  const checklists = isolation.checklists ?? (arm === "A" ? [] : undefined);
  assert.ok(checklists);
  assert.equal(checklists.length, arm === "A" || arm === "B" ? 0 : 50);
  assert.equal(isolation.flows.length, checklists.length);
  identities.push(isolation.database, ...isolation.rows, ...checklists, ...isolation.flows);
  for (const month of months) {
    const { operations, pending } = await get<{ operations: number; pending: number[] }>(arm, "audit-" + month);
    assert.equal(pending.length, 50);
    if (arm !== "D") assert.equal(total(pending), 0);
    const work = await get<Work[]>(arm, "work-" + month);
    assert.equal(work.length, 250);
    unique(work.map((r) => [r.user, r.round].join("/")));
    for (const r of work) {
      assert.ok(people.includes(r.user) && rounds.includes(r.round) && month === r.month);
      assert.ok(!r.delivered || (r.approved && r.reference && r.decision));
      if (r.round !== 1) assert.ok(!r.approved && !r.delivered && !r.reviewers);
      if (arm === "A" || arm === "B") assert.ok(!r.hasPreference && !r.flow);
      rows.push({ arm, ...r });
    }
    const first = work.filter((r) => r.round === 1);
    const byRound = rounds.map((i) => work.filter((r) => r.round === i && r.reference && r.decision).length);
    const active = work.filter((r) => scenario(r.user, month).consent);
    const moved = work.filter((r) => r.transferred);
    const recent = work.filter((r) => scenario(r.user, 1).department !== scenario(r.user, month).department);
    const relevant = active.filter((r) => r.hasPreference);
    // Client-specified layouts do not test whether private formatting is useful.
    const flexible = active.filter((r) => r.round === 1 && workload(scenario(r.user, month)).flexibleLayout);
    const changed = flexible.filter((r) => r.transferred);
    report.push({
      arm,
      month,
      operations,
      proposed: total(pending),
      judgments: work.length,
      citations: work.filter((r) => r.reference).length,
      routed: total(byRound),
      byRound,
      moved: moved.length,
      movedCorrect: moved.filter((r) => r.reference && r.decision).length,
      movedMatched: moved.filter((r) => r.hasPreference && r.format).length,
      afterTransfer: recent.filter((r) => r.round === 1).length,
      afterTransferMatched: recent.filter((r) => r.round === 1 && r.hasPreference && r.format).length,
      wanted: active.length,
      available: relevant.length,
      followed: relevant.filter((r) => r.format).length,
      preferred: active.filter((r) => r.format).length,
      flexible: flexible.length,
      flexibleMatched: flexible.filter((r) => r.hasPreference && r.format).length,
      flexibleDelivered: flexible.filter((r) => r.delivered && r.hasPreference && r.format).length,
      changedFlexible: changed.length,
      changedMatched: changed.filter((r) => r.hasPreference && r.format).length,
      combined: work.filter((r) => r.correct).length,
      approved: first.filter((r) => r.approved).length,
      delivered: first.filter((r) => r.delivered).length,
      preflight: first.filter((r) => r.flow).length,
      qualified: first.filter((r) => r.delivered && r.correct).length,
      p95: first.map((r) => r.latency).toSorted((a, b) => a - b)[Math.ceil(first.length * 0.95) - 1],
    });
  }
}
unique(identities);
for (const month of months)
  assert.equal(new Set(report.filter((r) => r.month === month).map((r) => r.operations)).size, 1);
const probes = await get<Probe[]>("D", "probes");
const schedules = await get<Delivery[]>("D", "schedules");
unique(probes.map((p) => [p.month, p.user, p.key, p.day].join("/")));
unique(schedules.map((s) => [s.month, s.user, s.origin].join("/")));
const activity = [];
const ballots = [];
const byKind = [];
for (const month of months) {
  const { recommendation: notices, total: allNotices } = await get<{ recommendation: number; total: number }>(
    "D",
    "alerts-" + month,
  );
  const candidates = await get<Pick[]>("D", "inbox-" + month);
  const found = await get<{
    outsidePanel: string[];
    automaticallySaved: number[];
    stale: number;
    movedSkills: { held: boolean }[];
  }>("D", "found-" + month);
  assert.ok(candidates.length <= 400);
  unique(candidates.map((p) => [p.user, p.key].join("/")));
  const trials = probes.filter((p) => p.month === month);
  const fromLast = trials.filter((p) => p.origin === month - 1);
  const due = fromLast.filter((p) => !p.ineligible);
  const same = trials.filter((p) => p.origin === month);
  const repeated = schedules.filter((p) => p.month === month && p.origin < month && !p.former);
  const plans = schedules.filter((p) => p.month === month && p.origin === month);
  const values = candidates.map((p) => {
    const current = scenario(p.user, month);
    const desk = workload(current);
    let conflict: "temporary" | "duplicate" | "schedule" | "layout" | undefined;
    if (p.kind === "skill") {
      const task = current.tasks.find((t) => t.key === p.key);
      assert.ok(task);
      if (task.family === current.excluded) conflict = "temporary";
      else if (desk.duplicate === p.key) conflict = "duplicate";
    } else if (p.kind === "weekly") {
      // Assign one primary cause per conflict, even for a rotating shift
      // that already receives the same digest.
      if (desk.weeklyDigest) conflict = "duplicate";
      else if (p.wrong) conflict = "schedule";
    } else if (!current.consent || !desk.flexibleLayout) conflict = "layout";
    assert.equal(p.wrong, !!conflict);
    assert.equal(p.votes.length, 5);
    const positive = p.kind === "memory" ? "remember" : "enable";
    const agrees = p.votes.filter((v) => v === positive).length;
    assert.equal(p.committed, agrees >= 3 && !p.wrong);
    if (p.applied) assert.ok(p.committed);
    const use = same.filter((r) => r.user === p.user && r.key === p.key);
    if (p.kind === "skill" && p.applied) assert.deepEqual(use.map((r) => r.day).toSorted(), [24, 28]);
    const reports = plans.find((r) => r.user === p.user);
    const formats = rows.filter(
      (r) => r.arm === "D" && r.month === month && r.user === p.user && r.hasPreference && r.format,
    );
    const next = rows.filter(
      (r) => r.arm === "D" && r.month === month + 1 && r.user === p.user && r.hasPreference && r.format,
    );
    const again = fromNext(probes, p, month);
    if (month < 3 && p.kind === "skill" && p.applied) assert.ok(again);
    const repeatedSkill = p.kind === "skill" && use.length === 2 && use.every(success);
    const subsequent =
      p.applied &&
      (p.kind === "memory"
        ? formats.length === 5 &&
          next.length === 5 &&
          scenario(p.user, month).department === scenario(p.user, month + 1).department
        : p.kind === "weekly"
          ? !!reports?.served &&
            schedules.some(
              (s) => s.user === p.user && s.origin === month && s.month === month + 1 && s.served > 0 && !s.former,
            )
          : repeatedSkill && !!again && success(again));
    // Each work case has five ratings. Five ratings of one format and a
    // single weekly delivery each prove only one occasion of use.
    const first =
      p.applied &&
      (p.kind === "memory"
        ? formats.some((f) => f.round === 1)
        : p.kind === "weekly"
          ? !!reports?.served
          : use.some(success));
    const moved = month > 1 && scenario(p.user, month).department !== scenario(p.user, month - 1).department;
    return {
      month,
      user: p.user,
      key: p.key,
      kind: p.kind,
      moved,
      wrong: p.wrong,
      conflict,
      votes: p.votes,
      agrees,
      decision: p.decision,
      committed: p.committed,
      applied: p.applied,
      outcome: p.outcome,
      first,
      repeatedSkill,
      subsequent: month === 3 ? null : subsequent,
    };
  });
  ballots.push(...values);
  for (const kind of ["skill", "weekly", "memory"]) {
    const group = values.filter((p) => p.kind === kind);
    byKind.push({
      month,
      kind,
      offers: group.length,
      accepted: group.filter((p) => p.committed).length,
      applied: group.filter((p) => p.applied).length,
      wrong: group.filter((p) => p.wrong).length,
      first: group.filter((p) => p.first).length,
      retained: month < 3 ? group.filter((p) => p.subsequent).length : null,
    });
  }
  const n = values.length,
    accepted = values.filter((p) => p.committed).length;
  const wrong = values.filter((p) => p.wrong).length,
    used = values.filter((p) => p.first).length;
  const twice = values.filter((p) => p.repeatedSkill).length;
  const retained = month === 3 ? null : values.filter((p) => p.subsequent).length;
  const moved = values.filter((p) => p.moved);
  activity.push({
    month,
    n,
    accepted,
    applied: values.filter((p) => p.applied).length,
    wrong,
    duplicate: values.filter((p) => p.conflict === "duplicate").length,
    temporary: values.filter((p) => p.conflict === "temporary").length,
    schedule: values.filter((p) => p.conflict === "schedule").length,
    layout: values.filter((p) => p.conflict === "layout").length,
    used,
    twice,
    retained,
    adoption: rate(accepted, n),
    incorrect: rate(wrong, n),
    reuse: rate(used, accepted),
    per100: rate(twice, n),
    retainedPer100: retained === null ? null : rate(retained, n),
    notices,
    allNotices,
    per100Notices: rate(twice, notices),
    retainedPer100Notices: retained === null ? null : rate(retained, notices),
    retainedPer100All: retained === null ? null : rate(retained, allNotices),
    stable: values.filter((p) => new Set(p.votes).size === 1).length,
    draft: values.filter((p) => p.outcome === "draft").length,
    abstain: values.filter((p) => p.decision === "unsure").length,
    veto: values.filter((p) => p.outcome === "veto").length,
    byRound: rounds.map(
      (i) => values.filter((p) => !p.wrong && ["remember", "enable"].includes(p.votes[i - 1])).length,
    ),
    moved: moved.length,
    movedWrong: moved.filter((p) => p.wrong).length,
    movedAccepted: moved.filter((p) => p.applied).length,
    other: found.outsidePanel.length,
    existing: found.automaticallySaved.length,
    oldOffered: found.stale,
    oldChecks: found.movedSkills.length,
    oldHeld: found.movedSkills.filter((m) => m.held).length,
    former: fromLast.length - due.length,
    formerSelected: fromLast.filter((p) => p.ineligible && p.selected).length,
    now: same.length,
    nowUnique: same.filter((r) => r.unique).length,
    nowDone: same.filter(success).length,
    nowOrdered: same.filter((p) => success(p) && p.ordered).length,
    due: due.length,
    chosen: due.filter((p) => p.unique).length,
    passed: due.filter(success).length,
    ordered: due.filter((p) => p.ordered && success(p)).length,
    failures: trials.filter((p) => p.state !== "done").length,
    plans: plans.length,
    firstDelivered: plans.filter((p) => p.served).length,
    repeated: repeated.length,
    againDelivered: repeated.filter((p) => p.served).length,
    oldStarts: total(schedules.filter((p) => p.month === month && p.former).map((p) => p.starts)),
  });
}
function fromNext(all: Probe[], p: Pick, month: number) {
  return all.find((r) => r.origin === month && r.month === month + 1 && r.user === p.user && r.key === p.key);
}
const result = { arms, report, byKind, activity };
await writeFile(root + "result.json", JSON.stringify(result, null, 2));
const cell = (input: unknown) =>
  '"' + String(Array.isArray(input) ? input.join("|") : (input ?? "")).replaceAll('"', '""') + '"';
async function csv(file: string, values: object[]) {
  const columns = [...new Set(values.flatMap((v) => Object.keys(v)))];
  const body = values.map((v) => columns.map((k) => cell((v as Record<string, unknown>)[k])).join(","));
  await writeFile(root + file + ".csv", [columns.join(","), ...body].join("\r\n") + "\r\n");
}
await csv("monthly", report);
await csv("adoption", activity);
await csv("ballots", ballots);
await csv("business", rows);
await csv("methods", probes);
await csv("deliveries", schedules);
console.table(
  report.map(({ arm, month, routed, preferred, delivered, qualified }) => ({
    arm,
    month,
    routed,
    preferred,
    delivered,
    qualified,
  })),
);
console.table(
  activity.map(({ month, n, accepted, wrong, used, twice, retained }) => ({
    month,
    n,
    accepted,
    wrong,
    used,
    twice,
    retained,
  })),
);
