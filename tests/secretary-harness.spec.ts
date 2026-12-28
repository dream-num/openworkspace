import assert from "node:assert/strict";
import { test } from "@playwright/test";
import {
  checkSecretaryDelivery,
  discoverOperation,
  followSecretary,
  secretaryMetrics,
  verifySecretaryOutputs,
} from "./support/secretary-harness";
import type { SecretaryStep, SecretaryTransport } from "./support/secretary-harness";

const file = { call: "write", capability: "office.document.create", outcome: "done", outputFile: "saved" };
const run = {
  id: "original",
  session: "current",
  state: "done",
  answer: "",
  steps: [file],
  startedAt: 0,
  endedAt: 3000,
};
const result = {
  run,
  events: [
    { type: "tool.ended", ...file },
    { type: "run.finished", modelCalls: 2 },
  ],
};

function reader(read: SecretaryTransport["read"], pause: SecretaryTransport["pause"] = async () => {}) {
  return {
    agent: async () => assert.fail("Never start or approve another operation"),
    read,
    pause,
  } satisfies SecretaryTransport;
}

test("resume a throttled read with the original ID and the exact retry delay", async () => {
  const waits: number[] = [];
  let calls = 0;
  const transport = reader(
    async (id, input) => {
      assert.equal(id, "copilot.run.read");
      assert.deepEqual(input, { id: run.id, after: 0 });
      if (++calls === 1) throw { code: "rate_limited", retryable: true, retryAfter: 3 };
      return result;
    },
    async (ms) => {
      waits.push(ms);
    },
  );
  assert.deepEqual(await followSecretary(transport, run.id), result);
  assert.deepEqual(waits, [3000]);
  assert.equal(calls, 2);
});

test("repeated outages are bounded and permission failures stop immediately", async () => {
  for (const code of ["unavailable", "forbidden", "conflict", "rate_limited"]) {
    let attempts = 0;
    const transport = reader(async () => {
      attempts++;
      throw { code, retryable: true };
    });
    await assert.rejects(followSecretary(transport, run.id), { code });
    assert.equal(attempts, code === "unavailable" ? 2 : 1);
  }
});

test("a missing acknowledgement retains the ID and waiting never triggers a decision", async () => {
  const state = (state: string) => reader(async () => ({ ...result, run: { ...run, state } }));
  await assert.rejects(followSecretary(state("running"), run.id, 1), /same run ID: original/);
  assert.equal((await followSecretary(state("waiting"), run.id)).run.state, "waiting");
  await assert.rejects(
    followSecretary(
      reader(async () => result),
      "other",
    ),
    /Different run/,
  );
});

test("only a confirmed save resolves repeated input corrections for its destination", () => {
  const bad = { capability: file.capability, call: "first", outcome: "failed", issue: { code: "invalid_input" } };
  const again = { ...bad, call: "next", corrects: bad.call };
  const saved = { ...file, corrects: again.call };
  const check = (steps: SecretaryStep[]) =>
    verifySecretaryOutputs({ ...result, run: { ...run, steps } }, ["saved"]).passed;
  assert.equal(check([bad, again, saved]), true);
  assert.equal(check([bad, again, file]), false);
  assert.equal(check([{ ...bad, issue: { code: "unavailable" } }, again, saved]), false);
});

test("lost events, incomplete tasks and incorrect contents cannot pass delivery checks", async () => {
  const expired = { run, events: [] };
  assert.equal(verifySecretaryOutputs(expired, ["saved"]).eventsAvailable, false);
  assert.equal(secretaryMetrics(expired).modelCalls, undefined);
  const partial = { ...result, run: { ...run, steps: [file, { ...file, call: "other", outcome: "failed" }] } };
  assert.equal(verifySecretaryOutputs(partial, ["saved"]).passed, false);
  const transport = reader(async () => ({ run: { ...run, verified: ["saved"], taskOutcome: "success", missing: [] } }));
  const check = [{ kind: "sheet" }];
  assert.equal((await checkSecretaryDelivery(transport, result, check, async () => false)).passed, false);
  assert.equal(
    (await checkSecretaryDelivery(transport, result, [...check, { kind: "doc" }], async () => true)).passed,
    false,
  );
  assert.equal((await checkSecretaryDelivery(transport, result, check, async () => true)).passed, true);
});

test("a selected editor must agree across discovery and the paged schema before a call", async () => {
  const name = "office_base_read";
  const match = { name, effect: "none", targetKinds: ["base"] };
  const transport = (kind: string) => ({
    ...reader(async () => assert.fail("Discovery must not invoke a tool")),
    async agent(tool: string, args: object) {
      if (tool === "find_workspace_tools") {
        assert.deepEqual(args, { query: name, targetKind: "base" });
        return { tools: [match] };
      }
      assert.equal(tool, "describe_workspace_tool");
      const data = JSON.stringify({ ...match, inputSchema: {}, targetKinds: [kind] });
      return (args as { offset: number }).offset === 0
        ? { items: [data.slice(0, 10)], next: 1 }
        : { items: [data.slice(10)] };
    },
  });
  assert.equal((await discoverOperation(transport("base"), name, "base")).name, name);
  await assert.rejects(discoverOperation(transport("sheet"), name, "base"), /does not support base/);
});
