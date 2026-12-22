import assert from "node:assert/strict";
import { test } from "node:test";
import { SECRETARY_TASK } from "@open-workspace/chat-contracts";
import { secretaryReplyPreview } from "./secretary.ts";

test("an agent's Chat activity requires its full private review, including the choices (AGP-031)", () => {
  const action = SECRETARY_TASK;
  const text = "Choose a date";
  const preview = "Choose a date\n1. Monday\n2. Wednesday";
  assert.equal(secretaryReplyPreview({ input: { text } }), undefined);
  assert.equal(secretaryReplyPreview({ action }), null);
  assert.equal(secretaryReplyPreview({ action, input: { text } }), text);
  for (const kind of ["poll", "survey"]) {
    const input = { [kind]: {}, text };
    assert.equal(secretaryReplyPreview({ action, input }), null);
    assert.equal(secretaryReplyPreview({ action, input: { ...input, preview } }), preview);
  }
});
