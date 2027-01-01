import assert from "node:assert/strict";
import { test } from "node:test";
import type { UsableOperation } from "@open-workspace/automation-contracts/connectors";
import { payloadSchemaProblem, startsOnIncomingWebhook } from "@open-workspace/automation-contracts/incoming-webhooks";
import { starterVariables } from "@open-workspace/automation-contracts/tree";
import { githubStarter, githubStarters, startWithGithub } from "./github-starters.ts";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import { fieldTerms, operationId, operationInput, schemaFields } from "./operation-fields.ts";

test("flow operations follow the runner or bind an explicitly named account, never a private grant", () => {
  const operation: UsableOperation = {
    connector: "sales",
    connectorName: "Sales",
    connection: "private",
    authorization: "fixture",
    operation: "get_record",
    kind: "personal",
    reads: true,
    input: {},
  };
  assert.deepEqual(operationInput(operation), { connector: "sales", operation: "get_record" });
  const shared = operationInput({ ...operation, kind: "organization", connection: "shared" });
  assert.deepEqual(shared, { connector: "sales", operation: "get_record", connection: "shared" });
  assert.notEqual(operationId(operationInput(operation)), operationId(shared));
  assert.equal(operationId(shared), operationId({ ...shared, arguments: { id: "record" } }));
});

test("searchable input fields retain declared choices, required fields and nested arrays", () => {
  const schema = {
    properties: {
      method: { type: "string", enum: ["get", "get_reviews"] },
      files: {
        type: "array",
        items: { properties: { path: { type: "string", description: "Filename" } }, required: ["path"] },
      },
    },
  };
  assert.ok(fieldTerms(schema).includes("get_reviews"));
  assert.ok(fieldTerms(schema).includes("Filename"));
  assert.ok(schemaFields(schema).some((field) => field.path === "files[].path" && field.required));
});

test("GitHub webhook templates offer signed payload fields to the variable picker without subscribing", () => {
  for (const preset of githubStarters) {
    assert.ok(english[preset.label]);
    assert.ok(chinese[preset.label]);
    assert.equal(payloadSchemaProblem(preset.schema), undefined);
    const flow = startWithGithub(
      {
        document: { dsl: "1.0.0", name: "test", namespace: "default", version: "1.0.0" },
        schedule: { cron: "0 9 * * *" },
        do: [],
      },
      preset,
    );
    assert.equal(startsOnIncomingWebhook(flow), true);
    assert.equal(flow.schedule, undefined);
    assert.equal(githubStarter(flow)?.id, preset.id);
    const paths = new Set(starterVariables(flow).map((v) => v.reference.path.join(".")));
    assert.ok(paths.has("input.repository.owner.login"));
    assert.ok(paths.has("input.repository.name"));
    if (preset.id === "github:issues.opened") assert.ok(paths.has("input.issue.number"));
    if (preset.id === "github:pull_request.opened") assert.ok(paths.has("input.pull_request.number"));
    if (preset.id === "github:push") assert.ok(paths.has("input.ref"));
  }
});
