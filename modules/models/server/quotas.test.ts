import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import { memoryConfig } from "@open-workspace/server-core/config/memory";
import { sealedSecrets } from "@open-workspace/server-core/config/secrets";
import { memoryModels } from "./memory.ts";
import { providerQuotas } from "./quotas.ts";
import type { ProviderQuota } from "./quotas.ts";
import type { ConnectionLimits, ModelConnection } from "./repository.ts";

function fixture() {
  const repository = memoryModels();
  const secrets = sealedSecrets(memoryConfig(), randomBytes(32));
  const quotas = providerQuotas(repository, secrets, Date.now);
  async function connect(id: string, key: string, quota?: ConnectionLimits["quota"]) {
    const connection: ModelConnection = {
      id,
      name: id,
      preset: "qwen",
      keyRef: await secrets.write(key),
      limits: { concurrency: 16, timeoutMs: 5000, quota },
      private: false,
      enabled: true,
      version: 1,
      createdAt: 1,
      changedAt: 1,
      changedBy: "admin",
    };
    await repository.putConnection(connection);
    return connection;
  }
  return { quotas, connect };
}

async function reserve(quota: ProviderQuota, tokens = 0, priority: "interactive" | "batch" = "interactive") {
  const result = await quota.acquire(priority, Date.now() + 90_000, undefined, tokens);
  if ("refused" in result) assert.fail(result.refused);
  return result;
}

test("the same key or a billing alias shares a model quota, other models, accounts and providers do not", async () => {
  const { quotas, connect } = fixture();
  const a = await connect("a", "one");
  const b = await connect("b", "one");
  const c = await connect("c", "two");
  const first = await quotas(a, "voice");
  assert.equal(await quotas(b, "voice"), first);
  assert.notEqual(await quotas(c, "voice"), first);
  assert.notEqual(await quotas(a, "chat"), first);
  assert.notEqual(await quotas({ ...a, preset: "openai" }, "voice"), first);
  assert.notEqual(await quotas({ ...a, address: "https://relay.example/v1" }, "voice"), first);
  const d = await connect("d", "three", { account: "team" });
  const e = await connect("e", "four", { account: "team" });
  const shared = await quotas(e, "voice");
  shared.hold(Date.now() + 5000);
  assert.equal((await quotas(d, "voice")).until, shared.until);
  assert.equal(first.until, 0);
});

test("interactive calls pass warmups across connections and cancellation never occupies a permit", async () => {
  const { quotas, connect } = fixture();
  const first = await connect("first", "one", { account: "team", models: [{ model: "voice", concurrency: 1 }] });
  const other = await connect("second", "two", { account: "team", models: [{ model: "voice", concurrency: 2 }] });
  const quota = await quotas(other, "voice");
  const busy = await reserve(quota);
  const warm = reserve(quota, 0, "batch");
  const cancel = quota.acquire("interactive", Date.now() + 500, AbortSignal.timeout(10));
  const answer = reserve(await quotas(first, "voice"));
  assert.ok("refused" in (await cancel));
  busy.release();
  busy.release();
  const next = await answer;
  next.release();
  (await warm).release();
});

test("only the published Bailian speech endpoint smooths the fourth start and queue time cannot age a reservation", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 100_000 });
  const { quotas, connect } = fixture();
  const a = await connect("a", "one");
  const voice = await quotas(a, "qwen3-tts-flash");
  const held = await Promise.all([reserve(voice), reserve(voice), reserve(voice)]);
  let sent = false;
  const fourth = reserve(voice).then((permit) => {
    sent = permit.start();
    return permit;
  });
  t.mock.timers.tick(2000);
  for (const permit of held) {
    assert.ok(permit.start());
    permit.release();
  }
  for (const other of [
    await quotas(a, "qwen3.7-flash"),
    await quotas({ ...a, address: "https://relay.example" }, "qwen3-tts-flash"),
  ]) {
    for (let i = 0; i < 4; i++) {
      const permit = await reserve(other);
      assert.ok(permit.start());
      permit.release();
    }
  }
  t.mock.timers.tick(999);
  await Promise.resolve();
  assert.equal(sent, false);
  t.mock.timers.tick(1);
  (await fourth).release();
  assert.ok(sent);
});

test("token reservations expire on a rolling minute and never charge a withdrawn start", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 100_000 });
  const { quotas, connect } = fixture();
  const a = await connect("a", "one", { models: [{ model: "chat", tokensPerMinute: 10 }] });
  const chat = await quotas(a, "chat");
  (await reserve(chat, 10)).release();
  const permit = await reserve(chat, 6);
  assert.ok(permit.start());
  permit.release();
  assert.ok("refused" in (await chat.acquire("interactive", Date.now() + 500, undefined, 11)));
  const queued = chat.acquire("interactive", Date.now() + 59_999, undefined, 5);
  t.mock.timers.tick(59_999);
  assert.ok("refused" in (await queued));
  t.mock.timers.tick(1);
  (await reserve(chat, 10)).release();
});

test("a renewed hold stops a pending dispatch and admits one recovery probe", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 100_000 });
  const { quotas, connect } = fixture();
  const quota = await quotas(await connect("a", "one"), "voice");
  const queued = await reserve(quota);
  quota.hold(Date.now() + 100);
  assert.equal(queued.start(), false);
  queued.release();
  const first = reserve(quota);
  const later = quota.acquire("interactive", Date.now() + 150);
  t.mock.timers.tick(100);
  const probe = await first;
  assert.ok(probe.start());
  quota.hold(Date.now() + 100);
  probe.release();
  assert.ok("refused" in (await later));
  t.mock.timers.tick(100);
  (await reserve(quota)).release();
});

test("a stream confirms recovery on setup while still holding its session", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 100_000 });
  const { quotas, connect } = fixture();
  const quota = await quotas(await connect("a", "one"), "asr");
  quota.hold(Date.now() + 100);
  const first = reserve(quota);
  const second = reserve(quota);
  const fallback = await quota.acquire("interactive", Date.now() + 1000, undefined, 0, true);
  assert.ok("refused" in fallback);
  t.mock.timers.tick(100);
  const stream = await first;
  assert.ok(stream.start());
  stream.accepted();
  const next = await second;
  assert.ok(next.start());
  stream.release();
  next.release();
});

test("drafts leave capacity for confirmed requests and yield to a shared cooldown", async (t) => {
  const { quotas, connect } = fixture();
  const quota = await quotas(await connect("chat", "one"), "answer");
  assert.equal(quota.reserveDraft(t.signal, 2), false);
  assert.ok(quota.reserveDraft(t.signal, 3));
  assert.equal(quota.reserveDraft(t.signal, 3), false);
  const confirmed = await reserve(quota);
  assert.ok(confirmed.start());
  confirmed.release();
  quota.hold(Date.now() + 1000);
  assert.equal(quota.reserveDraft(t.signal, 16), false);
});

test("a per-minute ceiling rejects an impossible deadline without occupying another model", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 100_000 });
  const { quotas, connect } = fixture();
  const a = await connect("a", "one", { models: [{ model: "chat", requestsPerMinute: 1 }] });
  const b = await connect("b", "one");
  const permit = await reserve(await quotas(a, "chat"));
  assert.ok(permit.start());
  permit.release();
  const shared = await quotas(b, "chat");
  assert.ok("refused" in (await shared.acquire("interactive", Date.now() + 1000)));
  (await reserve(await quotas(a, "voice"))).release();
  t.mock.timers.tick(60_000);
  (await reserve(shared)).release();
});
