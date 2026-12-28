import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { accountsServer } from "../../apps/api/src/testing.ts";
import type { Headers } from "../../apps/api/src/testing.ts";
import type { KnowledgeSearchPage } from "../../platform/core/src/knowledge.ts";
import { teamFolder } from "./team-paths.mts";

// Separate the committed-text path from the slower model extraction probe.
// Five different readers poll while the writers are still adding new messages.
test(
  "fifty colleagues see the latest policy in their own department under concurrent writes",
  { timeout: 300_000 },
  async (t) => {
    const api = await accountsServer(t, {
      WORKSPACE_TESTING: "1",
      WORKSPACE_WORKER: "embedded",
      WORKSPACE_WORKER_INTERVAL: "50",
      WORKSPACE_CHAT_PROVIDER: "builtin",
      WORKSPACE_SEARCH_ENGINE: "database",
      WORKSPACE_MODULES: "organization,authorization,localization,admin,files,drive,chat,knowledge",
    });
    const names = Array.from({ length: 50 }, (_, i) => "reviewer" + i);
    const team: Headers[] = [];
    for (const name of names) team.push(await api.person(name, name === names[0] ? "owner" : "member"));
    async function call(id: string, input: object, who: Headers) {
      const result = await api.capability(id, input, who);
      assert.equal(result.status, 200, id + " " + result.body.message);
      return result.body;
    }
    const rooms: string[] = [];
    for (let i = 0; i < 50; i += 10) {
      const room = await call(
        "chat.conversation.create",
        {
          kind: "space",
          name: "Review " + i,
          people: names.slice(i + 1, i + 10),
        },
        team[i],
      );
      rooms.push(room.id);
    }
    const search = async (query: string, user: number) =>
      (
        (await call(
          "knowledge.search",
          { module: "chat", query, ranking: "keyword", limit: 100 },
          team[user],
        )) as KnowledgeSearchPage
      ).passages;
    const admission: number[] = [],
      visible: number[] = [],
      revision: number[] = [];
    const elapsed = (start: number) => Math.ceil(performance.now() - start);
    for (const [wave, query] of ["Maplewood", "Birchwood", "Pinehurst", "Rosewood"].entries()) {
      const receipts = rooms.map(() => new Map<string, number>());
      const seen = new Set<string>();
      const poll = t.waitFor(
        async () => {
          for (const [d, room] of receipts.entries()) {
            if (!room.size) continue;
            for (const passage of await search(query, 10 * d + 1)) {
              const id = passage.resource.id;
              // A transaction can commit just before the sender receives its HTTP response.
              const at = room.get(id);
              if (at === undefined || seen.has(id)) continue;
              if (wave) visible.push(elapsed(at));
              seen.add(id);
            }
          }
          assert.equal(seen.size, 50);
        },
        { interval: 150, timeout: 60_000 },
      );
      const write = async (i: number) => {
        const d = i % 5,
          person = 10 * d + Math.floor(i / 5);
        const start = performance.now();
        const sent = await call(
          "chat.message.send",
          { conversation: rooms[d], text: query + " policy limit 3200 for item " + i },
          team[person],
        );
        if (wave) admission.push(elapsed(start));
        receipts[d].set(sent.id, performance.now());
      };
      const publish = async () => {
        for (let i = 0; i < 50; i += 2) await Promise.all([write(i), write(i + 1)]);
      };
      await Promise.all([poll, publish()]);
      for (const [d, room] of receipts.entries()) {
        const message = [...room.keys()][0];
        const reader = 10 * d + 1;
        const passages = await search(query, reader);
        assert.deepEqual(new Set(passages.map((p) => p.resource.id)), new Set(room.keys()));
        await call(
          "chat.message.edit",
          { conversation: rooms[d], message, text: query + " revised policy limit 2800" },
          team[10 * d],
        );
        const start = performance.now();
        await t.waitFor(
          async () => {
            const found = (await search(query, reader)).filter((p) => p.resource.id === message);
            assert.ok(found.some((p) => p.text.includes("2800")));
            assert.ok(!found.some((p) => p.text.includes("3200")));
          },
          { interval: 100, timeout: 30_000 },
        );
        if (wave) revision.push(elapsed(start));
        assert.ok(!(await search(query, (reader + 10) % 50)).some((p) => p.resource.id === message));
      }
    }
    const phase = process.env.EVAL_PHASE;
    if (phase === "before" || phase === "after") {
      const dir = teamFolder(true) + "month-" + phase;
      await mkdir(dir, { recursive: true });
      await writeFile(dir + "/index.json", JSON.stringify({ admission, visible, revision }));
    }
    assert.deepEqual([admission.length, visible.length, revision.length], [150, 150, 15]);
  },
);
