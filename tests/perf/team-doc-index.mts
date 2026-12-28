import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import { accountsServer } from "../../apps/api/src/testing.ts";
import type { KnowledgeSearchPage } from "../../platform/core/src/knowledge.ts";
import { teamFolder } from "./team-paths.mts";

test("measure a new native revision through an authorized colleague's search", { timeout: 240_000 }, async (t) => {
  const api = await accountsServer(t, {
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER: "embedded",
    WORKSPACE_WORKER_INTERVAL: "50",
    WORKSPACE_CHAT_PROVIDER: "builtin",
    WORKSPACE_SEARCH_ENGINE: "database",
    WORKSPACE_MODULES: "organization,authorization,localization,admin,files,drive,office,exchange,knowledge",
  });
  const owner = await api.person("editor", "owner");
  const reader = await api.person("buyer", "member");
  const outsider = await api.person("outsider", "member");
  async function call(id: string, input: object, who = owner) {
    const res = await api.capability(id, input, who);
    assert.equal(res.status, 200, id + " " + res.body.message);
    return res.body;
  }
  const query = "AlpineSourcing";
  const body = (version: number) => query + " approval threshold " + (3000 + version);
  const { id } = await call("office.document.create", { kind: "doc", name: "Procurement", text: body(0) });
  await call("drive.access.grant", { id, subject: { kind: "user", id: "buyer" }, role: "viewer" });
  const search = async (who = reader) =>
    ((await call("knowledge.search", { query, ranking: "keyword" }, who)) as KnowledgeSearchPage).passages.filter(
      (p) => p.resource.id === id,
    );
  const samples = [];
  for (let i = 0; i <= 20; i++) {
    const start = performance.now();
    if (i) await call("office.doc.write", { id, mode: "replace", text: body(i) });
    const saved = performance.now();
    let old = false;
    await t.waitFor(
      async () => {
        const hits = await search();
        old ||= hits.some((p) => p.text.includes(body(i - 1)));
        assert.ok(hits.some((p) => p.text.includes(body(i))));
      },
      { interval: 50, timeout: 10_000 },
    );
    const end = performance.now();
    if (i)
      samples.push({
        editMs: Math.ceil(saved - start),
        searchMs: Math.ceil(end - saved),
        totalMs: Math.ceil(end - start),
        old,
      });
    assert.equal((await search(outsider)).length, 0);
  }
  const output = teamFolder(true) + "month-" + process.env.EVAL_PHASE + "/doc-index.json";
  await writeFile(output, JSON.stringify(samples, null, 2));
  console.log("Updated documents", samples.length, "old values returned", samples.filter((s) => s.old).length);
});
