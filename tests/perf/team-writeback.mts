import assert from "node:assert/strict";
import type { TestContext } from "node:test";
import type { teamWorkspace } from "./team-workspace.mts";

// Operator-authored control. Never mix these writes with model adoption or reuse.
export async function writeback(
  t: TestContext,
  { call, team, api, names }: Awaited<ReturnType<typeof teamWorkspace>>,
  templateId: string,
  policy: string,
) {
  const who = team[10];
  const asEmployee = (operation: string, input: object) => call(operation, input, who);
  const grant = { id: policy, subject: { kind: "user", id: names[10] } };
  await call("drive.access.grant", { ...grant, role: "viewer" });
  const note = await asEmployee("copilot.memory.save", {
    text: "I prefer to review the approved ledger after reconciliation.",
  });
  const skill = await asEmployee("copilot.skill.create", {
    name: "Reconciliation evidence",
    description: "Check posted evidence.",
    instructions: "Match a final approved request to its receipt. Do not infer a decision.",
  });
  const ledger = await asEmployee("office.document.create", { kind: "doc", name: "Approved ledger", text: "Initial" });
  const source = { kind: "knowledge", id: policy };
  const rule = { kind: "memory", id: note.id };
  const method = { kind: "skill", id: skill.id };
  const entries = () => asEmployee("copilot.assets.list", {});
  async function link(target: object, source: object) {
    await asEmployee("copilot.assets.review", { version: (await entries()).version, target, source });
  }
  const definition = (version: number) => ({
    document: { dsl: "1.0.0", namespace: "default", name: "record-receipt-" + version, version: "1.0.0" },
    input: {
      schema: {
        format: "json",
        document: { type: "object", required: ["request"], properties: { request: { type: "string" } } },
      },
    },
    do: [
      {
        receipt: {
          call: "approvals.request.get:1@default",
          with: { id: "${ $workflow.input.request }" },
          export: { as: "${ $context + { receipt: . } }" },
        },
      },
      {
        route: {
          switch: [
            {
              approved: {
                when:
                  '${ $context.receipt.status == "approved" and $context.receipt.templateId == ' +
                  JSON.stringify(templateId) +
                  " and $context.receipt.templateVersion == " +
                  version +
                  " and $context.receipt.requesterId == " +
                  JSON.stringify(names[10]) +
                  " }",
                // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
                then: "post",
              },
            },
            // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
            { hold: { then: "stop" } },
          ],
        },
      },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { stop: { set: { posted: false }, then: "exit" } },
      {
        post: {
          call: "office.doc.write:1@default",
          with: { id: ledger.id, text: "${ $context.receipt.id }", mode: "replace" },
        },
      },
      { followup: { call: "todos.item.create:1@default", with: { title: "${ $context.receipt.id }" } } },
    ],
  });
  let flow: string;
  let previous: string | undefined;
  async function run(request: string, expected: "blocked" | "held" | "posted") {
    const before = await asEmployee("office.doc.read", { id: ledger.id });
    const { run } = await asEmployee("automation.flow.run", { id: flow, mode: "live", input: { request } });
    const read = () => asEmployee("automation.run.get", { id: run });
    await t.waitFor(async () => assert.ok(["done", "failed"].includes((await read()).state)), {
      timeout: 45_000,
      interval: 200,
    });
    const state = await read();
    const writes = state.steps.filter(
      (step: { name: string; state: string }) => ["post", "followup"].includes(step.name) && step.state === "done",
    );
    const after = await asEmployee("office.doc.read", { id: ledger.id });
    if (expected === "blocked") assert.equal(state.error?.code, "precondition_failed");
    else assert.equal(state.state, "done");
    if (expected === "posted") {
      assert.ok(after.includes(request));
      assert.equal(writes.length, 2);
      assert.ok(JSON.stringify(await asEmployee("todos.item.list", { view: "open" })).includes(request));
      previous = request;
    } else {
      assert.equal(writes.length, 0);
      assert.equal(after, before);
    }
    return writes.length;
  }
  return {
    async policy(version: number) {
      if (version > 1) {
        const { items } = await entries();
        const direct = items.find((item: { id: string }) => item.id === policy);
        assert.ok(direct.affected.length >= 3);
        assert.ok(items.filter((item: { blocked: boolean }) => item.blocked).length >= 3);
        assert.ok(previous);
        await run(previous, "blocked");
      }
      await link(rule, source);
      if (version === 1) await link(method, rule);
      const created = await asEmployee("automation.flow.create", { definition: definition(version) });
      flow = created.id;
      const target = { id: flow, revision: created.draftRevision };
      const { findings } = await asEmployee("automation.flow.verify", target);
      assert.deepEqual(
        findings.filter((f: { severity: string }) => f.severity === "error"),
        [],
      );
      await link({ kind: "flow", id: flow }, method);
      await asEmployee("automation.flow.turnon", target);
      if (previous) await run(previous, "held");
      assert.equal((await api.capability("office.doc.read", { id: ledger.id }, team[51])).status === 200, false);
      console.log(JSON.stringify({ assetControl: version, staleBlocked: version > 1, privateLedger: true }));
    },
    async check(day: number, request: string, status: string) {
      const writes = await run(request, status === "approved" ? "posted" : "held");
      console.log(JSON.stringify({ writeControl: day, status, writes }));
    },
    async revoke() {
      assert.ok(previous);
      await call("drive.access.revoke", grant);
      assert.ok(!JSON.stringify(await entries()).includes(policy));
      await run(previous, "blocked");
      console.log(JSON.stringify({ assetRevoked: true }));
    },
  };
}
