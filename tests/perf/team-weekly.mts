import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

const day = 86_400_000;
type Choice = { localTime?: string; timingConflict?: boolean; id: string; decision: string; profile: string };
type Sample = {
  id: string;
  user: number;
  asset: string;
  enabled: boolean;
  weekday: number;
  dates: number[];
  active?: boolean;
};

// Follow every weekly choice from a fresh copy. No explicit flow run or
// rehearsal may earn credit in this scheduler-only experiment.
test("deliver the schedule notice and observe five weeks of unattended work", { timeout: 1_800_000 }, async (t) => {
  const model = process.env.EVAL_REVIEWER;
  assert.ok(model === "qwen-plus" || model === "gpt-6.3-astra");
  assert.equal(process.env.EVAL_YIELD, "1");
  const phase = process.env.EVAL_PHASE;
  assert.ok(phase === "before" || phase === "after");
  const folder = teamFolder(true) + "month-" + phase + "/";
  const load = async (name: string) => JSON.parse(await readFile(folder + name + ".json", "utf8"));
  const rows: Suggestion[] = await load("decisions");
  const original = await load("votes-" + model);
  const revised = phase === "after" && process.env.EVAL_WEEKLY_NOTICE === "1";
  const votes = revised ? await load("notice-votes-" + model) : original;
  assert.equal(votes.model, model);
  const choices: Choice[] = votes.result.filter((v: Choice) => rows[Number(v.id.slice(1)) - 1].kind === "weekly");
  assert.equal(new Set(choices.map((v) => v.id)).size, 54);
  const data = await mkdtemp(join(tmpdir(), "workspace-weekly-notice-"));
  t.after(() => removeTestDirectory(data));
  await cp(folder + "seed", data, { recursive: true });
  const { start } = await load("work");
  let today = 30;
  const origin = Date.now();
  const clock = () => start + (today - 1) * day + 3_600_000 + Date.now() - origin;
  const { call, team } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
  const flows: Sample[] = [];
  for (const vote of choices) {
    const index = Number(vote.id.slice(1)) - 1;
    const row = rows[index];
    assert.equal(row.kind, "weekly");
    assert.equal(vote.profile, original.result[index].profile);
    const who = team[row.user];
    const { proposals } = await call("models.learning.proposals.list", { status: "proposed" }, who);
    const proposal = proposals.find((p: { title: string }) => p.title === row.title);
    const { items } = await call("notifications.attention.list", { kind: "models.learning.proposal", limit: 100 }, who);
    const card = items.find((n: { resource?: { id: string } }) => n.resource?.id === proposal.id);
    const details = row.details as { notice: string; schedulePreview: object };
    assert.deepEqual(proposal.draftPayload.schedulePreview, details.schedulePreview);
    details.notice = card.body;
    if (vote.decision === "UNSURE" || vote.timingConflict) continue;
    const saved = await call(
      "models.learning.proposals.decide",
      { id: proposal.id, decision: vote.decision.toLowerCase(), ...(vote.localTime && { localTime: vote.localTime }) },
      who,
    );
    if (vote.decision === "DECLINE") {
      assert.ok(!saved.flowId);
      continue;
    }
    const flow = await call("automation.flow.get", { id: saved.flowId }, who);
    assert.equal(flow.enabled, vote.decision === "ENABLE");
    assert.match(flow.definition.schedule.cron, vote.localTime ? /^30 7 [*] [*] [14]$/ : /^0 9 [*] [*] [14]$/);
    flows.push({
      id: vote.id,
      user: row.user,
      asset: saved.flowId,
      enabled: flow.enabled,
      weekday: Number(flow.definition.schedule.cron.slice(-1)),
      dates: [],
    });
  }
  if (!revised) {
    assert.deepEqual(rows, await load("decisions"));
    assert.equal(
      createHash("sha256")
        .update(await readFile(folder + "decisions.json"))
        .digest("hex"),
      votes.corpus,
    );
  } else assert.equal(createHash("sha256").update(JSON.stringify(rows)).digest("hex"), votes.corpus);
  const checkpoint = () =>
    writeFile(
      folder + "weekly-" + model + ".json",
      JSON.stringify({
        model,
        today,
        corpus: votes.corpus,
        flows: flows.map(({ id, enabled, weekday, dates, active }) => ({ id, enabled, weekday, dates, active })),
      }),
    );
  await checkpoint();
  async function read(flow: Sample) {
    const runs = await call(
      "automation.run.list",
      { format: "document", flow: flow.asset, limit: 100 },
      team[flow.user],
    );
    const live: { at: number; state: string }[] = runs.filter((r: { mode: string }) => r.mode === "live");
    assert.ok(flow.enabled || !live.length);
    flow.dates = [...new Set(live.filter((r) => r.state === "done").map((r) => Math.floor(r.at / day)))].sort(
      (a, b) => a - b,
    );
  }
  for (today of [32, 36, 39, 43, 46, 50, 53, 57, 60, 64]) {
    const waiting = new Set(flows.filter((f) => f.enabled && f.weekday === new Date(clock()).getUTCDay()));
    const due = waiting.size;
    const deadline = performance.now() + 90_000;
    while (waiting.size && performance.now() < deadline) {
      for (const flow of waiting) {
        await read(flow);
        if (flow.dates.includes(Math.floor(clock() / day))) waiting.delete(flow);
      }
      if (waiting.size) await delay(1000);
    }
    if (waiting.size) console.log("Missed deadline", today, waiting.size);
    console.log("Due", today, due, "done", due - waiting.size);
    await checkpoint();
  }
  for (const flow of flows) {
    await read(flow);
    const { items } = await call("copilot.assets.list", {}, team[flow.user]);
    const item = items.find((r: { id: string }) => r.id === flow.asset);
    const dates = flow.dates;
    flow.active = dates.length >= 3 && dates.at(-1)! - dates[0] >= 28 && Math.floor(clock() / day) - dates.at(-1)! < 14;
    assert.equal(item.activity.started, dates.length > 0);
    assert.equal(item.activity.active, flow.active);
  }
  await checkpoint();
});
