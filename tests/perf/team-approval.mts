import assert from "node:assert/strict";
import type { TestContext } from "node:test";
import type { teamWorkspace } from "./team-workspace.mts";

type Workspace = Awaited<ReturnType<typeof teamWorkspace>>;

// A separately authored control exercises real durable approvals. It never initiates a payment.
export async function approvalTrial(t: TestContext, { call, api, owner, author }: Workspace) {
  const definition = {
    document: {
      dsl: "1.0.0",
      namespace: "default",
      name: "glacier-close",
      version: "1.0.0",
      title: "Check refund evidence",
    },
    input: {
      schema: {
        format: "json",
        document: { type: "object", required: ["amount"], properties: { amount: { type: "number" } } },
      },
    },
    do: [
      { prepare: { set: { amount: "${ $workflow.input.amount }" } } },
      {
        route: {
          switch: [
            // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
            { large: { when: "${ $workflow.input.amount > 1000 }", then: "review" } },
            // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
            { routine: { then: "small" } },
          ],
        },
      },
      {
        review: {
          call: "automation.decision.ask:1@default",
          with: { message: "Is the refund evidence complete?", approvers: ["bob"] },
          export: { as: "${ $context + { review: . } }" },
        },
      },
      { accepted: { if: "${ $context.review.approved }", set: { result: "approved" } } },
      { refused: { if: "${ $context.review.approved == false }", set: { result: "declined" } } },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { finish: { set: { reviewed: true, approved: "${ $context.review.approved }" }, then: "exit" } },
      { small: { set: { reviewed: false } } },
    ],
  };
  const flow = await call("automation.flow.create", { definition });
  const target = { id: flow.id, revision: flow.draftRevision };
  const { findings } = await call("automation.flow.verify", target);
  assert.deepEqual(
    findings.filter((f: { severity: string }) => f.severity === "error"),
    [],
  );
  await call("automation.flow.turnon", target);
  const paths = [];
  for (const [amount, approved] of [
    [1000, undefined],
    [1001, true],
    [4200, false],
  ] as const) {
    const { run } = await call("automation.flow.run", { id: flow.id, mode: "live", input: { amount } });
    const read = () => call("automation.run.get", { id: run });
    const wait = (state: string) =>
      t.waitFor(async () => assert.equal((await read()).state, state), { timeout: 45_000, interval: 250 });
    if (approved !== undefined) {
      await wait("waiting");
      const pending = (await call("automation.decision.list", {}, author)).find((d: { run: string }) => d.run === run);
      assert.ok(pending);
      const answer = { id: pending.id, approved };
      assert.equal((await api.capability("automation.decision.answer", answer, owner)).status, 404);
      await call("automation.decision.answer", answer, author);
      assert.notEqual(
        (await api.capability("automation.decision.answer", { ...answer, approved: !approved }, author)).status,
        200,
      );
    }
    await wait("done");
    const { steps, answer } = await read();
    const state = (name: string) => steps.find((s: { name: string }) => s.name === name)?.state;
    assert.deepEqual(answer, approved === undefined ? { reviewed: false } : { reviewed: true, approved });
    if (approved !== undefined) {
      assert.equal(state("accepted"), approved ? "done" : "skipped");
      assert.equal(state("refused"), approved ? "skipped" : "done");
    }
    paths.push({ amount, answer, steps: steps.map((s: { name: string; state: string }) => [s.name, s.state]) });
  }
  return paths;
}
