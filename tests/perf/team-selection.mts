import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { identity } from "./team-shortlist.mts";
import type { Rank } from "./team-shortlist.mts";

const root = teamFolder(true);
const phases = ["before", "after"] as const;
const kinds = ["knowledge", "memory", "skill", "weekly", "approval"] as const;
const cycles = [37, 51];
type Phase = (typeof phases)[number];
type Ballot = {
  id: string;
  inputHash: string;
  decision: string;
  localTime?: string;
  mismatch: boolean;
  timingConflict?: boolean;
};
type Asset = Suggestion & {
  id: string;
  asset?: string;
  error?: string;
  checks: boolean[];
  enabled?: boolean;
  mismatch: boolean;
  localTime?: string;
  visibleMs?: (number | null)[];
};
type Event = { id: string; day: number; event: string };
type Probe = { id: string; kind: string; applied: boolean };
type Attempt = { id: string; day: number; mode: string; totalMs: number; queueMs: number | null };
type Activity = { id: string; started: boolean; active: boolean };
type Value = {
  fewerRequests?: number;
  deliveries?: number;
  edited?: number;
  opened?: number;
  applied?: number;
  verifiedDays?: number;
};
const read = async <T,>(path: string): Promise<T> => JSON.parse(await readFile(root + path + ".json", "utf8"));
const count = <T,>(rows: T[], keep: (item: T) => boolean) => rows.filter(keep).length;
const accept = (b: Ballot) => b.decision === "ACCEPT" || b.decision === "ENABLE";
const choice = (b: Ballot) => b.decision + (b.localTime ?? "");
const percent = (a: number, b: number) => (b ? +((100 * a) / b).toFixed(3) : null);
const mean = (values: number[]) => values.reduce((sum, v) => sum + v, 0) / values.length;
const spread = (values: number[]) => ({ mean: mean(values), min: Math.min(...values), max: Math.max(...values) });
function distribution(values: number[]) {
  const sorted = values.toSorted((a, b) => a - b);
  return {
    measured: values.length,
    p50: sorted[Math.ceil(values.length * 0.5) - 1],
    p95: sorted[Math.ceil(values.length * 0.95) - 1],
    max: sorted.at(-1),
  };
}

async function receipts(phase: Phase, corpus: string, rows: Suggestion[]) {
  const folder = "fixed-" + phase + "/";
  async function checked<T>(name: string) {
    const r = await read<T & { corpus: string }>(folder + name);
    assert.equal(r.corpus, corpus);
    return r;
  }
  const { today, assets, outcomes } = await checked<{ today: number; assets: Asset[]; outcomes: Event[] }>(
    "reuse-fixed",
  );
  assert.equal(today, 51);
  assert.equal(assets.length, rows.length);
  assert.equal(
    new Set(assets.map((a) => a.asset).filter(Boolean)).size,
    count(assets, (a) => !!a.asset),
  );
  const { timings } = await checked<{ timings: Attempt[] }>("queue-fixed");
  const { retention } = await checked<{ retention: Activity[] }>("activity-fixed");
  const { values } = await checked<{ values: { id: string; value?: Value }[] }>("evidence-fixed-51");
  const { guards } = await checked<{ guards: Record<string, number> }>("guards-fixed");
  const sources = await read<Record<string, number>>(folder + "source-guards-fixed");
  const { probes } = await checked<{ probes: Probe[] }>("intent-controls-fixed");
  const memory = await Promise.all(
    cycles.map(async (d) => (await checked<{ memoryChecks: Probe[] }>("preferences-fixed-" + d)).memoryChecks),
  );
  const overrides = memory.flat().filter((m) => m.kind === "override");
  const trials = assets.map((a, i) => {
    assert.equal(a.id, "r" + (i + 1));
    assert.equal(identity(a), identity(rows[i]));
    const flow = a.kind === "weekly" || a.kind === "approval";
    const history = retention.find((t) => t.id === a.id);
    const events = cycles.map((day, index) => {
      if (a.kind === "memory")
        return memory[index].find((m) => m.kind !== "override" && m.id === a.id)?.applied ? "followed" : "ignored";
      const actions = outcomes.filter((r) => r.id === a.id && r.day === day);
      assert.ok(actions.length <= 1);
      return actions[0]?.event ?? "";
    });
    const live =
      !flow ||
      (history?.started &&
        cycles.every(
          (day) =>
            count(
              timings,
              (r) => r.id === a.id && r.day === day && r.mode === "live" && r.queueMs !== null && r.totalMs <= 20_000,
            ) >= (a.kind === "approval" ? 2 : 1),
        ));
    const ok = !!a.asset && !a.error && !a.mismatch && a.checks.length === 2 && a.checks.every(Boolean) && !!live;
    const expected = {
      knowledge: "cited",
      memory: "followed",
      skill: "accepted",
      weekly: "opened",
      approval: "applied",
    }[a.kind];
    const strict = ok && events.every((e) => e === expected);
    const effective =
      strict ||
      (ok &&
        a.kind === "skill" &&
        events.includes("accepted") &&
        events.every((e) => e === "accepted" || e === "edited"));
    const v = values.find((row) => row.id === a.id)?.value;
    const drift =
      count(events, (e) => e === "accepted" || e === "edited") !== (v?.deliveries ?? 0) ||
      count(events, (e) => e === "edited") !== (v?.edited ?? 0) ||
      count(events, (e) => e === "opened") !== (v?.opened ?? 0) ||
      count(events, (e) => e === "applied") !== (v?.applied ?? 0);
    return {
      a,
      ok,
      events,
      strict,
      effective,
      drift,
      fewerRequests: v?.fewerRequests ?? 0,
      active: !!history?.active,
      started: !!history?.started,
    };
  });
  const times = assets.flatMap((a) => a.visibleMs ?? []);
  const live = timings.filter((t) => cycles.includes(t.day) && t.mode === "live");
  const controls = {
    guards,
    sources,
    attempts: live.length,
    slow: count(live, (t) => t.totalMs > 20_000),
    flowMs: distribution(live.map((t) => t.totalMs)),
    queueMs: distribution(live.flatMap((t) => t.queueMs ?? [])),
    visibilityMs: distribution(times.flatMap((t) => t ?? [])),
    missed: count(times, (t) => t === null || t > 30_000),
    wrongPurpose: count(probes, (p) => p.applied),
    probes: probes.length,
    overrides: overrides.length,
    respected: count(overrides, (m) => m.applied),
    errors: count(assets, (a) => !!a.error),
    receiptDrift: count(trials, (t) => t.drift),
  };
  return { trials, controls };
}

function score(pool: Awaited<ReturnType<typeof receipts>>, votes: Ballot[], ids: string[]) {
  return ids.map((id) => {
    const i = Number(id.slice(1)) - 1;
    const { a, ok, events, strict, effective, active, started, fewerRequests } = pool.trials[i];
    const b = votes[i];
    assert.equal(b.id, id);
    assert.equal(a.mismatch, b.mismatch);
    // Saving an inactive weekly draft cannot earn live usage. Approval
    // routes have an independent human activation step and no schedule.
    const compatible = a.kind !== "weekly" || (b.decision === "ENABLE" && a.enabled && b.localTime === a.localTime);
    const applied = accept(b) && !b.timingConflict && !b.mismatch && !!compatible;
    return {
      id,
      user: a.user,
      kind: a.kind,
      decision: choice(b),
      accepted: accept(b),
      mismatch: a.mismatch,
      conflict: !!b.timingConflict,
      technical: applied && ok,
      effective: applied && effective,
      strict: applied && strict,
      fewerRequests: applied && a.kind === "skill" ? fewerRequests : 0,
      editedBoth: applied && ok && a.kind === "skill" && events.every((e) => e === "edited"),
      started: applied && started,
      active: applied && active,
      day37: applied ? events[0] : "",
      day51: applied ? events[1] : "",
    };
  });
}
type Scored = ReturnType<typeof score>;
function summary(items: Scored) {
  const n = items.length;
  const accepted = count(items, (x) => x.accepted),
    effective = count(items, (x) => x.effective),
    mismatch = count(items, (x) => x.mismatch);
  return {
    offered: n,
    accepted,
    effective,
    adoptionRate: percent(accepted, n),
    reuseRate: percent(effective, accepted),
    falseRate: percent(mismatch, n),
    mismatch,
    conflicts: count(items, (x) => x.conflict),
    technical: count(items, (x) => x.technical),
    fewerRequests: items.reduce((sum, t) => sum + t.fewerRequests, 0),
    strict: count(items, (x) => x.strict),
    editedBoth: count(items, (x) => x.editedBoth),
    started: count(items, (x) => x.started),
    active: count(items, (x) => x.active),
  };
}
function aggregate(runs: Scored[]) {
  const totals = runs.map(summary);
  return {
    effective: spread(totals.map((r) => r.effective)),
    accepted: spread(totals.map((r) => r.accepted)),
    pooled: summary(runs.flat()),
    byKind: Object.fromEntries(kinds.map((kind) => [kind, summary(runs.flat().filter((x) => x.kind === kind))])),
  };
}

test("compare identical ballots on two slates and two independent local outcome replays", async () => {
  assert.equal(process.env.EVAL_SELECTION, "1");
  const source = await readFile(root + "month-after/available.json", "utf8");
  const corpus = createHash("sha256").update(source).digest("hex");
  const rows: Suggestion[] = JSON.parse(source);
  assert.equal(new Set(rows.map(identity)).size, rows.length);
  const slate = await read<Record<Phase, string[]> & { corpus: string; ranking: Rank[] }>("fixed-after/selection");
  assert.equal(slate.corpus, corpus);
  const before = await receipts("before", corpus, rows);
  const after = await receipts("after", corpus, rows);
  const controls = { before: before.controls, after: after.controls };
  const scoreMap = new Map(slate.ranking.map((r) => [r.id, r.ranking?.score]));
  const logs: string[] = [];
  const blinded = ["model,round,id,kind,selectedBefore,selectedAfter,decision,mismatch,timingConflict,inputHash"];
  const reports = [];
  const hashes = new Map<string, string>();
  const changed = slate.after.filter((id) => !slate.before.includes(id));
  const removed = slate.before.filter((id) => !slate.after.includes(id));
  for (const model of ["gpt-6.3-astra", "qwen-plus"]) {
    const batches: Ballot[][] = [];
    for (let round = 1; round <= 6; ++round) {
      const b = await read<{ model: string; corpus: string; result: Ballot[] }>(
        "month-after/blind-" + round + "-" + model,
      );
      assert.equal(b.corpus, corpus);
      assert.equal(b.model, model);
      assert.equal(new Set(b.result.map((r) => r.id)).size, b.result.length);
      if (round < 6) assert.equal(b.result.length, rows.length);
      else assert.ok(b.result.length > 0 && b.result.length < rows.length);
      for (const r of b.result) {
        assert.ok(r.inputHash);
        if (!hashes.has(r.id)) hashes.set(r.id, r.inputHash);
        assert.equal(hashes.get(r.id), r.inputHash);
        assert.ok(["ACCEPT", "ENABLE", "DECLINE", "UNSURE"].includes(r.decision));
        const i = Number(r.id.slice(1)) - 1;
        assert.ok(rows[i] && r.id === "r" + (i + 1));
        assert.match(r.inputHash, /^[0-9a-f]{64}$/);
        blinded.push(
          [
            model,
            round,
            r.id,
            rows[i].kind,
            slate.before.includes(r.id),
            slate.after.includes(r.id),
            choice(r),
            r.mismatch,
            !!r.timingConflict,
            r.inputHash,
          ].join(","),
        );
      }
      batches.push(b.result);
    }
    const repeated = batches.pop()!;
    const first = batches[0];
    const original = (b: Ballot) => first[Number(b.id.slice(1)) - 1];
    const noise = {
      batches: new Set(first.map((b) => b.inputHash)).size,
      accepted: batches.map((v) => count(v, accept)),
      changedChoice: count(first, (b) => batches.some((v) => choice(v[Number(b.id.slice(1)) - 1]) !== choice(b))),
      changedAdoption: count(first, (b) => batches.some((v) => accept(v[Number(b.id.slice(1)) - 1]) !== accept(b))),
      repeated: repeated.length,
      repeatedBatches: new Set(repeated.map((b) => b.inputHash)).size,
      changedOnRepeat: count(repeated, (b) => choice(b) !== choice(original(b))),
      changedAdoptionOnRepeat: count(repeated, (b) => accept(b) !== accept(original(b))),
    };
    const jitterByKind = Object.fromEntries(
      kinds.map((kind) => [
        kind,
        count(first, (b) => {
          const i = Number(b.id.slice(1)) - 1;
          return rows[i].kind === kind && batches.some((v) => accept(v[i]) !== accept(b));
        }),
      ]),
    );
    const runs = batches.map((ballots, index) => {
      const a = score(before, ballots, slate.before);
      const b = score(after, ballots, slate.after);
      const sameBefore = score(before, ballots, slate.after);
      const sameAfter = score(after, ballots, slate.before);
      for (const phase of phases)
        for (const item of phase === "before" ? a : b) {
          const row = {
            model,
            round: index + 1,
            phase,
            ...item,
            priority: scoreMap.get(item.id) ?? "",
            hash: hashes.get(item.id),
          };
          if (!logs.length) logs.push(Object.keys(row).join(","));
          logs.push(Object.values(row).join(","));
        }
      const delta = (x: Scored, y: Scored) => summary(x).effective - summary(y).effective;
      return {
        a,
        b,
        sameBefore,
        sameAfter,
        summary: {
          round: index + 1,
          before: summary(a),
          after: summary(b),
          newSlateOldRuntime: summary(sameBefore),
          oldSlateNewRuntime: summary(sameAfter),
          total: delta(b, a),
          rankOld: delta(sameBefore, a),
          rankNew: delta(b, sameAfter),
          runtimeOldSlate: delta(sameAfter, a),
          runtimeNewSlate: delta(b, sameBefore),
        },
      };
    });
    // Pair every distinct pair of rounds on an unchanged build. This is
    // a descriptive noise comparison, not ten independent observations.
    const distances = runs.flatMap((r, i) =>
      runs.slice(i + 1).map((other) => Math.abs(r.summary.before.effective - other.summary.before.effective)),
    );
    const changedOwners = new Set(changed.map((id) => rows[Number(id.slice(1)) - 1].user));
    const differences = [...changedOwners].map((user) =>
      mean(
        runs.map(
          (r) =>
            count(r.b, (t) => t.user === user && t.effective) -
            count(r.sameAfter, (t) => t.user === user && t.effective),
        ),
      ),
    );
    const fixedOutcomes = {
      owners: differences.length,
      gained: count(differences, (d) => d > 0),
      lost: count(differences, (d) => d < 0),
      unchanged: count(differences, (d) => !d),
      fixedFirst: runs[0].summary.rankNew,
      meanAbsoluteNoise: mean(distances),
      worstAbsoluteNoise: Math.max(...distances),
    };
    const stableDeclines = (ids: string[]) =>
      count(ids, (id) => batches.every((v) => v[Number(id.slice(1)) - 1].decision === "DECLINE"));
    reports.push({
      model,
      noise,
      jitterByKind,
      fixedOutcomes,
      rounds: runs.map((r) => r.summary),
      before: aggregate(runs.map((r) => r.a)),
      after: aggregate(runs.map((r) => r.b)),
      rankOld: spread(runs.map((r) => r.summary.rankOld)),
      rankNew: spread(runs.map((r) => r.summary.rankNew)),
      runtimeOldSlate: spread(runs.map((r) => r.summary.runtimeOldSlate)),
      total: spread(runs.map((r) => r.summary.total)),
      alwaysDeclined: { before: stableDeclines(slate.before), after: stableDeclines(slate.after) },
      added: aggregate(runs.map((r) => r.b.filter((t) => changed.includes(t.id)))),
      displaced: aggregate(runs.map((r) => r.sameAfter.filter((t) => removed.includes(t.id)))),
    });
  }
  const scores = { corpus, candidates: rows.length, changed, removed, controls, reports };
  await writeFile(root + "ballots.csv", blinded.join("\r\n") + "\r\n");
  await writeFile(root + "paired.csv", logs.join("\r\n") + "\r\n");
  await writeFile(root + "summary.json", JSON.stringify(scores, null, 2) + "\n");
  for (const report of reports)
    console.log(report.model, report.before.effective, report.after.effective, report.rankNew);
  for (const c of Object.values(controls)) {
    assert.equal(c.wrongPurpose, 0);
    assert.equal(c.respected, c.overrides);
    assert.equal(c.receiptDrift, 0);
  }
});
