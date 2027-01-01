import assert from "node:assert/strict";
import { test } from "node:test";
import { connectorArgumentFindings } from "./connector-arguments.ts";

test("connector arguments check nested literals before activation, then resolved values before sending", () => {
  const schema = {
    type: "object",
    required: ["method", "number"],
    additionalProperties: false,
    properties: {
      method: { type: "string", enum: ["get", "comments"] },
      number: { type: "integer", minimum: 1 },
      files: {
        type: "array",
        items: { type: "object", required: ["path/encoded~"], properties: { content: { type: "string" } } },
      },
    },
  };
  const variable = "${ $workflow.input.issue.number }";
  const args = { method: "get", number: variable };
  assert.deepEqual(connectorArgumentFindings(schema, args, "draft"), []);
  assert.equal(connectorArgumentFindings(schema, args, "run")[0].path, "/arguments/number");
  assert.deepEqual(connectorArgumentFindings(schema, { ...args, number: 1 }, "run"), []);
  assert.deepEqual(
    connectorArgumentFindings(schema, { method: "delete", number: 0, extra: 5, files: [{ content: "" }] }, "draft").map(
      (error) => [error.path, error.code],
    ),
    [
      ["/arguments/method", "input_invalid"],
      ["/arguments/number", "input_invalid"],
      ["/arguments/extra", "input_unknown"],
      ["/arguments/files/0/path~1encoded~0", "input_missing"],
    ],
  );
  assert.deepEqual(connectorArgumentFindings(schema, variable, "draft"), []);
  assert.equal(connectorArgumentFindings(schema, {}, "draft").length, 2);
  assert.deepEqual(connectorArgumentFindings({ pattern: "(", type: ["string", "null"] }, null, "run"), []);
  assert.deepEqual(connectorArgumentFindings({ minLength: 1, maxLength: 1 }, "🚀", "run"), []);
  assert.equal(connectorArgumentFindings({ const: "get" }, "put", "run")[0].code, "input_invalid");
  assert.equal(connectorArgumentFindings({ minItems: 1 }, [], "run")[0].code, "input_invalid");
});
