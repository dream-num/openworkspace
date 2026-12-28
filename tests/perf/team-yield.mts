import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { teamFolder } from "./team-paths.mts";

interface Decision {
  id: string;
  kind: string;
  decision: "ACCEPT" | "ENABLE" | "UNSURE" | "DECLINE";
  mismatch: boolean;
}
interface History {
  id: string;
  enabled: boolean;
  weekday: number;
  dates: number[];
  active: boolean;
}

const adopted = (v: Decision) => v.decision === "ACCEPT" || v.decision === "ENABLE";

// The mixed replay checks the response deadline for direct starts. This
// separate measure replaces the whole weekly cohort on both sides. A draft
// rehearsal, a manual invocation or an extra run on one day cannot count.
test("count verified assets per 400 with five unattended weekly occurrences", async () => {
  assert.equal(process.env.EVAL_YIELD, "1");
  assert.equal(process.env.EVAL_REVISED, undefined);
  const root = teamFolder(true);
  const load = async (path: string) => JSON.parse(await readFile(root + path + ".json", "utf8"));
  // An iteration can freeze the 346 other choices before changing a
  // notification. A new paired month can use its own ballots directly.
  const replay = process.env.EVAL_WEEKLY_NOTICE === "1" ? "revised/" : "";
  const comparison = await load(replay + "two-cycle-summary");
  assert.equal(comparison.length, 4);
  const result = [];
  for (const { phase, model, outcomes, all } of comparison) {
    const dir = "month-" + phase + "/";
    const mixed = await load(replay + dir + "reuse-" + model);
    const { start } = await load(dir + "work");
    const schedule = await load(dir + "weekly-" + model);
    const revisedNotice = phase === "after" && replay !== "";
    const ballot = await load(dir + (revisedNotice ? "notice-votes-" : "votes-") + model);
    assert.equal(schedule.model, model);
    assert.equal(schedule.today, 64);
    assert.equal(schedule.corpus, ballot.corpus);
    assert.equal(mixed.model, model);
    const rows: Decision[] = mixed.assets;
    assert.equal(rows.length, 400);
    const weekly = rows.filter((r) => r.kind === "weekly");
    const other = rows.filter((r) => r.kind !== "weekly");
    const ids = new Set(weekly.map((r) => r.id));
    const votes: Decision[] = ballot.result.filter((v: Decision) => ids.has(v.id));
    assert.equal(ids.size, 54);
    assert.equal(votes.length, ids.size);
    assert.deepEqual(new Set(votes.map((v) => v.id)), ids);
    const saved = votes.filter(adopted);
    const flows: History[] = schedule.flows;
    assert.deepEqual(flows.map((r) => r.id).sort(), saved.map((v) => v.id).sort());
    const verified = flows.filter((flow) => {
      const vote = saved.find((v) => v.id === flow.id)!;
      assert.equal(flow.enabled, vote.decision === "ENABLE");
      assert.equal(typeof flow.active, "boolean");
      if (!flow.enabled) assert.deepEqual(flow.dates, []);
      const due = Array.from({ length: 35 }, (_, i) => Math.floor(start / 86_400_000) + 30 + i).filter(
        (date) => new Date(date * 86_400_000).getUTCDay() === flow.weekday,
      );
      return (
        !vote.mismatch &&
        flow.active &&
        flow.dates.length === due.length &&
        due.every((date, i) => flow.dates[i] === date)
      );
    });
    const choices = other.concat(votes);
    assert.equal(new Set(choices.map((v) => v.id)).size, 400);
    assert.equal(all.accepted, rows.filter(adopted).length);
    const { knowledge, memory, skill, approval } = outcomes.byKind;
    const nonWeekly = knowledge + memory + skill + approval;
    assert.equal(nonWeekly, outcomes.effectivePer400 - outcomes.byKind.weekly);
    const effectivePer400 = nonWeekly + verified.length;
    const accepted = choices.filter(adopted).length;
    assert.ok(effectivePer400 <= accepted);
    result.push({
      phase,
      model,
      accepted,
      effectivePer400,
      incompatible: choices.filter((v) => v.mismatch).length,
      byKind: { knowledge, memory, skill, approval, weekly: verified.length },
      flows: {
        saved: outcomes.approval.saved + saved.length,
        started: outcomes.approval.started + flows.filter((f) => f.dates.length > 0).length,
        active: outcomes.approval.active + flows.filter((f) => f.active).length,
      },
      weekly: { saved: saved.length, enabled: flows.filter((f) => f.enabled).length, allFive: verified.length },
    });
  }
  assert.equal(new Set(result.map((r) => r.phase + "/" + r.model)).size, 4);
  await writeFile(root + replay + "yield.json", JSON.stringify(result, null, 2));
});
