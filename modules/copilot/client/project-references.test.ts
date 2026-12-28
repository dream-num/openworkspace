import assert from "node:assert/strict";
import { test } from "node:test";
import { projectAlertKinds } from "@open-workspace/copilot-contracts";
import en from "./messages.ts";
import zh from "./messages.zh-CN.ts";
import { references, selections, serializePrompt, starterProjects } from "./project-references.ts";

test("every project risk has matching date and title placeholders in both languages", () => {
  for (const kind of projectAlertKinds) {
    const key = `copilot.projectAlert.${kind}` as const;
    assert.ok(en[key] && zh[key], key);
    assert.deepEqual(en[key].match(/\{\w+\}/g)?.sort(), zh[key].match(/\{\w+\}/g)?.sort(), key);
  }
});

test("a project pick binds its id, including duplicate names and repeated mentions", () => {
  const a = { id: "a", title: "Client A", linkedSince: 123 };
  const b = { id: "b", title: a.title };
  const { text, tokens } = starterProjects([a, b, a], "compare");
  const draft = serializePrompt(text, tokens);
  const selected = selections(draft.refs, draft.text);
  assert.equal(selected.length, 2);
  assert.equal(selected[0].linkedSince, 123);
  assert.deepEqual(
    references(selected).map((r) => r.projectId),
    ["a", "b", "a"],
  );
  assert.deepEqual(serializePrompt("@Client A", []).refs, []);
});

test("editor mentions are plain names and keep following project spans aligned", () => {
  const text = "@智能表格 @采购 清点库存";
  const draft = serializePrompt(text, [
    { kind: "app", app: "base", start: 0, end: 6 },
    { kind: "project", projectId: "purchase", start: 6, end: 10 },
  ]);
  assert.equal(draft.text, "智能表格 @采购 清点库存");
  assert.equal(draft.refs.length, 1);
  const [ref] = draft.refs;
  assert.equal(draft.text.slice(ref.start, ref.end), "@采购");
});

test("skill and project chips count UTF-16 offsets after insertion, boundary repair and trimming", () => {
  const text = "  \u{1f5c2}@Plan and@Plan now";
  const result = serializePrompt(text, [
    { kind: "skill", start: 4, end: 10 },
    { kind: "project", projectId: "project", start: 13, end: 19 },
  ]);
  assert.equal(result.text, "  \u{1f5c2} @Plan and @Plan now");
  const [ref] = references(selections(result.refs, result.text));
  assert.equal(ref.start, result.text.trim().lastIndexOf("@"));
  assert.equal(result.text.trim().slice(ref.start, ref.end), "@Plan");
});
