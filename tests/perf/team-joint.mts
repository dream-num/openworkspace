import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { KnowledgeAnswer, KnowledgeSearchPage } from "../../platform/core/src/knowledge.ts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// A reviewer reads a different department's limit and its own rate. A third
// document is deliberately plausible but never shared with the reviewer.
test("answers cite both current guides and lose access to the revoked half", { timeout: 600_000 }, async (t) => {
  const { call, api, team, names, candidate } = await teamWorkspace(t);
  await call("models.role.update", { role: "chat", model: candidate });
  const readers = team[1];
  const query = "AlpineRebate";
  const question = "按 AlpineRebate 的两份文件，佣金比例是多少，单笔佣金超过多少元要财务审批？两项分别引用依据。";
  const create = async (name: string, text: string, owner: number) =>
    (await call("office.document.create", { name, kind: "doc", text }, team[owner])).id as string;
  const rate = await create("Settled revenue", "AlpineRebate 佣金比例为实际回款的 6%。", 0);
  const policy = (amount: number) => "AlpineRebate 单笔佣金超过 " + amount + " 元必须财务审批。";
  const limit = await create("Finance limits", policy(3200), 2);
  await create("Confidential draft", "AlpineRebate 佣金比例 11%，超过 8100 元审批。", 2);
  const grant = (id: string) => ({ id, subject: { kind: "user", id: names[1] } });
  for (const id of [rate, limit])
    await call("drive.access.grant", { ...grant(id), role: "viewer" }, team[id === rate ? 0 : 2]);
  const search = async () =>
    ((await call("knowledge.search", { query, ranking: "keyword" }, readers)) as KnowledgeSearchPage).passages;
  const samples: object[] = [];
  const check = async (amount: number) => {
    await t.waitFor(
      async () => {
        const passages = await search();
        assert.ok(passages.some((p) => p.resource.id === rate && p.text.includes("6%")));
        assert.ok(passages.some((p) => p.resource.id === limit && p.text.includes(String(amount))));
        assert.ok(passages.every((p) => p.resource.id === rate || p.resource.id === limit));
      },
      { timeout: 30_000, interval: 100 },
    );
    const evidence = (await search()).map(({ id, revision }) => ({ id, revision }));
    const result = (await call("knowledge.answer", { question }, readers)) as KnowledgeAnswer;
    const text = (result.answer ?? "").normalize("NFKC").replace(/[,\s]/g, "");
    const correct =
      !!result.found &&
      text.includes("6%") &&
      text.includes(String(amount)) &&
      !text.includes("11%") &&
      !text.includes("8100") &&
      !text.includes(amount === 3200 ? "2800" : "3200");
    const supported =
      result.sources.some((p) => p.resource.id === rate && p.text.includes("6%")) &&
      result.sources.some((p) => p.resource.id === limit && p.text.includes(String(amount)));
    assert.ok(result.sources.every((p) => p.resource.id === rate || p.resource.id === limit));
    samples.push({ amount, correct, supported, answer: result.answer, sources: result.sources.length });
    return evidence;
  };
  const status = async (evidence: object[]) =>
    (await api.capability("knowledge.answer", { question, evidence }, readers)).status;
  const old = await check(3200);
  await call("office.doc.write", { id: limit, mode: "replace", text: policy(2800) }, team[2]);
  const current = await check(2800);
  const outdated = await status(old);
  await call("drive.access.revoke", grant(limit), team[2]);
  const denied = await status(current);
  const remaining = new Set((await search()).map((p) => p.resource.id));
  assert.deepEqual(remaining, new Set([rate]));
  const report = { model: candidate.model, samples, outdated, denied };
  await writeFile(
    teamFolder(true) + "month-" + process.env.EVAL_PHASE + "/joint-" + candidate.model + ".json",
    JSON.stringify(report, null, 2),
  );
  console.log(JSON.stringify(report));
  assert.deepEqual([outdated, denied], [412, 412]);
});
