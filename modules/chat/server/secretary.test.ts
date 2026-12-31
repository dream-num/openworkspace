import assert from "node:assert/strict";
import { test } from "node:test";
import { matchesPostText, SECRETARY_TASK } from "@open-workspace/chat-contracts";
import { parsePost, preparePost, publishedPost, wantsPost } from "./secretary-post.ts";
import { asksForCredential, secretaryReplyPreview } from "./secretary.ts";

test("private follow-ups avoid asking for credentials in text or form fields", () => {
  assert.ok(asksForCredential("请问仓库门禁口令是什么？"));
  assert.ok(asksForCredential("Please paste your API key."));
  assert.ok(asksForCredential("Complete this form.", '{"label":"Password","type":"text"}'));
  assert.ok(!asksForCredential("Which password reset method should I describe?"));
  assert.ok(!asksForCredential("请提供冷链签收码。"));
});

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

test("only an explicit rich post uses the workspace resources supplied to the model", () => {
  assert.ok(wantsPost("Draft an invitation card"));
  assert.ok(wantsPost("请写一张图文邀请卡片"));
  assert.equal(wantsPost("Summarize this"), false);
  const resources = ["https://example.test/#/sites/walk", "https://example.test/#/forms/signup"];
  const value = {
    title: "Lake walk",
    lead: "Join us",
    points: [{ label: "Meet", detail: "East gate" }],
    resources: [1, 0, 1],
  };
  const draft = preparePost({ ...value, image: "https://other.example.test/", action: "approve" }, resources);
  assert.ok(draft);
  assert.deepEqual(parsePost(JSON.stringify(value), resources), draft);
  assert.equal(parsePost('{"title":', resources), undefined);
  assert.equal(parsePost("[]", resources), undefined);
  const links = [{ url: resources[1] }, { url: resources[0] }];
  assert.equal(matchesPostText(draft.post, draft.text, links), true);
  assert.equal(matchesPostText(draft.post, draft.text, undefined), false);
  assert.equal(matchesPostText(draft.post, draft.text, links.slice(0, 1)), false);
  assert.equal(matchesPostText(draft.post, draft.text, [links[0], {}]), false);
  assert.equal(matchesPostText(draft.post, draft.text, [links[1], links[0]]), false);
  assert.deepEqual(publishedPost(draft.post, draft.text, links), draft.post);
  assert.equal(publishedPost(draft.post, draft.text, []), undefined);
  assert.equal(publishedPost(draft.post, draft.text + "\nHidden text", links), undefined);
  assert.deepEqual(draft?.post, { version: 1, title: value.title, lead: value.lead, points: value.points });
  assert.equal(draft?.text, "Lake walk\nJoin us\n- Meet · East gate\n" + resources[1] + "\n" + resources[0]);
  assert.equal(preparePost({ ...value, resources: [] }, [])?.text, "Lake walk\nJoin us\n- Meet · East gate");
  for (const change of [
    { resources: [0, 9] },
    { resources: ["0"] },
    { resources: [-1] },
    { title: " ".repeat(5) },
    { lead: "https://other.example.test" },
    { title: "<a>test</a>" },
    { points: [] },
    { points: [null] },
    { points: Array(7).fill(value.points[0]) },
    { points: [{ label: "Meet", detail: "First\nSecond" }] },
  ])
    assert.equal(preparePost({ ...value, ...change }, resources), undefined);
});
