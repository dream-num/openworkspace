import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { teamWorkspace } from "./team-workspace.mts";

const day = 86_400_000;
const start = Date.UTC(2027, 0, 4, 10);
async function prepared(t: TestContext, titles: string[]) {
  let at = start;
  const w = await teamWorkspace(t, () => at, "decisions", undefined, "D");
  const { call, api, history } = w;
  assert.ok(history);
  const checks = ["todos.item.list", "chat.conversation.list"];
  await call("calendar.workinghours.save", {
    rules: {
      timeZone: "UTC",
      workingDays: [1, 2, 3, 4, 5, 6, 7],
      hours: [{ start: "00:00", end: "23:59" }],
      holidays: [],
      exceptions: [],
    },
    expectedVersion: 0,
  });
  for (const date of [1, 2, 4, 5]) {
    at = start + date * day;
    for (const title of titles) {
      for (const id of checks) await call(id);
      await call("models.learning.capture.record", {
        kind: "trajectory",
        app: "todos",
        outcome: "accepted",
        audience: "private",
        capabilityIds: checks,
        objectTypes: [title],
      });
    }
  }
  await call("copilot.agent.get");
  const offers = async () => (await call("models.learning.mine", { includeOffers: true })).pendingProposals;
  await t.waitFor(
    async () => {
      const work = await api.database.copilot.work("default", "alice");
      if (work?.nextWake && work.nextWake > at && work.nextWake < start + 6 * day) at = work.nextWake + 1;
      assert.ok((await offers()).length);
    },
    { interval: 400, timeout: 30000 },
  );
  const skills = new Map<string, string>();
  for (const title of titles) {
    const proposal = (await offers()).find(
      (p: { kind: string; draftPayload: { objectTypes?: string[] } }) =>
        p.kind === "skill" && p.draftPayload.objectTypes?.includes(title),
    );
    assert.ok(proposal?.draftPayload.discovered);
    const skill = (await call("models.learning.proposals.decide", { id: proposal.id, decision: "accept" }))
      .createdSkillId;
    await call("copilot.skill.turnon", { id: skill });
    skills.set(title, skill);
  }
  const title = "Harbor dispatch";
  const { id: list } = await call("todos.list.create", { title });
  const { id: conversation } = await call("chat.conversation.create", { kind: "space", name: title, people: [] });
  async function task(offset: number, explicit: boolean, version = title) {
    at = start + offset * day;
    const date = new Date(at).toISOString().slice(0, 10);
    const subject = version + " / " + date + " OPEN";
    const code = "REF-" + (900 + offset);
    await call("todos.item.create", { list, title: subject });
    await call("chat.message.send", { conversation, text: subject + " " + code });
    const request = explicit ? "Check the tasks and messages." : "Cross-check against related records.";
    const { id }: { id: string } = await call("copilot.run.start", {
      prompt: "Review " + title + " for " + date + ". " + request + " Give only the open reference. Read only.",
    });
    await t.waitFor(
      async () => assert.ok(["done", "failed"].includes((await call("copilot.run.read", { id })).run.state)),
      { interval: 100, timeout: 15000 },
    );
    const result = (await call("copilot.run.read", { id })).run;
    return { result, id, code };
  }
  return { task, w, skills, history };
}

test("a live primary and confirmation bind the earlier revision without guessing from its number", async (t) => {
  const titles = ["Harbor dispatch R2", "Harbor dispatch R20"];
  const { task, w, skills } = await prepared(t, titles);
  assert.ok(w.replay);
  await w.replay("gpt-4.1", [{ promptIncludes: "Harbor dispatch", text: JSON.stringify({ method: "1" }) }]);
  const { result, code } = await task(7, true, titles[0]);
  assert.equal(result.answer, code, JSON.stringify(result));
  assert.deepEqual(
    result.skills?.map((s: { id: string }) => s.id),
    [skills.get(titles[0])],
  );
});

test("the secretary validates a private strategy on new work and withdraws it after a correction", async (t) => {
  const title = "Harbor dispatch";
  const { task, w, skills, history } = await prepared(t, [title]);
  const { call } = w;
  const skill = skills.get(title)!;
  assert.ok(!(await w.applySkill(1, skill))?.applied.length);
  for (const offset of [7, 8, 9, 10]) {
    const explicit = offset < 10;
    const { result, id, code } = await task(offset, explicit);
    assert.equal(result.answer, code, JSON.stringify(result));
    assert.ok(result.skills?.some((s: { id: string; how: string }) => s.id === skill && s.how === "fits"));
    await t.waitFor(
      async () => {
        const rows = await history.learning.listCaptures("default", { userId: "alice" });
        const receipt = rows
          .flatMap((c) => c.approvals.map((a) => a.reuse))
          .find((r) => r?.output === id && r.id === skill);
        assert.match(receipt?.trial?.caseKey ?? "", /^[0-9a-f]{32}$/);
        assert.deepEqual(receipt?.trial, {
          version: 1,
          caseKey: receipt?.trial?.caseKey,
          goal: "reference.v1.open",
          candidate: "messages",
          difference: "gain",
          mode: explicit ? "observed" : "applied",
        });
      },
      { interval: 100, timeout: 10000 },
    );
    if (!explicit) await call("copilot.feedback.submit", { outputId: id, verdict: "bad", reasons: ["inaccurate"] });
  }
  const { result, code } = await task(11, false);
  assert.notEqual(result.answer, code);
  assert.ok(!result.steps.some((s: { capability: string }) => s.capability === "chat.message.search"));
});

test("an execution failure withdraws the learned reader and contributes one private failure case", async (t) => {
  const title = "Harbor dispatch";
  const { task, w, skills, history } = await prepared(t, [title]);
  const skill = skills.get(title)!;
  for (const offset of [7, 8, 9]) {
    const { result, code, id } = await task(offset, true);
    assert.equal(result.answer, code);
    await t.waitFor(
      async () => {
        const rows = await history.learning.listCaptures("default", { userId: "alice" });
        assert.ok(
          rows.some((c) => c.approvals.some((a) => a.reuse?.output === id && a.reuse.trial?.difference === "gain")),
        );
      },
      { interval: 100, timeout: 10000 },
    );
  }
  const execute = w.registry.execute.bind(w.registry);
  const reader = t.mock.method(w.registry, "execute", async (...args: Parameters<typeof execute>) => {
    if (args[0] === "chat.message.search") throw Error("Confirmation reader unavailable");
    return execute(...args);
  });
  const { result, id } = await task(10, false);
  reader.mock.restore();
  assert.equal(result.state, "failed");
  await t.waitFor(
    async () => {
      const rows = await history.learning.listCaptures("default", { userId: "alice" });
      const matches = rows.filter((c) =>
        c.approvals.some((a) => a.reuse?.output === id && a.reuse.id === skill && a.reuse.result === "failed"),
      );
      assert.equal(matches.length, 1);
      assert.deepEqual(matches[0].objectTypes, ["outcome:evidence:incomplete"]);
      assert.equal(matches[0].content, undefined);
    },
    { interval: 100, timeout: 10000 },
  );
  const next = await task(11, false);
  assert.ok(!next.result.steps.some((s: { capability: string }) => s.capability === "chat.message.search"));
  const dataset = await w.call("models.learning.dataset.create", {
    name: "Reader failures",
    kinds: ["eval_set", "trajectories"],
  });
  const release = await w.call("models.learning.release.build", { datasetId: dataset.id });
  const { samples } = await w.call("models.learning.sample.list", { releaseId: release.id });
  const cases = samples.filter(
    (s: { payload: { metadata?: { reason?: string } } }) =>
      s.payload.metadata?.reason === "outcome:evidence:incomplete",
  );
  assert.equal(cases.length, 1);
  assert.equal(cases[0].sampleKind, "eval_set");
  assert.equal(cases[0].payload.metadata.shape, "task.message");
  assert.equal(cases[0].reviewStatus, "pending");
  assert.equal(JSON.stringify(cases[0].payload).includes(skill), false);
});
