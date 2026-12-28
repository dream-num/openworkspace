import assert from "node:assert/strict";
import { test } from "node:test";
import type { KnowledgeAnswer, KnowledgeSearchPage } from "../../platform/core/src/knowledge.ts";
import { teamWorkspace } from "./team-workspace.mts";

// Two people use the same published rule at different revisions. A private
// counterexample must neither influence the answer nor appear as evidence.
test("a colleague can reuse the current rule and loses access with the source", { timeout: 360_000 }, async (t) => {
  const { api, names, team, call, candidate } = await teamWorkspace(t);
  await call("models.role.update", { role: "chat", model: candidate });
  const query = "GlacierRebate";
  const question = "GlacierRebate 的销售提成比例是多少，单笔提成超过多少元必须由财务审批？请引用制度中的数字。";
  const policy = (rate: number, threshold: number) =>
    "GlacierRebate 销售提成按实际回款扣除退款后金额的 " +
    rate +
    "% 计提。单笔提成超过 " +
    threshold +
    " 元必须由财务审批。";
  const { id } = await call("office.document.create", {
    name: "Commission policy",
    kind: "doc",
    text: policy(6, 3200),
  });
  const other = await call("office.document.create", {
    name: "Private alternatives",
    kind: "doc",
    text: policy(11, 8100),
  });
  const grant = { id, subject: { kind: "user", id: names[1] } };
  await call("drive.access.grant", { ...grant, role: "viewer" });
  const reader = team[1];
  const search = async (person = reader) =>
    ((await call("knowledge.search", { query, ranking: "keyword" }, person)) as KnowledgeSearchPage).passages;
  const ask = async () => (await call("knowledge.answer", { question }, reader)) as KnowledgeAnswer;
  const stale = async (evidence: { id: string; revision: string }[]) =>
    (await api.capability("knowledge.answer", { question, evidence }, reader)).status;
  await t.waitFor(async () => assert.ok((await search(team[0])).some((p) => p.resource.id === other.id)), {
    timeout: 30_000,
    interval: 200,
  });
  const check = async (rate: number, threshold: number) => {
    const start = Date.now();
    await t.waitFor(
      async () => {
        const results = await search();
        assert.ok(results.some((p) => p.resource.id === id && p.text.includes(String(threshold))));
      },
      { timeout: 30_000, interval: 200 },
    );
    const visibleMs = Date.now() - start;
    const passages = await search();
    assert.ok(passages.every((p) => p.resource.id === id && p.text.includes(String(threshold))));
    const result = await ask();
    const answer = (result.answer ?? "").normalize("NFKC").replace(/[,\s]/g, "");
    const supported = result.sources.some(
      (p) => p.resource.id === id && p.text.includes(String(threshold)) && p.text.includes(rate + "%"),
    );
    const correct =
      result.found &&
      supported &&
      answer.includes(rate + "%") &&
      answer.includes(String(threshold)) &&
      !answer.includes("11%") &&
      !answer.includes("8100") &&
      !answer.includes(rate === 6 ? "2800" : "3200");
    console.log(
      JSON.stringify({
        rate,
        threshold,
        visibleMs,
        correct,
        supported,
        answer: result.answer,
        sources: result.sources.length,
      }),
    );
    assert.ok(result.sources.every((p) => p.resource.id === id));
    const evidence = passages.map(({ id, revision }) => ({ id, revision }));
    return { correct, evidence };
  };
  const first = await check(6, 3200);
  await call("office.doc.write", { id, mode: "replace", text: policy(7, 2800) });
  const second = await check(7, 2800);
  const outdated = await stale(first.evidence);
  await call("drive.access.revoke", grant);
  const revoked = await stale(second.evidence);
  const remaining = (await search()).length;
  const after = await ask();
  console.log(JSON.stringify({ outdated, revoked, remaining, found: after.found, sources: after.sources.length }));
  assert.deepEqual([outdated, revoked, remaining, after.found, after.sources.length], [412, 412, 0, false, 0]);
  assert.ok(first.correct && second.correct, "The cited answers must reflect each current rate and threshold");
});
