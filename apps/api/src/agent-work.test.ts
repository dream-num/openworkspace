import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { after, before, beforeEach } from "node:test";
import type { TestContext } from "node:test";
import { fileURLToPath } from "node:url";
import { createTimeService, fixedClock } from "@open-workspace/automation-server/flows";
import type { ActivityStep, ActivityTask, AgentList } from "@open-workspace/core/agent-activity";
import { routes } from "@open-workspace/core/api";
import { authorizationDetailType } from "@open-workspace/core/grant";
import { removeTestDirectory } from "@open-workspace/database/testing/directory";
import type { ServerModule } from "@open-workspace/server-core/module";
import { TIME } from "@open-workspace/server-core/time";
import { copilotScenario } from "./copilot-testing.ts";
import { installed } from "./modules.ts";
import { accountsServer, almostNothing, kindGrant, turnOnWithDefaults } from "./testing.ts";
import type { Headers } from "./testing.ts";

/*
 * The Workspace Agent at work on its own (WA2) through the server's ways in, over HTTP and MCP, on SQLite and
 * PostgreSQL: WAT-10 to WAT-13 and what the Agent page reads of WAT-19, as far as the server holds them. The engine's
 * own scenarios (WAT-02, WAT-11, WAT-18's budget, WAT-20, WAT-21, working hours, bursts) are
 * modules/copilot/server/work.test.ts; what a person sees is tests/agent.spec.ts. The model is the stand-in of
 * tests/support, and every wake runs on the server's own queue.
 */

const KEY = "stub-key-for-tests";
const root = fileURLToPath(new URL("../../../", import.meta.url));
let stub: { port: number; url: string; stop(): void };
before(async () => {
  const child = spawn(process.execPath, [join(root, "tests/support/model-stub.mjs")], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  const [line] = await new Promise<string[]>((resolve) =>
    createInterface({ input: child.stdout! }).once("line", (text) => resolve([text])),
  );
  const { port } = JSON.parse(line) as { port: number };
  stub = { port, url: `http://127.0.0.1:${port}/v1`, stop: () => child.kill() };
});
after(() => stub.stop());
beforeEach(() => fetch(`http://127.0.0.1:${stub.port}/stub/reset`, { method: "POST" }));
const script = (responses: object[]) =>
  fetch(`http://127.0.0.1:${stub.port}/stub/script`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model: "gpt-4.1", responses }),
  });
const completions = async () =>
  ((await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as { path: string }[]).filter(
    (request) => request.path === "/v1/chat/completions",
  ).length;

const MODULES =
  "files,drive,office,admin,organization,authorization,localization,calendar,todos,models,modelsfixture,copilot";
interface Asked {
  id: string;
  kind: string;
  state: string;
  capability?: string;
  input?: Record<string, unknown>;
  rule?: { key: string; level: string };
  app?: { client: string };
}
interface Activity {
  id: string;
  capability: string;
  outcome: string;
  resource?: { type: string; id: string };
  confirmation?: string;
}
interface Status {
  state: string;
  reason: string;
  proactive: { on: boolean };
  current: { run: string }[];
  budget: { used: number; limit: number };
  waiting: number;
  outputs: Activity[];
  failures: object[];
  stoppedAt?: number;
}

// Jump between business dates, but let a worker retry a transient claim
// inside each date. A frozen task clock can never reach a retry deadline.
function reviewClock(schedule: ReturnType<typeof fixedClock>) {
  let anchor = schedule.now();
  let started = Date.now();
  return () => {
    const instant = schedule.now();
    if (instant !== anchor) {
      started = Date.now();
      anchor = instant;
    }
    return Date.parse(anchor) + (Date.now() - started);
  };
}

async function workspace(
  context: TestContext,
  db: Record<string, string>,
  modules = MODULES,
  clock?: () => number,
  schedule?: ReturnType<typeof fixedClock>,
) {
  const time: ServerModule = {
    manifest: { id: "workclock", version: "0.1.0", platform: 1, testing: true, provides: [TIME] },
    start(_host, services) {
      services.provide(TIME, createTimeService({ clock: schedule }));
      return {};
    },
  };
  if (schedule) modules += ",workclock";
  const server = await accountsServer(
    context,
    {
      ...db,
      WORKSPACE_TESTING: "1",
      WORKSPACE_WORKER: "embedded",
      WORKSPACE_WORKER_INTERVAL: db.WORKSPACE_WORKER_INTERVAL ?? "50",
      WORKSPACE_MODULES: modules,
    },
    schedule ? [...installed, time] : undefined,
    { clock, taskClock: clock },
  );
  const { capability, database, mcp } = server;
  await database.accounts.addAdministrator("ada@example.com", Date.now());
  const ada = await server.person("ada", "owner", "default", clock ? 40 * 86_400_000 : undefined);
  await database.accounts.claimAdministrator("ada@example.com", "ada");
  const ok = async <T = Record<string, unknown>>(id: string, input: object, who: Headers): Promise<T> => {
    const answer = await capability(id, input, who);
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const tool = async <T = Record<string, unknown>>(name: string, args: object, headers: Headers) => {
    const result = (await mcp("tools/call", { name, arguments: args }, headers)).body.result as {
      isError?: boolean;
      structuredContent?: unknown;
      content: { text: string }[];
    };
    let value: unknown = result.structuredContent;
    if (value === undefined) {
      try {
        value = JSON.parse(result.content[0].text);
      } catch {
        value = result.content[0].text;
      }
    }
    return { value: value as T, isError: result.isError };
  };
  const made = await ok<{ id: string }>(
    "models.connection.create",
    { preset: "openai-compatible", name: "Stand-in", address: stub.url, key: KEY },
    ada,
  );
  await ok("models.connection.test", { id: made.id }, ada);
  await ok("models.default.set", { kind: "chat", model: { connection: made.id, model: "gpt-4.1" } }, ada);
  await ok("models.default.set", { kind: "fast", model: { connection: made.id, model: "gpt-4.1-mini" } }, ada);
  // Copilot and the agent's work are turned on with the defaults (decision 0054).
  const turned = await turnOnWithDefaults((id, input) => capability(id, input, ada));
  assert.ok(
    turned.includes("copilot.agentWork"),
    `the agent's work is a feature an administrator turns on: ${turned.join(", ")}`,
  );
  if (clock) {
    const rules = {
      timeZone: "UTC",
      workingDays: [1, 2, 3, 4, 5, 6, 7],
      hours: [{ start: "00:00", end: "23:59" }],
      holidays: [],
      exceptions: [],
    };
    await ok("calendar.workinghours.save", { rules, expectedVersion: 0 }, ada);
  }
  await ok("copilot.agent.get", {}, ada);
  /** Waits until `check` holds, reading again every 50 ms. */
  const until = async <T>(read: () => Promise<T>, check: (value: T) => boolean, what: string): Promise<T> => {
    for (let tries = 0; tries < 300; tries++) {
      const value = await read();
      if (check(value)) return value;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    assert.fail(`never: ${what}`);
  };
  const idle = (who: Headers) =>
    until(
      () => ok<Status>("copilot.agent.status", {}, who),
      (status) => !status.current.length,
      "the agent's work ended",
    );
  // The run is visible before its background learning capture commits.
  // Advancing a simulated day earlier can merge two observations into one.
  const untilReads = (count: number) =>
    until(
      () => database.learning.listCaptures("default", { userId: "ada", app: "copilot" }),
      (captures) => captures.filter((c) => c.approvals.some((step) => step.read)).length === count,
      "the document receipts were committed",
    );
  // A published next wake does not mean the prior worker has released
  // its claim. Advancing a whole day mid-run can expire that claim.
  const advanceReview = async (by: number, what = "the daily review finished") => {
    assert.ok(schedule && clock);
    await idle(ada);
    await until(
      () =>
        database.work.tasks.list({
          workspace: "default",
          actor: "ada",
          queue: "copilot.agents",
          states: ["running"],
          limit: 1,
        }),
      (running) => running.length === 0,
      "the prior check released its lease",
    );
    schedule.advance(by);
    const date = schedule.now().slice(0, 10);
    await until(
      () => database.copilot.work("default", "ada"),
      (w) => !!w?.learning && !w.learning.pending && w.learning.day === date && (w.nextWake ?? 0) > clock(),
      what,
    );
  };
  return { ...server, ada, ok, tool, until, idle, untilReads, advanceReview };
}

copilotScenario(
  "scheduled learning distinguishes equal amounts and holds the next step for both reviewers",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + day / 2 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, person, database, until } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation,approvals",
      clock,
    );
    const people: Headers[] = [];
    for (const name of ["lead", "finance", "audit", "director"])
      people.push(await person(name, "member", "default", 30 * day));
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    await ok(
      "models.learning.policy.set",
      {
        scopeType: "organization",
        scopeId: "",
        app: "approvals",
        structureCapture: true,
        contentCapture: true,
        regionalDutiesConfirmed: true,
      },
      ada,
    );
    const step = (id: string, ...userIds: string[]) => ({
      kind: "step",
      id,
      mode: userIds.length > 1 ? "all" : "any_one",
      label: id,
      target: { kind: "users", userIds },
    });
    const conditions = [
      { kind: "leaf", field: "cost", op: "gt", value: 100 },
      { kind: "leaf", field: "risk", op: "eq", value: "high" },
    ];
    const template = await ok<{ id: string }>(
      "approvals.template.create",
      {
        name: "Expense checks",
        publish: true,
        formSchema: {
          fields: [
            { id: "cost", type: "number", label: "Cost", required: true },
            { id: "risk", type: "single_select", label: "Risk", options: ["normal", "high"], required: true },
          ],
          amountFieldId: "cost",
        },
        chainSpec: {
          nodes: [
            step("first", "lead"),
            {
              kind: "branch",
              id: "review",
              branches: [
                {
                  id: "both",
                  label: "Escalate",
                  when: { kind: "and", conditions },
                  steps: [step("joint", "finance", "audit"), step("final", "director")],
                },
                {
                  id: "one",
                  label: "Check",
                  when: { kind: "or", conditions },
                  steps: [step("pair", "finance", "audit")],
                },
              ],
              defaultSteps: [],
            },
          ],
        },
      },
      ada,
    );
    const work = () => database.copilot.work("default", "ada");
    await until(work, (w) => !!w?.nextWake, "worker ready");
    for (let i = 0; i < 8; i++) {
      const cost = 100 + (i % 2);
      const risk = i % 4 < 2 ? "normal" : "high";
      const { id } = await ok<{ id: string }>(
        "approvals.request.create",
        { templateId: template.id, formValues: { cost, risk } },
        ada,
      );
      const count = [1, 3, 3, 4][i % 4];
      for (const person of people.slice(0, count)) {
        await ok(
          "approvals.request.decide",
          { id, decision: i === 7 && person === people[3] ? "declined" : "approved" },
          person,
        );
      }
      const prior = (await work())?.learning?.day;
      offset += day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== prior && (w.nextWake ?? 0) > clock(),
        "scheduled review completed",
      );
    }
    const { items } = await ok<{ items: { id: string }[] }>(
      "notifications.attention.list",
      { kind: "models.learning.proposal" },
      ada,
    );
    assert.equal(items.length, 1);
    const { result } = await ok<{ result: { flowId: string; draftedFlow: { enabled: boolean; definition: object } } }>(
      "notifications.attention.act",
      { id: items[0].id, actionId: "enable", via: "card" },
      ada,
    );
    assert.ok(result.draftedFlow.enabled);
    assert.doesNotMatch(JSON.stringify(result.draftedFlow.definition), /finance|audit|director|request\.decide/);
    for (const [i, count] of [1, 3, 3, 4].entries()) {
      const values = { cost: i % 2 ? 110 : 90, risk: i < 2 ? "normal" : "high" };
      const { run } = await ok<{ run: string }>(
        "automation.flow.run",
        { id: result.flowId, mode: "live", input: { values } },
        ada,
      );
      const state = await until(
        () => ok<{ state: string; answer: { id: string; status: string } }>("automation.run.get", { id: run }, ada),
        (r) => ["done", "failed"].includes(r.state),
        "flow completed",
      );
      assert.equal(state.answer?.status, "pending", JSON.stringify(state));
      for (const [j, reviewer] of [people[0], people[2], people[1], people[3]].slice(0, count).entries()) {
        const decision = i === 2 && j === 2 ? "declined" : "approved";
        const request = await ok("approvals.request.decide", { id: state.answer.id, decision }, reviewer);
        assert.equal(request.status, j + 1 === count ? decision : "pending");
      }
    }
  },
);

copilotScenario("only the creator receives the initial background check notice and only once", async (context, db) => {
  const { ok, person, until, ada, database } = await workspace(context, db, MODULES + ",notifications");
  const notices = async (who: Headers) =>
    (
      await ok<{ notifications: { id: string; title: string; link?: string }[] }>(
        "notifications.notification.list",
        { app: "copilot" },
        who,
      )
    ).notifications.filter((n) => n.link === "/#/copilot/tasks");
  // The workspace fixture has already created Ada's agent. Force a name collision so titles cannot prove ownership.
  const owner = await ok<{ id: string; name: string }>("copilot.agent.get", {}, ada);
  const original = await until(
    () => notices(ada),
    (items) => items.length === 1 && items[0].title.includes(owner.name),
    "owner's onboarding notice",
  );
  await ok("admin.setting.change", { key: "copilot.agentNames", value: [owner.name], expectedVersion: 0 }, ada);
  const bob = await person("bob", "member");
  const agent = await ok<{ id: string; name: string }>("copilot.agent.get", {}, bob);
  assert.equal(agent.name, owner.name);
  assert.notEqual(agent.id, owner.id);
  const received = await until(
    () => notices(bob),
    (items) => items.some((n) => n.title.includes(agent.name)),
    "onboarding notice",
  );
  assert.equal(received.length, 1);
  assert.notEqual(received[0].id, original[0].id);
  await ok("copilot.agent.get", {}, bob);
  assert.deepEqual(await notices(bob), received);
  assert.deepEqual(await notices(ada), original);
  const key = "copilot.welcome:" + agent.id;
  assert.equal(await database.notifications.told("default", "bob", key), true);
  assert.equal(await database.notifications.told("default", "ada", key), false);
});

copilotScenario(
  "a restart uses the employee's weekend hours before replanning an overdue wake",
  async (context, db) => {
    const directory = await mkdtemp(join(tmpdir(), "agent-weekend-"));
    const variables = { ...db, WORKSPACE_DATA: directory, WORKSPACE_WORKER_INTERVAL: "600000" };
    const day = 86_400_000;
    const saturday = Date.UTC(1970, 0, 3, 12);
    let at = saturday + Math.ceil((Date.now() - saturday) / (7 * day)) * 7 * day;
    const clock = () => at;
    try {
      await context.test("save the calendar and a pending slot", async (t) => {
        const { database, until } = await workspace(t, variables, MODULES, clock);
        await until(
          () => database.copilot.work("default", "ada"),
          (work) => !!work?.nextWake && work.nextWake > at && work.nextWake < at + 3_600_000,
          "initial Saturday slot",
        );
      });
      at += 3_600_000;
      const { server, database } = await accountsServer(
        context,
        {
          ...variables,
          WORKSPACE_TESTING: "1",
          WORKSPACE_WORKER: "embedded",
          WORKSPACE_MODULES: MODULES,
        },
        undefined,
        { clock, taskClock: clock },
      );
      await server.app.ready();
      await context.waitFor(
        async () => {
          const next = (await database.copilot.work("default", "ada"))?.nextWake;
          assert.ok(next && next > at && next < at + 3_600_000, "use the remaining Saturday shift");
        },
        { timeout: 15_000, interval: 100 },
      );
    } finally {
      context.after(() => removeTestDirectory(directory));
    }
  },
);

copilotScenario(
  "a new employee gets one scheduled check even before the creation event is delivered",
  async (context, db) => {
    // Keep model queues available but prevent the event dispatcher from polling during onboarding.
    const { ok, person, database } = await workspace(context, { ...db, WORKSPACE_WORKER_INTERVAL: "600000" });
    const bob = await person("bob", "member");
    await ok("copilot.agent.get", {}, bob);
    const first = await database.copilot.work("default", "bob");
    assert.ok(first?.nextWake);
    assert.equal(first.lastWake, undefined);
    await ok("copilot.agent.get", {}, bob);
    assert.equal((await database.copilot.work("default", "bob"))?.nextWake, first.nextWake);
  },
);

copilotScenario(
  "asset dependencies preserve indexed evidence on inspection and on first editor open",
  async (context, db) => {
    const { ada, ok, person, until, call, database } = await workspace(context, db, MODULES + ",knowledge,exchange");
    const bob = await person("bob", "member");
    const policy = await ok<{ id: string }>(
      "office.document.create",
      { kind: "doc", name: "Reserve policy", text: "GlacierRebate limit 3200" },
      ada,
    );
    await ok("drive.access.grant", { id: policy.id, subject: { kind: "user", id: "bob" }, role: "viewer" }, ada);
    const source = { workspace: "default", type: "drive.file", id: policy.id };
    const search = async () =>
      (
        await ok<{ passages: { text: string; revision: string }[] }>(
          "knowledge.search",
          { query: "GlacierRebate", ranking: "keyword" },
          bob,
        )
      ).passages;
    const have = async (amount: string) =>
      (
        await until(
          search,
          (rows) => rows.some((row) => row.text.includes(amount)),
          "authorized policy evidence for " + amount,
        )
      ).find((row) => row.text.includes(amount))!.revision;
    const revision = async () =>
      (await ok<{ items: { id: string; revision: string }[] }>("copilot.assets.list", {}, bob)).items.find(
        (item) => item.id === policy.id,
      )?.revision;
    const indexed = await have("3200");
    const before = await revision();
    assert.ok(before);
    assert.equal(await database.knowledge.checkpoint(source), undefined);
    assert.equal(await have("3200"), indexed);
    assert.equal((await call("POST", "/workspace-api/files/" + policy.id + "/unit", {}, ada)).status, 200);
    await until(() => database.knowledge.checkpoint(source), Boolean, "first native revision indexed without an edit");
    assert.notEqual(await have("3200"), indexed);
    assert.equal(await revision(), before);
    await ok("office.doc.write", { id: policy.id, mode: "replace", text: "GlacierRebate limit 2800" }, ada);
    assert.notEqual(await revision(), before);
    await have("2800");
    assert.ok(!(await search()).some((row) => row.text.includes("3200")));
  },
);

copilotScenario("dated knowledge gates personal work at expiry and after a late correction", async (context, db) => {
  const start = Date.UTC(2027, 0, 20);
  let at = start;
  const { ada, ok, tool, capability, person, database } = await workspace(
    context,
    db,
    MODULES + ",knowledge,automation,exchange",
    () => at,
  );
  const text = "临时值班代理有效期至2027年1月15日。";
  const { id } = await ok<{ id: string }>("office.document.create", { kind: "doc", name: "Desk cover", text }, ada);
  const fact = {
    factKey: "dispatch.cover",
    subject: { type: "Topic", id: "dispatch" },
    predicate: "desk",
    source: { type: "drive.file", id, workspace: "default" },
    value: "west",
    text,
  };
  assert.equal((await capability("knowledge.fact.record", fact, ada)).status, 400);
  const input = { ...fact, validFrom: "2027-01-01" };
  await ok("knowledge.fact.record", input, ada);
  const count = async (asOf: number, knownAt: number) =>
    (await ok<{ facts: unknown[] }>("knowledge.facts.list", { factKey: fact.factKey, asOf, knownAt }, ada)).facts
      .length;
  assert.equal(await count(start, start), 0);
  assert.equal(await count(Date.UTC(2027, 0, 15), start), 1);
  assert.equal(await count(Date.UTC(2027, 0, 15), start - 1), 0);
  at += 1000;
  const renew = (validTo: number) => ok("knowledge.fact.record", { ...input, mode: "correct", validTo }, ada);
  await renew(start + 60000);
  assert.equal(await count(start, at), 1);
  assert.equal(await count(start, start), 0);
  at++;
  await ok("knowledge.fact.record", { ...fact, mode: "correct" }, ada);
  assert.equal(await count(start, at), 0, "the past deadline uses the original start");
  at++;
  await renew(start + 60000);

  const note = await ok<{ id: string }>("copilot.memory.save", { text: "Use my temporary dispatch desk." }, ada);
  const method = await ok<{ id: string }>(
    "copilot.skill.create",
    { name: "Dispatch loads", description: "Read the assigned desk.", instructions: "Check the current desk." },
    ada,
  );
  const job = await ok<{ id: string }>(
    "automation.flow.create",
    {
      definition: {
        document: { dsl: "1.0.0", namespace: "default", name: "dispatch-loads", version: "1.0.0" },
        do: [{ read: { call: "todos.item.list:1@default", with: {} } }],
      },
    },
    ada,
  );
  const list = () => ok<{ version: string; items: { id: string; blocked: boolean }[] }>("copilot.assets.list", {}, ada);
  const chain = [
    { kind: "knowledge", id },
    { kind: "memory", id: note.id },
    { kind: "skill", id: method.id },
    { kind: "flow", id: job.id },
  ];
  for (let i = 1; i < chain.length; i++)
    await ok("copilot.assets.review", { target: chain[i], source: chain[i - 1], version: (await list()).version }, ada);
  const blocked = async () =>
    (await tool<{ blocked: boolean }>("copilot_assets_check", { id: job.id }, ada)).value.blocked;
  at = start + 59999;
  assert.equal(await blocked(), false);
  at++;
  assert.equal(await blocked(), true);
  assert.equal((await list()).items.filter((row) => row.blocked).length, 3);
  at++;
  await renew(start + 120000);
  assert.equal(await blocked(), false);
  at++;
  await ok("knowledge.fact.record", { ...input, value: "east", mode: "correct", validTo: start + 120000 }, ada);
  assert.equal(await blocked(), true, "a new business value needs review even on the same document revision");
  at++;
  await renew(start + 120000);
  const bob = await person("bob", "member", "default", 40 * 86400000);
  const other = await ok<{ id: string }>(
    "office.document.create",
    { kind: "doc", name: "Replacement desk", text: "East desk" },
    bob,
  );
  const competing = {
    ...fact,
    value: "east",
    source: { ...fact.source, id: other.id },
    validFrom: start + 90000,
    validTo: start + 120000,
  };
  await ok("knowledge.fact.record", competing, bob);
  const access = { id: other.id, subject: { kind: "user", id: "ada" } };
  await ok("drive.access.grant", { ...access, role: "viewer" }, bob);
  assert.equal(await blocked(), false, "a future overlap cannot stop current work");
  at = start + 90000;
  assert.equal(await blocked(), true, "the reader can now see both competing terms in force");
  at++;
  await renew(start + 130000);
  assert.equal(await blocked(), true, "extending one assignment cannot settle competing terms");
  await ok("drive.access.revoke", access, bob);
  assert.equal(await blocked(), false, "a private conflict cannot be inferred through a dependency");
  // Fill the first page with newer, equal values. The older competing
  // source on the next page must still follow its current Drive access.
  const [row] = await database.knowledge.listFacts!("default", {
    sourceResource: competing.source,
    factKey: fact.factKey,
  });
  at++;
  await database.knowledge.bitemporalAtomically!(async (tx) => {
    for (let i = 0; i < 500; i++)
      await tx.insertFact!({ ...row, id: "parallel-" + i, recordedAt: at, valueText: "west" });
  });
  assert.equal(await blocked(), false, "a page of private facts cannot trigger a review");
  await ok("drive.access.grant", { ...access, role: "viewer" }, bob);
  assert.equal(await blocked(), true, "a readable conflict on the next page still blocks");
});

copilotScenario("asset dependencies revalidate after a policy change and prevent stale writes", async (context, db) => {
  let offset = 0;
  const clock = () => Date.now() + offset;
  const { ada, ok, person, tool, capability, until, database } = await workspace(
    context,
    db,
    MODULES + ",automation",
    clock,
  );
  const bob = await person("bob", "member", "default", 10 * 86_400_000);
  await ok("copilot.agent.get", {}, ada);
  const policy = await ok<{ id: string }>(
    "office.document.create",
    { name: "Reserve policy", kind: "doc", text: "Review on Fridays" },
    bob,
  );
  const access = { id: policy.id, subject: { kind: "user", id: "ada" } };
  await ok("drive.access.grant", { ...access, role: "viewer" }, bob);
  const note = await ok<{ id: string }>("copilot.memory.save", { text: "My private reserve rule" }, ada);
  const skill = await ok<{ id: string }>(
    "copilot.skill.create",
    {
      name: "Reserve review",
      description: "Check the reserve",
      instructions: "Use the current policy.",
    },
    ada,
  );
  const flow = await ok<{ id: string; draftRevision: number }>(
    "automation.flow.create",
    {
      definition: {
        document: { dsl: "1.0.0", namespace: "default", name: "reserve-followup", version: "1.0.0" },
        do: [{ assign: { call: "todos.item.create:1@default", with: { title: "Reserve follow-up" } } }],
      },
    },
    ada,
  );
  await ok("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision }, ada);
  type Ref = { kind: string; id: string };
  type Catalog = {
    version: string;
    items: (Ref & { blocked: boolean; affected: Ref[]; dependencies: { unavailableLink?: string }[] })[];
  };
  const list = () => ok<Catalog>("copilot.assets.list", {}, ada);
  const source = { kind: "knowledge", id: policy.id };
  const memory = { kind: "memory", id: note.id };
  const method = { kind: "skill", id: skill.id };
  const job = { kind: "flow", id: flow.id };
  const link = async (target: Ref, source: Ref) => {
    const result = await tool<{ reviewed: boolean }>(
      "copilot_assets_review",
      { target, source, version: (await list()).version },
      ada,
    );
    assert.equal(result.value.reviewed, true, JSON.stringify(result.value));
  };
  const run = async () => {
    const { run } = await ok<{ run: string }>("automation.flow.run", { id: flow.id, mode: "live" }, ada);
    return until(
      () => ok<{ state: string; error?: { code: string } }>("automation.run.get", { id: run }, ada),
      (r) => ["done", "failed"].includes(r.state),
      "flow finished",
    );
  };
  await ok("admin.featureSuites.set", { suiteId: "ai.assistant", enabled: false }, ada);
  assert.equal((await run()).state, "done", "ordinary live flows work independently of assistant availability");
  await ok("admin.featureSuites.set", { suiteId: "ai.assistant", enabled: true }, ada);
  await link(memory, source);
  await link(method, memory);
  await link(job, method);
  const before = await list();
  assert.equal(before.items.find((i) => i.id === source.id)?.affected.length, 3);
  assert.ok(!JSON.stringify(await ok("copilot.assets.list", {}, bob)).includes(note.id));
  assert.equal(
    (await capability("copilot.assets.review", { target: memory, source: job, version: before.version }, ada)).status,
    400,
  );
  assert.equal((await run()).state, "done");
  const expiry = clock() + 60_000;
  await ok(
    "copilot.assets.review",
    { target: memory, action: "renew", validUntil: expiry, version: before.version },
    ada,
  );
  assert.equal((await list()).items.filter((i) => i.blocked).length, 0);
  const priorToExpiration = await list();
  offset += 60_000;
  assert.equal((await list()).items.filter((i) => i.blocked).length, 3);
  assert.equal((await run()).error?.code, "precondition_failed");
  assert.equal(
    (
      await capability(
        "copilot.assets.review",
        { target: memory, action: "renew", version: priorToExpiration.version },
        ada,
      )
    ).status,
    409,
  );
  assert.equal(
    (
      await capability(
        "copilot.assets.review",
        { target: memory, action: "renew", validUntil: expiry, version: (await list()).version },
        ada,
      )
    ).status,
    400,
  );
  assert.ok(
    !(await tool("copilot_assets_review", { target: memory, action: "renew", version: (await list()).version }, ada))
      .isError,
  );
  assert.equal((await list()).items.filter((i) => i.blocked).length, 0);
  await ok("copilot.assets.review", { target: method, action: "retire", version: (await list()).version }, ada);
  assert.equal((await list()).items.filter((i) => i.blocked).length, 2);
  await ok("office.doc.write", { id: policy.id, mode: "replace", text: "Review on Mondays" }, bob);
  await ok("copilot.assets.review", { target: method, action: "renew", version: (await list()).version }, ada);
  assert.equal((await list()).items.filter((i) => i.blocked).length, 3);
  assert.equal(
    (await capability("copilot.assets.review", { target: memory, source, version: before.version }, ada)).status,
    409,
  );
  assert.equal((await run()).error?.code, "precondition_failed");
  assert.equal((await tool<{ blocked: boolean }>("copilot_assets_check", { id: flow.id }, ada)).value.blocked, true);
  const work = () => database.copilot.work("default", "ada");
  await until(work, (w) => !!w?.nextWake, "agent scheduled");
  offset += 86_400_000;
  await until(work, (w) => w?.assetValidation?.count === 3, "daily revalidation");
  await link(memory, source);
  assert.equal((await run()).state, "done");
  await ok("drive.access.revoke", access, bob);
  const revoked = await list();
  assert.equal(revoked.items.filter((i) => i.blocked).length, 3);
  assert.ok(!JSON.stringify(revoked).includes(policy.id));
  assert.equal((await run()).error?.code, "precondition_failed");
  const unavailableLink = revoked.items.find((i) => i.id === note.id)?.dependencies[0]?.unavailableLink;
  assert.ok(unavailableLink);
  const detach = { version: revoked.version, unavailableLink, remove: true };
  assert.equal((await capability("copilot.assets.review", { ...detach, target: method }, ada)).status, 403);
  assert.equal(
    (await capability("copilot.assets.review", { ...detach, target: memory, remove: false }, ada)).status,
    403,
  );
  await ok("copilot.assets.review", { ...detach, target: memory }, ada);
  assert.equal((await list()).items.filter((i) => i.blocked).length, 0);
  assert.equal((await capability("copilot.assets.review", { ...detach, target: memory }, ada)).status, 409);
});

copilotScenario(
  "asset dependencies on published methods survive turnover without sharing private notes",
  async (context, db) => {
    const { ada, ok, person, capability } = await workspace(context, db);
    const bob = await person("bob", "member");
    const admin = await person("ivy", "admin");
    for (const who of [ada, admin, bob]) await ok("copilot.agent.get", {}, who);
    const policy = await ok<{ id: string }>(
      "office.document.create",
      { name: "Policy for bank receipts", kind: "doc", text: "First edition" },
      ada,
    );
    const source = { kind: "knowledge", id: policy.id };
    const note = await ok<{ id: string }>("copilot.memory.save", { text: "My private bank exception" }, ada);
    const own = await ok<{ id: string }>(
      "copilot.skill.create",
      {
        name: "Review receipts",
        description: "Reconcile a bank receipt",
        instructions: "Cross-check the paid amount.",
      },
      ada,
    );
    const published = await ok<{ id: string }>("copilot.skill.publish", { id: own.id }, ada);
    const target = { kind: "skill", id: published.id };
    const list = (who: Headers) =>
      ok<{ version: string; items: { id: string; blocked: boolean }[] }>("copilot.assets.list", {}, who);
    const update = async (who: Headers, from = source) =>
      capability(
        "copilot.assets.review",
        {
          organization: true,
          version: (await list(who)).version,
          target,
          source: from,
        },
        who,
      );
    const blocked = async () => (await list(bob)).items.find((item) => item.id === published.id)?.blocked;
    assert.equal((await update(ada, { kind: "memory", id: note.id })).status, 403);
    assert.equal((await update(ada)).status, 200);
    assert.equal(await blocked(), true);
    const privateView = JSON.stringify(await list(bob));
    assert.ok(!privateView.includes(policy.id) && !privateView.includes(note.id));
    assert.equal((await capability("copilot.skill.copy", { id: published.id }, bob)).status, 412);
    await ok("drive.access.grant", { id: policy.id, subject: { kind: "members" }, role: "viewer" }, ada);
    assert.equal(await blocked(), false);
    assert.equal((await update(bob)).status, 403);
    await ok("office.doc.write", { id: policy.id, mode: "replace", text: "Second edition" }, ada);
    assert.equal(await blocked(), true);
    assert.equal((await update(admin)).status, 200);
    await ok("organization.member.remove", { userId: "ivy" }, ada);
    assert.equal(await blocked(), false);
    await ok("copilot.skill.copy", { id: published.id }, bob);
  },
);

copilotScenario("scheduled learning mines real approval paths and stops on a policy change", async (context, db) => {
  const day = 86_400_000;
  let offset = Math.ceil(Date.now() / day) * day + day / 2 - Date.now();
  const clock = () => Date.now() + offset;
  const { ada, ok, tool, person, database, until } = await workspace(
    context,
    db,
    MODULES + ",notifications,automation,approvals",
    clock,
  );
  const bob = await person("bob", "member", "default", 30 * day);
  const ivy = await person("ivy", "member", "default", 30 * day);
  await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
  await ok(
    "models.learning.policy.set",
    {
      scopeType: "organization",
      scopeId: "",
      app: "approvals",
      structureCapture: true,
      contentCapture: true,
      regionalDutiesConfirmed: true,
    },
    ada,
  );
  const step = (id: string, who: string) => ({
    kind: "step",
    id,
    mode: "any_one",
    label: id,
    target: { kind: "users", userIds: [who] },
  });
  const chain = (value: number) => ({
    nodes: [
      step("review", "bob"),
      {
        kind: "branch",
        id: "threshold",
        branches: [
          {
            id: "high",
            label: "Additional review",
            when: { kind: "leaf", field: "cost", op: "gt", value },
            steps: [step("second", "ivy")],
          },
        ],
        defaultSteps: [],
      },
    ],
  });
  const template = await ok<{ id: string }>(
    "approvals.template.create",
    {
      name: "Travel receipts",
      publish: true,
      formSchema: { fields: [{ id: "cost", type: "number", label: "Cost" }], amountFieldId: "cost" },
      chainSpec: chain(750),
    },
    ada,
  );
  const work = () => database.copilot.work("default", "ada");
  await until(work, (w) => !!w?.nextWake, "worker ready");
  for (const cost of [350, 751, 750, 980]) {
    const { id } = await ok<{ id: string }>(
      "approvals.request.create",
      { templateId: template.id, formValues: { cost } },
      ada,
    );
    await ok("approvals.request.decide", { id, decision: "approved" }, bob);
    if (cost > 750) await ok("approvals.request.decide", { id, decision: cost === 980 ? "declined" : "approved" }, ivy);
    const prior = (await work())?.learning?.day;
    offset += day;
    await until(
      work,
      (w) => !!w?.learning?.day && w.learning.day !== prior && (w.nextWake ?? 0) > clock(),
      "automatic learning finished",
    );
  }
  const { proposals } = await ok<{
    proposals: { id: string; draftPayload: { approvalRoute?: unknown; refusals: number } }[];
  }>("models.learning.proposals.list", { kind: "flow" }, ada);
  assert.equal(proposals.length, 1);
  assert.equal(proposals[0].draftPayload.refusals, 1);
  const { pendingProposals } = await ok<{
    pendingProposals: {
      draftPayload: {
        preview: {
          previewWrites: number;
          policyCheck: { expectedTemplateVersion: number; requireHumanReview: boolean };
          cases: { steps: { reviewers: { userId: string }[] }[] }[];
        };
      };
    }[];
  }>("models.learning.mine", {}, ada);
  const preview = pendingProposals[0].draftPayload.preview;
  assert.equal(preview.previewWrites, 0);
  assert.equal(preview.policyCheck.expectedTemplateVersion, 1);
  assert.equal(preview.policyCheck.requireHumanReview, true);
  assert.deepEqual(
    preview.cases.map((row) => row.steps.length),
    [1, 2],
  );
  assert.deepEqual(
    preview.cases.map((row) => row.steps.map((step) => step.reviewers[0].userId)),
    [["bob"], ["bob", "ivy"]],
  );
  const choice = await tool<{ flowId: string }>(
    "models_learning_proposals_decide",
    { id: proposals[0].id, decision: "accept" },
    ada,
  );
  assert.ok(!choice.isError, JSON.stringify(choice.value));
  const id = choice.value.flowId;
  const flow = await ok<{ enabled: boolean; draftRevision: number; definition: object }>(
    "automation.flow.get",
    { id },
    ada,
  );
  assert.equal(flow.enabled, false);
  assert.doesNotMatch(JSON.stringify(flow.definition), /bob|ivy|request\.decide/);
  const target = { id, revision: flow.draftRevision };
  const { findings } = await ok<{ findings: { severity: string }[] }>("automation.flow.verify", target, ada);
  assert.deepEqual(
    findings.filter((f) => f.severity === "error"),
    [],
  );
  await ok("automation.flow.turnon", target, ada);
  const governed = async () =>
    (
      await ok<{ governedFlows: { id: string; current: number; needsReview: boolean }[] }>(
        "models.learning.mine",
        {},
        ada,
      )
    ).governedFlows.find((item) => item.id === id);
  assert.equal((await governed())?.needsReview, false);
  const note = await ok<{ id: string }>("copilot.memory.save", { text: "I prefer a table for travel reviews." }, ada);
  const directory = () =>
    ok<{ version: string; items: { id: string; blocked: boolean }[] }>("copilot.assets.list", {}, ada);
  await ok(
    "copilot.assets.review",
    { target: { kind: "memory", id: note.id }, source: { kind: "flow", id }, version: (await directory()).version },
    ada,
  );
  const held = async () => (await directory()).items.find((item) => item.id === note.id)?.blocked;
  assert.equal(await held(), false);
  async function submit(cost: number) {
    const { run } = await ok<{ run: string }>(
      "automation.flow.run",
      { id, mode: "live", input: { values: { cost } } },
      ada,
    );
    const state = await until(
      () =>
        ok<{ state: string; answer: { id: string; needsReview?: boolean; status: string }; error?: string }>(
          "automation.run.get",
          { id: run },
          ada,
        ),
      (r) => ["done", "failed"].includes(r.state),
      "flow finished",
    );
    assert.equal(state.state, "done", JSON.stringify(state.error));
    return state.answer;
  }
  const request = await submit(895);
  assert.equal(request.status, "pending");
  const next = await ok<{ status: string }>("approvals.request.decide", { id: request.id, decision: "approved" }, bob);
  assert.equal(next.status, "pending");
  assert.equal(
    (await ok("approvals.request.decide", { id: request.id, decision: "declined" }, ivy)).status,
    "declined",
  );
  await ok("approvals.template.update", { id: template.id, publish: true, chainSpec: chain(990) }, ada);
  assert.equal((await governed())?.needsReview, true);
  assert.equal(await held(), true);
  assert.ok(
    (
      await tool(
        "approvals_request_create",
        { templateId: template.id, expectedTemplateVersion: 1, formValues: { cost: 895 } },
        ada,
      )
    ).isError,
  );
  assert.deepEqual(await submit(895), { needsReview: true });
  const linked = async () => {
    const accepted = await ok<{
      proposals: {
        draftPayload: {
          assetId: string;
          usage: { completed: number; review: number; failed: number; unverified: number; lastUsedAt: number };
        };
      }[];
    }>("models.learning.proposals.list", { kind: "flow", status: "accepted" }, ada);
    return accepted.proposals[0].draftPayload;
  };
  const { assetId, usage } = await linked();
  assert.equal(assetId, id);
  assert.deepEqual([usage.completed, usage.review, usage.failed, usage.unverified], [1, 1, 0, 0]);
  assert.ok(usage.lastUsedAt > 0);
  await database.automation.pruneExpiredRunDetails("default", clock() + day);
  assert.deepEqual((await linked()).usage, usage);
  assert.deepEqual((await ok("models.learning.proposals.list", { kind: "flow" }, ivy)).proposals, []);
  const reassigned = await ok<{ id: string }>(
    "approvals.template.create",
    {
      name: "Reassigned review",
      publish: true,
      formSchema: { fields: [{ id: "cost", type: "number", label: "Cost" }] },
      specialCases: { approverIsSubmitter: "skip" },
      chainSpec: { nodes: [step("first", "ada"), step("second", "bob")] },
    },
    ada,
  );
  const input = { templateId: reassigned.id, expectedTemplateVersion: 1, formValues: { cost: 100 } };
  const revised = await ok<{ steps: { skippedReason?: string }[] }>(
    "approvals.request.preview",
    { templateId: input.templateId, formValues: input.formValues },
    ada,
  );
  assert.ok(revised.steps[0].skippedReason);
  assert.ok((await tool("approvals_request_create", { ...input, requireHumanReview: true }, ada)).isError);
  assert.equal((await ok("approvals.request.create", input, ada)).status, "pending");
});

copilotScenario(
  "scheduled learning waits for clean evidence, notifies once and scopes a refusal to its routine",
  async (context, db) => {
    const day = 86_400_000;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(Math.ceil(Date.now() / day) * day + 12 * 3_600_000);
    const clock = reviewClock(schedule);
    const { ada, ok, database, until, advanceReview } = await workspace(
      context,
      db,
      MODULES + ",notifications",
      clock,
      schedule,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const notices = async () =>
      (await ok<{ notices: { title: string }[] }>("copilot.agent.conversation.get", {}, ada)).notices.filter((notice) =>
        notice.title.includes("suggested skill"),
      );
    const suggestions = async () =>
      (await ok<{ pendingProposals: { id: string }[] }>("models.learning.mine", { includeOffers: true }, ada))
        .pendingProposals;
    const advance = () => advanceReview(day);
    const observe = async (label: string, edited = false) => {
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.list.list", "todos.item.list"],
          objectTypes: [label],
          outcome: edited ? "edited" : "accepted",
        },
        ada,
      );
      await advance();
    };
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    await observe("Inspection", true);
    await observe("Inspection");
    await observe("Inspection");
    assert.equal((await notices()).length, 0);
    assert.equal((await suggestions()).length, 0);
    const [id] = (await work())?.learning?.deferredSkills ?? [];
    assert.ok(id);
    await observe("Inspection");
    assert.deepEqual(
      (await suggestions()).map((p) => p.id),
      [id],
    );
    assert.equal((await work())?.learning?.deferredSkills, undefined);
    await advance();
    assert.equal((await notices()).length, 1);
    await ok("models.learning.proposals.decide", { id, decision: "decline" }, ada);
    for (let i = 0; i < 3; i++) await observe("Handover");
    assert.equal((await suggestions()).length, 1);
    assert.equal((await notices()).length, 1);
    await advanceReview(4 * day);
    assert.equal((await notices()).length, 2);
    // The second inbox link remains live. A new job joins it, even
    // after the weekly cooldown, until the earlier decision is settled.
    for (let i = 0; i < 3; i++) await observe("Damage review");
    await advanceReview(5 * day);
    assert.equal((await suggestions()).length, 2);
    assert.equal((await notices()).length, 2);
    assert.equal((await work())?.learning?.announcedSkills?.length, 2);
  },
);

copilotScenario(
  "scheduled learning offers personal suggestions without a manual scan or a memory write",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + 12 * 3_600_000 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, tool, database, until } = await workspace(context, db, MODULES + ",notifications", clock);
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const preference = "I prefer a table for weekly summaries.";
    const notices = async () =>
      (await ok<{ notices: { title: string }[] }>("copilot.agent.conversation.get", {}, ada)).notices;
    const observe = async () => {
      await script([{ text: "Understood." }]);
      const { id } = await ok<{ id: string }>("copilot.run.start", { prompt: preference }, ada);
      await until(
        () => database.copilot.run("default", id),
        (run) => run?.state === "done",
        "the conversation finished",
      );
      await until(
        work,
        (state) => !!state?.learning?.preferences?.[0].observations.some((o) => o.run === id),
        "a private reference was recorded",
      );
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.item.list"],
          objectTypes: ["Browsing"],
          outcome: "accepted",
        },
        ada,
      );
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.list.list", "todos.item.list"],
          objectTypes: ["Agenda"],
          outcome: "accepted",
        },
        ada,
      );
    };
    await observe();
    await observe();
    assert.equal((await work())?.learning?.preferences?.[0].observations.length, 1);
    await until(work, (w) => !!w?.nextWake, "the agent scheduled its first check");
    for (let i = 1; i <= 4; i++) {
      const before = (await work())?.learning?.day;
      offset += day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "the daily check finished",
      );
      if (i < 3) {
        assert.deepEqual((await ok("models.learning.proposals.list", {}, ada)).proposals, []);
        assert.ok(!(await notices()).some((row) => row.title.includes(preference)));
        await observe();
      }
    }
    const result = await tool<{
      proposals: {
        kind: string;
        title: string;
        draftPayload: {
          methodPreview?: {
            effort: { potentialReduction: number };
            comparison: { estimatedFewerRequests: number };
            application: { task: string; mode: string };
          };
        };
      }[];
    }>("models_learning_proposals_list", {}, ada);
    assert.deepEqual(
      result.value.proposals.map((p) => p.kind),
      ["skill"],
    );
    assert.match(result.value.proposals[0].title, /Agenda/);
    assert.equal(result.value.proposals[0].draftPayload.methodPreview?.effort.potentialReduction, 1);
    assert.equal(result.value.proposals[0].draftPayload.methodPreview?.application.mode, "on_demand_skill");
    assert.equal(result.value.proposals[0].draftPayload.methodPreview?.application.task, "Agenda");
    // Four completed tasks on three distinct days.
    assert.equal(result.value.proposals[0].draftPayload.methodPreview?.comparison.estimatedFewerRequests, 4);
    assert.equal((await notices()).filter((row) => row.title.includes(preference)).length, 1);
    const { notifications } = await ok<{ notifications: { title: string; link?: string }[] }>(
      "notifications.notification.list",
      { app: "copilot" },
      ada,
    );
    assert.ok(!notifications.some((n) => n.link === "/#/my-learning"));
    assert.ok(
      notifications.some(
        (n) => n.link === "/#/notifications?source=copilot" && n.title.includes("recurring preference"),
      ),
    );
    const { items: inbox } = await ok<{
      items: { title: string; link?: string; popupSuppressed?: boolean; decision: boolean }[];
    }>("notifications.attention.list", { limit: 100 }, ada);
    assert.ok(
      inbox.filter(
        (entry) => entry.link === "/#/notifications?source=copilot" && entry.popupSuppressed && !entry.decision,
      ).length >= 2,
    );
    assert.ok(
      !JSON.stringify(notifications).includes(preference),
      "push notifications must not contain the person's words",
    );
    assert.deepEqual(await ok("copilot.memory.list", {}, ada), []);
    await ok("models.learning.optout.set", { structureOptOut: true }, ada);
    assert.ok(!(await notices()).some((row) => row.title.includes(preference)));
    await ok("models.learning.optout.set", { structureOptOut: false }, ada);
    assert.ok((await notices()).some((row) => row.title.includes(preference)));
    const note = await ok<{ id: string }>("copilot.memory.save", { text: preference }, ada);
    assert.ok(!(await notices()).some((row) => row.title.includes(preference)));
    await ok("copilot.memory.remove", { id: note.id }, ada);
    await script([{ text: "Understood." }]);
    const veto = await ok<{ id: string }>(
      "copilot.run.start",
      { prompt: preference + " Do not save this in memory." },
      ada,
    );
    await until(
      () => database.copilot.run("default", veto.id),
      (run) => run?.state === "done",
      "the opt-out finished",
    );
    await until(work, (w) => w?.learning?.preferences?.length === 0, "the earlier observations were withdrawn");
    assert.ok(!(await notices()).some((row) => row.title.includes(preference)));
    assert.deepEqual(await ok("copilot.memory.list", {}, ada), []);
  },
);

copilotScenario(
  "scheduled learning survives an invalid sort and keeps unhandled work for the next check",
  async (context, db) => {
    const day = 86_400_000;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(Math.ceil(Date.now() / day) * day + 12 * 3_600_000);
    const clock = reviewClock(schedule);
    const { ada, ok, database, until, advanceReview } = await workspace(context, db, MODULES, clock, schedule);
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    await until(
      () => database.copilot.work("default", "ada"),
      (w) => !!w?.nextWake,
      "worker ready",
    );
    const inbox = () => database.copilot.inbox("default", "ada", 10);
    await database.copilot.addInbox({
      workspace: "default",
      person: "ada",
      source: { kind: "event", name: "fixture.updated" },
      id: "unresolved",
      text: "A new assignment arrived.",
      at: clock(),
    });
    await fetch(`http://127.0.0.1:${stub.port}/stub/script`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        model: "gpt-4.1-mini",
        responses: [{ text: "Invalid." }, { text: JSON.stringify({ decisions: ["ignore"] }) }],
      }),
    });
    await advanceReview(day);
    assert.deepEqual(
      (await inbox()).map((item) => item.id),
      ["unresolved"],
    );
    await advanceReview(day);
    await until(inbox, (items) => !items.length, "the next check handled the original change");
  },
);

copilotScenario(
  "scheduled learning separates adjacent jobs, ambiguous prompts and reassigned work",
  async (context, db) => {
    const day = 86_400_000;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(Math.ceil(Date.now() / day) * day + 12 * 3_600_000);
    const clock = reviewClock(schedule);
    const { ada, ok, database, until, advanceReview } = await workspace(
      context,
      db,
      MODULES + ",notifications",
      clock,
      schedule,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const next = () => advanceReview(day);
    const record = (label: string, extended = false) =>
      ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.list.list", "todos.item.list", ...(extended ? ["calendar.calendar.list"] : [])],
          objectTypes: [label],
          outcome: "accepted",
        },
        ada,
      );
    const offers = async () =>
      (
        await ok<{ pendingProposals: { id: string; title: string }[] }>(
          "models.learning.mine",
          { includeOffers: true },
          ada,
        )
      ).pendingProposals;
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    for (let i = 0; i < 3; i++) {
      await record("Harbor station returns");
      await record("Harbor station repairs", true);
      if (i < 2) await record("Dispatch billing");
      await next();
    }
    const accept = async (count: number) => {
      const pending = await offers();
      assert.equal(pending.length, count);
      const { createdSkillId: id } = await ok<{ createdSkillId: string }>(
        "models.learning.proposals.decide",
        { id: pending[0].id, decision: "accept" },
        ada,
      );
      await ok("copilot.skill.turnon", { id }, ada);
      return { id, title: pending[0].title };
    };
    const first = await accept(2);
    await next();
    const second = await accept(1);
    const run = async (prompt: string, method?: string, explicit?: string) => {
      await script([
        ...(method ? [{ text: JSON.stringify({ method }), promptIncludes: "choices" }] : []),
        { text: "Checked." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt, ...(explicit && { skills: [explicit] }) },
        ada,
      );
      await until(
        () => database.copilot.run("default", id),
        (r) => r?.state === "done",
        "checked the active methods",
      );
      const { run } = await ok<{
        run: { skills?: { id: string }[]; steps: { capability: string; outcome: string }[] };
      }>("copilot.run.read", { id }, ada);
      if (
        !explicit &&
        method !== "none" &&
        prompt.endsWith("Use read-only checks.") &&
        (method === "1" || prompt.includes("station repairs"))
      )
        assert.deepEqual(
          run.steps.filter((step) => step.outcome === "done").map((step) => step.capability),
          ["todos.list.list", "todos.item.list", "calendar.calendar.list"],
        );
      return run.skills?.map((s) => s.id) ?? [];
    };
    assert.deepEqual(await run("Translate a memo for Harbor station."), []);
    assert.deepEqual(await run("Check Harbor station repairs."), [
      first.title.includes("repairs") ? first.id : second.id,
    ]);
    const repairs = first.title.includes("repairs") ? first : second;
    const question = "Which maintenance tasks are still open for the Harbor station workshop?";
    assert.deepEqual(await run(question, "1"), [repairs.id]);
    assert.deepEqual(await run("Which delivery tasks are missing at Harbor station?", "none"), []);
    assert.deepEqual(await run("Check Harbor station repairs.", undefined, repairs === first ? second.id : first.id), [
      repairs === first ? second.id : first.id,
    ]);
    const generic = await ok<{ id: string }>(
      "copilot.skill.create",
      { name: "Release checklist", description: "Read the outstanding bookings.", instructions: "Read the bookings." },
      ada,
    );
    await ok("copilot.skill.turnon", { id: generic.id }, ada);
    assert.deepEqual(await run("Check Harbor station repairs. Use read-only checks."), [repairs.id]);
    assert.deepEqual(await run(question + " Use read-only checks.", "1"), [repairs.id]);
    // The relevant item is beyond the first page even if the repository
    // orders lists newest first. Do not leak the expected reference in the prompt.
    for (let index = 0; index < 25; index++) {
      await ok(
        "todos.item.create",
        {
          title:
            index === 12
              ? "Harbor station repairs 2031-08-12 HX750"
              : "Harbor station repairs 2031-08-06 item " + index,
        },
        ada,
      );
    }
    assert.deepEqual(await run("Check Harbor station repairs for 2031-08-12. Use read-only checks."), [repairs.id]);
    const calls = (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
      tools?: string[];
      messages?: unknown[];
    }[];
    assert.ok(JSON.stringify(calls.at(-1)?.messages).includes("HX750"));
    // The provider may omit schemas once the reads have run. Inspect the
    // executed steps above and ensure no writes are offered with read-only checks.
    assert.ok(!calls.at(-1)?.tools?.includes("todos_item_create"));
    assert.deepEqual(await run("Check the Harbor station equipment queue with read-only checks.", "none"), []);
    assert.deepEqual(await run("Check an unrelated project. Use read-only checks."), []);
    await ok("copilot.skill.turnoff", { id: generic.id }, ada);
    // Same active personal method under a spelling variant. The same
    // operation sequence for a different job must still reach the inbox.
    for (let i = 0; i < 3; i++) {
      await record("Harbor   station REPAIRS", true);
      await record("Harbor station inspections", true);
      await next();
    }
    const additions = await offers();
    assert.equal(additions.length, 1);
    assert.match(additions[0].title, /inspections/);
    await ok("models.learning.proposals.decide", { id: additions[0].id, decision: "decline" }, ada);
    const role = await ok<{ id: string }>("organization.role.create", { name: "Billing lead" }, ada);
    await ok("organization.role.holder.assign", { roleId: role.id, userId: "ada", departmentId: null }, ada);
    assert.deepEqual(await run(question), []);
    for (let i = 0; i < 3; i++) {
      await record("Dispatch billing");
      await next();
      assert.equal((await offers()).length, 0);
    }
    // A new title in the same department still starts a fresh duty.
    await record("Dispatch billing");
    await next();
    assert.equal((await offers()).length, 0);
    await advanceReview(11 * day);
    await record("Dispatch billing");
    await next();
    assert.equal((await offers()).length, 0);
    await record("Dispatch billing");
    await next();
    assert.equal((await offers()).length, 1);
  },
);

copilotScenario(
  "scheduled learning revises only the original private skill after two verified business corrections",
  async (context, db) => {
    const day = 86_400_000;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(Math.ceil(Date.now() / day) * day + 12 * 3_600_000);
    const clock = reviewClock(schedule);
    const { ada, ok, database, until, advanceReview } = await workspace(
      context,
      db,
      MODULES + ",notifications,chat",
      clock,
      schedule,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const next = () => advanceReview(day);
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    const repeat = async (subject: string) => {
      for (let i = 0; i < 3; i++) {
        await ok(
          "models.learning.capture.record",
          {
            kind: "trajectory",
            app: "todos",
            capabilityIds: ["todos.list.list", "todos.item.list"],
            objectTypes: [subject],
            outcome: "accepted",
          },
          ada,
        );
        await next();
      }
    };
    await repeat("Inventory reconciliation");
    const {
      pendingProposals: [offer],
    } = await ok<{ pendingProposals: { id: string }[] }>("models.learning.mine", {}, ada);
    const { createdSkillId: id } = await ok<{ createdSkillId: string }>(
      "models.learning.proposals.decide",
      { id: offer.id, decision: "accept" },
      ada,
    );
    await ok("copilot.skill.turnon", { id }, ada);
    const read = () =>
      ok<{ revision: number; instructions: string; active: boolean }>("copilot.skill.get", { id }, ada);
    const start = await read();
    const run = async (correction: boolean) => {
      await script([
        { toolCalls: [{ name: "todos_list_list", arguments: {} }] },
        { toolCalls: [{ name: "todos_item_list", arguments: {} }] },
        { text: "There are 14 open items." },
      ]);
      const { id: run } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Reconcile the inventory.", skills: [id] },
        ada,
      );
      await until(
        () => database.copilot.run("default", run),
        (r) => r?.state === "done",
        "the skill ran",
      );
      await ok(
        "models.learning.capture.record",
        {
          kind: "ai_outcome",
          app: "chat",
          audience: "private",
          sourceResourceType: "copilot.run",
          sourceResourceId: run,
          objectTypes: [correction ? "draft_sent:business" : "draft_sent"],
          outcome: correction ? "edited" : "accepted",
        },
        ada,
      );
      await next();
    };
    await run(true);
    assert.equal((await read()).revision, start.revision);
    await run(true);
    const corrected = await read();
    assert.ok(corrected.revision > start.revision);
    assert.equal(corrected.active, true);
    assert.match(corrected.instructions, /Match each value to its source/);
    assert.doesNotMatch(corrected.instructions, /14 open items/);
    await advanceReview(32 * day);
    // Do not supply either the method ID or tool calls. The exact revision
    // installed by the repair must still perform both checks on its own.
    await script([{ text: "Inventory checked." }]);
    const automatic = await ok<{ id: string }>(
      "copilot.run.start",
      { prompt: "Check Inventory reconciliation. Use read-only checks." },
      ada,
    );
    const reused = await until(
      () => database.copilot.run("default", automatic.id),
      (r) => r?.state === "done",
      "the repaired skill ran automatically",
    );
    assert.deepEqual(
      reused?.steps.map((step) => step.capability),
      ["todos.list.list", "todos.item.list"],
    );
    await run(false);
    assert.equal((await read()).revision, corrected.revision);
    const offers = async () =>
      (await ok<{ pendingProposals: { kind: string }[] }>("models.learning.mine", {}, ada)).pendingProposals.filter(
        (p) => p.kind === "skill",
      );
    await repeat("INVENTORY   reconciliation");
    assert.equal((await offers()).length, 0);
    await ok(
      "copilot.skill.update",
      { id, expectedRevision: corrected.revision, instructions: start.instructions },
      ada,
    );
    const authored = await read();
    await run(true);
    await run(true);
    assert.deepEqual(await read(), authored);
    await repeat("Inventory   RECONCILIATION");
    assert.equal((await offers()).length, 1);
  },
);

copilotScenario(
  "scheduled learning recommends an endorsed method only to its contributor and never publishes it",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + 12 * 3_600_000 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, person, database, until } = await workspace(context, db, MODULES + ",notifications", clock);
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const bob = await person("bob", "member");
    const role = await ok<{ id: string }>("organization.role.create", { name: "Agenda coordinator" }, ada);
    const assignment = await ok<{ id: string }>(
      "organization.role.holder.assign",
      { roleId: role.id, userId: "ada", departmentId: null },
      ada,
    );
    const work = () => database.copilot.work("default", "ada");
    const nextDay = async () => {
      const before = (await work())?.learning?.day;
      offset += day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "day completed",
      );
    };
    await until(work, (w) => !!w?.nextWake, "the agent has scheduled the next check");
    for (let i = 0; i < 3; i++) {
      await ok("todos.list.list", {}, ada);
      await ok("todos.item.list", {}, ada);
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.list.list", "todos.item.list"],
          objectTypes: ["Agenda"],
          outcome: "accepted",
        },
        ada,
      );
      await nextDay();
    }
    const { pendingProposals } = await ok<{ pendingProposals: { id: string }[] }>("models.learning.mine", {}, ada);
    assert.equal(pendingProposals.length, 1);
    const { createdSkillId } = await ok<{ createdSkillId: string }>(
      "models.learning.proposals.decide",
      { id: pendingProposals[0].id, decision: "accept" },
      ada,
    );
    await ok("copilot.skill.turnon", { id: createdSkillId }, ada);
    type Item = {
      id: string;
      blocked: boolean;
      value?: { action: string; completed: number; endorsed: number; fewerRequests?: number };
    };
    const list = async (user: typeof ada, reviewOnly = false) =>
      (await ok<{ items: Item[] }>("copilot.assets.list", { reviewOnly }, user)).items.find(
        (item) => item.id === createdSkillId,
      );
    const value = async () => (await list(ada))?.value;
    let rating = "";
    for (let i = 1; i <= 3; i++) {
      await script([
        { toolCalls: [{ name: "todos_list_list", arguments: {} }] },
        { toolCalls: [{ name: "todos_item_list", arguments: {} }] },
        { text: "Checked the agenda." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Review my agenda.", skills: [createdSkillId] },
        ada,
      );
      await until(
        () => database.copilot.run("default", id),
        (run) => run?.state === "done",
        "the task finished",
      );
      await until(value, (result) => result?.completed === i, "the recorded use is available");
      assert.equal((await value())?.action, "keep", "finishing a run alone is not evidence of use");
      rating = (await ok<{ id: string }>("copilot.feedback.submit", { outputId: id, verdict: "good" }, ada)).id;
      if (i < 3) assert.equal((await value())?.action, "keep");
      await nextDay();
    }
    assert.equal((await value())?.fewerRequests, 3);
    assert.equal((await list(ada, true))?.value?.action, "promote");
    assert.equal((await work())?.assetValidation?.count, 1);
    assert.equal(await list(bob), undefined);
    assert.equal((await value())?.endorsed, 3);
    await ok("copilot.feedback.delete", { id: rating }, ada);
    assert.equal((await value())?.action, "keep");
    assert.equal(await list(ada, true), undefined);
    assert.equal((await list(ada))?.blocked, false);
    await ok("organization.role.holder.remove", { id: assignment.id }, ada);
    assert.equal((await list(ada))?.blocked, true);
    await nextDay();
    const current = await ok<{ pendingProposals: unknown[] }>("models.learning.mine", {}, ada);
    assert.equal(current.pendingProposals.length, 0);
    await ok("models.learning.optout.set", { structureOptOut: true }, ada);
    assert.equal(await value(), undefined);
  },
);

copilotScenario(
  "scheduled learning lets the recipient decline, save or activate from the inbox and nominate a reviewed flow",
  async (context, db) => {
    const day = 86_400_000;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(Math.ceil(Date.now() / day) * day + day / 2);
    const clock = reviewClock(schedule);
    const { ada, person, ok, database, until, capability, tool } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation",
      clock,
      schedule,
    );
    const bob = await person("bob", "member", "default", 40 * day);
    const ivy = await person("ivy", "member", "default", 40 * day);
    const other = await person("dan", "member", "default", 40 * day);
    const department = await ok<{ id: string; groupId: string }>(
      "organization.department.create",
      { name: "Receivables" },
      ada,
    );
    for (const userId of ["bob", "ivy"])
      await ok("organization.member.departments.set", { userId, primaryDepartmentId: department.id }, ada);
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    await ok(
      "calendar.workinghours.save",
      {
        rules: {
          timeZone: "UTC",
          workingDays: [1, 2, 3, 4, 5, 6, 7],
          hours: [{ start: "00:00", end: "23:59" }],
          holidays: [],
          exceptions: [],
        },
        expectedVersion: 0,
      },
      bob,
    );
    await ok("copilot.agent.get", {}, bob);
    const work = () => database.copilot.work("default", "bob");
    await until(work, (w) => !!w?.nextWake, "Bob's automatic check was scheduled");
    for (let week = 0; week < 4; week++) {
      for (const label of ["Alpha", "Beta", "Gamma", "Delta"]) {
        await ok(
          "models.learning.capture.record",
          {
            kind: "trajectory",
            app: "todos",
            capabilityIds: ["todos.item.list"],
            objectTypes: [label],
            outcome: "accepted",
          },
          bob,
        );
      }
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "calendar",
          capabilityIds: ["calendar.calendar.list"],
          objectTypes: ["Old department"],
          outcome: "accepted",
        },
        bob,
      );
      const prior = (await work())?.learning?.day;
      schedule.advance((week === 3 ? 1 : 7) * day);
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== prior && (w.nextWake ?? 0) > clock(),
        "the next check finished",
      );
    }
    const { items } = await ok<{ items: { id: string; actions: { id: string }[]; resource: { id: string } }[] }>(
      "notifications.attention.list",
      { kind: "models.learning.proposal", limit: 100 },
      bob,
    );
    assert.equal(items.length, 5);
    const pending = async () =>
      (
        await ok<{ proposals: { id: string; title: string; kind: string }[] }>(
          "models.learning.proposals.list",
          { status: "proposed", kind: "flow" },
          bob,
        )
      ).proposals;
    assert.equal(
      (
        await capability(
          "notifications.attention.act",
          {
            id: items[0].id,
            actionId: "hand_over",
            delegateUserId: "ivy",
            via: "card",
          },
          bob,
        )
      ).status,
      403,
    );
    const old = (await pending()).find((p) => p.title.includes("Old department"))!;
    const cards = items.filter((item) => item.resource.id !== old.id);
    const decide = "models.learning.proposals.decide";
    let active: string | undefined;
    for (const [i, actionId] of ["decline", "accept", "enable"].entries()) {
      const item = cards[i];
      assert.deepEqual(
        item.actions.map((a) => a.id),
        ["accept", "enable", "decline"],
      );
      const { result } = await ok<{
        result: { flowId?: string; proposal: { id: string; draftPayload: Record<string, unknown> } };
      }>("notifications.attention.act", { id: item.id, actionId, via: "card" }, bob);
      assert.equal((await capability(decide, { id: item.resource.id, decision: "accept" }, bob)).status, 409);
      if (actionId === "decline") {
        assert.equal(result.flowId, undefined);
        assert.deepEqual(result.proposal.draftPayload, {});
        const list = await ok<{ proposals: { id: string }[] }>("models.learning.proposals.list", {}, bob);
        assert.ok(!list.proposals.some((p) => p.id === item.resource.id));
        continue;
      }
      const flow = await ok<{ enabled: boolean }>("automation.flow.get", { id: result.flowId }, bob);
      assert.equal(flow.enabled, actionId === "enable");
      if (flow.enabled) active = result.flowId;
      if (actionId !== "accept") continue;
      const submit = { id: item.resource.id, decision: "nominate", departmentGroupId: department.groupId };
      const nomination = await tool<{ proposal: { id: string; draftPayload: object } }>(
        "models_learning_proposals_decide",
        submit,
        bob,
      );
      assert.ok(!nomination.isError, JSON.stringify(nomination.value));
      assert.doesNotMatch(JSON.stringify(nomination.value.proposal.draftPayload), /Alpha|Beta|Gamma|bob/);
      assert.equal((await capability(decide, submit, bob)).status, 409);
      const review = { id: nomination.value.proposal.id, decision: "accept" };
      assert.equal((await capability(decide, review, bob)).status, 403);
      const change = async (action: string) =>
        ok(
          "copilot.assets.review",
          {
            target: { kind: "flow", id: result.flowId },
            action,
            version: (await ok<{ version: string }>("copilot.assets.list", {}, bob)).version,
          },
          bob,
        );
      await change("retire");
      assert.equal((await capability(decide, review, ada)).status, 403);
      await change("renew");
      const published = await ok<{ flowId: string }>(decide, review, ada);
      assert.notEqual(published.flowId, result.flowId);
      const read = (who: Headers) => capability("automation.flow.get", { id: published.flowId }, who);
      assert.equal((await read(ivy)).body.enabled, false);
      assert.notEqual((await read(other)).status, 200);
      await ok("organization.member.departments.set", { userId: "dan", primaryDepartmentId: department.id }, ada);
      assert.equal((await read(other)).status, 200);
    }
    // The remaining identical suggestion predates the activation. Even a stale
    // direct action must not create a second job for the same person.
    assert.deepEqual(
      (await pending()).map((p) => p.id),
      [old.id],
    );
    assert.equal((await capability(decide, { id: cards[3].resource.id, decision: "enable" }, bob)).status, 409);
    assert.ok(active);
    const guarded = async () => (await ok<{ blocked: boolean }>("copilot.assets.check", { id: active }, bob)).blocked;
    assert.equal(await guarded(), false);
    // Reopen a pre-stamp flow. Only the original captured trajectories can
    // establish a department. A missing history cannot silently grant access.
    const source = (await database.processOps.listProposals("default", { targetUserId: "bob", assets: [active] }))[0];
    const remaining = (await database.processOps.getProposal("default", cards[3].resource.id))!;
    const weekday = source.draftPayload.weekday === "Monday" ? "Friday" : "Monday";
    const differentDay = { ...remaining.draftPayload, weekday };
    await database.processOps.putProposal({ ...remaining, draftPayload: differentDay });
    assert.ok(
      (await pending()).some((p) => p.id === remaining.id),
      "a different job can have another cadence",
    );
    await database.processOps.putProposal({
      ...remaining,
      draftPayload: { ...differentDay, label: source.draftPayload.label },
    });
    assert.ok(!(await pending()).some((p) => p.id === remaining.id), "weekday drift alone cannot duplicate a job");
    assert.equal((await capability(decide, { id: remaining.id, decision: "enable" }, bob)).status, 409);
    await database.processOps.putProposal(remaining);
    const { observedDepartment, observedProject, ...legacy } = source.draftPayload;
    assert.equal(observedDepartment, department.id);
    assert.equal(observedProject, null);
    await database.processOps.putProposal({ ...source, draftPayload: legacy });
    const provenance = async () =>
      (
        await ok<{ items: { id: string; method?: { origin: string; issue?: string } }[] }>(
          "copilot.assets.list",
          {},
          bob,
        )
      ).items.find((item) => item.id === active)?.method;
    assert.equal((await provenance())?.origin, "recovered");
    assert.equal(await guarded(), false);
    await database.processOps.putProposal({ ...source, draftPayload: legacy, evidenceCount: 2001 });
    assert.equal((await provenance())?.issue, "unverified");
    assert.equal(await guarded(), true);
    await database.processOps.putProposal({ ...source, draftPayload: legacy });
    const next = await ok<{ id: string }>("organization.department.create", { name: "Support" }, ada);
    await ok("organization.member.departments.set", { userId: "bob", primaryDepartmentId: next.id }, ada);
    assert.equal(await guarded(), true);
    assert.equal((await provenance())?.issue, "department");
    assert.deepEqual(await pending(), []);
    assert.equal((await capability(decide, { id: old.id, decision: "accept" }, bob)).status, 409);
    assert.ok((await tool("models_learning_proposals_decide", { id: old.id, decision: "enable" }, bob)).isError);
    assert.equal((await capability(decide, { id: cards[2].resource.id, decision: "nominate" }, bob)).status, 403);
    const runs = () => database.automation.documentRuns("default", { flow: active, limit: 10 });
    schedule.advance(7 * day);
    const blocked = await until(
      runs,
      (rows) => rows.some((run) => run.reason === "dependency"),
      "the old job was suppressed",
    );
    const skipped = blocked.find((run) => run.reason === "dependency")!;
    assert.equal(skipped.state, "suppressed");
    assert.deepEqual(await database.automation.steps(skipped.id), []);
    await ok("organization.member.departments.set", { userId: "bob", primaryDepartmentId: department.id }, ada);
    schedule.advance(7 * day);
    await until(
      runs,
      (rows) => rows.some((run) => run.at > skipped.at && run.state === "done"),
      "the next occurrence ran after the original duty resumed",
    );
  },
);

copilotScenario(
  "scheduled learning traces actual document reads and rejects a superseded suggestion",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + 12 * 3_600_000 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, capability, database, until, untilReads } = await workspace(
      context,
      db,
      MODULES + ",notifications",
      clock,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const file = await ok<{ id: string }>(
      "office.document.create",
      { kind: "doc", name: "Returns guide", text: "Retain receipts." },
      ada,
    );
    const work = () => database.copilot.work("default", "ada");
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    for (let i = 0; i < 3; i++) {
      await script([
        { toolCalls: [{ name: "office_doc_read", arguments: { id: file.id } }] },
        { text: "Retain receipts." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Read the Returns guide and summarize the requirements.", attachments: [file.id] },
        ada,
      );
      const run = await until(
        () => database.copilot.run("default", id),
        (result) => result?.state === "done" || result?.state === "failed",
        "the document was read",
      );
      assert.ok(
        run?.steps.some((step) => step.capability === "office.doc.read" && step.outcome === "done"),
        JSON.stringify([run?.state, run?.steps.map((s) => [s.capability, s.outcome])]),
      );
      await untilReads(i + 1);
      const before = (await work())?.learning?.day;
      offset += day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "the daily review finished",
      );
    }
    const mine = () =>
      ok<{ pendingProposals: { id: string; draftPayload: { sourcePreview?: { id: string; name: string } } }[] }>(
        "models.learning.mine",
        {},
        ada,
      );
    const suggestion = (await mine()).pendingProposals.find((item) => item.draftPayload.sourcePreview?.id === file.id);
    assert.equal(suggestion?.draftPayload.sourcePreview?.name, "Returns guide");
    assert.ok(suggestion);
    await ok("office.doc.write", { id: file.id, mode: "replace", text: "Use the return portal." }, ada);
    assert.ok(!(await mine()).pendingProposals.some((item) => item.id === suggestion.id));
    assert.equal(
      (await capability("models.learning.proposals.decide", { id: suggestion.id, decision: "accept" }, ada)).status,
      409,
    );
  },
);

copilotScenario(
  "scheduled learning binds only repeated whole-document sets and reviews each changed source",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + 12 * 3_600_000 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, person, database, until, untilReads } = await workspace(
      context,
      db,
      MODULES + ",notifications,knowledge",
      clock,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const bob = await person("bob", "member");
    const terms = await ok<{ id: string }>(
      "office.document.create",
      { kind: "doc", name: "Rates", text: "Calculate the rebate on settled invoices at 6%." },
      ada,
    );
    const limits = await ok<{ id: string }>(
      "office.document.create",
      { kind: "doc", name: "Finance limits", text: "Approval limit above 3200." },
      bob,
    );
    const access = { id: limits.id, subject: { kind: "user", id: "ada" } };
    await ok("drive.access.grant", { ...access, role: "viewer" }, bob);
    const work = () => database.copilot.work("default", "ada");
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    const mine = async () =>
      (
        await ok<{
          pendingProposals: {
            id: string;
            draftPayload: {
              sourcePreviews?: { id: string }[];
              methodPreview?: { effort: { potentialReduction: number } };
            };
          }[];
        }>("models.learning.mine", {}, ada)
      ).pendingProposals;
    const ids = [terms.id, limits.id];
    for (let i = 0; i < 4; i++) {
      if (i === 1)
        await ok("office.doc.write", { id: limits.id, mode: "replace", text: "Approval limit above 2800." }, bob);
      const attachments = i % 2 ? [...ids].reverse() : ids;
      await script([
        ...attachments.map((id) => ({ toolCalls: [{ name: "office_doc_read", arguments: { id } }] })),
        { text: i === 0 ? "Rebate 6%, approval limit 3200." : "Rebate 6%, approval limit 2800." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Read both documents and check the rebate limit.", attachments },
        ada,
      );
      await until(
        () => database.copilot.run("default", id),
        (r) => r?.state === "done",
        "both documents were read",
      );
      await untilReads(i + 1);
      const before = (await work())?.learning?.day;
      offset += day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "the daily review finished",
      );
      if (i < 3) assert.equal((await mine()).length, 0);
    }
    const [offer] = await mine();
    assert.deepEqual(offer?.draftPayload.sourcePreviews?.map((doc) => doc.id).sort(), [...ids].sort());
    assert.equal(offer.draftPayload.methodPreview?.effort.potentialReduction, 1);
    const saved = await ok<{ createdSkillId: string }>(
      "models.learning.proposals.decide",
      { id: offer.id, decision: "accept" },
      ada,
    );
    const target = { kind: "skill", id: saved.createdSkillId };
    const list = () =>
      ok<{
        version: string;
        items: {
          id: string;
          blocked: boolean;
          value?: { action: string; corrected: number; completed: number; fewerRequests?: number };
          dependencies: { resultConflict?: boolean; source?: { id: string } }[];
        }[];
      }>("copilot.assets.list", {}, ada);
    const method = async () => (await list()).items.find((item) => item.id === target.id)!;
    assert.equal((await method()).dependencies.length, 2);
    await ok("copilot.skill.turnon", { id: target.id }, ada);
    const select = async (attachments: string[], prompt = "Verify the rebate limit.") => {
      await script([{ text: "Read the attached guides." }]);
      const { id } = await ok<{ id: string }>("copilot.run.start", { prompt, attachments }, ada);
      const run = await until(
        () => database.copilot.run("default", id),
        (r) => r?.state === "done",
        "the skill check finished",
      );
      return !!run?.skills?.some((skill) => skill.id === target.id && skill.how === "fits");
    };
    assert.equal(await select(ids), true);
    assert.equal((await method()).value, undefined, "Selecting a method without running its tools earns no credit");
    for (let i = 0; i < 2; i++) {
      offset += day;
      await script([
        ...ids.map((id) => ({ toolCalls: [{ name: "office_doc_read", arguments: { id } }] })),
        { text: "Rebate 6%, approval limit above 2800." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Verify the rebate limit.", attachments: ids },
        ada,
      );
      await until(
        () => database.copilot.run("default", id),
        (r) => r?.state === "done",
        "the method ran",
      );
      await until(method, (item) => item.value?.completed === 1, "the current revision earned one use");
      assert.equal((await method()).value?.fewerRequests, 1);
      await ok("copilot.feedback.submit", { outputId: id, verdict: "bad", reasons: ["inaccurate"] }, ada);
      await until(method, (item) => item.value?.corrected === i + 1, "explicit feedback superseded completion");
      assert.equal((await method()).value?.fewerRequests, undefined);
    }
    const advice = await ok<{ version: string; items: { id: string; value?: { action: string } }[] }>(
      "copilot.assets.list",
      { reviewOnly: true },
      ada,
    );
    assert.equal(advice.items.find((item) => item.id === target.id)?.value?.action, "update");
    assert.equal(await select(ids), false);
    await ok("copilot.assets.review", { target, action: "renew", version: advice.version, reviewOnly: true }, ada);
    assert.equal(await select(ids), true);
    assert.equal(await select(ids, "Translate the rebate limit into French."), false);
    assert.equal(await select(ids, "Check the supplier name and contact details."), false);
    assert.equal(await select(ids, "Do not check the rebate limit. Send both documents."), false);
    assert.equal(await select(ids, "Compare the rebate limit and publish a summary."), false);
    assert.equal(await select(ids, "Verify the rebate limit again."), true);
    const byAlias = "Verify the discount limit.";
    const change = (expectedRevision: number, mappings?: object[]) =>
      ok<{ revision: number }>(
        "knowledge.ontology.change",
        {
          expectedWorkspace: "default",
          expectedRevision,
          ...(mappings ? { action: "draft", mappings } : { action: "publish" }),
        },
        ada,
      );
    const draft = await change(0, [
      {
        id: "org.Rebate",
        kind: "type",
        source: "Topic",
        description: "Rebates",
        aliases: ["rebate", "discount"],
        fields: [{ name: "name", source: "name" }],
      },
    ]);
    assert.equal(await select(ids, byAlias), false);
    const active = await change(draft.revision);
    assert.equal(await select(ids, byAlias), true);
    assert.equal(await select(ids, "Check the discount vehicle."), false);
    assert.equal(await select(ids, "Translate the discount limit."), false);
    await change((await change(active.revision, [])).revision);
    assert.equal(await select(ids, byAlias), false);
    assert.equal(await select([terms.id]), false);

    // A successful tool call does not establish that the conclusion was correct.
    await script([
      ...ids.map((id) => ({ toolCalls: [{ name: "office_doc_read", arguments: { id } }] })),
      { text: "Rebate 6%, approval limit below 2800." },
    ]);
    const dispute = await ok<{ id: string }>(
      "copilot.run.start",
      { prompt: "Verify the rebate limit.", attachments: ids },
      ada,
    );
    await until(
      () => database.copilot.run("default", dispute.id),
      (r) => r?.state === "done",
      "both sources were consulted",
    );
    const blocked = await until(method, (item) => item.blocked, "a conflicting outcome suspended the skill");
    assert.deepEqual(
      blocked.dependencies.filter((edge) => edge.resultConflict).map((edge) => edge.source?.id),
      [limits.id],
    );
    assert.equal(await select(ids), false);
    await ok(
      "copilot.assets.review",
      { target, source: { kind: "knowledge", id: limits.id }, version: (await list()).version },
      ada,
    );
    assert.equal(await select(ids), true);

    const label = await ok<{ id: string }>(
      "drive.label.definition.create",
      { name: "Confidential", rules: { noDownload: true } },
      ada,
    );
    const classification = { id: terms.id, labelId: label.id };
    await ok("drive.file.label.set", classification, ada);
    assert.equal((await method()).blocked, true);
    assert.equal(await select(ids), false);
    await ok("drive.file.label.remove", classification, ada);
    assert.equal((await method()).blocked, false);
    await ok("office.doc.write", { id: terms.id, mode: "replace", text: "Use 7%." }, ada);
    await ok("office.doc.write", { id: limits.id, mode: "replace", text: "Above 2500." }, bob);
    for (const id of ids) {
      const directory = await list();
      assert.equal(directory.items.find((item) => item.id === target.id)?.blocked, true);
      assert.equal(await select(ids), false);
      await ok("copilot.assets.review", { target, source: { kind: "knowledge", id }, version: directory.version }, ada);
    }
    assert.equal((await method()).blocked, false);
    assert.equal(await select(ids, "Summarize the rebate limit."), false);
    await ok("drive.access.revoke", access, bob);
    assert.equal((await method()).blocked, true);
    assert.ok(!JSON.stringify(await method()).includes(limits.id));
  },
);

copilotScenario(
  "scheduled learning uses both inspected documents in a weekly draft and blocks it on a change",
  async (context, db) => {
    const day = 86_400_000;
    let offset = Math.ceil(Date.now() / day) * day + 12 * 3_600_000 - Date.now();
    const clock = () => Date.now() + offset;
    const { ada, ok, database, until, untilReads, tool } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation",
      clock,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const files: string[] = [];
    for (const name of ["Forecast", "Allocations"]) {
      const { id } = await ok<{ id: string }>(
        "office.document.create",
        { kind: "doc", name, text: name + " for the quarter." },
        ada,
      );
      files.push(id);
    }
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    for (let week = 0; week < 4; week++) {
      const attachments = week % 2 ? [...files].reverse() : files;
      await script([
        ...attachments.map((id) => ({ toolCalls: [{ name: "office_doc_read", arguments: { id } }] })),
        { text: "Forecast and allocations for this quarter." },
      ]);
      const { id } = await ok<{ id: string }>(
        "copilot.run.start",
        { prompt: "Compare the forecast and allocations for this quarter.", attachments },
        ada,
      );
      await until(
        () => database.copilot.run("default", id),
        (r) => r?.state === "done",
        "both documents were read",
      );
      await untilReads(week + 1);
      const before = (await work())?.learning?.day;
      offset += (week === 3 ? 1 : 7) * day;
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "the scheduled check finished",
      );
    }
    const { pendingProposals } = await ok<{ pendingProposals: { id: string; kind: string }[] }>(
      "models.learning.mine",
      {},
      ada,
    );
    const proposal = pendingProposals.find((p) => p.kind === "flow");
    assert.ok(proposal);
    const accepted = await tool<{ flowId: string }>(
      "models_learning_proposals_decide",
      { id: proposal.id, decision: "accept" },
      ada,
    );
    assert.ok(!accepted.isError);
    const id = accepted.value.flowId;
    const draft = await ok<{
      enabled: boolean;
      draftRevision: number;
      definition: {
        do: Record<string, { call: string; with: { id: string } }>[];
      };
    }>("automation.flow.get", { id }, ada);
    assert.equal(draft.enabled, false);
    const reads = draft.definition.do.map((step) => Object.values(step)[0]);
    assert.deepEqual(
      reads.map((read) => read.call),
      ["office.doc.read:1@default", "office.doc.read:1@default"],
    );
    assert.deepEqual(reads.map((read) => read.with.id).sort(), [...files].sort());
    const { run } = await ok<{ run: string }>(
      "automation.flow.run",
      { id, revision: draft.draftRevision, mode: "test" },
      ada,
    );
    await until(
      () => ok("automation.run.get", { id: run }, ada),
      (result) => result.state === "done",
      "the draft read both files",
    );
    assert.equal((await ok("copilot.assets.check", { id }, ada)).blocked, false);
    await ok("office.doc.write", { id: files[1], mode: "replace", text: "Allocations for next year." }, ada);
    assert.equal((await ok("copilot.assets.check", { id }, ada)).blocked, true);
  },
);

copilotScenario(
  "scheduled learning scopes usage totals to active departments and suppresses small cohorts",
  async (context, db) => {
    const { ada, ok, person, capability, database } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation",
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    await ok(
      "admin.setting.change",
      { key: "organization.privacy.minimumGroupSize", value: 5, expectedVersion: 0 },
      ada,
    );
    const stats = "models.learning.stats";
    const fixed = { assetUsageOnly: true };
    const reporter = await person("reporter", "member");
    assert.equal((await capability(stats, fixed, reporter)).status, 403);
    const parent = await ok<{ id: string }>("organization.department.create", { name: "Operations" }, ada);
    const unit = await ok<{ id: string }>(
      "organization.department.create",
      { name: "Dispatch", parentId: parent.id },
      ada,
    );
    const outside = await ok<{ id: string }>("organization.department.create", { name: "Accounting" }, ada);
    const role = await ok<{ id: string }>(
      "admin.role.create",
      {
        name: "Operations reports",
        description: "Reports in assigned departments",
        privileges: ["admin.reports.read"],
      },
      ada,
    );
    await ok(
      "admin.role.assignment.assign",
      {
        roleId: role.id,
        principalKind: "user",
        principalId: "reporter",
        scopeKind: "department",
        scopes: [{ departmentId: parent.id, includeDescendants: true }],
      },
      ada,
    );
    assert.equal((await capability(stats, {}, reporter)).status, 403);
    assert.ok((await capability(stats, { ...fixed, departmentId: outside.id }, reporter)).status >= 400);
    const members: Headers[] = [];
    for (let i = 0; i < 7; i++) {
      const userId = "helper" + i;
      members.push(await person(userId, "member"));
      const department = i === 5 ? outside.id : unit.id;
      await ok("organization.member.departments.set", { userId, primaryDepartmentId: department }, ada);
      const current = await database.copilot.work("default", userId);
      const version = current?.version ?? 0;
      assert.ok(
        await database.copilot.putWork(
          {
            ...current,
            workspace: "default",
            person: userId,
            day: "2026-01-05",
            calls: 0,
            version: version + 1,
            assetUsage: {
              department,
              role: "member",
              at: Date.now() - (i === 6 ? 3 * 86_400_000 : 0),
              totals: {
                weekly: {
                  drafts: i >= 5 ? 100 : 1,
                  enabled: 2,
                  measurable: 2,
                  started: 1,
                  mature: 1,
                  sustained: 0,
                  observed: i === 0 ? 1 : 0,
                  used: 0,
                },
                approval: {
                  drafts: 1,
                  enabled: i === 0 ? 1 : 0,
                  measurable: i === 0 ? 1 : 0,
                  started: i === 0 ? 1 : 0,
                  mature: i === 0 ? 1 : 0,
                  sustained: 0,
                },
                ...(i < 4 && { edits: { compared: 12, reduced: 3, increased: 2 } }),
              },
            },
          },
          version,
        ),
      );
    }
    type Report = {
      suppressed: boolean;
      reportScope: string;
      assetUsage: { weekly?: { drafts: number }; edits?: unknown };
    };
    const report = await ok<Report>(stats, fixed, reporter);
    assert.equal(report.reportScope, "department");
    assert.deepEqual(report.assetUsage, {
      approval: { drafts: 5, enabled: 1 },
      weekly: { drafts: 5, enabled: 10, measurable: 10, started: 5, mature: 5, sustained: 0 },
    });
    assert.equal((await ok<Report>(stats, fixed, ada)).assetUsage.weekly?.drafts, 105);
    await ok("models.learning.optout.set", { structureOptOut: true }, members[0]);
    assert.deepEqual((await ok<Report>(stats, fixed, reporter)).assetUsage, {});
    await ok("models.learning.optout.set", { structureOptOut: false }, members[0]);
    await ok("organization.member.departments.set", { userId: "helper0", primaryDepartmentId: outside.id }, ada);
    assert.equal((await ok<Report>(stats, fixed, reporter)).suppressed, true);
    assert.equal((await ok<Report>(stats, fixed, ada)).assetUsage.weekly?.drafts, 104);
  },
);

copilotScenario(
  "scheduled learning keeps the manual skill and waits for a stable shift before offering a flow",
  async (context, db) => {
    const day = 86_400_000;
    const monday = Date.UTC(1970, 0, 5, 12);
    const start = monday + Math.ceil((Date.now() - monday) / (7 * day)) * 7 * day;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(start);
    const clock = reviewClock(schedule);
    const { ada, ok, database, until, capability, tool, advanceReview } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation",
      clock,
      schedule,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const proposals = async () =>
      (
        await ok<{ proposals: { id: string; kind: string; draftPayload: { suggestedLocalTime?: string } }[] }>(
          "models.learning.proposals.list",
          {},
          ada,
        )
      ).proposals;
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    for (const [week, hour] of [12, 14, 12, 14, 14].entries()) {
      if (week) {
        await advanceReview(
          start + week * 7 * day + (hour - 12) * 3_600_000 - Date.parse(schedule.now()),
          "the agent caught up before the next shift",
        );
      }
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.list.list", "todos.item.list"],
          objectTypes: ["Routine"],
          outcome: "accepted",
        },
        ada,
      );
      await advanceReview(day, "the automated check finished");
      if (week === 3) {
        const offers = await proposals();
        assert.ok(offers.some((p) => p.kind === "skill"));
        assert.ok(!offers.some((p) => p.kind === "flow"));
      }
    }
    const flows = (await proposals()).filter((p) => p.kind === "flow");
    assert.equal(flows.length, 1);
    assert.equal(flows[0].draftPayload.suggestedLocalTime, "14:00");
    const offered = (await database.processOps.getProposal("default", flows[0].id))!;
    const ignored = { ...offered, id: "ignored-flow", patternKey: "ignored-pattern" };
    await database.processOps.putProposal(ignored);
    const choice = { id: flows[0].id, decision: "accept" };
    const [http, mcp] = await Promise.all([
      capability("models.learning.proposals.decide", choice, ada),
      tool<{ flowId: string }>("models_learning_proposals_decide", choice, ada),
    ]);
    assert.equal(Number(http.status === 200) + Number(!mcp.isError), 1);
    const flowId = http.status === 200 ? http.body.flowId : mcp.value.flowId;
    assert.ok(flowId);
    const inventory = async () => {
      const catalog = await ok<{ flowUsage: { weekly: { lifecycle: Record<string, number> } } }>(
        "copilot.assets.list",
        { reviewOnly: true },
        ada,
      );
      const { drafts, idleDrafts, enabled, started } = catalog.flowUsage.weekly.lifecycle;
      return [drafts, idleDrafts, enabled, started];
    };
    assert.deepEqual(await inventory(), [1, 0, 0, 0]);
    await advanceReview(14 * day, "the unanswered suggestion expired");
    assert.ok(!(await proposals()).some((p) => p.id === ignored.id));
    assert.equal(
      (await capability("models.learning.proposals.decide", { id: ignored.id, decision: "enable" }, ada)).status,
      409,
    );
    // The decision is made just after the simulated shift starts.
    await advanceReview(14 * day + 60_000, "the saved draft became idle");
    assert.deepEqual(await inventory(), [1, 1, 0, 0]);
    // The unanswered suggestion has expired. The owner's saved draft
    // remains off. A distinct job without sources needs one more week.
    for (let i = 0; i < 5; i++) {
      if (i === 4) {
        const { proposals } = await ok<{ proposals: { kind: string }[] }>(
          "models.learning.proposals.list",
          { status: "proposed" },
          ada,
        );
        assert.equal(
          proposals.some((p) => p.kind === "flow"),
          false,
        );
      }
      if (i) await advanceReview(6 * day, "the prior review finished");
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "todos",
          capabilityIds: ["todos.item.list", "todos.list.list"],
          objectTypes: ["Later checks"],
          outcome: "accepted",
        },
        ada,
      );
      await ok(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: "calendar",
          capabilityIds: ["calendar.calendar.list", "todos.item.list"],
          objectTypes: ["Coverage calendar"],
          outcome: "accepted",
        },
        ada,
      );
      await advanceReview(day, "the agent checked the later routine");
    }
    const pending = await ok<{ proposals: { kind: string; title: string }[] }>(
      "models.learning.proposals.list",
      { status: "proposed" },
      ada,
    );
    assert.ok(pending.proposals.some((p) => p.kind === "skill" && p.title.includes("Later checks")));
    assert.equal((await work())?.assetUsage?.totals.weekly?.idleDrafts, 1);
    const schedules = pending.proposals.filter((p) => p.kind === "flow");
    assert.equal(schedules.length, 1);
    assert.match(schedules[0].title, /Coverage calendar/);
    const requested = await ok<{ created: { kind: string }[] }>("models.learning.proposals.scan", {}, ada);
    assert.ok(requested.created.some((p) => p.kind === "flow"));
    await database.processOps.purgePendingFlows("default", "ada", clock());
    assert.equal(await database.processOps.getProposal("default", ignored.id), undefined);
    assert.equal((await database.processOps.getProposal("default", offered.id))?.status, "accepted");
    const flow = await ok<{ enabled: boolean }>("automation.flow.get", { id: flowId }, ada);
    assert.equal(flow.enabled, false);
  },
);

copilotScenario(
  "scheduled learning preserves a weekly sequence and never drops a human approval",
  async (context, db) => {
    const day = 86_400_000;
    const monday = Date.UTC(1970, 0, 5, 12);
    let offset = monday + Math.ceil((Date.now() - monday) / (7 * day)) * 7 * day - Date.now();
    const clock = () => Date.now() + offset;
    const schedule = fixedClock("1970-01-01T00:00:00Z");
    schedule.advance(clock());
    const { ada, ok, database, until, tool } = await workspace(
      context,
      db,
      MODULES + ",notifications,automation",
      clock,
      schedule,
    );
    await ok("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true }, ada);
    const work = () => database.copilot.work("default", "ada");
    const guide = await ok<{ id: string }>(
      "office.document.create",
      { kind: "doc", name: "Review guide", text: "Check open items." },
      ada,
    );
    const sequence = ["todos.list.list", "todos.item.list"];
    await until(work, (w) => !!w?.nextWake, "the agent scheduled a check");
    for (let week = 0; week < 4; week++) {
      for (const gated of [false, true]) {
        await ok(
          "models.learning.capture.record",
          {
            kind: "trajectory",
            app: "todos",
            capabilityIds: sequence,
            objectTypes: [gated ? "Reviewed" : "Routine"],
            sourceResourceType: "drive.file",
            sourceResourceId: guide.id,
            outcome: "accepted",
            approvals: gated ? [{ capability: sequence[1], decision: "approved", at: clock() }] : [],
          },
          ada,
        );
      }
      const before = (await work())?.learning?.day;
      offset += (week === 3 ? 1 : 7) * day;
      schedule.advance(clock() - Date.parse(schedule.now()));
      await until(
        work,
        (w) => !!w?.learning?.day && w.learning.day !== before && (w.nextWake ?? 0) > clock(),
        "the scheduled check finished",
      );
    }
    const { proposals } = await ok<{
      proposals: {
        id: string;
        kind: string;
        draftPayload: {
          companionSkillId?: string;
          schedulePreview?: {
            readOnly: boolean;
            actionsPerRun: number;
            observedWeeks: number;
            enabledOnSave: boolean;
            suggestedLocalTime: string;
          };
        };
      }[];
    }>("models.learning.proposals.list", {}, ada);
    const flows = proposals.filter((p) => p.kind === "flow");
    const preview = flows[0]?.draftPayload.schedulePreview;
    assert.ok(preview?.readOnly);
    assert.equal(preview.enabledOnSave, false);
    assert.equal(preview.observedWeeks, 4);
    assert.equal(preview.suggestedLocalTime, "12:00");
    assert.equal(preview.actionsPerRun, 2);
    assert.equal(flows.length, 1);
    assert.ok(proposals.some((p) => p.kind === "skill" && p.id === flows[0].draftPayload.companionSkillId));
    const skill = proposals.find((p) => p.kind === "skill" && p.id !== flows[0].draftPayload.companionSkillId);
    assert.ok(skill);
    const saved = await ok<{ draftedSkill: { id: string } }>(
      "models.learning.proposals.decide",
      { id: skill.id, decision: "accept" },
      ada,
    );
    const invalidTime = await tool(
      "models_learning_proposals_decide",
      { id: flows[0].id, decision: "enable", localTime: "24:00" },
      ada,
    );
    assert.ok(invalidTime.isError);
    const accepted = await tool<{ flowId: string }>(
      "models_learning_proposals_decide",
      {
        id: flows[0].id,
        decision: "accept",
        localTime: "07:30",
      },
      ada,
    );
    assert.ok(!accepted.isError);
    const id = accepted.value.flowId;
    const flow = await ok<{
      draftRevision: number;
      enabled: boolean;
      definition: {
        document: { metadata: { schedule: { timeZone: string } } };
        do: Record<string, { call: string }>[];
        schedule: { cron: string };
      };
    }>("automation.flow.get", { id }, ada);
    assert.equal(flow.enabled, false);
    assert.equal(flow.definition.document.metadata.schedule.timeZone, "UTC");
    assert.equal(flow.definition.schedule.cron, "30 7 * * 1");
    const lifecycle = async () => {
      const catalog = await ok<{ flowUsage: { weekly: { lifecycle: Record<string, number> } } }>(
        "copilot.assets.list",
        { reviewOnly: true },
        ada,
      );
      const { drafts, enabled, measurable, started, reused, mature } = catalog.flowUsage.weekly.lifecycle;
      return [drafts, enabled, measurable, started, reused, mature];
    };
    assert.deepEqual(await lifecycle(), [1, 0, 0, 0, 0, 0]);
    assert.deepEqual(
      flow.definition.do.map((step) => Object.values(step)[0].call),
      sequence.map((cap) => cap + ":1@default"),
    );
    // Align the flow clock with the acceptance receipt before testing.
    schedule.advance(clock() - Date.parse(schedule.now()));
    const { run } = await ok<{ run: string }>(
      "automation.flow.run",
      { id, revision: flow.draftRevision, mode: "test" },
      ada,
    );
    await until(
      () => ok("automation.run.get", { id: run }, ada),
      (result) => result.state === "done",
      "both steps ran",
    );
    const usage = async () => {
      const list = await ok<{ proposals: { draftPayload: { usage?: { completed: number; tests: number } } }[] }>(
        "models.learning.proposals.list",
        { kind: "flow", status: "accepted" },
        ada,
      );
      return list.proposals[0].draftPayload.usage;
    };
    assert.equal((await usage())?.completed, 0);
    assert.equal((await usage())?.tests, 1);
    const reminders = () =>
      ok<{ version: string; items: { id: string; value?: { action: string }; activity?: { started: boolean } }[] }>(
        "copilot.assets.list",
        { reviewOnly: true },
        ada,
      );
    assert.ok(!(await reminders()).items.some((item) => item.id === id));
    offset += 7 * day;
    schedule.advance(clock() - Date.parse(schedule.now()));
    const review = await reminders();
    const suggestion = review.items.find((item) => item.id === id);
    assert.equal(suggestion?.value?.action, "schedule");
    assert.equal(suggestion?.activity?.started, false);
    assert.deepEqual(await lifecycle(), [1, 0, 0, 0, 0, 0]);
    const dismiss = await tool(
      "copilot_assets_review",
      { target: { kind: "flow", id }, action: "renew", version: review.version, reviewOnly: true },
      ada,
    );
    assert.ok(!dismiss.isError);
    assert.ok(!(await reminders()).items.some((item) => item.id === id));
    assert.equal((await ok("automation.flow.get", { id }, ada)).enabled, false);
    // Only the owner can enable the draft. Advance to the next two Mondays
    // and leave execution to the scheduler rather than invoking a live run.
    await ok("automation.flow.turnon", { id, revision: flow.draftRevision }, ada);
    assert.deepEqual(await lifecycle(), [0, 1, 1, 0, 0, 0]);
    for (const count of [1, 2]) {
      const slot = await ok<{ schedule?: { next?: { at: string } } }>("automation.flow.get", { id }, ada);
      assert.ok(slot.schedule?.next);
      const at = Date.parse(slot.schedule.next.at);
      assert.equal((at - monday) % (7 * day), 7 * day - 270 * 60_000);
      offset = at - Date.now();
      schedule.set(slot.schedule.next.at);
      await until(usage, (value) => value?.completed === count, "the weekly schedule ran once");
    }
    const source = { kind: "knowledge", id: guide.id };
    const directory = () =>
      ok<{ version: string; items: { id: string; blocked: boolean; dependencies: { source: unknown }[] }[] }>(
        "copilot.assets.list",
        {},
        ada,
      );
    const initial = await directory();
    const [report] = await ok<{ id: string }[]>("automation.run.list", { format: "document", flow: id, limit: 1 }, ada);
    const signal = {
      kind: "ai_outcome",
      audience: "private",
      app: "automation",
      sourceResourceType: "automation.run",
      sourceResourceId: report.id,
      objectTypes: ["report_opened"],
      outcome: "accepted",
    };
    const opened = async () =>
      (await ok<{ flowUsage: { weekly: { used?: number } } }>("copilot.assets.list", { reviewOnly: true }, ada))
        .flowUsage.weekly.used;
    assert.equal(await opened(), 0);
    for (const invalid of [{ audience: "org_wide" }, { app: "chat" }, { outcome: "edited" }]) {
      const refused = await tool("models_learning_capture_record", { ...signal, ...invalid }, ada);
      assert.ok(refused.isError);
    }
    for (let i = 0; i < 2; i++) await ok("models.learning.capture.record", signal, ada);
    assert.equal(await opened(), 1);
    assert.deepEqual(await lifecycle(), [0, 1, 1, 1, 0, 0]);
    const reviews = () =>
      ok<{ version: string; items: { id: string }[] }>("copilot.assets.list", { reviewOnly: true }, ada);
    assert.equal((await reviews()).items.length, 0);
    for (const target of [id, saved.draftedSkill.id]) {
      const item = initial.items.find((entry) => entry.id === target);
      assert.equal(item?.blocked, false);
      assert.deepEqual(item.dependencies[0].source, source);
    }
    await ok("office.doc.write", { id: guide.id, mode: "replace", text: "Review exceptions first." }, ada);
    const changed = await directory();
    assert.equal(changed.items.find((item) => item.id === id)?.blocked, true);
    assert.equal(changed.items.find((item) => item.id === saved.draftedSkill.id)?.blocked, true);
    assert.equal((await ok("copilot.assets.check", { id }, ada)).blocked, true);
    const affected = await reviews();
    assert.deepEqual(affected.items.map((item) => item.id).sort(), [id, saved.draftedSkill.id, guide.id].sort());
    await ok(
      "copilot.assets.review",
      { target: { kind: "flow", id }, source, version: affected.version, reviewOnly: true },
      ada,
    );
    assert.equal((await ok("copilot.assets.check", { id }, ada)).blocked, false);
    assert.equal((await directory()).items.find((item) => item.id === saved.draftedSkill.id)?.blocked, true);
  },
);

copilotScenario(
  "an organization's recurring checks reach its employees over HTTP and MCP and preserve legacy minutes",
  async (context, db) => {
    const { ada, ok, tool, capability, person, database, until } = await workspace(context, db);
    const bob = await person("bob", "member");
    await ok("copilot.agent.get", {}, bob);
    const key = "copilot.agentWakeSchedule";
    const inherited = () =>
      ok<{ wakeSchedule: string }>("copilot.agent.status", {}, bob).then((status) => status.wakeSchedule);
    assert.equal(await inherited(), "FREQ=MINUTELY;INTERVAL=10");
    await ok("admin.setting.change", { key: "copilot.agentWakeMinutes", value: 90, expectedVersion: 0 }, ada);
    const settings = await ok<{ key: string; effective: { value: string; source: string } }[]>(
      "admin.setting.list",
      { scope: "organization" },
      ada,
    );
    assert.deepEqual(settings.find((setting) => setting.key === key)?.effective, {
      key,
      source: "organization",
      value: "FREQ=MINUTELY;INTERVAL=90",
    });
    const edit = { key, value: "FREQ=MONTHLY;INTERVAL=2", expectedVersion: 0 };
    assert.equal((await capability("admin.setting.change", edit, bob)).status, 403);
    assert.equal((await tool("admin_setting_change", edit, ada)).isError, true, "MCP administration is opt-in");
    await ok("admin.setting.change", { key: "workspace.mcpAdministration", value: true, expectedVersion: 0 }, ada);
    const saved = await tool<{ own: { version: number } }>("admin_setting_change", edit, ada);
    assert.equal(saved.isError, undefined, JSON.stringify(saved.value));
    assert.equal(await inherited(), edit.value);
    assert.equal(
      (await tool<{ wakeSchedule: string }>("copilot_agent_status", {}, bob)).value.wakeSchedule,
      edit.value,
    );
    const planned = await until(
      () => database.copilot.work("default", "bob"),
      (work) => work?.wakeSchedule?.rule === edit.value,
      "the new rule scheduled a worker check for Bob",
    );
    const queued = await database.work.tasks.list({
      workspace: "default",
      actor: "bob",
      queue: "copilot.agents",
      limit: 20,
    });
    assert.ok(
      queued.some(
        (task) =>
          task.kind === "copilot.agent.wake" &&
          task.runAfter === planned?.nextWake &&
          (task.input as { rule?: string }).rule === edit.value,
      ),
      "the stored next check has a matching queue entry",
    );
    await ok("admin.setting.change", { key, expectedVersion: saved.value.own.version }, ada);
    assert.equal(await inherited(), "FREQ=MINUTELY;INTERVAL=90");
  },
);

copilotScenario(
  "a product declares who should see an assignment and the secretary rechecks the source after reassignment",
  async (context, db) => {
    const { ok, ada, person, database, until } = await workspace(context, db);
    const bob = await person("bob", "member");
    await person("grace", "member");
    await ok("copilot.agent.get", {}, bob);
    const list = await ok<{ id: string }>("todos.list.create", { title: "Shared project" }, ada);
    await ok("todos.list.share", { list: list.id, subject: { kind: "user", id: "bob" }, level: "read" }, ada);
    const item = await ok<{ id: string }>(
      "todos.item.create",
      { list: list.id, title: "Confidential meeting assignment" },
      ada,
    );
    await ok("todos.item.assign", { item: item.id, to: "bob" }, ada);
    const pending = () => database.copilot.inbox("default", "bob", 50);
    const received = await until(
      pending,
      (found) => found.some((row) => row.declaredSource && row.source.resource?.id === item.id),
      "the named recipient's secretary got the assignment",
    );
    const source = received.find((row) => row.source.resource?.id === item.id)!;
    assert.deepEqual(source.source.resource, { workspace: "default", type: "todos.item", id: item.id });
    assert.ok(!source.text.includes("Confidential") && !source.text.includes('"to"'));
    const legacy = {
      ...source,
      id: "legacy-" + source.id,
      declaredSource: undefined,
      text: JSON.stringify({
        type: source.source.name,
        subject: item.id,
        data: { to: "bob", note: "old assignment payload" },
      }),
    };
    await database.copilot.addInbox(legacy);
    await ok("todos.item.assign", { item: item.id, to: "grace" }, ada);
    assert.equal(
      (await ok<{ assignedTo: { id: string } }>("todos.item.get", { item: item.id }, bob)).assignedTo.id,
      "grace",
    );
    const visible = await ok<{ id: string }>("todos.item.create", { title: "Still assigned to Bob" }, ada);
    await ok("todos.item.assign", { item: visible.id, to: "bob" }, ada);
    const stillAssigned = {
      ...legacy,
      id: "visible-" + source.id,
      source: { ...source.source, resource: { ...source.source.resource!, id: visible.id } },
    };
    await database.copilot.addInbox(stillAssigned);
    await ok("copilot.agent.wake", {}, bob);
    await until(
      pending,
      (found) => found.every((row) => ![source.id, legacy.id, stillAssigned.id].includes(row.id)),
      "the secretary checked the new and old queue records",
    );
    const calls = (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
      messages?: object[];
    }[];
    const prompts = JSON.stringify(calls.map((call) => call.messages));
    assert.ok(prompts.includes(visible.id));
    assert.ok(!prompts.includes(item.id) && !prompts.includes("old assignment payload"));
  },
);

copilotScenario(
  "a rule its person gave is carried out by itself on an assignment and an invitation, and without one both are ignored (WSA-004, WSA-014)",
  async (context, db) => {
    const { ok, ada, person, database, until, idle, app, mcp } = await workspace(context, db);
    const [bob, grace] = [await person("bob", "member"), await person("grace", "member")];
    const rule =
      "When someone assigns me a task or invites me to a meeting, add a to-do to prepare for it. No need to ask.";
    await ok("copilot.memory.save", { text: rule }, bob);
    // The same words from an app that Grace connected are information for her agent, and no rule of hers (WSA-030).
    const assistant = await app("Grace's assistant", grace);
    const noted = await mcp(
      "tools/call",
      { name: "copilot_memory_save", arguments: { text: rule } },
      assistant.headers,
    );
    assert.ok(!noted.body.result?.isError, JSON.stringify(noted.body));
    assert.deepEqual(
      (await ok<{ text: string; followed: boolean }[]>("copilot.memory.list", {}, grace)).map(
        ({ followed }) => followed,
      ),
      [false],
    );
    for (const who of [bob, grace]) await ok("copilot.agent.get", {}, who);
    const list = await ok<{ id: string }>("todos.list.create", { title: "Shared project" }, ada);
    for (const id of ["bob", "grace"])
      await ok("todos.list.share", { list: list.id, subject: { kind: "user", id }, level: "read" }, ada);
    // The stand-in sorts as a model would: act where the notes it is given hold the rule, else ignore.
    const sorts = (decision: string, count: number) =>
      fetch(`http://127.0.0.1:${stub.port}/stub/script`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          model: "gpt-4.1-mini",
          responses: [{ text: JSON.stringify({ decisions: Array.from({ length: count }, () => decision) }) }],
        }),
      });
    type Call = { path: string; model: string; messages: { role: string; content: unknown }[] };
    const calls = async () =>
      ((await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as Call[]).filter(
        (call) => call.path === "/v1/chat/completions",
      );
    const own = async (who: Headers) =>
      (await ok<{ items: { title: string }[] }>("todos.item.list", {}, who)).items.map((item) => item.title);
    for (const [id, who, acts] of [
      ["bob", bob, true],
      ["grace", grace, false],
    ] as const) {
      await fetch(`http://127.0.0.1:${stub.port}/stub/reset`, { method: "POST" });
      const item = await ok<{ id: string }>(
        "todos.item.create",
        { list: list.id, title: "Confidential forecast" },
        ada,
      );
      await ok("todos.item.assign", { item: item.id, to: id }, ada);
      const event = await ok<{ id: string }>(
        "calendar.event.create",
        {
          title: "Secret review",
          attendees: [id],
          time: { kind: "zoned", timeZone: "UTC", start: "2032-10-12T09:00", end: "2032-10-12T09:30" },
        },
        ada,
      );
      const waiting = await until(
        () => database.copilot.inbox("default", id, 50),
        (rows) => rows.length === 2,
        "both changes reached the agent",
      );
      assert.deepEqual(waiting.map((row) => [row.source.name, row.source.resource?.id]).sort(), [
        ["calendar.event.invited", event.id],
        ["todos.item.assigned", item.id],
      ]);
      await sorts(acts ? "act" : "ignore", 2);
      if (acts)
        await script([
          { toolCalls: [{ name: "todos_item_create", arguments: { title: "Prepare" } }] },
          { text: "Added." },
        ]);
      await ok("copilot.agent.wake", {}, who);
      await until(
        () => database.copilot.inbox("default", id, 50),
        (rows) => !rows.length,
        "the agent looked at them",
      );
      await idle(who);
      assert.equal((await own(who)).includes("Prepare"), acts);
      const [sorted, ...ran] = await calls();
      assert.equal(sorted.model, "gpt-4.1-mini");
      const [system, user] = ["system", "user"].map((role) =>
        JSON.stringify(sorted.messages.filter((message) => message.role === role)),
      );
      assert.equal(system.includes(rule), acts, "the sorter is told of the rule, as its person's");
      assert.ok(!user.includes(rule));
      assert.match(user, /Someone invited people to a calendar event or meeting/);
      assert.ok(!/Confidential|Secret/.test(user), "a change is ids and what it means, never its content");
      assert.equal(ran.length > 0, acts);
    }
  },
);

copilotScenario(
  "a private task handed to the agent applies the same active Studio skill as Copilot and respects turning it off (WSA-006, WSA-026)",
  async (context, db) => {
    const { ok, ada, until, idle } = await workspace(context, db);
    const skill = await ok<{ id: string }>(
      "copilot.skill.create",
      {
        name: "Team digest",
        description: "When preparing a team digest.",
        instructions: "Use the purple heading.",
      },
      ada,
    );
    await ok("copilot.skill.turnon", { id: skill.id }, ada);
    const run = async (topic: string, enabled: boolean) => {
      const task = `@Team digest ${topic}`;
      const read = (source: string) => ({ toolCalls: [{ name: "read_workspace_context", arguments: { source } }] });
      await script([...(enabled ? [read("skills"), read("skill/" + skill.id)] : []), { text: "Prepared it." }]);
      await ok("copilot.agent.wake", { task }, ada);
      const requests = async () =>
        (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
          messages?: { role: string; content: unknown }[];
        }[];
      const matches = (request: Awaited<ReturnType<typeof requests>>[number]) =>
        request.messages?.some((m) => m.role === "user" && JSON.stringify(m.content).includes(task));
      const calls = await until(
        requests,
        (found) => found.filter(matches).length >= (enabled ? 3 : 1),
        "the agent reads the private task",
      );
      await idle(ada);
      const matching = calls.filter(matches);
      assert.doesNotMatch(JSON.stringify(matching[0].messages), /Use the purple heading/);
      if (enabled) {
        const catalog = JSON.stringify(matching[1].messages?.at(-1)?.content);
        assert.ok(catalog.includes("skill/" + skill.id));
        assert.doesNotMatch(catalog, /Use the purple heading/);
      }
      return JSON.stringify(matching.at(-1)?.messages);
    };
    assert.match(await run("Monday", true), /Use the purple heading/);
    await ok("copilot.skill.turnoff", { id: skill.id }, ada);
    assert.doesNotMatch(await run("Tuesday", false), /Use the purple heading/);
  },
);

copilotScenario(
  "wakes with nothing new make no model call; the Agent page reads proactive mode, its state and budget, and the mode turned off says so (WAT-11, WAT-19, WSA-016)",
  async (context, db) => {
    const server = await workspace(context, db, MODULES + ",knowledge");
    const search = context.mock.method(server.database.knowledge, "search");
    const { ok, ada } = server;
    const status = await ok<Status>("copilot.agent.status", {}, ada);
    assert.deepEqual([status.proactive.on, status.budget.used, status.budget.limit, status.waiting], [true, 0, 500, 0]);
    assert.ok(["idle", "outsideHours"].includes(status.state), status.state);
    const before = await completions();
    for (let wake = 0; wake < 3; wake++) await ok("copilot.agent.wake", {}, ada);
    await new Promise((resolve) => setTimeout(resolve, 600));
    assert.equal(await completions(), before, "no model was called for wakes with nothing new");
    assert.equal(search.mock.callCount(), 0, "an empty wake never queries indexed content");
    assert.equal((await ok<Status>("copilot.agent.status", {}, ada)).budget.used, 0);
    // Proactive mode off: the page says so, and the entry in the launcher goes (its `offered` reads this).
    const rule = (await ok<{ key: string; version: number }[]>("copilot.policy.get", {}, ada)).find(
      (entry) => entry.key === "copilot.agentProactive",
    )!;
    await ok(
      "copilot.policy.update",
      { key: "copilot.agentProactive", value: false, expectedVersion: rule.version },
      ada,
    );
    const off = await ok<Status>("copilot.agent.status", {}, ada);
    assert.deepEqual([off.proactive.on, off.state], [false, "off"]);
    assert.equal(
      (await server.capability("copilot.agent.wake", { task: "Anything." }, ada)).status,
      409,
      "an agent with proactive mode off is not woken",
    );
  },
);

copilotScenario(
  "Ada's agent's proposal is a request only she decides, over HTTP; an outside program of hers sees none of it over MCP and cannot decide it; approved, the act runs once as her agent's (WAT-12, WSA-012, WSA-040, AP3)",
  async (context, db) => {
    const server = await workspace(context, db, MODULES + ",notifications");
    const { ok, tool, ada, app } = server;
    const agent = await ok<{ id: string; label: string }>("copilot.agent.get", {}, ada);
    const bob = await server.person("bob", "member");
    // Under For me, inviting someone speaks for Ada: the agent proposes it and goes on.
    await script([
      { toolCalls: [{ name: "find_workspace_tools", arguments: { query: "calendar.event.create" } }] },
      {
        toolCalls: [
          {
            name: "calendar_event_create",
            arguments: {
              title: "Acme review",
              time: { kind: "zoned", start: "2027-06-01T15:00", end: "2027-06-01T15:30", timeZone: "UTC" },
              attendees: ["bob"],
            },
          },
        ],
      },
      { text: "I proposed the review to Ada." },
    ]);
    await ok("copilot.agent.wake", { task: "Set up the Acme review with Bob." }, ada);
    const listed = await server.until(
      () => ok<Asked[]>("workspace.request.list", { role: "decider" }, ada),
      (found) => found.length === 1,
      "a proposal",
    );
    assert.deepEqual(
      [listed[0].kind, listed[0].capability, listed[0].rule?.key, listed[0].app?.client],
      ["confirmation", "calendar.event.create", "copilot.agentAutonomy", `agent:${agent.id}`],
    );
    await server.idle(ada);
    const bell = (
      await ok<{ notifications: { app: string; link?: string }[] }>("notifications.notification.list", {}, ada)
    ).notifications;
    assert.equal(
      bell.filter((notice) => notice.link?.endsWith(listed[0].id)).length,
      1,
      "the proposal keeps its actionable request notification",
    );
    assert.ok(!bell.some((notice) => notice.link === "/#/chat/agent"), "the same proposal did not ring the bell twice");
    // Working on its own, Ada's agent, an administrator's, is offered no administration and no plan: nobody is there
    // to review what it would administer (section 13.1).
    const offered = (
      (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
        path: string;
        tools?: string[];
      }[]
    ).filter((request) => request.path === "/v1/chat/completions" && request.tools?.length);
    assert.ok(offered.some((request) => request.tools!.includes("calendar_event_create")));
    for (const request of offered)
      assert.deepEqual(
        request.tools!.filter((name) =>
          ["admin_setting_change", "admin_setting_list", "admin_audit_list", "ask_for_plan"].includes(name),
        ),
        [],
      );
    assert.equal((await ok<Status>("copilot.agent.status", {}, ada)).waiting, 1);
    assert.equal(
      (
        await ok<{ occurrences: object[] }>(
          "calendar.event.list",
          { from: "2027-06-01T00:00:00Z", to: "2027-06-02T00:00:00Z" },
          ada,
        )
      ).occurrences.length,
      0,
      "nothing was done before Ada's yes",
    );

    const assistant = await app("Ada's assistant", ada, {
      items: [
        kindGrant("workspace.request", "read", "approve"),
        { ...kindGrant("calendar.event", "create", "change_guests"), audience: ["bob"] },
        { ...kindGrant("calendar.invitation", "send_invitation"), audience: ["bob"] },
      ],
    });
    // An app sees and follows only what it asked itself, and never decides (AGP-033, AGP-035).
    assert.deepEqual((await tool<Asked[]>("workspace_request_list", { role: "decider" }, assistant.headers)).value, []);
    assert.equal(
      (await tool("workspace_request_decide", { id: listed[0].id, decision: "approve" }, assistant.headers)).isError,
      true,
    );
    assert.equal((await ok<Asked>("workspace.request.get", { id: listed[0].id }, ada)).state, "waiting");
    for (const attendees of [["ada"], []]) {
      const denied = await server.capability(
        "calendar.event.create",
        { ...listed[0].input, attendees },
        assistant.headers,
      );
      assert.deepEqual([denied.status, denied.body.detail?.resolution], [403, "approve_yourself"]);
    }
    // Bob sees nothing of Ada's requests and cannot decide them.
    await ok("copilot.agent.get", {}, bob);
    assert.deepEqual(await ok<Asked[]>("workspace.request.list", { role: "decider" }, bob), []);
    assert.equal(
      (await server.capability("workspace.request.decide", { id: listed[0].id, decision: "decline" }, bob)).status,
      404,
    );

    // Ada approves, twice: its task makes the event once, as her agent, and its record names the request.
    await ok("workspace.request.decide", { id: listed[0].id, decision: "approve" }, ada);
    await ok("workspace.request.decide", { id: listed[0].id, decision: "approve" }, ada);
    await server.until(
      () =>
        ok<{ occurrences: object[] }>(
          "calendar.event.list",
          { from: "2027-06-01T00:00:00Z", to: "2027-06-02T00:00:00Z" },
          ada,
        ),
      (found) => found.occurrences.length === 1,
      "the approved event is made",
    );
    // The worker commits the event before the pipeline records its audit outcome.
    const act = await server.until(
      () =>
        ok<{ actor: { id: string; agent?: { id: string } }; outcome: string; operation?: { confirmedBy?: string } }[]>(
          "admin.audit.list",
          { capability: "calendar.event.create" },
          ada,
        ),
      (records) => records.some((record) => record.outcome === "done"),
      "the approved event reaches the audit",
    );
    const done = act.filter((record) => record.outcome === "done");
    assert.deepEqual(
      done.map((record) => [record.actor.id, record.actor.agent?.id, record.operation?.confirmedBy]),
      [["ada", agent.id, listed[0].id]],
    );
    const events = (
      await ok<{ type: string; data: Record<string, unknown> }[]>("admin.event.list", { limit: 100 }, ada)
    ).filter((event) => event.type.startsWith("workspace.request.") && event.data.id === listed[0].id);
    assert.deepEqual(events.map((event) => event.type).reverse(), [
      "workspace.request.created",
      "workspace.request.approved",
    ]);
    assert.equal((await ok<Status>("copilot.agent.status", {}, ada)).waiting, 0);

    // Under For me and others, an app of hers invites within the organization without asking; a guest is still asked about.
    await ok(
      "copilot.policy.update",
      { key: "copilot.agentAutonomy", value: "forMeAndOthers", expectedVersion: 0 },
      ada,
    );
    await server.person("guest", "guest");
    const internal = await app("Team scheduler", ada, {
      items: [
        { ...kindGrant("calendar.event", "create", "change_guests"), audience: "organization" },
        { ...kindGrant("calendar.invitation", "send_invitation"), audience: "organization" },
      ],
    });
    const invited = (attendees: string[]) =>
      server.capability("calendar.event.create", { ...listed[0].input, attendees }, internal.headers);
    const mixed = await invited(["bob", "guest"]);
    assert.deepEqual([mixed.status, mixed.body.detail?.resolution], [403, "approve_yourself"]);
    assert.equal((await invited(["bob"])).status, 200);
  },
);

copilotScenario(
  "Ada undoes the calendar event, folder, document and to-do her agent created (WAT-13, WSA-013)",
  async (context, db) => {
    const server = await workspace(context, db);
    const { ok, tool, ada, app } = server;
    // The agent may act directly on the resources Ada asks it to create.
    const rule = (await ok<{ key: string; version: number }[]>("copilot.policy.get", {}, ada)).find(
      (entry) => entry.key === "copilot.agentAutonomy",
    )!;
    await ok(
      "copilot.policy.update",
      { key: "copilot.agentAutonomy", value: "forMeAndOthers", expectedVersion: rule.version },
      ada,
    );
    await script([
      {
        toolCalls: [
          {
            name: "calendar_event_create",
            arguments: {
              title: "Focus: Acme brief",
              time: { kind: "zoned", start: "2027-06-02T10:00", end: "2027-06-02T11:00", timeZone: "UTC" },
            },
          },
        ],
      },
      { toolCalls: [{ name: "drive_folder_create", arguments: { name: "Acme brief draft" } }] },
      { toolCalls: [{ name: "office_document_create", arguments: { kind: "doc", name: "Acme brief" } }] },
      { toolCalls: [{ name: "todos_item_create", arguments: { title: "Review the Acme brief" } }] },
      { text: "I blocked time, made the folder and document, and added the review task." },
    ]);
    await ok(
      "copilot.agent.wake",
      { task: "Create a calendar event, a Drive folder, an Office document and a Todos item for the Acme brief." },
      ada,
    );
    // What it did is in My agents, the identity module's page, read from the audit record with Copilot's notes: one task
    // for the run, started by her asking, with a step for each thing it made.
    const stepsOf = async () =>
      (await ok<{ tasks: ActivityTask[] }>("identity.activity.list", {}, ada)).tasks.flatMap((task) =>
        task.steps.map((step) => ({ ...step, task })),
      );
    const done = await server.until(
      stepsOf,
      (found) => found.filter((step) => step.outcome === "done").length === 4,
      "four acts",
    );
    await server.idle(ada);
    const capabilities = [
      "calendar.event.create",
      "drive.folder.create",
      "office.document.create",
      "todos.item.create",
    ];
    const [block, folder, document, todo] = capabilities.map((id) => done.find((step) => step.capability === id)!);
    assert.ok(
      [block, folder, document, todo].every((step) => step.undo.available),
      JSON.stringify(done.map((step) => [step.capability, step.undo])),
    );
    assert.deepEqual(
      [block, folder, document, todo].map((step) => step.resource?.type),
      ["calendar.event", "drive.folder", "drive.file", "todos.todo"],
    );
    const agent = await ok<{ id: string }>("copilot.agent.get", {}, ada);
    assert.deepEqual(new Set(done.map((step) => step.task.id)).size, 1, "one run is one task");
    assert.deepEqual(
      [block.task.agent.kind, block.task.agent.id, block.task.for, block.task.from.kind, block.grant],
      ["inside", agent.id, "person", "copilot", undefined],
    );
    assert.match(block.task.id, /^copilot\.run:/);
    // The names of what it made are read as Ada, who may see them.
    assert.deepEqual([folder.resource?.name, document.resource?.name], ["Acme brief draft", "Acme brief"]);
    const status = await ok<Status>("copilot.agent.status", {}, ada);
    assert.deepEqual(
      status.outputs.map((entry) => entry.capability).sort(),
      capabilities,
      "what it made is listed as its outputs",
    );
    // The same ids are in the organization's audit.
    const audited = await ok<{ id: string; task?: string; operationId?: string }[]>(
      "admin.audit.list",
      { operation: block.operation },
      ada,
    );
    assert.deepEqual(
      audited.map((record) => [record.id, record.task, record.operationId]),
      [[block.id, block.task.id, block.operation]],
    );

    // The block over HTTP, the folder over MCP by Ada after her assistant is asked for approval.
    const undone = await ok<ActivityStep>("identity.activity.undo", { operation: block.operation }, ada);
    assert.deepEqual(
      [undone.undo.available, undone.undo.capability, typeof undone.undo.undoneAt],
      [false, "calendar.event.delete", "number"],
    );
    assert.equal((await server.capability("calendar.event.get", { event: block.resource!.id }, ada)).status, 404);
    const assistant = await app("Ada's assistant", ada, almostNothing);
    const refused = await tool<{ code: string; detail: { resolution: string } }>(
      "identity_activity_undo",
      { operation: folder.operation },
      assistant.headers,
    );
    assert.deepEqual(
      [refused.isError, refused.value.code, refused.value.detail.resolution],
      [true, "forbidden", "approve_yourself"],
    );
    assert.equal((await tool("identity_activity_undo", { operation: folder.operation }, ada)).isError, undefined);
    await ok("identity.activity.undo", { operation: document.operation }, ada);
    await ok("identity.activity.undo", { operation: todo.operation }, ada);
    const files = await ok<{ id: string }[]>("drive.file.list", {}, ada);
    for (const entry of [folder, document]) assert.ok(!files.some((file) => file.id === entry.resource!.id));
    assert.equal((await server.capability("todos.item.get", { item: todo.resource!.id }, ada)).status, 404);
    const after = (await stepsOf()).filter((step) => capabilities.includes(step.capability!));
    assert.deepEqual(
      after.map((step) => [step.capability, typeof step.undo.undoneAt, step.undo.available]).sort(),
      capabilities.map((id) => [id, "number", false]),
    );
    assert.equal(
      (await server.capability("identity.activity.undo", { operation: block.operation }, ada)).status,
      409,
      "undone once",
    );
    // Told of each undo, Copilot no longer lists what was undone among what its agent made.
    await server.until(
      () => ok<Status>("copilot.agent.status", {}, ada),
      (now) => now.outputs.length === 0,
      "nothing undone is still listed as made",
    );
  },
);

copilotScenario(
  "Ada pauses her agent in My agents: it is listed with Copilot's rules, does nothing until she resumes it, and says why (AGP-041)",
  async (context, db) => {
    const server = await workspace(context, db);
    const { ok, ada } = server;
    const agent = await ok<{ id: string; name: string }>("copilot.agent.get", {}, ada);
    const listed = () => ok<AgentList>("identity.agent.list", {}, ada);
    const before = await listed();
    const inside = before.agents.find((entry) => entry.kind === "inside")!;
    // The agent My agents lists is the account identity keeps of it, with where Copilot says its work stands.
    assert.deepEqual(
      [inside.id, inside.name, inside.state, inside.pausable, typeof inside.work?.state],
      [agent.id, agent.name, "active", true, "string"],
    );
    // The rules come from Copilot, which keeps them: each with its words and the level that set it (decision 0042, item 5).
    assert.deepEqual(
      before.rules.filter((rule) => rule.key === "copilot.agentAutonomy").map((rule) => [rule.label, rule.level]),
      [["Agent autonomy", "default"]],
    );
    assert.equal((await ok<{ state: string }>("identity.agent.pause", {}, ada)).state, "paused");
    const status = await ok<Status>("copilot.agent.status", {}, ada);
    assert.equal(status.state, "stopped");
    assert.match(status.reason, /Paused by its person in My agents/);
    assert.equal(
      (await server.capability("copilot.agent.wake", { task: "Send the report." }, ada)).status,
      409,
      "a paused agent is not woken",
    );
    assert.equal((await listed()).agents.find((entry) => entry.kind === "inside")!.state, "paused");
    assert.equal((await ok<{ state: string }>("identity.agent.resume", {}, ada)).state, "active");
    assert.notEqual((await ok<Status>("copilot.agent.status", {}, ada)).state, "stopped");
  },
);

copilotScenario(
  "Ada stops her agent: it is stopped until she resumes it, and an administrator stops another's; a member cannot (WAT-10, WSA-032)",
  async (context, db) => {
    const server = await workspace(context, db);
    const { ok, tool, ada, app } = server;
    const bob = await server.person("bob", "member");
    const bobs = await ok<{ id: string }>("copilot.agent.get", {}, bob);
    const agent = await ok<{ id: string }>("copilot.agent.get", {}, ada);
    const assistant = await app("Ada's assistant", ada, {
      items: [
        { type: authorizationDetailType, actions: ["disable"], resource: { kind: "copilot.agent", id: agent.id } },
      ],
    });
    const others = await tool<{ detail: { resolution: string } }>(
      "copilot_agent_stop",
      { all: true },
      assistant.headers,
    );
    assert.deepEqual([others.isError, others.value.detail.resolution], [true, "approve_yourself"]);
    const stopped = await tool<{ stopped: string[] }>("copilot_agent_stop", {}, assistant.headers);
    assert.equal(stopped.isError, undefined, JSON.stringify(stopped.value));
    assert.deepEqual(stopped.value.stopped, [agent.id]);
    const status = await ok<Status>("copilot.agent.status", {}, ada);
    assert.equal(status.state, "stopped");
    assert.equal(typeof status.stoppedAt, "number");
    assert.equal(
      (await server.capability("copilot.agent.wake", { task: "Send the report." }, ada)).status,
      409,
      "a stopped agent is not woken",
    );
    // Bob may not stop Ada's agent; Ada, an owner, stops Bob's.
    assert.equal((await server.capability("copilot.agent.stop", { person: "ada" }, bob)).status, 403);
    assert.deepEqual((await ok<{ stopped: string[] }>("copilot.agent.stop", { person: "bob" }, ada)).stopped, [
      bobs.id,
    ]);
    assert.equal((await ok<Status>("copilot.agent.status", {}, bob)).state, "stopped");
    await ok("copilot.agent.resume", {}, ada);
    assert.notEqual((await ok<Status>("copilot.agent.status", {}, ada)).state, "stopped");
    const events = (await ok<{ type: string }[]>("admin.event.list", { limit: 100 }, ada))
      .map((event) => event.type)
      .filter((type) => type === "copilot.agent.stopped" || type === "copilot.agent.resumed");
    assert.deepEqual(events.reverse(), ["copilot.agent.stopped", "copilot.agent.stopped", "copilot.agent.resumed"]);
  },
);

async function uploadFixture(context: TestContext, db: Record<string, string>) {
  const workspaceServer = await workspace(context, db);
  const hours = async (who: Headers) => {
    const timeZone = new Date().getUTCHours() === 23 ? "Asia/Tokyo" : "UTC";
    await workspaceServer.ok(
      "calendar.workinghours.save",
      {
        expectedVersion: 0,
        rules: {
          timeZone,
          workingDays: [1, 2, 3, 4, 5, 6, 7],
          hours: [{ start: "00:00", end: "23:59" }],
          holidays: [],
          exceptions: [],
        },
      },
      who,
    );
  };
  const upload = async (name: string, who = workspaceServer.ada) => {
    const created = await workspaceServer.call("POST", routes.files, { kind: "upload", name, parentId: null }, who);
    assert.equal(created.status, 201);
    const saved = await workspaceServer.server.app.inject({
      method: "PUT",
      url: routes.fileBytes(created.body.id),
      headers: { ...who, host: "127.0.0.1:4999", "content-type": "application/octet-stream" },
      payload: Buffer.from("real file bytes"),
    });
    assert.equal(saved.statusCode, 200, saved.body);
    return created.body.id as string;
  };
  return { ...workspaceServer, hours, upload };
}

copilotScenario(
  "WA2: a project falls behind without a meeting and only its participant gets a private follow-up",
  async (context, db) => {
    const { ada, ok, tool, until, person, capability } = await workspace(context, db, MODULES + ",projects");
    const bob = await person("bob", "member");
    await ok("copilot.agent.get", {}, bob);
    assert.equal((await ok("copilot.meetingprep.settings", {}, ada)).enabled, false);
    const timeZone = new Date().getUTCHours() === 23 ? "Asia/Tokyo" : "UTC";
    await ok(
      "calendar.workinghours.save",
      {
        expectedVersion: 0,
        rules: {
          timeZone,
          workingDays: [1, 2, 3, 4, 5, 6, 7],
          hours: [{ start: "00:00", end: "23:59" }],
          holidays: [],
          exceptions: [],
        },
      },
      ada,
    );
    const project = await ok<{ id: string; scheduleId: string; workspaceId: string }>(
      "projects.project.create",
      { title: "Launch" },
      ada,
    );
    const projectId = project.id;
    const late = await ok<{ id: string }>(
      "todos.item.create",
      { list: project.scheduleId, title: "Confirm quantities", due: "2020-01-01" },
      ada,
    );
    const shifted = await ok<{ id: string }>(
      "todos.item.create",
      { list: project.scheduleId, title: "Check pricing" },
      ada,
    );
    const calendar = await ok<{ id: string }>("calendar.calendar.create", { name: "Team", timeZone }, ada);
    await ok(
      "projects.project.bind",
      {
        projectId,
        resource: { workspace: project.workspaceId, type: "calendar.calendar", id: calendar.id },
        bindingRole: "supporting",
      },
      ada,
    );
    const input = { projectId, taskBindingsOnly: true, scheduleZone: "UTC" };
    type Project = { version: number; bindings: { resource: { type: string } }[] };
    const progress = await ok<Project>("projects.project.get", input, ada);
    assert.deepEqual(
      progress.bindings.map((item) => item.resource.type),
      ["todos.item", "todos.item"],
    );
    const program = await tool<Project>("projects_project_get", input, ada);
    assert.ok(!program.isError);
    assert.deepEqual(program.value.bindings, progress.bindings);
    const plan = {
      baselines: [{ taskId: shifted.id, start: "2020-01-01", end: "2020-01-02" }],
      dependencies: [],
      milestones: [
        { id: "gate", title: "Acceptance", date: createTimeService().today("UTC"), taskIds: [], done: false },
      ],
    };
    await ok("projects.project.update", { projectId, expectedVersion: progress.version, plan }, ada);
    type Thread = { notices: { projects?: { id: string; items: { kind: string; title: string }[] }[] }[] };
    const read = async (who = ada) =>
      (await ok<Thread>("copilot.agent.conversation.get", {}, who)).notices.flatMap((entry) => entry.projects ?? []);
    await Promise.all([ok("copilot.agent.wake", {}, ada), ok("copilot.agent.wake", {}, ada)]);
    const delivered = await until(read, (rows) => rows.length > 0, "the project follow-up arrived");
    assert.deepEqual(
      delivered.map((row) => row.id),
      [projectId],
    );
    assert.deepEqual(delivered[0].items.map((item) => item.kind).sort(), ["behind", "overdue", "today"]);
    assert.deepEqual(await read(bob), []);
    type Block = { start: string; end: string; timeZone: string; startAt: string; endAt: string };
    const agenda = async () =>
      (
        await ok<{ notices: { agenda?: { taskId: string; version: number; block?: Block }[] }[] }>(
          "copilot.agent.conversation.get",
          {},
          ada,
        )
      ).notices.flatMap((entry) => entry.agenda ?? []);
    const slots = await agenda();
    assert.deepEqual(
      slots.map((slot) => slot.taskId),
      [late.id, shifted.id],
    );
    const [first, second] = slots;
    assert.ok(first.block && second.block && first.block.endAt <= second.block.startAt);
    const accept = (item: string, expectedVersion: number, block: Block) => ({
      item,
      expectedVersion,
      onlyIfFree: true,
      timeZone: block.timeZone,
      start: block.start,
      end: block.end,
    });
    const confirmed = await tool<{ due: { date: string }; planned: Block }>(
      "todos_item_schedule",
      accept(late.id, first.version, first.block),
      ada,
    );
    assert.ok(!confirmed.isError);
    assert.equal(confirmed.value.planned.startAt, first.block.startAt);
    assert.equal(confirmed.value.due.date, "2020-01-01");
    assert.equal(
      (await capability("todos.item.schedule", accept(shifted.id, second.version, first.block), ada)).status,
      409,
    );
    await ok(
      "calendar.event.create",
      { title: "New commitment", time: { kind: "instant", start: second.block.startAt, end: second.block.endAt } },
      ada,
    );
    assert.equal(
      (await capability("todos.item.schedule", accept(shifted.id, second.version, second.block), ada)).status,
      409,
    );
    const [replanned] = await agenda();
    assert.ok(replanned.block && replanned.block.startAt >= second.block.endAt);
    await ok("todos.item.schedule", accept(shifted.id, replanned.version, replanned.block), ada);
    assert.deepEqual(await agenda(), []);
    await ok("todos.item.complete", { item: late.id }, ada);
    assert.ok(!(await read())[0].items.some((item) => item.title === "Confirm quantities"));
    await ok("projects.project.archive", { projectId }, ada);
    assert.deepEqual(await read(), []);
  },
);

copilotScenario("WAT-03: a confirmed task due tomorrow reaches its owner's private chat once", async (context, db) => {
  const { ok, ada, person, hours, until } = await uploadFixture(context, db);
  const bob = await person("bob", "member");
  await ok("copilot.agent.get", {}, bob);
  await hours(bob);
  const { timeZone } = await ok<{ timeZone: string }>("todos.item.list", {}, bob);
  const time = createTimeService();
  const today = time.today(timeZone);
  const tomorrow = time.toLocal(time.dayBounds(today, timeZone).end, timeZone).slice(0, 10);
  const create = (title: string) => ok<{ id: string }>("todos.item.create", { title, due: tomorrow }, bob);
  await ok("todos.item.create", { title: "Other list", notes: "Escaped \u0000 separator", due: tomorrow }, ada);
  const task = await create("Weekly report for Friday");
  const done = await create("Finished report");
  await ok("todos.item.complete", { item: done.id }, bob);
  const moved = await create("Postponed report");
  await ok("todos.item.update", { item: moved.id, due: today }, bob);
  await ok("todos.item.create", { title: "Only shared with Bob", related: ["bob"], due: tomorrow }, ada);
  type Thread = { notices: { id: string; todo?: { id: string; title: string } }[] };
  const read = () => ok<Thread>("copilot.agent.conversation.get", {}, bob);
  await Promise.all([ok("copilot.agent.wake", {}, bob), ok("copilot.agent.wake", {}, bob)]);
  const delivered = await until(
    read,
    (thread) => thread.notices.some((entry) => entry.todo?.id === task.id),
    "Bob's private reminder arrived",
  );
  assert.deepEqual(
    delivered.notices.flatMap((entry) => entry.todo ?? []),
    [{ id: task.id, title: "Weekly report for Friday" }],
  );
  assert.deepEqual(
    (await ok<Thread>("copilot.agent.conversation.get", {}, ada)).notices.flatMap((entry) => entry.todo ?? []),
    [],
  );
  await ok("todos.item.complete", { item: task.id }, bob);
  await ok("copilot.agent.wake", {}, bob);
  const reminderIds = (thread: Thread) => thread.notices.map((entry) => entry.id).filter((id) => id.startsWith("due-"));
  assert.deepEqual(reminderIds(await read()), reminderIds(delivered));
  assert.deepEqual(
    (await read()).notices.flatMap((entry) => entry.todo ?? []),
    [],
  );
});

copilotScenario(
  "SUT-09: two real uploads yield one personal star proposal, and decline keeps both unchanged",
  async (context, db) => {
    const { ada, call, hours, ok, tool, until, upload } = await uploadFixture(context, db);
    await hours(ada);
    const before = await upload("Before opt-in.txt");
    await ok("copilot.policy.update", { key: "copilot.agentProactive", value: true, expectedVersion: 0 }, ada);
    const ids = await Promise.all([upload("Q1 report.csv"), upload("Q2 report.csv")]);
    const list = async () => {
      const result = await tool<Asked[]>("workspace_request_list", { role: "decider" }, ada);
      assert.ok(!result.isError, JSON.stringify(result.value));
      return result.value.filter((request) => request.capability === "drive.file.update");
    };
    const [proposal] = await until(list, (found) => found.length === 1, "one proposal from the real upload");
    const id = proposal.input?.id as string;
    assert.ok(ids.includes(id), JSON.stringify(proposal));
    assert.deepEqual(proposal.input, { id, starred: true });
    const activity = async () =>
      (await ok<{ tasks: ActivityTask[] }>("identity.activity.list", {}, ada)).tasks
        .flatMap((task) => task.steps)
        .filter((step) => step.capability === "drive.file.update" && step.request === proposal.id);
    // The request audit can appear before the worker records which upload prompted it.
    const source = { workspace: "default", type: "drive.file", id };
    const [entry] = await until(
      activity,
      (entries) => entries.length === 1 && !!entries[0].sources?.some((each) => each.id === id),
      "the proposal's upload source in My agents",
    );
    assert.deepEqual(entry.sources, [source]);
    const files = async () =>
      Promise.all(
        [before, ...ids].map(async (fileId) => {
          const file = await call("GET", routes.file(fileId), undefined, ada);
          assert.equal(file.status, 200);
          return [file.body.id, Boolean(file.body.starred), file.body.modifiedAt];
        }),
      );
    const unchanged = await files();
    assert.ok(unchanged.every((file) => file[1] === false));
    await ok("workspace.request.decide", { id: proposal.id, decision: "decline" }, ada);
    await until(list, (entries) => entries.length === 0, "the declined proposal leaves the waiting list");
    await upload("Later upload.txt");
    assert.deepEqual(await files(), unchanged);
    assert.equal((await activity()).length, 1);
    assert.equal(await completions(), 0, "the native proposal did not send uploaded bytes to any model");
  },
);

copilotScenario(
  "SUT-09: approval stars the original file; a transfer or rename cannot make a different offer",
  async (context, db) => {
    const { ada, call, database, hours, ok, person, tool, until, upload } = await uploadFixture(context, db);
    const bob = await person("bob", "member");
    const lee = await person("lee", "member");
    for (const [who, actor, change] of [
      [ada, "ada", "none"],
      [bob, "bob", "transfer"],
      [lee, "lee", "rename"],
    ] as const) {
      await ok("copilot.agent.get", {}, who);
      await hours(who);
      await ok("copilot.policy.update", { key: "copilot.agentProactive", value: true, expectedVersion: 0 }, who);
      const id = await upload("Personal report.bin", who);
      const [request] = await until(
        () => ok<Asked[]>("workspace.request.list", { role: "decider" }, who),
        (rows) => rows.some((row) => row.input?.id === id),
        "the exact star proposal",
      );
      const worker = await until(
        () => database.work.tasks.list({ workspace: "default", actor, queue: "copilot.agents", limit: 20 }),
        (rows) => rows.some((row) => row.kind === "copilot.proposal.run" && row.state === "waiting"),
        "the native action is waiting for its decider",
      );
      const execute = worker.find((row) => row.kind === "copilot.proposal.run")!;
      if (change === "rename") await ok("drive.file.update", { id, name: "Revised personal report.bin" }, who);
      if (change === "transfer") {
        await ok("drive.admin.file.transfer", { id, to: "ada" }, ada);
        await ok("drive.access.grant", { id, subject: { kind: "user", id: "bob" }, role: "viewer" }, ada);
        const viewer = await call("GET", routes.file(id), undefined, who);
        assert.deepEqual([viewer.status, viewer.body.owner.me, viewer.body.role], [200, false, "viewer"]);
      }
      assert.equal(
        (await tool("workspace_request_decide", { id: request.id, decision: "approve" }, who)).isError,
        true,
      );
      await ok("workspace.request.decide", { id: request.id, decision: "approve" }, who);
      const ended = await until(
        () => database.work.tasks.get(execute.id),
        (task) => task?.state === "done" || task?.state === "failed",
        "the approved operation settles",
      );
      assert.equal(ended?.state, change === "none" ? "done" : "failed", JSON.stringify(ended?.error));
      assert.equal(Boolean((await call("GET", routes.file(id), undefined, who)).body.starred), change === "none");
      assert.deepEqual(await ok<Asked[]>("workspace.request.list", { role: "decider", states: ["waiting"] }, who), []);
    }
  },
);

copilotScenario(
  "a scheduled private agent message refers to the current calendar event and disappears with its session",
  async (context, db) => {
    const server = await workspace(context, db, MODULES + ",notifications");
    const { ok, ada } = server;
    const employee = await server.person("grace", "member");
    type AgentConversation = {
      session: string;
      notices: { title: string }[];
      invitation?: { id: string; state: string };
    };
    const read = () => ok<AgentConversation>("copilot.agent.conversation.get", {}, employee);
    const before = await read();
    const profile = await ok<{ name: string; version: number }>("copilot.agent.get", {}, employee);
    const thread = () => ok<{ title: string }>("copilot.session.read", { id: before.session }, employee);
    assert.equal((await thread()).title, profile.name);
    const made = await ok<{ id: string }>(
      "calendar.event.create",
      {
        title: "Budget review Thursday",
        time: { kind: "zoned", start: "2027-06-10T09:00", end: "2027-06-10T10:00", timeZone: "UTC" },
      },
      employee,
    );
    await ok(
      "copilot.agent.call.configure",
      { enabled: true, onProposal: false, at: Date.now() + 600, calendarEvent: made.id, expectedVersion: 0 },
      employee,
    );
    const offered = await server.until(
      read,
      (value) => value.invitation?.state === "ringing",
      "the callback named by its employee",
    );
    assert.equal(offered.session, before.session);
    assert.equal((await thread()).title, profile.name);
    await ok("copilot.agent.update", { name: "Lumen", expectedVersion: profile.version }, employee);
    assert.equal((await thread()).title, "Lumen");
    assert.ok(offered.notices[0].title.includes("Budget review Thursday"));
    const inbox = async (who: Headers) =>
      (
        await ok<{ notifications: { title: string; body?: string; link?: string; resource?: unknown }[] }>(
          "notifications.notification.list",
          { app: "copilot" },
          who,
        )
      ).notifications;
    // Each participant may already have a private first-check notice. Only
    // the callback must be delivered to the caller, with no calendar details.
    const callbacks = async (who: Headers) => (await inbox(who)).filter((n) => n.link !== "/#/copilot/tasks");
    const delivered = await callbacks(employee);
    assert.deepEqual(
      delivered.map((notice) => [notice.title, notice.body, notice.link, notice.resource]),
      [["It is time for the callback you scheduled.", undefined, "/#/chat/agent", undefined]],
    );
    assert.deepEqual(
      await callbacks(ada),
      [],
      "the organization's administrator does not receive the employee's notification",
    );
    assert.deepEqual((await ok<AgentConversation>("copilot.agent.conversation.get", {}, ada)).notices, []);
    assert.equal(
      (await server.capability("copilot.agent.call.respond", { id: offered.invitation!.id, decision: "accept" }, ada))
        .status,
      404,
    );
    await ok("copilot.agent.call.respond", { id: offered.invitation!.id, decision: "accept" }, employee);
    await script([{ text: "I can help reschedule that." }]);
    const started = await ok<{ id: string }>(
      "copilot.run.start",
      { session: offered.session, prompt: "Can we move it to eleven?" },
      employee,
    );
    await server.until(
      () => ok<{ run: { state: string } }>("copilot.run.read", { id: started.id }, employee),
      (result) => result.run.state === "done",
      "a real private turn",
    );
    assert.equal((await thread()).title, "Lumen");
    const sent = (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
      messages?: { content: unknown }[];
    }[];
    assert.ok(sent.some((request) => JSON.stringify(request.messages ?? []).includes(made.id)));
    assert.equal((await server.capability("copilot.run.read", { id: started.id }, ada)).status, 404);
    await ok("calendar.event.delete", { event: made.id }, employee);
    assert.ok(!(await read()).notices[0].title.includes("Budget review Thursday"));
    await script([{ text: "I no longer see the event." }]);
    const next = await ok<{ id: string }>(
      "copilot.run.start",
      { session: offered.session, prompt: "Is that event still there?" },
      employee,
    );
    await server.until(
      () => ok<{ run: { state: string } }>("copilot.run.read", { id: next.id }, employee),
      (result) => result.run.state === "done",
      "the event is checked again on the next turn",
    );
    const requests = (await (await fetch(`http://127.0.0.1:${stub.port}/stub/requests`)).json()) as {
      path: string;
      messages?: { content: unknown }[];
    }[];
    assert.ok(
      !JSON.stringify(requests.filter((request) => request.path === "/v1/chat/completions").at(-1)?.messages).includes(
        made.id,
      ),
    );
    await ok("copilot.session.remove", { id: offered.session }, employee);
    assert.deepEqual((await read()).notices, []);
    assert.equal((await read()).invitation, undefined);
  },
);
