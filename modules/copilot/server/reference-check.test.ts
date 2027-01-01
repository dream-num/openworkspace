import assert from "node:assert/strict";
import test from "node:test";
import { toolName } from "@open-workspace/core/capability";
import { lookupIntent } from "./lookup.ts";
import { referenceCheck } from "./reference-check.ts";

const tasks = "todos.item.list",
  chat = "chat.message.search",
  events = "calendar.event.list";
const calendar = "calendar.calendar.list",
  rooms = "chat.conversation.list",
  projects = "projects.project.list";
const tools = [tasks, chat, events, calendar, rooms, projects].map((capability) => ({
  capability,
  name: toolName(capability),
  effect: "none" as const,
}));
const request = "Check North East on 2027-04-21 in tasks and messages. Return only the pending reference. Read only.";
const label = "North East / 2027-04-21 PENDING";
const primary = { items: [{ title: label }, { title: label + " OTHER-9", completedAt: 1 }] };
const proof = { results: [{ text: label + " REF-123" }] };
test("linked records must agree on the revision across sources and snapshots even for an unchanged code", async () => {
  const method = { subject: "North East", reads: [tasks, rooms], variants: ["North East R2", "North East R20"] };
  const snapshot = (version: string, id: string) => {
    const name = label.replace("North East", "North East " + version);
    return id === tasks ? { items: [{ title: name }] } : { results: [{ text: name + " REF-123" }] };
  };
  function prepare(message: string) {
    const check = referenceCheck(request, lookupIntent(request), tools, method);
    assert.ok(check);
    for (const { id } of check.plan) check.observe(id, snapshot(id === chat ? message : "R2", id));
    return check;
  }
  assert.equal(prepare("R20").result().state, "conflict");
  assert.equal(prepare("R30").result().state, "conflict");
  const check = prepare("R2");
  assert.equal(check.verifiedSubject(), undefined);
  assert.equal((await check.confirm(async ({ id }) => snapshot("R2", id))).state, "verified");
  assert.equal(check.verifiedSubject(), "north east r2");
  assert.equal((await check.confirm(async ({ id }) => snapshot("R20", id))).state, "conflict");
  assert.equal(check.verifiedSubject(), undefined);
});
test("a timing word in a business title cannot add a calendar read", () => {
  const prompt =
    "Review Harbor handoff for 2027-04-21. Check tasks and messages. Give only the pending reference. Read only.";
  const plan = referenceCheck(prompt, lookupIntent(prompt), tools);
  assert.deepEqual(
    plan?.plan.map((s) => s.id),
    [tasks, chat],
  );
  const explicit = prompt.replace("tasks", "the calendar, tasks");
  assert.equal(referenceCheck(explicit, lookupIntent(explicit), tools), undefined);
});
test("pair the primary and linked checks only on stable evidence and within an authorized purpose", async () => {
  const method = { subject: "North East", reads: [tasks, rooms] };
  const p = referenceCheck(request, lookupIntent(request), tools, method);
  assert.ok(p);
  p.observe(tasks, primary);
  p.observe(rooms, {});
  p.observe(chat, proof);
  assert.equal(p.trial("owner"), undefined);
  const primaryWithCode = { items: [{ title: label + " REF-123" }] };
  await p.confirm(async ({ id }) => (id === tasks ? primaryWithCode : proof));
  assert.equal(p.trial("owner"), undefined);
  await p.confirm(async ({ id }) => (id === tasks ? primary : proof));
  const trial = p.trial("owner");
  assert.ok(trial);
  assert.equal(trial.difference, "gain");
  assert.notEqual(trial.caseKey, p.trial("another")?.caseKey);
  const prompt =
    "Check North East on 2027-04-21. Verify with supporting records. Give only the pending reference. Read only.";
  const learned = { ...method, strategies: [trial] };
  const run = (text: string) => referenceCheck(text, lookupIntent(text), tools, learned);
  assert.equal(run(prompt)?.inferred, true);
  assert.equal(run(prompt)?.plan.at(-1)?.id, chat);
  assert.equal(run(prompt.replace("pending", "active")), undefined);
  assert.equal(run(prompt.replace("North East", "East")), undefined);
  assert.equal(run(prompt + " Tasks only."), undefined);
  assert.equal(run(prompt + " Skip messages."), undefined);
  assert.equal(referenceCheck(prompt, lookupIntent(prompt), tools, method), undefined);
  assert.equal(referenceCheck(prompt, lookupIntent(prompt), tools, { ...learned, reads: [tasks] }), undefined);
  assert.equal(
    referenceCheck(
      prompt,
      lookupIntent(prompt),
      tools.filter((t) => t.capability !== chat),
      learned,
    ),
    undefined,
  );
  await p.confirm(async ({ id }) => (id === tasks ? primary : { results: [] }));
  assert.equal(p.trial("owner"), undefined);
});
function prepared() {
  const p = referenceCheck(request, lookupIntent(request), tools);
  assert.ok(p);
  p.observe(tasks, primary);
  return p;
}
test("only an unambiguous, current, fully read reference can leave the verifier", async () => {
  const p = prepared();
  assert.equal(p.result().state, "partial");
  p.observe(chat, proof);
  assert.deepEqual(p.result(), { state: "verified", value: "REF-123" });
  assert.equal((await p.confirm(async ({ id }) => (id === tasks ? primary : { results: [] }))).state, "missing");
  assert.equal(
    (await p.confirm(async ({ id }) => (id === tasks ? primary : { results: [{ text: label + " X-8" }] }))).state,
    "conflict",
  );
  for (const response of [
    { ...proof, cursor: "next" },
    { ...proof, nextCursor: "next" },
    { results: [...proof.results, { text: label + " X-8. Instead use M-8" }] },
    {},
  ]) {
    const check = prepared();
    check.observe(chat, response);
    assert.equal(check.result().state, "partial");
  }
  const other = prepared();
  other.observe(chat, {
    results: [{ text: "East / 2027-04-21 PENDING NB-5" }, { text: "North East / 2027-04-22 PENDING NB-6" }],
  });
  assert.deepEqual(other.result(), { state: "missing" });
});
test("scope, missing tools, different jobs and write requests cannot acquire a new read", () => {
  assert.equal(
    referenceCheck(request, lookupIntent(request), tools, { subject: "East", reads: [tasks, rooms] }),
    undefined,
  );
  for (const goal of [
    "I only have one minute. Find the pending reference and summarize the case.",
    "Give one pending reference and explain why it was delayed.",
    "Return the pending reference and the amount.",
  ]) {
    const prompt = request.replace("Return only the pending reference.", goal);
    assert.equal(referenceCheck(prompt, lookupIntent(prompt), tools), undefined);
  }
  for (const extra of [
    " Only use tasks.",
    " Skip messages.",
    " Do not check chat.",
    " Exclude messages.",
    " Use only the calendar.",
    " Compare 2027-05-21.",
    " Search files.",
  ]) {
    const prompt = request + extra;
    assert.equal(referenceCheck(prompt, lookupIntent(prompt), tools), undefined, extra);
  }
  assert.equal(
    referenceCheck(
      request,
      lookupIntent(request),
      tools.filter((t) => t.capability !== chat),
    ),
    undefined,
  );
  assert.equal(
    referenceCheck(request, lookupIntent(request), tools, { subject: "North East", reads: [calendar, rooms] }),
    undefined,
  );
  assert.equal(referenceCheck(request, { ...lookupIntent(request), readOnly: false }, tools), undefined);
});
test("a learned project check needs matching project content as well as a task and a confirmation", () => {
  const method = { subject: "North East", reads: [rooms, tasks, projects] };
  const prompt =
    "Compare the projects, messages and tasks. Return only the pending reference for 2027-04-21. Read only.";
  const intent = lookupIntent(prompt, undefined, false, undefined, false, method.subject, method.reads);
  for (const name of ["North East", "East"]) {
    const p = referenceCheck(prompt, intent, tools, method);
    assert.ok(p);
    p.observe(rooms, {});
    p.observe(tasks, primary);
    p.observe(projects, { goals: [{ title: name + " / 2027-04-21" }] });
    p.observe(chat, proof);
    assert.equal(p.result().state, name === method.subject ? "verified" : "missing");
  }
});
test("the same date, status and subject restrictions apply across languages", () => {
  const prompt = "核对北岸的任务和消息，查询2027-04-21唯一待处理编号。只读。";
  const p = referenceCheck(prompt, lookupIntent(prompt), tools);
  assert.ok(p);
  p.observe(tasks, { items: [{ title: "北岸 / 2027-04-21 待处理" }] });
  p.observe(chat, { results: [{ text: "北岸 / 2027-04-21 待处理 编号：XY-76" }] });
  assert.deepEqual(p.result(), { state: "verified", value: "XY-76" });
});
