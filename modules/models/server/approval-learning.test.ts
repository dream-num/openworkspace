import assert from "node:assert/strict";
import { test } from "node:test";
import type { ApprovalRequestDetail, ApprovalStepView } from "@open-workspace/core/approvals";
import { approvalBand, approvalOutcome, observedRoute, reviewPaths } from "./approval-learning.ts";

function sample(cost: number, date: number, extra: boolean): ApprovalRequestDetail {
  const id = "request-" + date;
  const steps = (extra ? ["manager", "director"] : ["manager"]).map((userId, i): ApprovalStepView => ({
    id: id + "-" + i,
    requestId: id,
    label: userId,
    mode: "any_one",
    status: "approved",
    stepOrder: i,
    targetSpec: i ? { kind: "users", userIds: [userId] } : { kind: "manager" },
    assignedUsers: [{ userId, name: userId }],
    activeAt: date,
    dueAt: null,
    remindedAt: null,
    escalatedAt: null,
    ap3RequestId: null,
    decisions: [{ userId, decision: "approved", decidedAt: date }],
  }));
  return {
    id,
    workspaceId: "default",
    templateId: "supplies",
    templateVersion: 1,
    templateName: "Supplies",
    subjectKind: "template",
    subjectRefId: null,
    title: "Purchase",
    requesterId: "ada",
    requesterName: "Ada",
    requesterDepartmentId: "team",
    status: "approved",
    formValues: { cost, note: "Private reason" },
    formSchema: { amountFieldId: "cost", fields: [{ id: "cost", type: "number", label: "Cost", required: true }] },
    steps,
    currentStepIndex: steps.length - 1,
    attachments: [],
    copyTo: [],
    comments: [],
    resubmissionCount: 0,
    canDecide: false,
    canReturn: false,
    canWithdraw: false,
    canResubmit: false,
    canAddApprover: false,
    canComment: false,
    createdAt: date,
    updatedAt: date,
    completedAt: date,
  };
}

const records = () => [sample(40, 1, false), sample(50, 2, false), sample(51, 3, true), sample(70, 4, true)];
const infer = (rows: ApprovalRequestDetail[]) => observedRoute(rows, "ada", String);

test("closed choices need complete evidence and a unanimous stage requires distinct authorized votes", () => {
  const rows = [...records(), ...records()].map((row, index) => {
    row.id = "example-" + index;
    row.formSchema!.fields.push({
      id: "risk",
      type: "single_select",
      label: "Risk",
      required: true,
      options: ["normal", "high"],
    });
    row.formValues.risk = index < 4 ? "normal" : "high";
    if (index >= 4) {
      const first = row.steps[0];
      first.mode = "all";
      first.assignedUsers.push({ userId: "finance", name: "Finance" });
      first.decisions.push({ userId: "finance", decision: "approved", decidedAt: row.createdAt });
    }
    return row;
  });
  assert.deepEqual(
    infer(rows)?.bands.map((b) => [b.when?.risk, b.stages[0].unanimous]),
    [
      ["normal", undefined],
      ["normal", undefined],
      ["high", 2],
      ["high", 2],
    ],
  );
  assert.equal(infer(rows.slice(0, 4)), undefined);
  const route = infer(rows)!;
  assert.equal(approvalBand(route, { risk: "normal", cost: 51 }), route.bands[1]);
  assert.equal(approvalBand(route, { risk: "high", cost: 50 }), route.bands[2]);
  assert.equal(approvalBand(route, { risk: "high", cost: 51 }), route.bands[3]);
  for (const values of [
    { cost: 51 },
    { risk: "other", cost: 51 },
    { risk: "normal", cost: -1 },
    { risk: "high", cost: 50.5 },
    { risk: "high", cost: "50" },
  ])
    assert.equal(approvalBand(route, values), undefined);
  assert.doesNotMatch(JSON.stringify(infer(rows)), /finance|Private reason/);
  assert.deepEqual(reviewPaths(infer(rows)!).slice(-2), [
    "risk = high ∧ cost ≤ 50 → manager (2/2)",
    "risk = high ∧ cost > 50 → manager (2/2) → users",
  ]);
  rows[4].steps[0].decisions[1].userId = "manager";
  assert.equal(infer(rows), undefined);
  rows[4].steps[0].decisions.pop();
  assert.equal(infer(rows), undefined);
});

test("a finished route without retained values still needs evidence of a submission", () => {
  const route = infer(records())!;
  const outcome = (...names: string[]) =>
    approvalOutcome(
      names.map((name) => ({ name, state: "done" })),
      route,
    );
  assert.equal(outcome("route", "choose", "review"), "review");
  assert.equal(outcome("route", "choose", "submit_1"), "submitted");
  assert.equal(outcome("route", "choose", "submit_4"), "unverified");
  assert.equal(outcome("route", "choose"), "unverified");
  assert.equal(outcome("submit_1"), "unverified");
});

test("a learned boundary requires adjacent, distinct and consistent observations in the same scope", () => {
  const learned = infer(records().reverse());
  assert.deepEqual(
    learned?.bands.map((b) => [b.upper, b.stages.length]),
    [
      [50, 1],
      [Number.MAX_SAFE_INTEGER, 2],
    ],
  );
  assert.doesNotMatch(JSON.stringify(learned), /director|Private reason|request-|ada/);
  for (const cost of [49, 50, 51.5, 52]) {
    const rows = records();
    rows[2].formValues.cost = cost;
    assert.equal(infer(rows), undefined);
  }
  for (const changes of [
    { createdAt: 1 },
    { id: "request-1" },
    { templateVersion: 2 },
    { requesterDepartmentId: "other" },
    { resubmissionCount: 1 },
    { requesterId: "other" },
    { completedAt: null },
  ]) {
    const rows = records();
    Object.assign(rows[1], changes);
    assert.equal(infer(rows), undefined);
  }
});

test("a missing, delegated or automated vote cannot train a human approval gate", () => {
  for (const change of [
    (step: ApprovalStepView) => {
      step.decisions = [];
    },
    (step: ApprovalStepView) => {
      step.decisions[0].onBehalfOfUserId = "director";
    },
    (step: ApprovalStepView) => {
      step.decisions[0].userId = "ada";
    },
    (step: ApprovalStepView) => {
      step.decisions[0].decidedByAgent = { id: "a", name: "A", delegationId: "d" };
    },
    (step: ApprovalStepView) => {
      step.status = "auto_passed";
    },
    (step: ApprovalStepView) => {
      step.escalatedAt = 1;
    },
  ]) {
    const rows = records();
    change(rows[3].steps[1]);
    assert.equal(infer(rows), undefined);
  }
});
