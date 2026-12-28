import assert from "node:assert/strict";
import { test } from "node:test";
import { quarterWork } from "./team-quarter.mts";
import { teamWorkspace } from "./team-workspace.mts";

test("controlled review of learned approvals across three policy versions", { timeout: 1_800_000 }, async (t) => {
  const day = 86_400_000;
  const origin = Date.now();
  const start = Math.ceil(origin / day) * day + day / 2;
  let today = 1;
  const clock = () => start + (today - 1) * day + Date.now() - origin;
  const century = process.env.EVAL_CENTURY === "1";
  const workspace = await teamWorkspace(t, clock, century ? "century" : "half");
  const { call, api, team, names, candidate } = workspace;
  await call("models.role.update", { role: "chat", model: candidate });
  const rules = {
    timeZone: "UTC",
    workingDays: [1, 2, 3, 4, 5, 6, 7],
    hours: [{ start: "00:00", end: "23:59" }],
    holidays: [],
    exceptions: [],
  };
  await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, team[10]);
  await call("copilot.agent.get", {}, team[10]);
  const state = () => api.database.copilot.work("default", names[10]);
  await t.waitFor(async () => assert.ok((await state())?.nextWake), { timeout: 30_000 });
  const trial = await quarterWork(t, workspace, true, true);
  // Only visit dates with inputs or checkpoints. Discovery still belongs to the worker.
  for (today = 1; today <= 180; today++) {
    const phase = ((today - 1) % 60) + 1;
    if (phase > 12 && ![13, 14, 17, 20, 22, 23, 39, 44, 46, 47, 50, 53, 59].includes(phase)) continue;
    if (today > 1) {
      const noon = start + (today - 1) * day;
      await t.waitFor(
        async () => {
          const current = await state();
          assert.ok((current?.lastWake ?? 0) >= noon && (current?.nextWake ?? 0) > clock());
        },
        { interval: 100, timeout: 60_000 },
      );
    }
    await trial.work(today);
  }
  assert.equal(trial.outcomes.filter((x) => "learned" in x && x.learned).length, 24);
  assert.equal(trial.outcomes.filter((x) => "blocked" in x && x.blocked).length, 2);
  assert.equal(trial.outcomes.filter((x) => "choice" in x).length, century ? 15 : 6);
});
