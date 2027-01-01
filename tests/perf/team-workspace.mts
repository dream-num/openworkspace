import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { createInterface } from "node:readline";
import type { TestContext } from "node:test";
import { installed } from "../../apps/api/src/modules.ts";
import { accountsServer } from "../../apps/api/src/testing.ts";
import type { Headers } from "../../apps/api/src/testing.ts";
import { LEARNING_REPOSITORY } from "../../modules/models/server/learning-repository.ts";
import type { LearningRepository } from "../../modules/models/server/learning-repository.ts";
import { PROCESS_OPS_REPOSITORY } from "../../modules/models/server/process-ops-repository.ts";
import type { ProcessOpsRepository } from "../../modules/models/server/process-ops-repository.ts";
import { NOTIFICATIONS_REPOSITORY } from "../../modules/notifications/server/repository.ts";
import type { StoredNotification } from "../../modules/notifications/server/repository.ts";
import { createTimeService, instant } from "../../platform/intl/src/time.ts";
import { CAPABILITIES } from "../../platform/server-core/src/capabilities.ts";
import type { CapabilityRegistry } from "../../platform/server-core/src/capabilities.ts";
import { MODELS } from "../../platform/server-core/src/models.ts";
import type { ModelService } from "../../platform/server-core/src/models.ts";
import type { ServerModule } from "../../platform/server-core/src/module.ts";
import { SKILLS } from "../../platform/server-core/src/skills.ts";
import type { Skills } from "../../platform/server-core/src/skills.ts";
import { TIME } from "../../platform/server-core/src/time.ts";

async function mailServer(t: TestContext, secret: string) {
  const mail = spawn(process.execPath, ["tests/support/native-mail-server.mjs"], {
    env: { PORT: "0", NATIVE_MAIL_SEED: "1", NATIVE_MAIL_SECRET: secret },
    stdio: ["ignore", "pipe", "inherit"],
  });
  t.after(async () => {
    if (mail.exitCode !== null) return;
    const closed = once(mail, "exit");
    mail.kill();
    await closed;
  });
  const [line] = await once(createInterface({ input: mail.stdout! }), "line");
  const url = /http:\/\/127\.0\.0\.1:\d+/.exec(line)?.[0];
  assert.ok(url);
  return url;
}

// The real provider sees only fictional work. The secret is never included in child environments or failure reports.
export async function teamWorkspace(
  t: TestContext,
  clock?: () => number,
  exercise?: "quarter" | "compare" | "half" | "century" | "decisions" | "votes",
  snapshot?: { data: string; restore?: boolean },
  trial?: "A" | "B" | "C" | "D",
  delivered?: (item: StoredNotification) => void,
) {
  const century = exercise === "century";
  const offline = exercise === "decisions";
  const half = exercise === "half" || century || offline || exercise === "votes";
  const quarter = exercise === "quarter" || half;
  const localKey = !offline && process.env.EVAL_LOCAL_KEY?.trim();
  const bailianKey = !offline && !trial && process.env.EVAL_MODEL_KEY?.trim();
  delete process.env.EVAL_MODEL_KEY;
  delete process.env.EVAL_LOCAL_KEY;
  assert.ok(exercise === "compare" || !(localKey && bailianKey), "Supply only one evaluation credential");
  if (exercise === "compare") assert.ok(bailianKey, "Comparing models needs a Bailian baseline");
  assert.ok(offline || localKey || bailianKey, "Supply a Bailian or local evaluation credential");
  const secret = randomUUID();
  const url = offline || exercise === "votes" ? undefined : await mailServer(t, secret);
  // Keep the synthetic reviewer outside people's conversations and learning history.
  let models!: ModelService;
  let registry!: CapabilityRegistry;
  let skills: Skills | undefined;
  let history: { learning: LearningRepository; processOps: ProcessOpsRepository } | undefined;
  const reviewerModule: ServerModule = {
    manifest: {
      id: "teamreviewfixture",
      version: "1.0.0",
      platform: 1,
      testing: true,
      requires: [
        MODELS,
        CAPABILITIES,
        ...(trial ? [SKILLS, LEARNING_REPOSITORY, PROCESS_OPS_REPOSITORY] : []),
        ...(delivered ? [NOTIFICATIONS_REPOSITORY] : []),
      ],
    },
    start(_host, services) {
      models = services.get(MODELS);
      registry = services.get(CAPABILITIES);
      // A monthly inbox snapshot loses reminders that were withdrawn or
      // resolved. Observe successful inserts only after their transaction.
      if (delivered) {
        const notifications = services.get(NOTIFICATIONS_REPOSITORY);
        const transaction = notifications.atomically.bind(notifications);
        notifications.atomically = async (change) => {
          const created: StoredNotification[] = [];
          const result = await transaction((store) =>
            change({
              ...store,
              async add(item) {
                const added = await store.add(item);
                if (added) created.push(item);
                return added;
              },
            }),
          );
          for (const item of created) delivered(item);
          return result;
        };
      }
      if (trial) {
        skills = services.get(SKILLS);
        // The inspection database in accountsServer is a separate connection.
        // Scope only the repository instances used by the embedded secretary.
        history = { learning: services.get(LEARNING_REPOSITORY), processOps: services.get(PROCESS_OPS_REPOSITORY) };
      }
      return {};
    },
  };
  // The worker's retention cutoff and a new flow run's creation time must
  // advance together, including when the fixture jumps beyond day 30.
  const flowClock: ServerModule = {
    manifest: { id: "teamclock", version: "0.1.0", platform: 1, testing: true, provides: [TIME] },
    start(_host, services) {
      if (clock) services.provide(TIME, createTimeService({ clock: { now: () => instant(clock()) } }));
      return {};
    },
  };
  // The schedules used to detect duplicate work during collection must
  // agree with the task clock as well, even before the first replay.
  const timed = clock && (trial || snapshot?.restore || (offline && process.env.EVAL_YIELD === "1"));
  const api = await accountsServer(
    t,
    {
      ...(snapshot && { WORKSPACE_DATA: snapshot.data }),
      WORKSPACE_TESTING: "1",
      WORKSPACE_WORKER: "embedded",
      WORKSPACE_WORKER_INTERVAL: half ? "50" : "100",
      WORKSPACE_CHAT_PROVIDER: "builtin",
      WORKSPACE_SEARCH_ENGINE: "database",
      WORKSPACE_RTC_MEETING_PARTICIPANTS: century ? "100" : half ? "50" : "20",
      WORKSPACE_MODULES:
        "organization,authorization,localization,admin,files,drive,office,exchange,models,copilot,automation,rtc,meet,chat,mail,projects,calendar,todos,notifications,teamreviewfixture" +
        (trial === "A" ? "" : ",knowledge") +
        (quarter ? ",approvals" : "") +
        (timed ? ",teamclock" : ""),
    },
    [...installed, reviewerModule, ...(timed ? [flowClock] : [])],
    { clock, taskClock: clock },
  );
  const names = [
    "alice",
    "bob",
    ...Array.from({ length: century ? 98 : half ? 48 : 18 }, (_, i) => "analyst" + (i + 1)),
  ];
  const team: Headers[] = [];
  for (const name of names)
    team.push(
      await api.person(
        name,
        name === "alice" ? "owner" : "member",
        "default",
        (half ? 220 : quarter ? 100 : 40) * 86_400_000,
      ),
    );
  const [owner, author, reviewer] = team;
  await api.database.accounts.addAdministrator("alice@example.com", Date.now());
  await api.database.accounts.claimAdministrator("alice@example.com", "alice");
  async function call(id: string, input: object = {}, who = owner) {
    const res = await api.capability(id, input, who);
    if (res.status !== 200) {
      const reason = id.startsWith("models.connection.") ? res.body.code : res.body.message;
      assert.fail(id + " " + res.status + " " + reason);
    }
    return res.body;
  }
  const setting = (key: string, value: unknown) => call("admin.setting.change", { key, value, expectedVersion: 0 });
  if (!snapshot?.restore) await call("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true });
  const model = "gpt-6.3-astra";
  // The local proxy has a single upstream worker. Serialize the longer stress run.
  const limits = { concurrency: half && localKey && process.env.EVAL_LIFECYCLE !== "1" ? 1 : 3, timeoutMs: 120_000 };
  let local: { connection: string; model: string } | undefined;
  if (localKey) {
    const { id } = await call("models.connection.create", {
      name: "Codex Local",
      preset: "openai-compatible",
      address: "http://127.0.0.1:3466/v1",
      models: [model],
      key: localKey,
      limits,
      route: "direct",
    });
    local = { connection: id, model };
    await call("models.model.update", { ...local, capabilities: ["chat", "tools", "structured-output"] });
  }
  let baseline = local;
  let replay: ((model: string, responses: object[]) => Promise<void>) | undefined;
  type Captured = { messages: { role: string; content: string }[] }[];
  let requests: (() => Promise<Captured>) | undefined;
  if (offline) {
    const { startModelStub } = await import(new URL("../support/model-stub.mjs", import.meta.url).href);
    const stub = await startModelStub();
    t.after(() => stub.close());
    // Long simulated days can outlive the local stub's keep-alive window.
    // Do not retry any workspace writes when installing the next script.
    requests = async () =>
      (
        await fetch("http://127.0.0.1:" + stub.port + "/stub/requests", { headers: { connection: "close" } })
      ).json() as Promise<Captured>;
    replay = async (model, responses) => {
      const response = await fetch("http://127.0.0.1:" + stub.port + "/stub/script", {
        method: "POST",
        headers: { "content-type": "application/json", connection: "close" },
        body: JSON.stringify({ model, responses }),
      });
      assert.ok(response.ok);
    };
    const { id } = await call("models.connection.create", {
      name: snapshot?.restore ? "Follow-up tasks" : "Workload replay",
      preset: "openai-compatible",
      address: stub.url,
      key: stub.key,
      private: true,
    });
    assert.ok((await call("models.connection.test", { id })).ok);
    baseline = { connection: id, model: "gpt-4.1" };
    const { uses }: { uses: { id: string; version: number }[] } = await call("models.use.list");
    const use = uses.find((item) => item.id === "knowledge.extract");
    assert.ok(use);
    await call("models.use.update", {
      use: use.id,
      expectedVersion: use.version,
      model: { connection: id, model: "gpt-4.1-mini" },
      fallbacks: [],
    });
  }
  if (bailianKey) {
    const { id } = await call("models.connection.create", {
      name: "Team evaluation",
      preset: "qwen",
      key: bailianKey,
      limits,
    });
    const verified = await call("models.connection.test", { id });
    assert.equal(verified.ok, true, "Bailian connection verification failed");
    baseline = { connection: id, model: "qwen-flash" };
  }
  assert.ok(baseline);
  const candidate = offline ? baseline : (local ?? { connection: baseline.connection, model: "qwen-plus" });
  for (const role of ["chat", "fast"]) await call("models.role.update", { role, model: baseline });
  if (!snapshot?.restore && trial !== "A") await setting("knowledge.privateExtraction", false);
  if (!snapshot?.restore)
    for (const feature of [
      "copilot.assistant",
      "copilot.agentWork",
      ...(trial === "A" ? [] : ["knowledge.answers", "knowledge.meetingFacts"]),
      "automation.flowDrafts",
    ])
      await call("models.feature.enable", { feature, expectedVersion: 0 });
  function reviewerContext(user: number) {
    const name = names[user];
    return {
      workspace: "default",
      actor: { id: name, name, kind: "person" as const },
      role: user === 0 ? ("owner" as const) : ("member" as const),
      scopes: ["read" as const],
      channel: "http" as const,
      requestId: randomUUID(),
    };
  }
  async function voteBatch(user: number, prompt: string, choices: Record<string, string[]>) {
    const properties = Object.fromEntries(
      Object.entries(choices).map(([id, values]) => [id, { type: "string", enum: values }]),
    );
    const result = await models.generate(
      {
        use: "copilot.chat",
        temperature: 0,
        maxOutputTokens: trial ? 512 : 256,
        output: { type: "object", additionalProperties: false, required: Object.keys(choices), properties },
        messages: [{ role: "user", content: prompt }],
      },
      reviewerContext(user),
    );
    assert.equal(result.source?.model, candidate.model);
    const votes = result.output as Record<string, string>;
    assert.deepEqual(Object.keys(votes).sort(), Object.keys(choices).sort());
    for (const id of Object.keys(choices)) assert.ok(choices[id].includes(votes[id]));
    return votes;
  }
  async function voteAs(user: number, prompt: string, structured = false) {
    const result = await models.generate(
      {
        use: "copilot.chat",
        temperature: 0,
        maxOutputTokens: structured ? 256 : 64,
        ...(structured && {
          output: {
            type: "object",
            additionalProperties: false,
            required: century ? ["decision", "reason"] : ["decision"],
            properties: {
              ...(century && {
                reason: { type: "string", enum: ["REVIEWERS", "IMPACT", "PREVIEW", "RISK", "FIT", "OTHER"] },
              }),
              decision: { type: "string", enum: ["ACCEPT", "DECLINE", "UNSURE"] },
            },
          },
        }),
        messages: [{ role: "user", content: prompt }],
      },
      reviewerContext(user),
    );
    assert.equal(result.source?.model, candidate.model);
    if (structured && century) {
      const { decision, reason } = result.output as { decision: string; reason: string };
      return [decision, reason].join("/");
    }
    if (structured) return (result.output as { decision: string }).decision;
    return result.text.trim();
  }
  return {
    api,
    registry,
    history,
    names,
    team,
    owner,
    author,
    reviewer,
    baseline,
    candidate,
    setting,
    call,
    url,
    secret,
    voteAs,
    voteBatch,
    applySkill: (user: number, id: string) => skills?.applicable(reviewerContext(user), [id]),
    replay,
    requests,
  };
}
