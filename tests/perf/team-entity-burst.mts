import assert from "node:assert/strict";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Both implementations operate on copies of the very same month.
test(
  "measure repeated cross-department entity lookups, revocation and edit latency",
  { timeout: 900_000 },
  async (t) => {
    const phase = process.env.EVAL_PHASE;
    assert.ok(phase === "before" || phase === "after");
    const folder = teamFolder(true) + "month-before/";
    const { start, rooms } = JSON.parse(await readFile(folder + "work.json", "utf8"));
    const rows: Suggestion[] = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
    const data = await mkdtemp(join(tmpdir(), "workspace-entity-"));
    t.after(() => removeTestDirectory(data));
    await cp(folder + "seed", data, { recursive: true });
    const origin = Date.now();
    const clock = () => start + 36 * 86_400_000 + Date.now() - origin;
    const { api, team, names, call, replay } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
    const topics = rows
      .filter((r) => r.kind === "knowledge")
      .map((r) => r.title)
      .sort();
    assert.equal(topics.length, 20);
    const types = new Map<string, string>();
    for (const label of topics) {
      const settings = await call("knowledge.ontology.settings");
      const draft = await call("knowledge.ontology.propose", {
        label,
        expectedWorkspace: "default",
        expectedRevision: settings.revision,
      });
      await call("knowledge.ontology.change", {
        expectedWorkspace: "default",
        expectedRevision: draft.revision,
        action: "publish",
      });
      const mapping = draft.mappings.find((m: { topic: string }) => m.topic === label);
      assert.ok(mapping?.id);
      types.set(label, mapping.id);
    }
    assert.ok(replay);
    const lag: number[] = [],
      latency: number[] = [],
      writes: number[] = [],
      edits: number[] = [];
    const sustained = process.env.EVAL_RELATIONS === "1";
    const concurrency = sustained ? 5 : 2;
    const writeEdits: number[] = [],
      elapsedBatches: number[] = [];
    const elapsed = (start: number) => Math.ceil(performance.now() - start);
    const guest = (d: number) => ((d + 1) % 5) * 10 + 2;
    const query = async (topic: string, user: number) => {
      const { entities } = await call(
        "knowledge.entity.search",
        { query: topic, type: types.get(topic), limit: 50 },
        team[user],
      );
      return new Set<string>(
        entities.flatMap((e: { sources: { resource: { id: string } }[] }) => e.sources.map((s) => s.resource.id)),
      );
    };
    for (const [d, conversation] of rooms.entries())
      await call("chat.member.add", { conversation, people: [names[guest(d)]], history: { mode: "none" } });
    const concurrent = process.env.EVAL_FUNNEL === "1" && process.env.EVAL_SERIAL !== "1";
    // The longer run crosses the per-organization extraction quota without
    // increasing parallel writers or reusing a topic after a revision.
    const waves = concurrent && sustained && process.env.EVAL_WAVES === "2" ? 2 : 1;
    // Published literal mentions must work without waiting for classification.
    await replay(
      "gpt-4.1-mini",
      Array.from({ length: sustained ? 210 * waves : 120 }, () => ({ text: JSON.stringify({ observations: [] }) })),
    );
    const submittedIds = new Set<string>();
    async function department(d: number, conversation: string, offset = 0) {
      const started = performance.now();
      const topic = topics[offset + d];
      const times = new Map<string, number>();
      const authors = new Map<string, number>();
      const visible = new Set<string>();
      const publish = async (i: number) => {
        const user = i % 10 === 5 ? ((d + 4) % 5) * 10 + 5 : d * 10 + (i % 10);
        const start = performance.now();
        const { id } = await call(
          "chat.message.send",
          { conversation, text: topic + " review " + i + " for the monthly report." },
          team[user],
        );
        writes.push(elapsed(start));
        times.set(id, performance.now());
        authors.set(id, user);
        submittedIds.add(id);
      };
      const watch = (
        label: string,
        submitted: Map<string, number>,
        seen: Set<string>,
        samples: number[],
        count: number,
      ) =>
        t.waitFor(
          async () => {
            for (const id of await query(label, guest(d))) {
              const time = submitted.get(id);
              if (time === undefined || seen.has(id)) continue;
              seen.add(id);
              samples.push(elapsed(time));
            }
            assert.equal(seen.size, count);
          },
          { interval: 50, timeout: 90_000 },
        );
      const wave = async (count: number, write: (i: number) => Promise<void>) => {
        for (let i = 0; i < count; i += concurrency)
          await Promise.all(Array.from({ length: Math.min(count - i, concurrency) }, (_, j) => write(i + j)));
      };
      await Promise.all([watch(topic, times, visible, lag, 20), wave(20, publish)]);
      for (let i = 0; i < 10; i++) {
        const start = performance.now();
        const seen = await query(topic, guest(d));
        latency.push(elapsed(start));
        assert.ok([...times.keys()].every((id) => seen.has(id)));
      }
      const messages = [...times.keys()].slice(0, sustained ? 20 : 1);
      const changed = topics[offset + 5 + d];
      const revised = new Map<string, number>();
      await Promise.all([
        watch(changed, revised, new Set<string>(), edits, messages.length),
        wave(messages.length, async (i) => {
          const message = messages[i];
          const start = performance.now();
          await call(
            "chat.message.edit",
            { conversation, message, text: changed + " revised scope " + i + "." },
            team[authors.get(message)!],
          );
          writeEdits.push(elapsed(start));
          revised.set(message, performance.now());
        }),
      ]);
      elapsedBatches.push(elapsed(started));
      assert.ok(![...(await query(topic, guest(d)))].some((id) => revised.has(id)));
      if (offset === 0 && waves === 2) {
        await department(d, conversation, 10);
      } else await call("chat.member.remove", { conversation, user: names[guest(d)] });
      assert.ok(![...(await query(topic, guest(d)))].some((id) => times.has(id)));
      assert.ok(![...(await query(changed, guest(d)))].some((id) => revised.has(id)));
      console.log("Department", d, "visible", visible.size, "revoked");
    }
    if (concurrent) await Promise.all(rooms.map((room: string, d: number) => department(d, room)));
    else for (const [d, conversation] of rooms.entries()) await department(d, conversation);
    const queue: number[] = [],
      run: number[] = [],
      attempts: number[] = [];
    if (process.env.EVAL_FUNNEL === "1") {
      const tasks = await api.database.work.tasks.list({ workspace: "default", queue: "knowledge.index", limit: 500 });
      for (const t of tasks) {
        if (t.kind !== "knowledge.resource.index" || !submittedIds.has((t.input as { id: string }).id)) continue;
        attempts.push(t.attempts);
        if (t.startedAt !== undefined) {
          queue.push(t.startedAt - t.createdAt);
          if (t.endedAt !== undefined) run.push(t.endedAt - t.startedAt);
        }
      }
    }
    if (attempts.length)
      console.log("Index attempts", attempts.length, attempts.filter((n) => n > 1).length, "closed", run.length);
    assert.deepEqual(
      [lag.length, latency.length, writes.length, edits.length],
      [100 * waves, 50 * waves, 100 * waves, sustained ? 100 * waves : 5],
    );
    const file = process.env.EVAL_BURST_REPEAT === "1" ? "/burst-repeat.json" : "/burst.json";
    await writeFile(
      process.env.EVAL_FUNNEL === "1"
        ? ".ref/team-learning/funnel/" +
            phase +
            "-" +
            (waves === 2 ? "double" : concurrent ? "busy" : "serial") +
            "-" +
            Number(process.env.EVAL_TRIAL ?? 1) +
            ".json"
        : process.env.EVAL_QUIET === "1"
          ? ".ref/team-learning/quiet" + file
          : teamFolder(true) + "month-" + phase + file,
      JSON.stringify({ lag, latency, writes, edits, writeEdits, elapsedBatches, queue, run, attempts }),
    );
  },
);
