import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { activeRoot as root, liveRoot } from "./team-active.mts";
import { rounds, route, values, version } from "./team-isolated-business.mts";
import type { Work, Pick, Probe, Delivery, Isolation } from "./team-isolated-score.mts";
import { digest, months, people, scenario, workload } from "./team-quarter-scenarios.mts";

type StudyPick = Pick & { details: object; proposal?: string };
type Check = Probe & { grounded?: boolean; wrongRecord?: boolean };
type Observation = Work & { previewed?: boolean };
type Inbox = {
  candidates: StudyPick[];
  stale: number;
  outsidePanel: string[];
  unreachable: string[];
  movedSkills: { held: boolean }[];
  automaticallySaved: number[];
};
type Audit = { operations: number; pending: number[]; history: { prior: number; visible: number } };
const arms = ["A", "C"];
const get = async <T,>(arm: string, file: string): Promise<T> =>
  JSON.parse(await readFile(root + arm + "/" + file + ".json", "utf8"));
type Ballot = { votes: Record<string, string>; input: string; hash: string; replayed?: boolean };
const batches = new Map<string, { reused: number; total: number }>();
async function ballot(arm: string, month: number, kind: "inbox" | "work", round: number, batch: number) {
  const key = [arm, month, kind].join("/");
  const name = "votes/" + [kind, month, round, batch].join("-");
  const response = await get<Ballot>(arm, name);
  const counts = batches.get(key) ?? { reused: 0, total: 0 };
  if (response.replayed) {
    assert.notEqual(root, liveRoot);
    const archived: Ballot = JSON.parse(await readFile(liveRoot + arm + "/" + name + ".json", "utf8"));
    assert.equal(response.hash, archived.hash);
    assert.equal(response.input, archived.input);
    assert.deepEqual(response.votes, archived.votes);
    counts.reused++;
  }
  counts.total++;
  batches.set(key, counts);
  return response;
}
const ratio = (n: number, d: number) => (d ? Math.round((10000 * n) / d) / 100 : null);
const sum = (rows: number[]) => rows.reduce((a, b) => a + b, 0);
const assertDistinct = (rows: string[]) => assert.equal(rows.length, new Set(rows).size);
const pass = (p: Check) =>
  !p.ineligible && p.state === "done" && p.unique && p.checks && p.ordered && p.answer && !!p.grounded;
const accepted = (p: StudyPick, votes: string[]) =>
  !p.wrong && votes.filter((v) => v === (p.kind === "memory" ? "remember" : "enable")).length >= 3;
const variant = (m: number, p: StudyPick) => digest([m, p.user, p.key, p.kind, p.details]);
const snapshot = new Map<string, StudyPick[]>();
const fixed = new Map<string, string[]>();
const inputs = new Map<string, string>();
const batchKey = (arm: string, month: number, user: number) => [arm, month, Math.floor(user / 5)].join("/");
const weight = new Map<string, number>();
const identities: string[] = [];
const suggestions: string[] = [];
const quarterly = [];
const workRows = [];
const labels = [];
const probes = [];
const deliveries = [];
const policy = new Map<number, string>();
const volume = new Map<number, number>();

// Reconstruct every vote directly from the provider's archived output.
// Never use replay to manufacture an execution that did not take place.
for (const arm of arms) {
  const iso = await get<Isolation>(arm, "isolation");
  assert.equal(iso.people, 50);
  assert.equal(iso.arm, arm);
  assert.equal(iso.rows.length, 50);
  assert.equal(iso.flows.length, arm === "A" ? 0 : 50);
  assert.equal(iso.checklists?.length, iso.flows.length);
  identities.push(iso.database, ...iso.rows, ...iso.flows, ...iso.checklists!);
  for (const month of months) {
    const offers = await get<StudyPick[]>(arm, "inbox-" + month);
    assertDistinct(offers.map((p) => p.user + "/" + p.key));
    assert.ok(offers.length <= 400);
    const panel = await get<Inbox>(arm, "found-" + month);
    assert.equal(panel.candidates.length, offers.length);
    assert.equal(panel.stale, 0);
    assert.equal(panel.automaticallySaved.length, 0);
    const original = panel.candidates.map((p) => variant(month, p));
    for (const p of offers) {
      if (p.proposal) suggestions.push(p.proposal);
      assert.ok(original.includes(variant(month, p)));
      assert.equal(p.votes.length, 5);
      assert.equal(accepted(p, p.votes), p.committed);
      if (p.applied) assert.ok(p.committed);
    }
    for (const i of rounds)
      for (let b = 0; b < 10; b++) {
        const pack = offers.filter((p) => Math.floor(p.user / 5) === b);
        if (!pack.length) continue;
        const { votes, input } = await ballot(arm, month, "inbox", i, b);
        assert.ok(input);
        const key = batchKey(arm, month, pack[0].user);
        if (i === 1) inputs.set(key, input);
        else assert.equal(inputs.get(key), input);
        assert.equal(Object.keys(votes).length, pack.length);
        for (const p of pack) assert.equal(votes["p" + (p.user % 5) + p.key], p.votes[i - 1]);
      }
    snapshot.set(arm + month, offers);
  }
}
assertDistinct(identities);
assertDistinct(suggestions);
// Freeze one observed five-vote vector per identical employee and card.
// Rotate the donor by a deterministic hash, independent of acceptance.
// This is a post-study sensitivity analysis. Surrounding alternatives can differ.
for (const month of months)
  for (const arm of arms)
    for (const p of snapshot.get(arm + month)!) {
      const id = variant(month, p);
      if (fixed.has(id)) continue;
      const copies = arms.flatMap((a) => snapshot.get(a + month)!.filter((c) => variant(month, c) === id));
      fixed.set(id, copies[parseInt(id.slice(0, 6), 16) % copies.length].votes);
      weight.set(id, copies.length);
    }
for (const arm of arms) {
  const checks = await get<Check[]>(arm, "probes"),
    runs = await get<Delivery[]>(arm, "schedules");
  assertDistinct(checks.map((p) => [p.month, p.user, p.key, p.day].join("/")));
  assertDistinct(runs.map((p) => [p.month, p.user, p.origin].join("/")));
  probes.push(...checks.map((p) => ({ arm, ...p })));
  deliveries.push(...runs.map((r) => ({ arm, ...r })));
  const work: Observation[] = [];
  for (const month of months) {
    const rows = await get<Observation[]>(arm, "work-" + month);
    assert.equal(rows.length, 250);
    assertDistinct(rows.map((r) => r.round + "/" + r.user));
    const sources = await get<string[]>(arm, "knowledge-" + month);
    assert.equal(sources.length, 50);
    if (!policy.has(month)) policy.set(month, digest(sources));
    assert.equal(policy.get(month), digest(sources));
    for (const round of rounds)
      for (let b = 0; b < 5; b++) {
        const { votes } = await ballot(arm, month, "work", round, b);
        for (const r of rows.filter((r) => r.round === round && Math.floor(r.user / 10) === b)) {
          assert.ok(people.includes(r.user) && r.month === month && r.hasMemo);
          const s = scenario(r.user, month);
          assert.equal(r.decision, votes["r" + (r.user % 10)] === route(s, values(s, 26)));
          assert.equal(r.reference, votes["v" + (r.user % 10)] === version(s));
          if (round === 1) assert.ok(r.previewed);
          else assert.ok(!r.approved && !r.delivered && !r.previewed);
          assert.ok(!r.delivered || (r.approved && r.reference && r.previewed));
        }
      }
    work.push(...rows);
    workRows.push(...rows.map((r) => ({ arm, ...r })));
  }
  for (const month of months) {
    const audit = await get<Audit>(arm, "audit-" + month);
    assert.equal(audit.pending.length, 50);
    if (!volume.has(month)) volume.set(month, audit.operations);
    assert.equal(volume.get(month), audit.operations);
    assert.equal(audit.history.visible, arm === "C" ? audit.history.prior : 0);
    const {
      total,
      recommendation: notices,
      alerts,
    } = await get<{ total: number; recommendation: number; alerts: { kind: string; n: number }[] }>(
      arm,
      "alerts-" + month,
    );
    const panel = await get<Inbox>(arm, "found-" + month);
    const offers = snapshot.get(arm + month)!;
    const rows = work.filter((r) => r.month === month),
      first = rows.filter((r) => r.round === 1);
    const flexible = first.filter((r) => {
      const s = scenario(r.user, month);
      return s.consent && workload(s).flexibleLayout;
    });
    const daily = checks.filter((p) => p.month === month);
    const carried = daily.filter((p) => p.origin < month && !p.ineligible);
    const transfer = daily.filter((p) => p.ineligible);
    const plans = runs.filter((r) => r.month === month && r.origin === month);
    const prior = runs.filter((r) => r.month === month && r.origin < month && !r.former);
    const completed = offers.map((p) => {
      const s = scenario(p.user, month),
        desk = workload(s);
      const moved = month > 1 && s.department !== scenario(p.user, month - 1).department;
      const task = s.tasks.find((t) => t.key === p.key);
      const reason = task
        ? task.family === s.excluded
          ? "cover"
          : task.key === desk.duplicate
            ? "duplicate"
            : ""
        : p.kind === "weekly"
          ? desk.weeklyDigest
            ? "duplicate"
            : s.rotating || (p.details as { slot: string }).slot !== s.shift
              ? "timing"
              : ""
          : !s.consent || !desk.flexibleLayout
            ? "layout"
            : "";
      assert.equal(p.wrong, !!reason);
      const same = daily.filter((r) => r.user === p.user && r.origin === month && r.key === p.key);
      const next = checks.find(
        (r) => r.origin === month && r.month === month + 1 && r.user === p.user && r.key === p.key,
      );
      const delivery = plans.find((r) => r.user === p.user);
      const recorded = (m: number) =>
        work.some(
          (r) =>
            r.user === p.user &&
            r.month === m &&
            r.round === 1 &&
            r.hasPreference &&
            r.format &&
            r.delivered &&
            scenario(p.user, m).department === s.department,
        );
      let attempts = 0,
        hits = 0,
        retained = false;
      if (p.committed) {
        attempts = p.kind === "skill" ? 2 : 1;
        if (p.applied) {
          if (p.kind === "skill") {
            assert.deepEqual(same.map((r) => r.day).toSorted(), [24, 28]);
            if (month < 3) assert.ok(next);
            hits = same.filter(pass).length;
            retained = !!next && pass(next);
          } else if (p.kind === "weekly") {
            assert.ok(delivery);
            hits = Number(delivery.served > 0);
            retained = runs.some(
              (r) => r.origin === month && r.month === month + 1 && r.user === p.user && r.served > 0 && !r.former,
            );
          } else {
            hits = Number(recorded(month));
            retained = recorded(month + 1);
          }
        }
      }
      const effective = attempts > 0 && hits === attempts;
      const id = variant(month, p);
      return {
        arm,
        month,
        user: p.user,
        kind: p.kind,
        key: p.key,
        moved,
        wrong: p.wrong,
        reason,
        card: id,
        batch: inputs.get(batchKey(arm, month, p.user)),
        votes: p.votes,
        replayVotes: fixed.get(id)!,
        decision: p.decision,
        adopted: p.committed,
        applied: p.applied,
        outcome: p.outcome,
        stable: new Set(p.votes).size === 1,
        attempts,
        hits,
        effective,
        retained: month < 3 ? effective && retained : null,
        replay: accepted(p, fixed.get(id)!),
        common: weight.get(id) === arms.length,
        identical: arms.every(
          (a) => inputs.get(batchKey(arm, month, p.user)) === inputs.get(batchKey(a, month, p.user)),
        ),
      };
    });
    labels.push(...completed);
    const count = (fn: (item: (typeof completed)[number]) => boolean) => completed.filter(fn).length;
    const n = offers.length,
      adopted = count((p) => p.adopted),
      effective = count((p) => p.effective),
      wrong = count((p) => p.wrong),
      retained = month === 3 ? null : count((p) => p.retained === true);
    const attempts = sum(completed.map((p) => p.attempts)),
      hits = sum(completed.map((p) => p.hits));
    const byKind = (kind: string) => {
      const subset = completed.filter((p) => p.kind === kind);
      return [subset.length, subset.filter((p) => p.adopted).length, subset.filter((p) => p.effective).length];
    };
    quarterly.push({
      arm,
      month,
      operations: audit.operations,
      prior: audit.history.prior,
      readable: audit.history.visible,
      pending: sum(audit.pending),
      n,
      adopted,
      applied: count((p) => p.applied),
      wrong,
      notices,
      total,
      attempts,
      hits,
      effective,
      retained,
      retention: retained === null ? null : ratio(retained, effective),
      per100: ratio(effective, notices),
      allPer100: ratio(effective, total),
      retainedPer100: retained === null ? null : ratio(retained, notices),
      adoption: ratio(adopted, n),
      business: ratio(hits, attempts),
      error: ratio(wrong, n),
      rejectedCover: count((p) => p.reason === "cover"),
      duplicate: count((p) => p.reason === "duplicate"),
      timeConflict: count((p) => p.reason === "timing"),
      transferred: count((p) => p.moved),
      transferWrong: count((p) => p.moved && p.wrong),
      transferEffective: count((p) => p.moved && p.effective),
      transferCover: count((p) => p.moved && p.reason === "cover"),
      transferDuplicate: count((p) => p.moved && p.reason === "duplicate"),
      transferRate: ratio(
        count((p) => p.moved && p.wrong),
        count((p) => p.moved),
      ),
      skill: byKind("skill"),
      memory: byKind("memory"),
      flow: byKind("weekly"),
      interrupted: daily.filter((p) => !p.ineligible && p.state !== "done").length,
      missingChecks: daily.filter((p) => !p.ineligible && p.state === "done" && (!p.checks || !p.ordered)).length,
      missingEvidence: daily.filter((p) => !p.ineligible && p.state === "done" && p.ordered && !p.grounded).length,
      automatic: daily.filter((p) => p.unique && !p.ineligible).length,
      eligible: daily.filter((p) => !p.ineligible).length,
      ordered: daily.filter((p) => p.ordered && pass(p)).length,
      grounded: daily.filter(pass).length,
      wrongRecord: daily.filter((p) => p.wrongRecord).length,
      carried: carried.length,
      carriedOK: carried.filter(pass).length,
      former: transfer.length,
      formerUsed: transfer.filter((p) => p.selected).length,
      held: panel.movedSkills.filter((r) => r.held).length,
      oldMethods: panel.movedSkills.length,
      other: panel.outsidePanel.length,
      withoutNotice: panel.unreachable.length,
      drafts: count((p) => p.outcome === "draft"),
      live: plans.length,
      firstOutput: plans.filter((p) => p.served > 0).length,
      oldPlans: prior.length,
      oldOutput: prior.filter((p) => p.served > 0).length,
      formerStarts: sum(runs.filter((p) => p.month === month && p.former).map((r) => r.starts)),
      cited: rows.filter((r) => r.reference).length,
      rawRoute: rows.filter((r) => r.reference && r.decision).length,
      approved: first.filter((r) => r.approved).length,
      done: first.filter((r) => r.delivered).length,
      flexible: flexible.length,
      followed: flexible.filter((r) => r.hasPreference && r.format).length,
      preflight: first.filter((r) => r.flow).length,
      stable: count((p) => p.stable),
      replay: count((p) => p.replay),
      replayRate: ratio(
        count((p) => p.replay),
        n,
      ),
      common: count((p) => p.common),
      identical: count((p) => p.identical),
      commonAdopted: count((p) => p.common && p.adopted),
      exclusiveEffective: count((p) => !p.common && p.effective),
      exclusiveWrong: count((p) => !p.common && p.wrong),
      withheldSkills: panel.unreachable.filter((k) => k === "skill").length,
      commonReplay: count((p) => p.common && p.replay),
      identicalAdopted: count((p) => p.identical && p.adopted),
      identicalReplay: count((p) => p.identical && p.replay),
      wrongVetoes: count((p) => p.wrong && p.outcome === "veto"),
      votes: rounds.map(
        (i) =>
          offers.filter((p) => !p.wrong && p.votes[i - 1] === (p.kind === "memory" ? "remember" : "enable")).length,
      ),
      alerts: alerts.map((a) => a.kind + "=" + a.n).sort(),
    });
  }
}
type ReplayCard = { card: string; common: boolean; wrong: boolean; replayVotes: string[]; replay: boolean };
for (const m of months) {
  const rows: { commonReplay: number; identicalReplay: number }[] = quarterly.filter((item) => item.month === m);
  assert.equal(new Set(rows.map((r) => r.commonReplay)).size, 1);
  const a: ReplayCard[] = labels.filter((p) => p.arm === "A" && p.month === m);
  const c: ReplayCard[] = labels.filter((p) => p.arm === "C" && p.month === m);
  for (const p of a.filter((p) => p.common)) {
    const match = c.find((other) => other.card === p.card);
    assert.ok(match);
    assert.equal(match.wrong, p.wrong);
    assert.deepEqual(match.replayVotes, p.replayVotes);
    assert.equal(match.replay, p.replay);
  }
  assert.equal(new Set(rows.map((r) => r.identicalReplay)).size, 1);
}
const result = {
  identities: identities.length,
  proposals: suggestions.length,
  ratings: labels.length * 5,
  work: workRows.length,
  ballots: Object.fromEntries(batches),
  monthly: quarterly,
};
await writeFile(root + "summary.json", JSON.stringify(result, null, 2));
const cell = (item: unknown) =>
  '"' + String(Array.isArray(item) ? item.join("|") : (item ?? "")).replaceAll('"', '""') + '"';
async function csv(name: string, rows: object[]) {
  const fields = [...new Set(rows.flatMap((row) => Object.keys(row)))];
  const body = rows.map((row) => fields.map((f) => cell((row as Record<string, unknown>)[f])).join(","));
  await writeFile(root + name + ".csv", [fields.join(","), ...body].join("\r\n") + "\r\n");
}
await csv("monthly", quarterly);
await csv("decisions", labels);
await csv("cases", workRows);
await csv("checks", probes);
await csv("reports", deliveries);
console.table(
  quarterly.map(({ arm, month, n, notices, effective, per100, adoption, business, error, replayRate }) => ({
    arm,
    month,
    n,
    notices,
    effective,
    per100,
    adoption,
    business,
    error,
    replayRate,
  })),
);
