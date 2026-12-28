import assert from "node:assert/strict";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Trigger the same morning rush on copies of a single closed workspace.
// Measure foreground work and ensure the scheduled backlog also drains.
test(
  "personal requests alongside 100 simultaneous three-step schedules and 50 daily reviews",
  { timeout: 600_000 },
  async (t) => {
    const phase = process.env.EVAL_PHASE;
    assert.ok(phase === "before" || phase === "after");
    const folder = teamFolder(true);
    const { start } = JSON.parse(await readFile(folder + "month-before/work.json", "utf8"));
    const data = await mkdtemp(join(tmpdir(), "workspace-flow-rush-"));
    t.after(() => removeTestDirectory(data));
    await cp(folder + "month-before/seed", data, { recursive: true });
    const origin = Date.now();
    let offset = 29 * 86_400_000 + 3_600_000;
    const clock = () => start + offset + Date.now() - origin;
    const { api, team, call } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
    const targets: string[] = [];
    for (let i = 0; i < 100; i++) {
      const who = team[i % team.length];
      const definition = {
        document: {
          dsl: "1.0.0",
          namespace: "default",
          name: "morning-" + i,
          version: "1.0.0",
          metadata: { schedule: { timeZone: "UTC" } },
        },
        schedule: { cron: "0 9 * * *" },
        do: ["calendar.calendar.list", "projects.project.list", "todos.item.list"].map((tool, n) => ({
          ["step" + n]: { call: tool + ":1@default", with: {} },
        })),
      };
      const { id, draftRevision } = await call("automation.flow.create", { name: "Morning " + i, definition }, who);
      await call("automation.flow.turnon", { id, revision: draftRevision }, who);
      targets.push(id);
    }
    const startOfRush = performance.now();
    offset += 86_400_000;
    const probe = async (i: number) => {
      const requested = performance.now();
      const { run, task } = await call("automation.flow.run", { id: targets[i], mode: "live" }, team[i]);
      await t.waitFor(
        async () => assert.equal((await api.database.automation.documentRun("default", run))?.state, "done"),
        { timeout: 120_000, interval: 100 },
      );
      const totalMs = Math.round(performance.now() - requested);
      const record = await api.database.work.tasks.get(task);
      assert.ok(record?.startedAt);
      return { totalMs, queueMs: record.startedAt - record.createdAt, priority: record.priority };
    };
    const timings = [];
    for (let batch = 0; batch < 5; batch++) {
      timings.push(...(await Promise.all([0, 1, 2].map((i) => probe(batch * 3 + i)))));
      console.log(
        "Interactive batch",
        batch,
        timings.slice(-3).map((r) => r.totalMs),
      );
    }
    await t.waitFor(
      async () => {
        const history = await api.database.automation.documentRuns("default", { limit: 500 });
        const fired = history.filter(
          (r) => targets.includes(r.flow) && r.event?.startsWith("schedule:") && r.state === "done",
        );
        assert.equal(fired.length, targets.length);
        assert.equal(new Set(fired.map((r) => r.flow)).size, targets.length);
      },
      { interval: 500, timeout: 180_000 },
    );
    const drainMs = Math.round(performance.now() - startOfRush);
    await writeFile(
      folder + "month-" + phase + "/flow-burst.json",
      JSON.stringify({ timings, drainMs, scheduled: targets.length }),
    );
  },
);
