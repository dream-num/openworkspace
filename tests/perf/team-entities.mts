import assert from "node:assert/strict";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Time one new message witness at a time. The bulk replay's first search
// starts only after the last submission, so it measures an upper bound.
test("a new source for a learned entity is searchable by its permitted reader", { timeout: 900_000 }, async (t) => {
  const phase = process.env.EVAL_PHASE;
  assert.ok(phase === "before" || phase === "after");
  const output = teamFolder(true) + "month-" + phase + "/";
  const folder = process.env.EVAL_INTENT === "1" ? teamFolder(true) + "month-before/" : output;
  const { start, rooms } = JSON.parse(await readFile(folder + "work.json", "utf8"));
  const rows: Suggestion[] = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
  const data = await mkdtemp(join(tmpdir(), "workspace-entity-"));
  t.after(() => removeTestDirectory(data));
  await cp(folder + "seed", data, { recursive: true });
  const origin = Date.now();
  const clock = () => start + 36 * 86_400_000 + Date.now() - origin;
  const { team, call, replay } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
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
  await replay(
    "gpt-4.1-mini",
    topics.map((title) => ({
      promptIncludes: title,
      text: JSON.stringify({ observations: [{ point: 1, kind: "Topic", quote: title, confidence: 0.95 }] }),
    })),
  );
  const samples: number[] = [];
  for (const query of topics) {
    const { id } = await call(
      "chat.message.send",
      { conversation: rooms[0], text: query + " need review for the next release." },
      team[3],
    );
    const sent = performance.now();
    const visible = async (reader: number) => {
      const { entities } = await call("knowledge.entity.search", { query, type: types.get(query) }, team[reader]);
      return entities.some((e: { sources: { resource: { id: string } }[] }) =>
        e.sources.some((s) => s.resource.id === id),
      );
    };
    await t.waitFor(async () => assert.ok(await visible(2)), { interval: 50, timeout: 30_000 });
    samples.push(Math.ceil(performance.now() - sent));
    assert.ok(!(await visible(12)));
  }
  await writeFile(output + "entities.json", JSON.stringify(samples));
  console.log("Single witness ms", JSON.stringify(samples));
});
