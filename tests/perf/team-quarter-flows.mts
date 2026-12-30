import assert from "node:assert/strict";
import type { TestContext } from "node:test";
import type { Scenario } from "./team-quarter-scenarios.mts";
import type { teamWorkspace } from "./team-workspace.mts";

// A saved route is inert. This separate human action is part of the
// follow-up task only, never part of the recommendation decision.
export function approvedUses(t: TestContext, { call, team }: Awaited<ReturnType<typeof teamWorkspace>>) {
  const ids = new Map<number, string>();
  async function prepare(user: number, proposal: string) {
    const who = team[user];
    const { flowId: id } = await call("models.learning.proposals.decide", { id: proposal, decision: "accept" }, who);
    const flow = await call("automation.flow.get", { id }, who);
    assert.ok(!flow.enabled && !flow.definition.schedule);
    await call("automation.flow.turnon", { id, revision: flow.draftRevision }, who);
    ids.set(user, id);
  }
  async function run(s: Scenario, date: number) {
    const who = team[s.user];
    const flow = ids.get(s.user);
    if (!flow) return { started: false, applied: false };
    const both = date === 28;
    const values = { cost: s.threshold + 1, risk: both ? "high" : "normal" };
    const { run } = await call("automation.flow.run", { id: flow, mode: "live", input: { values } }, who);
    const read = () => call("automation.run.get", { id: run }, who);
    await t.waitFor(async () => assert.ok(["done", "failed", "cancelled"].includes((await read()).state)), {
      interval: 100,
      timeout: 90000,
    });
    const r = await read();
    if (r.state !== "done" || r.answer?.status !== "pending")
      return { started: r.state !== "cancelled", applied: false };
    const { id } = r.answer;
    const lead = 10 * ((s.department + 1) % 5);
    const reviewers = both ? [6, 9, 8, 4] : [6, 8, 9];
    const decline = both && s.user % 7 === s.month;
    const current = () => call("approvals.request.get", { id }, who);
    for (const [j, role] of reviewers.entries()) {
      const request = await current();
      assert.equal(request.status, "pending");
      const step = request.steps.find((i: { status: string }) => i.status === "active");
      await call(
        "approvals.request.decide",
        { id, stepId: step.id, decision: decline && role === 4 ? "declined" : "approved" },
        team[lead + role],
      );
      if (j === 1)
        assert.ok(
          (await current()).steps.some(
            (i: { id: string; status: string }) => i.id === step.id && i.status === "active",
          ),
        );
    }
    assert.equal((await current()).status, decline ? "declined" : "approved");
    if (decline) return { started: true, applied: false, declined: true };
    const item = await call(
      "todos.item.create",
      { title: "Release equipment", source: { type: "approvals.request", id } },
      who,
    );
    const done = await call("todos.item.complete", { item: item.id }, who);
    return { started: true, applied: done.item.state === "done" && done.item.source?.id === id };
  }
  return { prepare, run };
}

export async function prepareTemplates(
  w: Awaited<ReturnType<typeof teamWorkspace>>,
  scenarios: Scenario[],
  departments: { id: string }[],
) {
  const { call, names } = w;
  const templates: string[] = [];
  for (const d of departments.keys()) {
    const s = scenarios.find((x) => x.department === d)!;
    const step = (id: string, ...reviewers: number[]) => ({
      kind: "step",
      id,
      label: id,
      mode: reviewers.length > 1 ? "all" : "any_one",
      target: { kind: "users", userIds: reviewers.map((i) => names[i]) },
    });
    const conditions = [
      { kind: "leaf", field: "cost", op: "gt", value: s.threshold },
      { kind: "leaf", field: "risk", op: "eq", value: "high" },
    ];
    const offset = 10 * ((d + 1) % 5);
    const { id } = await call("approvals.template.create", {
      name: s.policy,
      publish: true,
      scopeDepartmentId: departments[d].id,
      formSchema: {
        fields: [
          { id: "cost", type: "number", label: "Total", required: true },
          { id: "risk", type: "single_select", label: "Risk", required: true, options: ["normal", "high"] },
        ],
        amountFieldId: "cost",
      },
      chainSpec: {
        nodes: [
          step("lead", offset + 6),
          {
            kind: "branch",
            id: "riskCheck",
            branches: [
              {
                id: "both",
                label: "Escalate",
                when: { kind: "and", conditions },
                steps: [step("joint", offset + 8, offset + 9), step("director", offset + 4)],
              },
              {
                id: "one",
                label: "Check",
                when: { kind: "or", conditions },
                steps: [step("pair", offset + 8, offset + 9)],
              },
            ],
            defaultSteps: [],
          },
        ],
      },
    });
    templates.push(id);
  }
  return templates;
}
