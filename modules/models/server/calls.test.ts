import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { setTimeout as pause } from "node:timers/promises";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import { memoryConfig } from "@open-workspace/server-core/config/memory";
import { sealedSecrets } from "@open-workspace/server-core/config/secrets";
import { createTasks } from "@open-workspace/server-core/tasks";
import { memoryTasks } from "@open-workspace/server-core/tasks/memory";
import { createCalls } from "./calls.ts";
import { memoryModels } from "./memory.ts";
import { modelNetwork } from "./network.ts";
import { httpFailure } from "./providers/failures.ts";
import { providerFor } from "./providers/index.ts";
import type { Provider } from "./providers/index.ts";

const ref = { connection: "test", model: "shared" };
const use = "copilot.chat";
const limited = (seconds: number) =>
  httpFailure(
    Response.json(
      {},
      {
        status: 429,
        headers: { "Retry-After": String(seconds) },
      },
    ),
  );

async function chat(t: TestContext, generate: Provider["generate"], timeoutMs = 5000, defaultWait = false) {
  const repository = memoryModels();
  await repository.putConnection({
    id: ref.connection,
    name: "Test",
    preset: "openai-compatible",
    address: "http://127.0.0.1:9/v1",
    private: true,
    enabled: true,
    limits: { concurrency: 8, timeoutMs },
    version: 1,
    createdAt: 1,
    changedAt: 1,
    changedBy: "admin",
  });
  await repository.putModel({ ...ref, name: "Shared", enabled: true, corrected: false, capabilities: ["chat"] });
  await repository.putUse({
    workspace: "test",
    use,
    enabled: true,
    model: ref,
    fallbacks: [],
    version: 1,
    changedAt: 1,
    changedBy: "admin",
  });
  const tasks = createTasks({ repository: memoryTasks() });
  const notices: boolean[] = [];
  const { service } = createCalls({
    repository,
    tasks,
    runsQueues: true,
    secrets: sealedSecrets(memoryConfig(), randomBytes(32)),
    uses: new Map([
      [
        use,
        {
          module: "copilot",
          declaration: { id: use, label: "Chat", description: "Chat", kind: "chat", sends: ["typed"] },
        },
      ],
    ]),
    waitMs: defaultWait ? undefined : { interactive: 2000, batch: 2000 },
    restMs: 100,
    providerFor: () => ({
      generate,
      async listModels() {
        return [];
      },
      async embed() {
        assert.fail("Unexpected embedding");
      },
    }),
    async onProviderUnavailable(_context, _id, _reason, rateLimited) {
      notices.push(Boolean(rateLimited));
    },
  });
  tasks.start(5);
  t.after(() => tasks.stop());
  function ask(id: string, signal?: AbortSignal, onText?: (delta: string) => void) {
    const context: ExecutionContext = {
      workspace: "test",
      actor: { id, name: id, kind: "person" },
      scopes: ["read"],
      channel: "page",
      requestId: id,
    };
    return service.generate({ use, messages: [{ role: "user", content: id }], signal, onText }, context);
  }
  return { repository, ask, notices };
}

for (const [timeout, expected] of [
  [5000, 30_000],
  [75_000, 75_000],
  [180_000, 120_000],
]) {
  test("bounded interactive queue admission for the final generator with timeout " + timeout, async (t) => {
    const { ask } = await chat(
      t,
      async () => ({ text: "ready", toolCalls: [], finish: "stop", usage: {} }),
      timeout,
      true,
    );
    const timer = t.mock.method(globalThis, "setTimeout");
    assert.equal((await ask("ada")).text, "ready");
    const delays = timer.mock.calls.map(({ arguments: args }) => Number(args[1]));
    assert.ok(
      delays.some((delay) => delay <= expected && delay > expected - 1000),
      String(delays),
    );
  });
}

test("one caller checks recovery after a shared 429 and a renewed limit reaches each caller (AI-02)", async (t) => {
  let requests = 0;
  const { ask, repository, notices } = await chat(t, async () => {
    requests++;
    await pause(50);
    throw limited(60);
  });
  await repository.rest(ref, Date.now() + 100);
  const answers = await Promise.allSettled(["ada", "grace", "lin", "sam"].map((id) => ask(id)));
  assert.equal(requests, 1);
  for (const answer of answers) {
    assert.ok(answer.status === "rejected" && isWorkspaceError(answer.reason));
    assert.equal(answer.reason.code, "rate_limited");
    assert.ok((answer.reason.toBody().retryAfter ?? 0) >= 59);
  }
  assert.deepEqual(notices, [true, true, true, true]);
  const usage = await repository.usage("test", { limit: 20 });
  assert.equal(usage.length, 4);
  assert.equal(usage.filter((entry) => entry.detail?.startsWith("Not asked:")).length, 3);
});

test("chat distinguishes provider limits from a local cooldown without saving the provider response", async (t) => {
  const network = modelNetwork({});
  t.after(() => network.close());
  const address = "https://chat.example.test/v1";
  const route = await network.transport(
    { private: false, limits: { route: "direct", concurrency: 1, timeoutMs: 1000 } },
    address,
  );
  assert.ok(route);
  for (const [code, reason, message] of [
    ["Throttling.RateQuota", "requests", "Requests rate limit exceeded."],
    ["limit_burst_rate", "burst", "Request rate increased too quickly."],
    ["Throttling.Concurrency", "concurrency", "Too many concurrent requests."],
    ["Throttling.AllocationQuota", "quota", "Allocated quota exceeded."],
    ["rate_limit_exceeded", "tokens", "Tokens per minute exceeded."],
    ["Throttling.ResourceExhausted", "capacity", "Too many requests."],
    ["Throttling.ServiceOverloaded", "capacity", "Service temporarily overloaded."],
    ["rate_limit_exceeded", "burst", "Request rate increased too quickly."],
    ["rate_limit_exceeded", "requests", "Requests rate limit exceeded."],
    ["private-marker", "unknown", "Too many requests."],
  ]) {
    let requests = 0;
    const send: typeof fetch = async () => {
      requests++;
      return Response.json(
        { error: { code, message: message + " private-marker", type: "rate_limit_exceeded" } },
        { status: 429, headers: { "Retry-After": "60" } },
      );
    };
    const provider = providerFor({
      address,
      family: "openai-compatible",
      preset: "qwen",
      transport: { ...route, send },
    });
    const { ask, repository } = await chat(t, provider.generate);
    const failed = async (expected: string, contacted: boolean) => {
      await assert.rejects(ask("ada", undefined, reason === "burst" ? () => {} : undefined), (error) => {
        assert.ok(isWorkspaceError(error));
        const body = error.toBody();
        assert.equal(body.code, "rate_limited");
        assert.deepEqual(body.detail, {
          state: "provider",
          reason: expected,
          providerContacted: contacted,
          ...(contacted && { providerStatus: 429 }),
        });
        assert.doesNotMatch(JSON.stringify(body), /private-marker/);
        return true;
      });
    };
    await failed(reason, true);
    await failed("cooldown", false);
    assert.equal(requests, 1);
    const usage = await repository.usage("test", { limit: 2 });
    assert.equal(usage.filter((entry) => entry.detail?.includes("HTTP 429")).length, 1);
    assert.doesNotMatch(JSON.stringify(usage), /private-marker/);
  }
});

test("a recovering model keeps answers private and a cancelled waiter never reaches the provider", async (t) => {
  const sent: string[] = [];
  const { ask, repository, notices } = await chat(t, async (_, request) => {
    const text = String(request.messages[0].content);
    sent.push(text);
    return { text, toolCalls: [], finish: "stop", usage: {} };
  });
  await repository.rest(ref, Date.now() + 120);
  const first = ask("ada");
  await pause(10);
  const second = ask("grace");
  const stopped = assert.rejects(ask("sam", AbortSignal.timeout(15)), /stopped/);
  assert.deepEqual(
    (await Promise.all([first, second])).map((answer) => answer.text),
    ["ada", "grace"],
  );
  await stopped;
  assert.deepEqual(sent, ["ada", "grace"]);
  assert.deepEqual(notices, []);
});

test("only one waiter replaces a cancelled recovery call after the cooldown expires", async (t) => {
  const sent: string[] = [];
  const { ask, repository } = await chat(t, async (_, request, signal) => {
    const id = String(request.messages[0].content);
    sent.push(id);
    if (id === "ada") await pause(5000, undefined, { signal });
    await pause(50);
    throw limited(60);
  });
  await repository.rest(ref, Date.now() + 100);
  const first = assert.rejects(ask("ada", AbortSignal.timeout(300)), /stopped/);
  await pause(10);
  const others = ["grace", "lin", "sam"].map((id) => assert.rejects(ask(id), { code: "rate_limited" }));
  await Promise.all([first, ...others]);
  assert.equal(sent[0], "ada");
  assert.equal(sent.length, 2);
});

test("a hold equal to the queue budget stays a provider limit without an unusable retry", async (t) => {
  let requests = 0;
  const { ask, notices } = await chat(t, async () => {
    requests++;
    throw limited(2);
  });
  await assert.rejects(ask("ada"), (error) => {
    assert.ok(isWorkspaceError(error));
    assert.equal(error.code, "rate_limited");
    const detail = error.toBody().detail;
    assert.ok(typeof detail === "object");
    assert.equal(detail.providerStatus, 429);
    return true;
  });
  assert.equal(requests, 1);
  assert.deepEqual(notices, [true]);
});

test("a zero retry delay still observes a cooldown and stops after two retries", async (t) => {
  let requests = 0;
  const { ask, notices } = await chat(t, async () => {
    requests++;
    throw limited(0);
  });
  const started = Date.now();
  await assert.rejects(ask("ada"), { code: "rate_limited" });
  assert.ok(Date.now() - started >= 200);
  assert.equal(requests, 3);
  assert.deepEqual(notices, [true]);
});

test("a 429 after a streamed answer starts never replays the request", async (t) => {
  const parts: string[] = [];
  const { ask, notices } = await chat(t, async (_, request) => {
    request.onText?.("partial");
    throw limited(0);
  });
  await assert.rejects(
    ask("ada", undefined, (text) => parts.push(text)),
    { code: "unavailable" },
  );
  assert.deepEqual(parts, ["partial"]);
  assert.deepEqual(notices, []);
});

test("a service outage keeps the availability notice and does not claim a rate limit", async (t) => {
  const { ask, notices } = await chat(t, async () => {
    throw httpFailure(Response.json({}, { status: 503 }));
  });
  await assert.rejects(ask("ada"), { code: "unavailable" });
  assert.deepEqual(notices, [false]);
});
