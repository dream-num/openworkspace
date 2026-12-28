import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import { directory, months, people, scenario, time } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

type Entity = { name: string; sources: { resource: { id: string } }[] };
// Isolate graph ordering from preference and skill traffic. Use the
// same three real messages per desk, with distinct authors. The caller
// needs a new, authorized citation at the second checkpoint.
test("revisit the exact topics of a quarter and link distinct dispatches", { timeout: 1_800_000 }, async (t) => {
  const start = Date.now();
  let now = time(1, 1);
  const clock = () => now + Date.now() - start;
  const { team, names, call, replay, setting } = await teamWorkspace(t, clock, "decisions");
  await setting("knowledge.extractChatTopics", true);
  await setting("knowledge.suggestOntologyTypes", true);
  const rooms: string[] = [];
  for (let i = 0; i < 5; i++) {
    const { id } = await call("chat.conversation.create", {
      kind: "space",
      name: "Dispatch " + i,
      people: names.slice(1),
    });
    await call("chat.conversation.update", { conversation: id, settings: { knowledgeTopics: true } });
    rooms.push(id);
  }
  for (const month of months) {
    const scenarios = people.map((i) => scenario(i, month));
    const sources = new Map<number, string[]>();
    const cited = new Map<number, string[]>();
    for (const date of [3, 9, 16]) {
      now = time(month, date);
      for (const d of rooms.keys()) {
        const group = scenarios.filter((s) => s.department === d);
        const observations = group.map((s) => ({ point: 1, kind: "Topic", quote: s.topic, confidence: 0.95 }));
        const text = "Dispatch record " + date + " covers " + group.map((s) => s.topic).join(", ") + ".";
        await replay!("gpt-4.1-mini", [{ promptIncludes: group[0].topic, text: JSON.stringify({ observations }) }]);
        const { id } = await call("chat.message.send", { conversation: rooms[d], text }, team[group[date % 10].user]);
        sources.set(d, [...(sources.get(d) ?? []), id]);
      }
      await t.waitFor(
        async () => {
          for (const d of rooms.keys()) {
            const query = scenarios.find((s) => s.department === d)!.topic;
            const { entities }: { entities: Entity[] } = await call("knowledge.entity.search", {
              query,
              type: "Topic",
            });
            const id = sources.get(d)!.at(-1);
            assert.ok(entities.some((e) => e.name === query && e.sources.some((s) => s.resource.id === id)));
          }
        },
        { timeout: 90000, interval: 500 },
      );
    }
    for (const date of [24, 28]) {
      now = time(month, date);
      const samples = [];
      for (const s of scenarios) {
        const { entities }: { entities: Entity[] } = await call(
          "knowledge.entity.search",
          { query: s.topic, type: "Topic" },
          team[s.user],
        );
        const previous = cited.get(s.user) ?? [];
        const exact = entities.filter((e) => e.name === s.topic);
        const eligible = exact
          .flatMap((e) => e.sources)
          .filter((c) => sources.get(s.department)?.includes(c.resource.id));
        const match = eligible.find((c) => !previous.includes(c.resource.id));
        let ok = false;
        if (match) {
          const id = match.resource.id;
          const task = await call(
            "todos.item.create",
            {
              title: "Check " + s.topic,
              source: { type: "chat.conversation", id: rooms[s.department], anchor: { kind: "message", id } },
            },
            team[s.user],
          );
          ok = task.source?.anchor?.id === id;
          if (ok) cited.set(s.user, [...previous, id]);
        }
        samples.push({
          user: s.user,
          key: "k",
          ok,
          first: entities[0]?.name === s.topic,
          sources: new Set(eligible.map((c) => c.resource.id)).size,
        });
      }
      await writeFile(directory + "sources-" + month + "-" + date + ".json", JSON.stringify(samples));
      console.log("Cited", month, date, samples.filter((i) => i.first).length, samples.filter((i) => i.ok).length);
    }
  }
});
