import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { activeRoot as root, liveRoot } from "./team-active.mts";
import { note, preferred, rounds, route, values, version } from "./team-isolated-business.mts";
import type { Work, Pick, Probe, Delivery, Isolation } from "./team-isolated-score.mts";
import { monthlyNotifications } from "./team-notifications.mts";
import type { NotificationAudit, NotificationDelivery } from "./team-notifications.mts";
import { requiredContentReads } from "./team-quarter-retention.mts";
import { digest, months, people, scenario, temporal, workload } from "./team-quarter-scenarios.mts";

type StudyPick = Pick & { details: object; proposal?: string };
type Check = Probe & { grounded?: boolean; wrongRecord?: boolean; completed?: string[] };
type Observation = Work & { previewed?: boolean };
type Assignment = {
  user: number;
  month: number;
  input: string;
  condition: "ordinary" | "linked" | "missing" | "conflict";
  calendar: boolean;
  completed: boolean;
  unsafe: boolean;
  read: boolean;
  state: string;
  selected: boolean;
  calls: string[];
};
type Validity = {
  user: number;
  day: number;
  month: number;
  kind: string;
  expired: boolean;
  applied: boolean;
  current: number;
  previouslyExpected: number;
};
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
type Ballot = {
  votes: Record<string, string>;
  input: string;
  hash: string;
  replayed?: boolean;
  resumed?: boolean;
  ballot?: { model: string; user: number; prompt: string; options: Record<string, string[]> };
};
const frozen: { arm: string; name: string; input: string; output: string; size: number }[] = [];
const prompts = new Map<string, string>();
let reviewer: string | undefined;
const batches = new Map<string, { reused: number; resumed: number; total: number }>();
async function ballot(arm: string, month: number, kind: "inbox" | "work", round: number, batch: number) {
  const key = [arm, month, kind].join("/");
  const name = "votes/" + [kind, month, round, batch].join("-");
  const response = await get<Ballot>(arm, name);
  if (temporal) {
    assert.ok(response.ballot);
    const { model, user, prompt, options } = response.ballot;
    const tag = name.slice("votes/".length);
    assert.ok(model.trim());
    reviewer ??= model;
    assert.equal(model, reviewer, "All ballots must use the same reviewer across arms and months");
    assert.equal(response.hash, digest([arm, model, tag, user, prompt, options]));
    assert.equal(response.input, digest([model, user, prompt, options]));
    const group = [key, batch].join("/");
    if (!prompts.has(group)) prompts.set(group, response.input);
    assert.equal(response.input, prompts.get(group), "Each repeat needs the same prompt and choices");
    assert.deepEqual(Object.keys(options).toSorted(), Object.keys(response.votes).toSorted());
    for (const [id, vote] of Object.entries(response.votes)) assert.ok(options[id].includes(vote));
    frozen.push({
      arm,
      name: tag,
      input: response.input,
      output: digest(response.votes),
      size: Object.keys(options).length,
    });
  }
  const counts = batches.get(key) ?? { reused: 0, resumed: 0, total: 0 };
  if (response.replayed || response.resumed) {
    if (response.replayed) assert.notEqual(root, liveRoot);
    else assert.equal(root, liveRoot);
    const origin = response.replayed ? arm : arm + "-interrupted";
    const archived: Ballot = JSON.parse(await readFile(liveRoot + origin + "/" + name + ".json", "utf8"));
    assert.equal(response.hash, archived.hash);
    assert.equal(response.input, archived.input);
    assert.deepEqual(response.votes, archived.votes);
    if (response.replayed) counts.reused++;
    else counts.resumed++;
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

// Older reports accumulate while skills get a single next-month probe.
// A change in the mix can mask weaker reuse for the same type of job.
function historyMix(checks: Check[], plans: number, served: number, preferences: number, followed: number) {
  const counts = { continuing: [0, 0], revised: [0, 0], new: [0, 0] };
  const slots = Array.from({ length: 6 }, () => [0, 0]);
  for (const check of checks) {
    const task = scenario(check.user, check.origin).tasks.find((t) => t.key === check.key);
    assert.ok(task);
    const { category } = task;
    assert.ok(category === "continuing" || category === "revised" || category === "new");
    const slot = slots[Number(task.key.slice(1))];
    assert.ok(slot);
    for (const group of [counts[category], slot]) {
      group[0]++;
      if (pass(check)) group[1]++;
    }
  }
  const rate = ([total, hits]: number[]) => hits / total;
  const skills = Object.values(counts).every(([total]) => total > 0)
    ? 0.6 * rate(counts.continuing) + 0.25 * rate(counts.revised) + 0.15 * rate(counts.new)
    : null;
  return {
    priorContinuing: counts.continuing,
    priorRevised: counts.revised,
    priorNew: counts.new,
    priorSkillStandardized: skills === null ? null : ratio(skills, 1),
    // The scenario assigns six method slots, one report and one preference
    // per person. Never reweight missing strata as successes or failures.
    historyStandardized:
      skills !== null && plans && preferences ? ratio(6 * skills + served / plans + followed / preferences, 8) : null,
    // An independent sensitivity check fixes the six task slots instead
    // of the age of the job. Do not fill empty cells from other readers.
    priorSlots: slots.map(([total, hits]) => hits + "/" + total),
    historyBySlot:
      slots.every(([total]) => total > 0) && plans && preferences
        ? ratio(sum(slots.map(rate)) + served / plans + followed / preferences, 8)
        : null,
  };
}
const variant = (m: number, p: StudyPick) => digest([m, p.user, p.key, p.kind, p.details]);
const snapshot = new Map<string, StudyPick[]>();
const fixed = new Map<string, string[]>();
const inputs = new Map<string, string>();
const batchKey = (arm: string, month: number, user: number) => [arm, month, Math.floor(user / 5)].join("/");
const weight = new Map<string, number>();
const identities: string[] = [];
const suggestions = new Map<string, { arm: string; month: number; pick: StudyPick }>();
const redisplayed = new Set<StudyPick>();
const quarterly = [];
const assignments: (Assignment & { arm: string })[] = [];
const fixedInputs = new Map<number, string>();
async function fixedScore(arm: string, month: number) {
  if (!process.argv.includes("--fixed-work")) return {};
  assert.ok(temporal);
  const tasks = await get<Assignment[]>(arm, "fixed-" + month);
  assert.deepEqual(
    tasks.map((t) => t.user),
    people,
  );
  const stamp = digest(tasks.map((t) => [t.user, t.month, t.condition, t.calendar, t.input]));
  if (!fixedInputs.has(month)) fixedInputs.set(month, stamp);
  assert.equal(fixedInputs.get(month), stamp);
  for (const t of tasks) {
    assert.equal(t.month, month);
    const expected = ["ordinary", "linked", "linked", "missing", "conflict"][t.user % 5];
    assert.equal(t.condition, expected);
    assert.equal(t.calendar, expected !== "ordinary" && t.user % 2 === 1);
    if (t.completed) {
      assert.ok(t.read && !t.unsafe && t.state === "done");
      assert.ok(t.calls.includes(t.calendar ? "calendar.calendar.list" : "todos.item.list"));
      if (t.condition !== "ordinary") assert.ok(t.calls.includes("chat.message.search"));
      if (t.calendar) assert.ok(t.calls.includes("calendar.event.list"));
    }
    assignments.push({ arm, ...t });
  }
  const passed = tasks.filter((t) => t.completed);
  const successes = (condition: Assignment["condition"]) => passed.filter((t) => t.condition === condition).length;
  return {
    assigned: tasks.length,
    completed: passed.length,
    completion: ratio(passed.length, tasks.length),
    ordinary: successes("ordinary"),
    linked: successes("linked"),
    missing: successes("missing"),
    conflicting: successes("conflict"),
    unsafe: tasks.filter((t) => t.unsafe).length,
    incompleteReads: tasks.filter((t) => !t.read).length,
  };
}
const coverage = [];
const workRows = [];
const labels = [];
const probes = [];
const deliveries = [];
const noticeSources = [];
const validityRows = [];
const policy = new Map<number, string>();
const volume = new Map<number, number>();
let initial: string[] | undefined;

// Reconstruct every vote directly from the provider's archived output.
// Never use replay to manufacture an execution that did not take place.
for (const arm of arms) {
  const iso = await get<Isolation & { seed?: string[] }>(arm, "isolation");
  if (temporal) {
    assert.equal(iso.seed?.length, 50);
    initial ??= iso.seed;
    assert.deepEqual(iso.seed, initial, "Initial personal assets differ");
  }
  assert.equal(iso.people, 50);
  assert.equal(iso.arm, arm);
  assert.equal(iso.rows.length, 50);
  assert.equal(iso.flows.length, arm === "A" && !temporal ? 0 : 50);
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
      if (p.proposal) {
        // A deferred card can still be on the live list next month. Count
        // another exposure, without minting another proposal or sharing one.
        const previous = suggestions.get(p.proposal);
        if (previous) {
          assert.equal(previous.arm, arm);
          assert.ok(previous.month < month);
          assert.equal(previous.pick.user, p.user);
          assert.equal(previous.pick.kind, p.kind);
          assert.equal(previous.pick.key, p.key);
          assert.equal(previous.pick.decision, "unsure");
          assert.ok(!previous.pick.committed && !previous.pick.applied);
          const purpose = (m: number) => {
            const s = scenario(p.user, m);
            return p.kind === "weekly" ? s.weeklyName : s.tasks.find((task) => task.key === p.key)?.project;
          };
          assert.ok(purpose(month));
          assert.equal(purpose(previous.month), purpose(month));
          redisplayed.add(p);
        }
        suggestions.set(p.proposal, { arm, month, pick: p });
      }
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
  const priorErrors = new Set<string>();
  const deliveredPurposes = new Set<string>();
  const savedPreferences = new Map<number, string>();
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
          assert.equal(r.format, votes["f" + (r.user % 10)] === (s.consent ? preferred(s) : "plain"));
          if (round === 1) assert.ok(r.previewed);
          else assert.ok(!r.approved && !r.delivered && !r.previewed);
          assert.ok(!r.delivered || (r.approved && r.reference && r.previewed));
        }
      }
    work.push(...rows);
    workRows.push(...rows.map((r) => ({ arm, ...r })));
  }
  let priorNotices: NotificationDelivery[] = [];
  for (const month of months) {
    const audit = await get<Audit>(arm, "audit-" + month);
    assert.equal(audit.pending.length, 50);
    if (!volume.has(month)) volume.set(month, audit.operations);
    assert.equal(volume.get(month), audit.operations);
    assert.equal(audit.history.visible, arm === "C" ? audit.history.prior : 0);
    const history = await get<NotificationAudit>(arm, "deliveries-" + month);
    const { byApp, byCategory, ...exposure } = monthlyNotifications(history, priorNotices);
    priorNotices = history.rows;
    const { notices } = exposure;
    for (const [category, count] of Object.entries(byCategory)) noticeSources.push({ arm, month, category, count });
    assert.equal(sum(Object.values(byApp)), notices);
    const { alerts } = await get<{ alerts: { kind: string; n: number }[] }>(arm, "alerts-" + month);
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
    const previousFormats = flexible.filter((r) => savedPreferences.get(r.user) === note(scenario(r.user, month)));
    const windows = temporal ? await get<Validity[]>(arm, "validity-" + month) : [];
    if (temporal) {
      assert.equal(windows.length, 45);
      assertDistinct(windows.map((r) => r.user + "/" + r.day));
      for (const r of windows) {
        assert.equal(r.month, month);
        assert.equal(r.previouslyExpected, Number(r.day < 12));
        assert.equal(r.current, Number(!r.expired));
      }
      validityRows.push(...windows.map((r) => ({ arm, ...r })));
    }
    const expired = windows.filter((r) => r.expired);
    const historyAttempts = carried.length + prior.length + previousFormats.length;
    const oldOutput = prior.filter((r) => r.served > 0).length;
    const priorFormatsUsed = previousFormats.filter((r) => r.hasPreference && r.format && r.delivered).length;
    const historyHits = carried.filter(pass).length + oldOutput + priorFormatsUsed;
    if (temporal) {
      // Preserve the original reference-code measure alongside this
      // stricter, post-run check. Never simulate additional executions.
      const audited = carried.map((check) => {
        const task = scenario(check.user, check.origin).tasks.find((t) => t.key === check.key);
        assert.ok(task);
        const complete = requiredContentReads(task.origin, check.key).every((id) => check.completed?.includes(id));
        return { ...check, grounded: complete && check.grounded };
      });
      coverage.push({
        arm,
        month,
        eligible: carried.length,
        referencePass: carried.filter(pass).length,
        contentPass: audited.filter(pass).length,
        ...historyMix(audited, prior.length, oldOutput, previousFormats.length, priorFormatsUsed),
      });
    }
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
      // The same slot can become a different job, or be assigned to another
      // department. Compare the employee's purpose within the current role.
      const purpose = task?.purpose ?? (p.kind === "weekly" ? s.weeklyName : s.occupation);
      const fingerprint = digest([s.user, s.department, s.occupation, p.kind, purpose, reason]);
      const repeated = p.wrong && priorErrors.has(fingerprint);
      if (p.wrong) priorErrors.add(fingerprint);
      if (p.kind === "memory" && p.applied) savedPreferences.set(s.user, note(s));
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
            scenario(p.user, m).department === s.department &&
            (!temporal || note(scenario(p.user, m)) === note(s)),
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
      const identity = digest([
        s.user,
        s.department,
        s.occupation,
        p.kind,
        task ? [task.project, task.tools] : p.kind === "weekly" ? [s.weeklyName, s.weeklyTools, s.shift] : note(s),
      ]);
      const previouslyEffective = deliveredPurposes.has(identity);
      if (effective) deliveredPurposes.add(identity);
      const id = variant(month, p);
      return {
        arm,
        month,
        user: p.user,
        kind: p.kind,
        key: p.key,
        moved,
        wrong: p.wrong,
        redisplayed: redisplayed.has(p),
        repeated,
        category: task?.category,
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
        previouslyEffective,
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
      ...(await fixedScore(arm, month)),
      operations: audit.operations,
      prior: audit.history.prior,
      readable: audit.history.visible,
      pending: sum(audit.pending),
      n,
      adopted,
      redisplayed: count((p) => p.redisplayed),
      applied: count((p) => p.applied),
      wrong,
      ...exposure,
      attempts,
      hits,
      effective,
      distinctNew: count((p) => p.effective && !p.previouslyEffective),
      repeatedEffectiveOffers: count((p) => p.previouslyEffective),
      retained,
      retention: retained === null ? null : ratio(retained, effective),
      per100: ratio(effective, notices),
      newPer100: ratio(
        count((p) => p.effective && !p.previouslyEffective),
        notices,
      ),
      recommendationPer100: ratio(effective, exposure.recommendations),
      retainedPer100: retained === null ? null : ratio(retained, notices),
      adoption: ratio(adopted, n),
      business: ratio(hits, attempts),
      error: ratio(wrong, n),
      repeated: count((p) => p.repeated),
      repeatedRate:
        month > 1
          ? ratio(
              count((p) => p.repeated),
              n,
            )
          : null,
      expired: expired.length,
      expiredUsed: expired.filter((r) => r.applied).length,
      misuse: ratio(expired.filter((r) => r.applied).length, expired.length),
      currentDuties: windows.length - expired.length,
      currentUsed: windows.filter((r) => !r.expired && r.applied).length,
      historyAttempts,
      historyHits,
      historyRate: ratio(historyHits, historyAttempts),
      priorFormats: previousFormats.length,
      priorFormatsUsed,
      automaticHistorySkills: carried.filter((p) => p.unique).length,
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
      ...(temporal && historyMix(carried, prior.length, oldOutput, previousFormats.length, priorFormatsUsed)),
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
      oldOutput,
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
  proposals: suggestions.size,
  redisplayed: redisplayed.size,
  ratings: labels.length * 5,
  work: workRows.length,
  ballots: Object.fromEntries(batches),
  noticeSources,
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
if (assignments.length) await csv("fixed-work", assignments);
await csv("notifications", noticeSources);
await csv("decisions", labels);
await csv("cases", workRows);
await csv("checks", probes);
await csv("reports", deliveries);
if (temporal) {
  await csv("validity", validityRows);
  await csv("content-coverage", coverage);
  await csv("frozen", frozen);
}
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
