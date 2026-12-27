import assert from "node:assert/strict";
import { test, type TestContext } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { RequestState } from "@open-workspace/core/request";
import { DEVICE_ACT, DEVICE_RULE, deviceChanged, type DeviceBind, type DeviceSaid, type DeviceWorkAnswer } from "@open-workspace/copilot-contracts";
import type { AgentHooks, AgentTool } from "./agent.ts";
import { createDevices, deviceSettings, type DevicePlace } from "./devices.ts";
import { memoryCopilot } from "./memory.ts";

/* What the tests over HTTP (apps/api/src/devices.test.ts) cannot wait for or bring about. */

const grace: ExecutionContext = {
  workspace: "test", role: "member", actor: { kind: "person", id: "grace", name: "Grace" }, scopes: ["read", "write"], channel: "http", requestId: "r1", correlationId: "copilot.run:one",
};
const codex: DeviceBind = { device: "mac-1", deviceName: "Study", agent: "codex", changes: true, outside: true, handover: true, models: [{ id: "deep-2", name: "Deep 2", preset: true }] };

async function setup(t: TestContext, more: { place?: boolean; handoverWait?: number } = {}) {
  const repository = memoryCopilot();
  let at = 1_000_000;
  let rule = ["full", "everyone", "changes", "outside", "remote", "agent:codex"];
  let standing: RequestState = "waiting";
  const published: string[] = [], acts: ExecutionContext[] = [], notified: object[] = [], shown: Parameters<AgentHooks["event"]>[0][] = [];
  const act: AgentTool = { name: "act", capability: DEVICE_ACT, description: "", input: {}, effect: "external", execute: async () => ({ text: "", isError: false }) };
  const place: DevicePlace = { tools: [], act, hooks: { event: event => { shown.push(event); }, before: async () => ({ allow: true }), after: async () => undefined } };
  const devices = createDevices({
    repository, now: () => at, handoverWait: more.handoverWait, agent: async () => ({ id: "agent-1" }),
    configuration: { value: async (key: string) => key === DEVICE_RULE ? rule : [] } as never,
    events: { publish: async (_context: ExecutionContext, type: string) => { published.push(type); } } as never,
    registry: {
      async execute(id, input, context) {
        assert.equal(id, DEVICE_ACT);
        acts.push(context);
        if (standing === "approved") return { allowed: true };
        throw new WorkspaceError("forbidden", "Ask first.", { detail: { resolution: "approve_yourself", request: { id: "request-1", state: "waiting", link: "/#/requests/request-1" } } });
      },
    },
    requests: { standing: async () => ({ state: standing }) },
    notifications: { notify: async (_context: ExecutionContext, notice: object) => { notified.push(notice); } } as never,
    place: () => more.place ? place : undefined,
  });
  t.after(() => devices.close());
  await repository.putAgent({ workspace: "test", person: "grace", id: "agent-1", name: "Iris", persona: "cheerful", face: {} as never, version: 1, createdAt: at, updatedAt: at }, 0);
  const { device, key } = await devices.bind(codex, grace);
  const claim = async () => {
    let task: string | undefined;
    while (!task) { [task] = (await devices.seen({ id: device.id, key }, grace)).tasks; await delay(5); }
    const { work } = await devices.exchange({ id: device.id, key, task }, grace);
    let numbered = 0, after = 0;
    const say = (...said: DeviceSaid[]) => devices.exchange({ id: device.id, key, task, attempt: work!.attempt, after, said: said.map(message => ({ seq: ++numbered, message })) }, grace);
    const hear = async () => {
      for (;;) {
        const answer: DeviceWorkAnswer = await devices.exchange({ id: device.id, key, task, attempt: work!.attempt, after, wait: 1 }, grace);
        assert.ok(!answer.over, "The turn ended.");
        if (answer.told.length) { after = answer.told[0].seq; return answer.told[0].message; }
      }
    };
    return { task, work: work!, say, hear };
  };
  const start = async () => (await devices.turn({ device: device.id, key, prompt: "Hello" }, grace))
    .start({ run: "one", session: "session-1", system: "", history: [], prompt: "Hello", use: "copilot.chat", maxTurns: 5, context: grace }, place);
  return {
    repository, devices, device, key, claim, start, published, acts, notified, shown,
    pass(ms: number) { at += ms; }, allow(next: string[]) { rule = next; }, decide(next: RequestState) { standing = next; },
  };
}

test("the rule is kept in one form, and half a rule is refused", () => {
  const normalize = deviceSettings[0].normalize!;
  assert.deepEqual(normalize([]), []);
  assert.deepEqual([...normalize(["agent:codex", "full", "everyone", "agent:codex"]) as string[]].sort(), ["agent:codex", "everyone", "full"]);
  for (const half of [["full"], ["everyone", "agent:codex"], ["full", "agent:codex"], ["full", "everyone"], ["full", "group:../x", "agent:codex"]]) assert.throws(() => normalize(half), /Name what a program/);
});

test("a computer that is not heard of any more fails its turn, before and after it took it", async (t) => {
  const s = await setup(t);
  const waiting = await s.start();
  await delay(20);
  s.pass(151_000);
  const lost = await waiting.done;
  assert.equal(lost.state, "failed");
  assert.match(lost.error!, /Study could not be reached/);
  assert.deepEqual((await s.devices.list(grace)).devices.map(device => device.online), [false]);
  await assert.rejects(s.devices.turn({ device: s.device.id, prompt: "Hello" }, grace), /offline/);

  const running = await s.start();
  const turn = await s.claim();
  await turn.say({ type: "text", message: "m", delta: "Half an ans" });
  s.pass(151_000);
  const half = await running.done;
  assert.deepEqual([half.state, half.answer], ["failed", "Half an ans"]);
  // It comes back too late: the turn is over and its words change nothing.
  assert.deepEqual(await turn.say({ type: "done", state: "done", answer: "Whole" }), { told: [], over: true });
  assert.equal((await s.repository.deviceTask("test", turn.task))?.state, "failed");
  assert.deepEqual(await s.repository.deviceMessages("test", turn.task, "said", 0, 10), []);
});

test("a turn whose run another process serves is stopped where it is, and no other", async (t) => {
  const { devices, device, start, claim } = await setup(t);
  const run = await start();
  const turn = await claim();
  await devices.stop("test", device.id, "another");
  assert.equal((await turn.say({ type: "text", message: "m", delta: "Still here" })).over, undefined);
  await devices.stop("test", device.id, "one");
  assert.deepEqual(await run.done.then(({ state, answer }) => [state, answer]), ["cancelled", "Still here"]);
  assert.equal((await turn.say({ type: "said", message: "m", text: "Too late" })).over, true);
});

test("a turn stops when the administrator's rule no longer allows the program", async (t) => {
  const s = await setup(t);
  const running = await s.start();
  const turn = await s.claim();
  s.allow([]);
  assert.deepEqual(await turn.say({ type: "text", message: "m", delta: "more" }), { told: [], over: true });
  const stopped = await running.done;
  assert.deepEqual([stopped.state, /does not allow/.test(stopped.error ?? "")], ["failed", true]);
  assert.deepEqual(await s.devices.seen({ id: s.device.id, key: s.key }, grace), { tasks: [], refused: true });
});

test("messages that come twice are taken once, and in their order", async (t) => {
  const s = await setup(t);
  const running = await s.start();
  const turn = await s.claim();
  const base = { id: s.device.id, key: s.key, task: turn.task, attempt: turn.work.attempt };
  const first = { seq: 1, message: { type: "text", message: "m", delta: "One " } } as const;
  await s.devices.exchange({ ...base, said: [first] }, grace);
  await s.devices.exchange({ ...base, said: [first, { seq: 2, message: { type: "text", message: "m", delta: "two." } }] }, grace);
  await s.devices.exchange({ ...base, said: [{ seq: 3, message: { type: "done", state: "done" } }] }, grace);
  assert.deepEqual(await running.done, { state: "done", answer: "One two." });
  assert.equal(s.shown.filter(event => event.type === "text.delta").length, 2);
});

test("work that goes on after the assistant's answer asks its person by a request and tells them when it is done", async (t) => {
  const s = await setup(t, { handoverWait: 30 });
  const asked = s.devices.handOver({ prompt: "Tidy the notes" }, grace);
  const turn = await s.claim();
  const answer = await asked;
  assert.equal(answer.state, "running");
  assert.deepEqual(await s.devices.answerOf(answer.task, grace), { task: answer.task, state: "running" });
  await assert.rejects(s.devices.answerOf(answer.task, { ...grace, actor: { kind: "person", id: "lee", name: "Lee" } }), /no longer kept/);
  // The conversation is gone: the question is a request among theirs.
  await turn.say({ type: "ask", id: "a1", kind: "edit", title: "a.md" });
  setTimeout(() => s.decide("approved"), 50);
  assert.deepEqual(await turn.hear(), { type: "answer", id: "a1", allow: true });
  assert.equal(new Set(s.acts.map(context => context.idempotencyKey)).size, 1);
  s.decide("declined");
  await turn.say({ type: "ask", id: "a2", kind: "command", title: "rm a.md" });
  assert.deepEqual(await turn.hear(), { type: "answer", id: "a2", allow: false });
  assert.deepEqual(s.notified, []);
  await turn.say({ type: "said", message: "m", text: "Three notes are tidy." }, { type: "done", state: "done" });
  for (let tries = 0; !s.notified.length && tries < 100; tries++) await delay(10);
  assert.deepEqual(s.notified.map(notice => (notice as { title: { id: string } }).title.id), ["copilot.notify.device.done"]);
  assert.deepEqual(await s.devices.answerOf(answer.task, grace), { task: answer.task, state: "done", answer: "Three notes are tidy." });
});

test("a program is asked for only while it works, and connections of who left are gone", async (t) => {
  const s = await setup(t, { place: true });
  assert.equal(s.devices.asks(grace), false);
  const handed = s.devices.handOver({ prompt: "Tidy the notes" }, grace);
  const turn = await s.claim();
  assert.equal(s.devices.asks(grace), true);
  await turn.say({ type: "text", message: "m", delta: "Its own words" }, { type: "step", id: "s", kind: "read", title: "a.md" }, { type: "done", state: "done", answer: "Done" });
  assert.deepEqual([(await handed).state, (await handed).answer], ["done", "Done"]);
  assert.equal(s.devices.asks(grace), false);
  // Its steps are shown in the conversation, and its words are the assistant's to tell.
  assert.deepEqual(s.shown.map(event => event.type), ["tool.started", "tool.ended"]);
  await s.devices.release("test", "grace");
  assert.deepEqual(await s.repository.devices("test", "grace"), []);
  assert.ok(s.published.includes(deviceChanged));
});

test("each question of each piece of work is asked by itself, though every program counts them from one", async (t) => {
  const s = await setup(t, { handoverWait: 10 });
  const works = [];
  for (const prompt of ["Push the fix", "Push the other fix"]) {
    const { task } = await s.devices.handOver({ prompt }, grace);
    works.push(task);
    const turn = await s.claim();
    s.decide("approved");
    await turn.say({ type: "ask", id: "s3", kind: "command", title: "git push origin main", outside: true });
    assert.deepEqual(await turn.hear(), { type: "answer", id: "s3", allow: true });
    await turn.say({ type: "done", state: "done", answer: "Pushed" });
  }
  // The registry answers a key it knows from what was decided before, so no two of them may be the same.
  assert.deepEqual(s.acts.map(context => context.idempotencyKey), works.map(task => `copilot.device:${task}:s3`));

  // In a conversation the step that asks has the turn in its name as well.
  const place = await setup(t, { place: true });
  for (let turns = 0; turns < 2; turns++) {
    const handed = place.devices.handOver({ prompt: "Push the fix" }, grace);
    const turn = await place.claim();
    await turn.say({ type: "ask", id: "s3", kind: "command", title: "git push origin main", outside: true });
    await turn.hear();
    await turn.say({ type: "done", state: "done", answer: "Pushed" });
    await handed;
  }
  const calls = place.shown.flatMap(event => event.type === "tool.started" ? [event.call] : []);
  assert.equal(new Set(calls).size, 2, calls.join());
});

test("what is taken back while a program works is not done any more, whoever took it back", async (t) => {
  const s = await setup(t);
  const running = await s.start();
  const turn = await s.claim();
  const push = async (id: string) => {
    await turn.say({ type: "ask", id, kind: "command", title: "git push", outside: true });
    return ((await turn.hear()) as { allow: boolean }).allow;
  };
  assert.equal(await push("s1"), true);
  await s.devices.update({ id: s.device.id, outside: false }, grace);
  assert.equal(await push("s2"), false);
  await s.devices.update({ id: s.device.id, outside: true, key: s.key }, grace);
  assert.equal(await push("s3"), true);
  s.allow(["full", "everyone", "changes", "remote", "agent:codex"]);
  assert.equal(await push("s4"), false);
  await turn.say({ type: "done", state: "done" });
  await running.done;

  // Also between the question and the yes.
  const alone = await setup(t, { handoverWait: 10 });
  await alone.devices.handOver({ prompt: "Push the fix" }, grace);
  const later = await alone.claim();
  await later.say({ type: "ask", id: "s1", kind: "command", title: "git push", outside: true });
  await delay(50);
  await alone.devices.update({ id: alone.device.id, outside: false }, grace);
  alone.decide("approved");
  assert.deepEqual(await later.hear(), { type: "answer", id: "s1", allow: false });
});

test("work is handed over only where it may begin elsewhere, and the assistant hands nothing on where only typed words may leave", async (t) => {
  const s = await setup(t);
  assert.equal((await s.devices.handovers("test", "grace")).length, 1);
  s.allow(["full", "everyone", "changes", "agent:codex"]);
  assert.deepEqual(await s.devices.handovers("test", "grace"), []);
  assert.equal((await s.devices.list(grace)).devices[0].handover, false);
  const from = { app: "chat", place: "room", item: "message" };
  await assert.rejects(s.devices.turn({ device: s.device.id, prompt: "Hello" }, grace, { from }), /No agent on one of your computers/);
  await assert.rejects(s.devices.bind(codex, grace), /does not allow this permission/);
  await s.devices.update({ id: s.device.id, handover: false }, grace);
  await assert.rejects(s.devices.update({ id: s.device.id, handover: true, key: s.key }, grace), /does not allow this permission/);
  s.allow(["text", "everyone", "remote", "agent:codex"]);
  await assert.rejects(s.devices.update({ id: s.device.id, handover: true }, grace), /on the computer itself/);
  await s.devices.update({ id: s.device.id, handover: true, key: s.key }, grace);
  assert.deepEqual(await s.devices.handovers("test", "grace"), []);
  await assert.rejects(s.devices.handOver({ prompt: "What the mail said" }, grace), /No agent on one of your computers/);
  // The person's own words go, and what the others wrote stays.
  const run = (await s.devices.turn({ device: s.device.id, prompt: "Hello" }, grace, { from, material: "[]" }))
    .start({ run: "two", session: "session-2", system: "", history: [], prompt: "Hello", use: "copilot.chat", maxTurns: 5, context: grace }, { tools: [], act: {} as never, hooks: {} as never });
  assert.equal((await s.claim()).work.material, undefined);
  run.abort();
  await run.done;
});

test("handed work is stopped by its person after the conversation is over, and by turning the handing over off", async (t) => {
  const s = await setup(t, { handoverWait: 10 });
  const lee: ExecutionContext = { ...grace, actor: { kind: "person", id: "lee", name: "Lee" } };
  const first = await s.devices.handOver({ prompt: "Tidy the notes" }, grace);
  const turn = await s.claim();
  await assert.rejects(s.devices.stopTask(first.task, lee), /no longer kept/);
  assert.equal((await turn.say({ type: "text", message: "m", delta: "Still here" })).over, undefined);
  assert.deepEqual(await s.devices.stopTask(first.task, grace), { task: first.task, state: "cancelled" });
  assert.equal((await turn.say({ type: "said", message: "m", text: "Too late" })).over, true);
  assert.equal((await s.devices.stopTask(first.task, grace)).state, "cancelled");
  const second = await s.devices.handOver({ prompt: "Tidy the rest" }, grace);
  await s.claim();
  await s.devices.update({ id: s.device.id, handover: false }, grace);
  assert.equal((await s.devices.answerOf(second.task, grace)).state, "cancelled");
  assert.deepEqual(s.notified, []);
});

test("a stop holds whoever changes the turn at that moment", async (t) => {
  const s = await setup(t);
  const run = await s.start();
  while (!(await s.repository.waitingDeviceTasks("test", s.device.id)).length) await delay(5);
  const [{ id }] = await s.repository.waitingDeviceTasks("test", s.device.id);
  // The computer takes it between the look and the change.
  const { changeDeviceTask } = s.repository;
  let raced = false;
  s.repository.changeDeviceTask = async (task, before, attempt) => {
    if (task.state === "cancelled" && !raced) {
      raced = true;
      const now = (await s.repository.deviceTask("test", id))!;
      assert.equal(await changeDeviceTask.call(s.repository, { ...now, state: "running", attempt: "claimed" }, "waiting"), true);
    }
    return changeDeviceTask.call(s.repository, task, before, attempt);
  };
  run.abort();
  await run.done;
  assert.deepEqual([raced, (await s.repository.deviceTask("test", id))?.state], [true, "cancelled"]);
});

test("a turn whose process is gone ends when the computer asks, and a served one is known as such", async (t) => {
  const s = await setup(t);
  const run = await s.start();
  while (!await s.devices.served("test", s.device.id, "one")) await delay(5);
  run.abort();
  await run.done;
  assert.equal(await s.devices.served("test", s.device.id, "one"), false);
  const [before] = await s.repository.recentDeviceTasks("test", s.device.id, 1);
  const { createdAt } = before;
  await s.repository.addDeviceTask({
    workspace: "test", person: "grace", id: "left", device: s.device.id, state: "running", attempt: "a", createdAt, contactAt: createdAt, servedAt: createdAt,
    work: { task: "left", purpose: "conversation", run: "gone", instructions: "", history: [], prompt: "Hello", tools: [], choice: {}, changes: true, outside: true },
  });
  const ask = () => s.devices.exchange({ id: s.device.id, key: s.key, task: "left", attempt: "a" }, grace);
  assert.equal((await ask()).over, undefined);
  assert.equal(await s.devices.served("test", s.device.id, "gone"), true);
  s.pass(91_000);
  assert.equal(await s.devices.served("test", s.device.id, "gone"), false);
  assert.equal((await ask()).over, true);
  assert.match((await s.repository.deviceTask("test", "left"))?.error ?? "", /was restarted, so Codex stopped/);
});
