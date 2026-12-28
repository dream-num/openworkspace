import assert from "node:assert/strict";
import { test } from "node:test";
import { readSequence } from "@open-workspace/automation-contracts/tree";
import type { ApprovalRoutePreview } from "@open-workspace/core/approvals";
import { terminalPaths } from "./terminal-paths.ts";

test("named exits keep their task pointers and a changed policy invalidates a parallel preview", () => {
  const args = { templateId: "purchase", formValues: "${ $workflow.input.values }" };
  const when =
    "${ $context.route.templateVersion == 2 and $workflow.input.values.cost > 75 and " +
    '$workflow.input.values.risk == "new and urgent" and $context.route.steps[0].mode == "all" and ' +
    "($context.route.steps[0].approvers | length) == 2 }";
  const nodes = readSequence(
    [
      { route: { call: "approvals.request.preview:1@default", with: args } },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { choose: { switch: [{ pair: { when, then: "send" } }, { other: { then: "review" } }] } },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { review: { set: { needsReview: true }, then: "exit" } },
      {
        send: {
          call: "approvals.request.create:1@default",
          with: { ...args, requireHumanReview: true, expectedTemplateVersion: 2 },
          // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
          then: "exit",
        },
      },
    ],
    "/do",
  );
  const paths = terminalPaths(nodes, nodes[1].pointer);
  assert.ok(paths);
  assert.deepEqual(
    paths.map((p) => p.target.pointer),
    ["/do/3/send", "/do/2/review"],
  );
  const example = paths[0].approval;
  assert.ok(example);
  assert.deepEqual({ ...example.formValues }, { cost: 76, risk: "new and urgent" });
  assert.deepEqual(example.stages, [{ mode: "all", count: 2 }]);
  const preview: ApprovalRoutePreview = {
    templateId: "purchase",
    templateVersion: 2,
    templateName: "Purchasing",
    computedValues: {},
    blockingErrors: [],
    warnings: [],
    copyTo: [],
    steps: [
      {
        stepOrder: 0,
        stepSpecId: "pair",
        mode: "all",
        label: "Review",
        target: { kind: "users", userIds: ["a", "b"] },
        approvers: [
          { userId: "a", name: "Ann" },
          { userId: "b", name: "Bob" },
        ],
      },
    ],
  };
  assert.equal(example.matches(preview), true);
  assert.equal(example.matches({ ...preview, templateVersion: 3 }), false);
  assert.equal(example.matches({ ...preview, steps: [{ ...preview.steps[0], approvers: [] }] }), false);
  assert.equal(paths[1].review, true);
  // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
  nodes[3].task.then = "continue";
  assert.equal(terminalPaths(nodes, nodes[1].pointer), undefined);
});
