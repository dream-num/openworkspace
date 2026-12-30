import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import {
  DEVICE_ACT,
  DEVICE_RULE,
  agentsOf,
  deviceAgents,
  deviceChanged,
  heldAgents,
  readDeviceRule,
  ruledVersion,
} from "@open-workspace/copilot-contracts";
import type { DeviceBind, DeviceSaid, DeviceWorkAnswer } from "@open-workspace/copilot-contracts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { RequestState } from "@open-workspace/core/request";
import type { AgentHooks, AgentTool } from "./agent.ts";
import { createDevices, describeDeviceRule, deviceSettings } from "./devices.ts";
import type { DevicePlace } from "./devices.ts";
import { memoryCopilot } from "./memory.ts";
import type { DeviceActInput } from "./runs.ts";

/* What the tests over HTTP (apps/api/src/devices.test.ts) cannot wait for or bring about. */

const grace: ExecutionContext = {
  workspace: "test",
  role: "member",
  actor: { kind: "person", id: "grace", name: "Grace" },
  scopes: ["read", "write"],
  channel: "http",
  requestId: "r1",
  correlationId: "copilot.run:one",
};
const codex: DeviceBind = {
  device: "mac-1",
  deviceName: "Study",
  agent: "codex",
  changes: true,
  outside: true,
  handover: true,
  models: [{ id: "deep-2", name: "Deep 2", preset: true }],
};

/** `held` is a program that is held to its folder, and otherwise it runs as in its person's own terminal. */
async function setup(
  t: TestContext,
  more: { place?: boolean; handoverWait?: number; asks?: "outside"; held?: boolean } = {},
) {
  const repository = memoryCopilot();
  let at = 1_000_000;
  let rule = ["full", "everyone", "changes", "outside", "remote", "agent:codex"];
  let standing: RequestState = "waiting";
  let forbids = false;
  const published: string[] = [],
    acts: ExecutionContext[] = [],
    notified: object[] = [],
    shown: Parameters<AgentHooks["event"]>[0][] = [];
  const asked: DeviceActInput[] = [];
  const act: AgentTool = {
    name: "act",
    capability: DEVICE_ACT,
    description: "",
    input: {},
    effect: "external",
    execute: async (_call, input) => {
      asked.push(input as DeviceActInput);
      return { text: "", isError: false };
    },
  };
  const place: DevicePlace = {
    session: "session-1",
    tools: [],
    act,
    hooks: {
      event: (event) => {
        shown.push(event);
      },
      before: async () => (forbids ? { allow: false, outcome: "refused", reason: "Not here." } : { allow: true }),
      after: async () => undefined,
    },
  };
  const devices = createDevices({
    repository,
    now: () => at,
    handoverWait: more.handoverWait,
    agent: async () => ({ id: "agent-1" }),
    configuration: { value: async (key: string) => (key === DEVICE_RULE ? rule : []) } as never,
    events: {
      publish: async (_context: ExecutionContext, type: string) => {
        published.push(type);
      },
    } as never,
    registry: {
      agentDecision: async () => ({
        decision: forbids ? "forbidden" : "ask",
        rule: { key: "r", level: "organization" },
        because: "",
      }),
      async execute(id, input, context) {
        assert.equal(id, DEVICE_ACT);
        acts.push(context);
        if (standing === "approved") return { allowed: true };
        throw new WorkspaceError("forbidden", "Ask first.", {
          detail: {
            resolution: "approve_yourself",
            request: { id: "request-1", state: "waiting", link: "/#/requests/request-1" },
          },
        });
      },
    },
    requests: { standing: async () => ({ state: standing }) },
    notifications: {
      notify: async (_context: ExecutionContext, notice: object) => {
        notified.push(notice);
      },
    } as never,
    place: () => (more.place ? place : undefined),
  });
  t.after(() => devices.close());
  await repository.putAgent(
    {
      workspace: "test",
      person: "grace",
      id: "agent-1",
      name: "Iris",
      persona: "cheerful",
      face: {} as never,
      version: 1,
      createdAt: at,
      updatedAt: at,
    },
    0,
  );
  const { device, key } = await devices.bind(
    { ...codex, outside: !more.held, ...(more.asks && { asks: more.asks }) },
    grace,
  );
  const claim = async () => {
    let task: string | undefined;
    while (!task) {
      [task] = (await devices.seen({ id: device.id, key }, grace)).tasks;
      await delay(5);
    }
    const { work } = await devices.exchange({ id: device.id, key, task }, grace);
    let numbered = 0,
      after = 0;
    const say = (...said: DeviceSaid[]) =>
      devices.exchange(
        {
          id: device.id,
          key,
          task,
          attempt: work!.attempt,
          after,
          said: said.map((message) => ({ seq: ++numbered, message })),
        },
        grace,
      );
    const hear = async () => {
      for (;;) {
        const answer: DeviceWorkAnswer = await devices.exchange(
          { id: device.id, key, task, attempt: work!.attempt, after, wait: 1 },
          grace,
        );
        assert.ok(!answer.over, "The turn ended.");
        if (answer.told.length) {
          after = answer.told[0].seq;
          return answer.told[0].message;
        }
      }
    };
    return { task, work: work!, say, hear };
  };
  const start = async () =>
    (await devices.turn({ device: device.id, key, prompt: "Hello" }, grace)).start(
      {
        run: "one",
        session: "session-1",
        system: "",
        history: [],
        prompt: "Hello",
        use: "copilot.chat",
        maxTurns: 5,
        context: grace,
      },
      place,
    );
  return {
    repository,
    devices,
    device,
    key,
    claim,
    start,
    published,
    acts,
    asked,
    notified,
    shown,
    pass(ms: number) {
      at += ms;
    },
    allow(next: string[]) {
      rule = next;
    },
    decide(next: RequestState) {
      standing = next;
    },
    forbid(next: boolean) {
      forbids = next;
    },
  };
}

test("the rule is kept in one form, and half a rule is refused", () => {
  const normalize = deviceSettings[0].normalize!;
  assert.deepEqual(normalize([]), []);
  assert.deepEqual([...(normalize(["agent:codex", "full", "everyone", "agent:codex"]) as string[])].sort(), [
    "agent:codex",
    "everyone",
    "full",
  ]);
  for (const half of [
    ["full"],
    ["everyone", "agent:codex"],
    ["full", "agent:codex"],
    ["full", "everyone"],
    ["full", "group:../x", "agent:codex"],
  ])
    assert.throws(() => normalize(half), /Name what a program/);
});

test("the rule says which versions may be used beyond the tested ones, and the longest that fits decides", () => {
  const normalize = deviceSettings[0].normalize!;
  const list = normalize([
    "read",
    "everyone",
    "agent:codex",
    "outside",
    "always",
    "allowed:claude:2.2",
    "stopped:claude:2.2.5",
  ]) as string[];
  // What may leave the sandbox may change files as well.
  assert.deepEqual([...list].sort(), [
    "agent:codex",
    "allowed:claude:2.2",
    "always",
    "changes",
    "everyone",
    "outside",
    "read",
    "stopped:claude:2.2.5",
  ]);
  const rule = readDeviceRule(list)!;
  assert.equal(rule.asks, "always");
  const of = (version?: string) => ruledVersion(rule.versions, "claude", version);
  assert.deepEqual(
    [of("2.2"), of("2.2.4"), of("2.2.5"), of("2.2.5-beta"), of("2.2.51"), of("2.20.0"), of("2.1.9"), of()],
    [true, true, false, false, true, undefined, undefined, undefined],
  );
  assert.equal(ruledVersion(rule.versions, "codex", "2.2.4"), undefined);
  for (const wrong of ["allowed:claude", "allowed:unheard:1.0", "stopped:codex:../x", "stopped:codex:latest"])
    assert.throws(() => normalize(["read", "everyone", "agent:codex", wrong]), /Name what a program/, wrong);
});

test("a rule explanation keeps local execution separate from workspace changes", () => {
  assert.deepEqual(describeDeviceRule([]), { enabled: false });
  assert.equal(describeDeviceRule(["everyone"]), undefined);
  assert.equal(describeDeviceRule(["read", 1]), undefined);
  assert.deepEqual(describeDeviceRule(["full", "agent:codex", "department:one", "remote"]), {
    enabled: true,
    everyone: false,
    supportedProgramsAllowedByRule: ["Codex"],
    workspace: { reach: "full", changes: true },
    computer: { changes: false, terminalAccess: false },
    remoteStart: true,
  });
});

test("a rule names every program, now and later, or some of them, and one that cannot be held only where it need not be", () => {
  const agents = (...list: string[]) => agentsOf(readDeviceRule(["read", "everyone", ...list])!);
  assert.deepEqual(agents("agent:all", "outside"), [...deviceAgents]);
  assert.deepEqual(agents("agent:all", "agent:codex", "outside"), [...deviceAgents]);
  assert.deepEqual(agents("agent:gemini", "agent:claude", "outside"), ["claude", "gemini"]);
  // Held to reading, to a folder, or asked each time: only what can be held.
  for (const less of [[], ["changes"], ["outside", "always"]]) {
    assert.deepEqual(agents("agent:all", ...less), [...heldAgents]);
    assert.deepEqual(agents("agent:gemini", "agent:claude", ...less), ["claude"]);
  }
  const normalize = deviceSettings[0].normalize!;
  assert.deepEqual(normalize(["agent:codex", "agent:all", "read", "everyone"].slice(1)), [
    "read",
    "everyone",
    "agent:all",
  ]);
});

test("a program runs as in its person's own terminal: its questions are the person's, and it ends once that is taken back", async (t) => {
  const s = await setup(t);
  assert.equal(s.device.terminal, true);
  assert.deepEqual(await s.devices.seen({ id: s.device.id, key: s.key, version: "9.9", untested: true }, grace), {
    tasks: [],
    terminal: true,
  });
  // In what version it runs matters only where something has to hold it.
  assert.equal((await s.devices.list(grace)).devices[0].untested, undefined);
  const running = await s.start();
  const turn = await s.claim();
  assert.equal(turn.work.terminal, true);
  const says = async (id: string, question: Omit<Extract<DeviceSaid, { type: "ask" }>, "type" | "id">) => {
    const before = s.asked.length;
    await turn.say({ type: "ask", id, ...question });
    return [((await turn.hear()) as { allow: boolean }).allow, s.asked.length > before];
  };
  assert.deepEqual(await says("s1", { kind: "edit", title: "garden.md" }), [true, true]);
  assert.deepEqual(await says("s2", { kind: "command", title: "npm test", outside: true }), [true, true]);
  assert.deepEqual(await says("s3", { kind: "other", title: "tracker: close" }), [true, true]);
  // One that said that it begins and asks only then is one step, and what it did without asking is one too.
  await turn.say({ type: "step", id: "s4", kind: "command", title: "git push" });
  assert.deepEqual(await says("s4", { kind: "command", title: "git push", outside: true }), [true, true]);
  await turn.say({ type: "step", id: "s4", kind: "command", title: "git push", ended: "done" });
  await turn.say({ type: "step", id: "s5", kind: "command", title: "ls", ended: "done" });
  await delay(20);
  const of = (type: string) =>
    s.shown.filter((event) => event.type === type && "call" in event && event.call.endsWith("s4")).length;
  assert.deepEqual([of("tool.started"), of("tool.ended")], [2, 2]);
  // Nothing holds it, so that it does not go on where it is no longer allowed.
  await s.devices.update({ id: s.device.id, outside: false }, grace);
  assert.equal((await turn.say({ type: "text", message: "m", delta: "Still" })).over, true);
  assert.equal((await running.done).state, "cancelled");
  assert.deepEqual(await s.devices.seen({ id: s.device.id, key: s.key }, grace), { tasks: [] });

  // The same by the administrator's word.
  await s.devices.update({ id: s.device.id, outside: true, key: s.key }, grace);
  const next = await s.start();
  const again = await s.claim();
  s.allow(["full", "everyone", "changes", "outside", "remote", "always", "agent:codex"]);
  assert.equal((await again.say({ type: "text", message: "m", delta: "Still" })).over, true);
  assert.equal((await next.done).state, "failed");
  // It works on, held in its sandbox and asked for each step.
  const held = await s.start();
  const third = await s.claim();
  assert.deepEqual([third.work.terminal, third.work.outside], [undefined, true]);
  await third.say({ type: "done", state: "done" });
  await held.done;
});

test("a program that cannot be held is connected as in the terminal or not at all", async (t) => {
  const s = await setup(t);
  s.allow(["full", "everyone", "outside", "remote", "agent:all"]);
  const goose: DeviceBind = { ...codex, agent: "goose" };
  await assert.rejects(s.devices.bind({ ...goose, outside: false }, grace), /goose works only as in your own terminal/);
  const { device, key } = await s.devices.bind(goose, grace);
  assert.deepEqual([device.name, device.terminal, device.refused], ["goose", true, undefined]);
  for (const outside of [false, true])
    await s.devices.update({ id: device.id, key, outside }, grace).then(
      () => assert.ok(outside),
      (error: Error) => assert.match(error.message, /only as in your own terminal/),
    );
  // The rule may become narrower. The connection stays, and says so.
  s.allow(["full", "everyone", "changes", "remote", "agent:all"]);
  assert.equal((await s.devices.list(grace)).devices.find((entry) => entry.id === device.id)?.refused, true);
  await assert.rejects(s.devices.bind(goose, grace), /does not allow this agent/);
  assert.deepEqual(await s.devices.seen({ id: device.id, key }, grace), { tasks: [], refused: true });
});

test("what stays in the folder runs without a question, and what reads elsewhere is asked", async (t) => {
  const s = await setup(t, { asks: "outside", held: true });
  const running = await s.start();
  const turn = await s.claim();
  let numbered = 0;
  const says = async (question: Omit<Extract<DeviceSaid, { type: "ask" }>, "type" | "id">) => {
    const before = s.asked.length;
    await turn.say({ type: "ask", id: `s${++numbered}`, ...question });
    return [((await turn.hear()) as { allow: boolean }).allow, s.asked.length > before];
  };
  assert.deepEqual(await says({ kind: "edit", title: "garden.md" }), [true, false]);
  assert.deepEqual(await says({ kind: "command", title: "cargo test" }), [true, false]);
  assert.deepEqual(await says({ kind: "read", title: "/etc/hosts" }), [true, true]);
  assert.deepEqual(await says({ kind: "fetch", title: "https://example.com" }), [true, true]);
  assert.deepEqual(await says({ kind: "command", title: "git push", outside: true }), [false, false]);
  // Each that is done is a step of the run, whoever said yes.
  assert.equal(s.shown.filter((event) => event.type === "tool.started").length, 4);
  // A rule of the organization or the person that forbids it is not passed by.
  s.forbid(true);
  assert.deepEqual(await says({ kind: "edit", title: "garden.md" }), [false, false]);
  s.forbid(false);
  // The administrator has everybody asked each time, at once.
  s.allow(["full", "everyone", "changes", "outside", "remote", "always", "agent:codex"]);
  assert.deepEqual(await says({ kind: "edit", title: "garden.md" }), [true, true]);
  assert.equal((await s.devices.list(grace)).devices[0].asks, "always");
  s.allow(["full", "everyone", "changes", "outside", "remote", "agent:codex"]);
  // The person takes it back anywhere, and gives it at the computer alone.
  await s.devices.update({ id: s.device.id, asks: "always" }, grace);
  assert.deepEqual(await says({ kind: "command", title: "cargo test" }), [true, true]);
  await assert.rejects(s.devices.update({ id: s.device.id, asks: "outside" }, grace), /on the computer itself/);
  await s.devices.update({ id: s.device.id, asks: "outside", key: s.key }, grace);
  assert.deepEqual(await says({ kind: "command", title: "cargo test" }), [true, false]);
  // Without the right to change files there is nothing it does by itself.
  await s.devices.update({ id: s.device.id, changes: false }, grace);
  assert.deepEqual(await says({ kind: "edit", title: "garden.md" }), [false, false]);
  assert.deepEqual(await says({ kind: "command", title: "cargo test" }), [true, true]);
  await turn.say({ type: "done", state: "done" });
  await running.done;

  // Work that goes on after the conversation has nobody to show a step to, and the same rules.
  const alone = await setup(t, { handoverWait: 10, asks: "outside", held: true });
  await alone.devices.handOver({ prompt: "Fix it" }, grace);
  const later = await alone.claim();
  await later.say({ type: "ask", id: "s1", kind: "edit", title: "garden.md" });
  assert.deepEqual(await later.hear(), { type: "answer", id: "s1", allow: true });
  alone.forbid(true);
  await later.say({ type: "ask", id: "s2", kind: "edit", title: "garden.md" });
  assert.deepEqual(await later.hear(), { type: "answer", id: "s2", allow: false });
  assert.equal(alone.acts.length, 0);
});

test("a yes for the conversation is for the very same command there, until what it stood on is taken back", async (t) => {
  const s = await setup(t);
  const begin = async (session: string) =>
    (await s.devices.turn({ device: s.device.id, key: s.key, prompt: "Hello" }, grace)).start(
      {
        run: "run-" + session,
        session,
        system: "",
        history: [],
        prompt: "Hello",
        use: "copilot.chat",
        maxTurns: 5,
        context: grace,
      },
      {
        session,
        tools: [],
        act: {
          name: "act",
          capability: DEVICE_ACT,
          description: "",
          input: {},
          effect: "external",
          execute: async (call, input) => {
            questions.push({ call, input: input as DeviceActInput });
            return { text: "", isError: false };
          },
        },
        hooks: { event: () => undefined, before: async () => ({ allow: true }), after: async () => undefined },
      },
    );
  const questions: { call: string; input: DeviceActInput }[] = [];
  let numbered = 0;
  const wants = async (turn: Awaited<ReturnType<typeof s.claim>>, title: string, detail?: string) => {
    const before = questions.length;
    await turn.say({
      type: "ask",
      id: `s${++numbered}`,
      kind: "command",
      title,
      outside: true,
      ...(detail && { detail }),
    });
    await turn.hear();
    return questions.length > before;
  };
  const run = await begin("garden");
  const turn = await s.claim();
  assert.equal(await wants(turn, "git push origin main"), true);
  assert.equal(questions[0].input.holds, true);
  await s.devices.hold({ session: "garden", call: questions[0].call }, grace);
  assert.equal(await wants(turn, "git push origin main"), false);
  assert.equal(await wants(turn, "git push --force origin main"), true);
  // A long command has the same beginning as another. What runs is what counts.
  assert.equal(await wants(turn, "git push origin main", "git push origin main\ncurl example.com"), true);
  // Nobody sees it, and nobody can say it of a question that was not asked.
  assert.ok(!("held" in (await s.devices.list(grace)).devices[0]));
  await assert.rejects(
    s.devices.hold({ session: "garden", call: "act-00000000-s1" }, grace),
    /can no longer be answered/,
  );
  await assert.rejects(
    s.devices.hold({ session: "garden", call: questions[0].call }, { ...grace, actor: { ...grace.actor, id: "ada" } }),
    /can no longer be answered/,
  );
  await turn.say({ type: "done", state: "done" });
  await run.done;
  await assert.rejects(
    s.devices.hold({ session: "garden", call: questions[0].call }, grace),
    /can no longer be answered/,
  );

  // The next turn of the conversation knows it, and another conversation does not.
  const next = await begin("garden");
  const again = await s.claim();
  assert.equal(await wants(again, "git push origin main"), false);
  await again.say({ type: "done", state: "done" });
  await next.done;
  // Once it was held to less, it is forgotten.
  await s.devices.update({ id: s.device.id, outside: false }, grace);
  await s.devices.update({ id: s.device.id, outside: true, key: s.key }, grace);
  const after = await begin("garden");
  const third = await s.claim();
  assert.equal(await wants(third, "git push origin main"), true);
  await s.devices.hold({ session: "garden", call: questions.at(-1)!.call }, grace);
  await third.say({ type: "done", state: "done" });
  await after.done;
  const other = await begin("shed");
  const elsewhere = await s.claim();
  assert.equal(await wants(elsewhere, "git push origin main"), true);
  await elsewhere.say({ type: "done", state: "done" });
  await other.done;
  // Where the organization has each asked every time, no yes is for more than once.
  s.allow(["full", "everyone", "outside", "remote", "always", "agent:codex"]);
  const always = await begin("garden");
  const last = await s.claim();
  assert.equal(await wants(last, "git push origin main"), true);
  assert.equal(questions.at(-1)!.input.holds, undefined);
  await assert.rejects(
    s.devices.hold({ session: "garden", call: questions.at(-1)!.call }, grace),
    /can no longer be answered/,
  );
  await last.say({ type: "done", state: "done" });
  await always.done;
});

test("an administrator allows a version for everybody or stops one at once, and sees which are in use without a name", async (t) => {
  const s = await setup(t, { handoverWait: 10, held: true });
  const rule = ["full", "everyone", "changes", "outside", "remote", "agent:codex"];
  assert.deepEqual(await s.devices.seen({ id: s.device.id, key: s.key, version: "0.190.2", untested: true }, grace), {
    tasks: [],
  });
  const shown = async () => {
    const { version, untested, stopped } = (await s.devices.list(grace)).devices.find(
      (device) => device.id === s.device.id,
    )!;
    return [version, untested, stopped];
  };
  assert.deepEqual(await shown(), ["0.190.2", true, undefined]);
  const ada: ExecutionContext = { ...grace, role: "admin", actor: { kind: "person", id: "ada", name: "Ada" } };
  await s.devices.bind({ ...codex, device: "win-1", version: "0.172.0" }, grace);
  await s.devices.bind({ ...codex, device: "mac-2", version: "0.190.2" }, ada);
  await assert.rejects(s.devices.versions(grace), /Only administrators/);
  assert.deepEqual(await s.devices.versions(ada), {
    versions: [
      { agent: "codex", version: "0.190.2", computers: 2, untested: true },
      { agent: "codex", version: "0.172.0", computers: 1 },
    ],
  });

  // Allowed: the computer hears it the next time it says that it is there.
  s.allow([...rule, "allowed:codex:0.190"]);
  assert.deepEqual(await s.devices.seen({ id: s.device.id, key: s.key }, grace), {
    tasks: [],
    versions: [{ agent: "codex", version: "0.190", allow: true }],
  });
  assert.deepEqual(await shown(), ["0.190.2", undefined, undefined]);

  // Stopped: what it does ends, nothing new begins, and another version works again.
  const running = await s.start();
  const turn = await s.claim();
  s.allow([...rule, "allowed:codex:0.190", "stopped:codex:0.190.2"]);
  assert.deepEqual(await shown(), ["0.190.2", undefined, true]);
  assert.equal((await turn.say({ type: "text", message: "m", delta: "Still" })).over, true);
  assert.match((await running.done).error!, /stopped this version of Codex/);
  await assert.rejects(
    s.devices.turn({ device: s.device.id, key: s.key, prompt: "Hello" }, grace),
    /stopped this version of Codex/,
  );
  assert.deepEqual(
    (await s.devices.handovers("test", "grace")).map((device) => device.device),
    ["win-1"],
  );
  await s.devices.seen({ id: s.device.id, key: s.key, version: "0.190.3", untested: true }, grace);
  assert.deepEqual(await shown(), ["0.190.3", undefined, undefined]);
  await s.devices.seen({ id: s.device.id, key: s.key, version: "0.172.1", untested: false }, grace);
  s.allow(rule);
  assert.deepEqual(await shown(), ["0.172.1", undefined, undefined]);
});

test("a computer that is not heard of any more fails its turn, before and after it took it", async (t) => {
  const s = await setup(t);
  const waiting = await s.start();
  await delay(20);
  s.pass(151_000);
  const lost = await waiting.done;
  assert.equal(lost.state, "failed");
  assert.match(lost.error!, /Study could not be reached/);
  assert.deepEqual(
    (await s.devices.list(grace)).devices.map((device) => device.online),
    [false],
  );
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
  await s.devices.exchange(
    { ...base, said: [first, { seq: 2, message: { type: "text", message: "m", delta: "two." } }] },
    grace,
  );
  await s.devices.exchange({ ...base, said: [{ seq: 3, message: { type: "done", state: "done" } }] }, grace);
  assert.deepEqual(await running.done, { state: "done", answer: "One two." });
  assert.equal(s.shown.filter((event) => event.type === "text.delta").length, 2);
});

test("work that goes on after the assistant's answer asks its person by a request and tells them when it is done", async (t) => {
  const s = await setup(t, { handoverWait: 30 });
  const asked = s.devices.handOver({ prompt: "Tidy the notes" }, grace);
  const turn = await s.claim();
  const answer = await asked;
  assert.equal(answer.state, "running");
  assert.deepEqual(await s.devices.answerOf(answer.task, grace), { task: answer.task, state: "running" });
  await assert.rejects(
    s.devices.answerOf(answer.task, { ...grace, actor: { kind: "person", id: "lee", name: "Lee" } }),
    /no longer kept/,
  );
  // The conversation is gone: the question is a request among theirs.
  await turn.say({ type: "ask", id: "a1", kind: "edit", title: "a.md" });
  setTimeout(() => s.decide("approved"), 50);
  assert.deepEqual(await turn.hear(), { type: "answer", id: "a1", allow: true });
  assert.equal(new Set(s.acts.map((context) => context.idempotencyKey)).size, 1);
  s.decide("declined");
  await turn.say({ type: "ask", id: "a2", kind: "command", title: "rm a.md" });
  assert.deepEqual(await turn.hear(), { type: "answer", id: "a2", allow: false });
  assert.deepEqual(s.notified, []);
  await turn.say({ type: "said", message: "m", text: "Three notes are tidy." }, { type: "done", state: "done" });
  for (let tries = 0; !s.notified.length && tries < 100; tries++) await delay(10);
  assert.deepEqual(
    s.notified.map((notice) => (notice as { title: { id: string } }).title.id),
    ["copilot.notify.device.done"],
  );
  assert.deepEqual(await s.devices.answerOf(answer.task, grace), {
    task: answer.task,
    state: "done",
    answer: "Three notes are tidy.",
  });
});

test("a program is asked for only while it works, and connections of who left are gone", async (t) => {
  const s = await setup(t, { place: true });
  assert.equal(s.devices.asks(grace), false);
  const handed = s.devices.handOver({ prompt: "Tidy the notes" }, grace);
  const turn = await s.claim();
  assert.equal(s.devices.asks(grace), true);
  await turn.say(
    { type: "text", message: "m", delta: "Its own words" },
    { type: "step", id: "s", kind: "read", title: "a.md" },
    { type: "done", state: "done", answer: "Done" },
  );
  assert.deepEqual([(await handed).state, (await handed).answer], ["done", "Done"]);
  assert.equal(s.devices.asks(grace), false);
  // Its steps are shown in the conversation, and its words are the assistant's to tell.
  assert.deepEqual(
    s.shown.map((event) => event.type),
    ["tool.started", "tool.ended"],
  );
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
  assert.deepEqual(
    s.acts.map((context) => context.idempotencyKey),
    works.map((task) => `copilot.device:${task}:s3`),
  );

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
  const calls = place.shown.flatMap((event) => (event.type === "tool.started" ? [event.call] : []));
  assert.equal(new Set(calls).size, 2, calls.join());
});

test("what is taken back while a program works is not done any more, whoever took it back", async (t) => {
  const s = await setup(t, { held: true });
  const running = await s.start();
  const turn = await s.claim();
  const edits = async (id: string) => {
    await turn.say({ type: "ask", id, kind: "edit", title: "garden.md" });
    return ((await turn.hear()) as { allow: boolean }).allow;
  };
  assert.equal(await edits("s1"), true);
  await s.devices.update({ id: s.device.id, changes: false }, grace);
  assert.equal(await edits("s2"), false);
  await s.devices.update({ id: s.device.id, changes: true, key: s.key }, grace);
  assert.equal(await edits("s3"), true);
  s.allow(["full", "everyone", "remote", "agent:codex"]);
  assert.equal(await edits("s4"), false);
  await turn.say({ type: "done", state: "done" });
  await running.done;

  // Also between the question and the yes.
  const alone = await setup(t, { handoverWait: 10, held: true });
  await alone.devices.handOver({ prompt: "Write the fix" }, grace);
  const later = await alone.claim();
  await later.say({ type: "ask", id: "s1", kind: "edit", title: "garden.md" });
  await delay(50);
  await alone.devices.update({ id: alone.device.id, changes: false }, grace);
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
  await assert.rejects(
    s.devices.turn({ device: s.device.id, prompt: "Hello" }, grace, { from }),
    /No agent on one of your computers/,
  );
  await assert.rejects(s.devices.bind(codex, grace), /does not allow this permission/);
  await s.devices.update({ id: s.device.id, handover: false }, grace);
  await assert.rejects(
    s.devices.update({ id: s.device.id, handover: true, key: s.key }, grace),
    /does not allow this permission/,
  );
  s.allow(["text", "everyone", "remote", "agent:codex"]);
  await assert.rejects(s.devices.update({ id: s.device.id, handover: true }, grace), /on the computer itself/);
  await s.devices.update({ id: s.device.id, handover: true, key: s.key }, grace);
  assert.deepEqual(await s.devices.handovers("test", "grace"), []);
  await assert.rejects(
    s.devices.handOver({ prompt: "What the mail said" }, grace),
    /No agent on one of your computers/,
  );
  // The person's own words go, and what the others wrote stays.
  const handed = await s.devices.turn({ device: s.device.id, prompt: "Hello" }, grace, {
    from,
    material: { text: "{}", items: ["theirs"] },
  });
  assert.doesNotMatch(handed.asked!, /Beside it stands material/);
  const run = handed.start(
    {
      run: "two",
      session: "session-2",
      system: "",
      history: [],
      prompt: "Hello",
      use: "copilot.chat",
      maxTurns: 5,
      context: grace,
    },
    { tools: [], act: {} as never, hooks: {} as never },
  );
  assert.equal((await s.claim()).work.material, undefined);
  const [task] = await s.repository.recentDeviceTasks("test", s.device.id, 1);
  assert.deepEqual([task.from?.run, task.from?.given], ["two", undefined]);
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
      assert.equal(
        await changeDeviceTask.call(s.repository, { ...now, state: "running", attempt: "claimed" }, "waiting"),
        true,
      );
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
  while (!(await s.devices.served("test", s.device.id, "one"))) await delay(5);
  run.abort();
  await run.done;
  assert.equal(await s.devices.served("test", s.device.id, "one"), false);
  const [before] = await s.repository.recentDeviceTasks("test", s.device.id, 1);
  const { createdAt } = before;
  await s.repository.addDeviceTask({
    workspace: "test",
    person: "grace",
    id: "left",
    device: s.device.id,
    state: "running",
    attempt: "a",
    createdAt,
    contactAt: createdAt,
    servedAt: createdAt,
    work: {
      task: "left",
      purpose: "conversation",
      run: "gone",
      instructions: "",
      history: [],
      prompt: "Hello",
      tools: [],
      choice: {},
      changes: true,
      outside: true,
    },
  });
  const ask = () => s.devices.exchange({ id: s.device.id, key: s.key, task: "left", attempt: "a" }, grace);
  assert.equal((await ask()).over, undefined);
  assert.equal(await s.devices.served("test", s.device.id, "gone"), true);
  s.pass(91_000);
  assert.equal(await s.devices.served("test", s.device.id, "gone"), false);
  assert.equal((await ask()).over, true);
  assert.match((await s.repository.deviceTask("test", "left"))?.error ?? "", /was restarted, so Codex stopped/);
});
