import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { compose } from "./server.ts";
import { accountsServer, accountsServerOn } from "./testing.ts";

async function setup(context: TestContext) {
  const { capability, database } = await accountsServer(context, {
    WORKSPACE_AUTH: "local",
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER: "embedded",
    WORKSPACE_WORKER_INTERVAL: "50",
    WORKSPACE_MODULES: "admin,models,modelsfixture",
  });
  const call = (id: string, input: object = {}) => capability(id, input, {});
  const made = await call("models.connection.create", {
    preset: "openai-compatible",
    address: "https://provider.example/v1",
    key: "fixture-key",
  });
  assert.equal(made.status, 200);
  return { call, database, id: made.body.id as string, version: made.body.version as number };
}

const catalog = () => Response.json({ data: [{ id: "gpt-4.1", context_length: 32_000 }] });

function pauseProvider(context: TestContext) {
  let started!: () => void;
  let answer!: (response: Response) => void;
  const requested = new Promise<void>((resolve) => {
    started = resolve;
  });
  const response = new Promise<Response>((resolve) => {
    answer = resolve;
  });
  context.mock.method(globalThis, "fetch", () => {
    started();
    return response;
  });
  return { requested, answer };
}

for (const engine of ["sqlite", "postgres"] as const) {
  test(`${engine}: startup adds missing Bailian presets offline without changing existing choices`, async (context) => {
    const { database, config, capability } = await accountsServerOn(context, engine, {
      WORKSPACE_AUTH: "local",
      WORKSPACE_TESTING: "1",
      WORKSPACE_MODULES: "admin,models,modelsfixture",
    });
    const call = (id: string, data: object = {}) => capability(id, data, {});
    const made = await call("models.connection.create", { preset: "qwen", key: "fixture-key" });
    assert.equal(made.status, 200);
    const connection = made.body.id;
    const chat = { connection, model: "qwen-plus" };
    await database.models.putModel({ ...chat, name: "Main", capabilities: ["chat"], corrected: true, enabled: true });
    const edited = {
      connection,
      model: "qwen3-asr-flash",
      name: "Custom name",
      capabilities: ["transcription" as const],
      corrected: true,
      enabled: false,
      price: { input: 4, output: 6 },
      contextLength: 12000,
    };
    await database.models.putModel(edited);
    assert.equal((await call("models.role.update", { role: "chat", model: chat })).status, 200);
    const roles = await database.models.roles("default");
    const before = await database.models.connection(connection);
    const outside = context.mock.method(globalThis, "fetch", catalog);
    let count;
    for (let run = 0; run < 2; run++) {
      const replica = await compose(config);
      try {
        const entries = await database.models.models(connection);
        assert.deepEqual(
          entries.find((entry) => entry.model === edited.model),
          edited,
        );
        const asr = entries.find((entry) => entry.model === "qwen-audio-3.1-asr-flash-streaming");
        assert.equal(asr?.enabled, true);
        assert.deepEqual(asr?.capabilities, ["transcription", "streaming-transcription"]);
        const tts = entries.find((entry) => entry.model === "qwen-audio-3.1-tts-flash");
        assert.equal(tts?.enabled, true);
        assert.deepEqual(tts?.capabilities, ["speech"]);
        count ??= entries.length;
        assert.equal(entries.length, count);
        assert.deepEqual(await database.models.roles("default"), roles);
        assert.deepEqual(await database.models.connection(connection), before);
        assert.ok(
          (await call("models.feature.list")).body.features.every((feature: { enabled: boolean }) => !feature.enabled),
        );
      } finally {
        await replica.close();
      }
    }
    assert.equal(outside.mock.callCount(), 0);
    for (const [role, model] of [
      ["transcription", "qwen-audio-3.1-asr-flash-streaming"],
      ["speech", "qwen-audio-3.1-tts-flash"],
    ]) {
      assert.equal((await call("models.role.update", { role, model: { connection, model } })).status, 200);
    }
  });
}

test("refresh deduplicates, preserves custom models and keeps the last successful time on failure", async (context) => {
  const { call, database, id } = await setup(context);
  const custom = {
    connection: id,
    model: "local/chat",
    name: "My model",
    capabilities: ["chat" as const],
    enabled: true,
    corrected: true,
  };
  await database.models.putModel(custom);
  const provider = context.mock.method(globalThis, "fetch", () =>
    Response.json({
      data: [{ id: "provider/chat" }, { id: "provider/chat" }, { id: "whisper-1", name: "Provider name" }],
    }),
  );
  const refresh = () => call("models.connection.test", { id });
  const first = await refresh();
  assert.equal(first.body.ok, true);
  assert.equal(first.body.models, 10);
  const entries = await database.models.models(id);
  assert.deepEqual(
    entries.find((entry) => entry.model === custom.model),
    custom,
  );
  assert.equal(entries.find((entry) => entry.model === "whisper-1")?.name, "Provider name");
  assert.equal(entries.filter((entry) => entry.model === "provider/chat").length, 1);
  assert.equal((await refresh()).body.models, entries.length);
  assert.deepEqual(await database.models.models(id), entries);
  provider.mock.mockImplementation(() => Response.json({ data: [{ id: "provider/new" }] }));
  const latest = await refresh();
  assert.equal(latest.body.models, entries.length + 1);
  const saved = await database.models.models(id);
  provider.mock.mockImplementation(() => Response.json({ error: "fixture-key" }, { status: 401 }));
  const failed = await refresh();
  assert.equal(failed.body.ok, false);
  assert.equal(failed.body.connection.health.refreshedAt, latest.body.connection.health.at);
  assert.equal(failed.body.connection.models, saved.length);
  assert.doesNotMatch(JSON.stringify(failed.body), /fixture-key/);
  assert.deepEqual(await database.models.models(id), saved);
});

test("quick setup suggests listed models while all built-ins remain selectable", async (context) => {
  const { call, id } = await setup(context);
  const provider = context.mock.method(globalThis, "fetch", catalog);
  const voice = async () => {
    const roles = (await call("models.role.list")).body.roles;
    return roles.find((role: { role: string }) => role.role === "transcription");
  };
  assert.equal((await call("models.connection.test", { id })).body.ok, true);
  assert.equal((await voice()).suggestion, undefined);
  provider.mock.mockImplementation(() => Response.json({ data: [{ id: "gpt-4.1" }, { id: "whisper-1" }] }));
  assert.equal((await call("models.connection.test", { id })).body.ok, true);
  assert.deepEqual((await voice()).suggestion, { connection: id, model: "whisper-1" });
  const model = { connection: id, model: "FunAudioLLM/SenseVoiceSmall" };
  assert.equal((await call("models.role.update", { role: "transcription", model })).status, 200);
});

test(
  "upstream context changes respect administrator limits and concurrent resets",
  { timeout: 15000 },
  async (context) => {
    const { call, database, id } = await setup(context);
    const provider = context.mock.method(globalThis, "fetch", catalog);
    const refresh = () => call("models.connection.test", { id });
    const edit = (contextLength: number | null) =>
      call("models.model.update", { connection: id, model: "gpt-4.1", contextLength });
    const window = async () => (await database.models.models(id, "gpt-4.1"))[0].contextLength;
    await refresh();
    assert.equal(await window(), 32_000);
    provider.mock.mockImplementation(() => Response.json({ data: [{ id: "gpt-4.1", context_length: 8000 }] }));
    await refresh();
    assert.equal(await window(), 8000);
    await edit(4000);
    await refresh();
    assert.equal(await window(), 4000);
    provider.mock.restore();
    const paused = pauseProvider(context);
    const pending = refresh();
    await paused.requested;
    try {
      assert.equal((await edit(null)).status, 200);
    } finally {
      paused.answer(catalog());
    }
    assert.equal((await pending).body.ok, true);
    assert.equal(await window(), undefined);
  },
);

test("another server holding the catalog lease blocks a refresh before provider I/O", async (context) => {
  const { call, database, id } = await setup(context);
  const provider = context.mock.method(globalThis, "fetch", catalog);
  const name = "models.catalog:" + id;
  const at = await database.cluster.now();
  await database.cluster.takeLease(name, "other-server", at, at + 60_000);
  assert.equal((await call("models.connection.test", { id })).status, 409);
  assert.equal(provider.mock.callCount(), 0);
  await database.cluster.releaseLease(name, "other-server");
  assert.equal((await call("models.connection.test", { id })).body.ok, true);
});

test("concurrent refreshes of the same connection contact the provider once", { timeout: 15000 }, async (context) => {
  const { call, id } = await setup(context);
  const provider = pauseProvider(context);
  const first = call("models.connection.test", { id });
  await provider.requested;
  try {
    assert.equal((await call("models.connection.test", { id })).status, 409);
  } finally {
    provider.answer(catalog());
  }
  assert.equal((await first).body.ok, true);
});

for (const action of ["remove", "update"] as const) {
  test(
    `a provider test cannot publish results after an administrator chooses to ${action} the connection`,
    { timeout: 10_000 },
    async (context) => {
      const { call, database, id, version } = await setup(context);
      const provider = pauseProvider(context);
      const testConnection = call("models.connection.test", { id });
      await provider.requested;
      const change =
        action === "remove"
          ? { id }
          : { id, expectedVersion: version, address: "https://changed.example/v1", key: "next-fixture-key" };
      assert.equal((await call(`models.connection.${action}`, change)).status, 200);
      provider.answer(catalog());
      assert.equal((await testConnection).status, action === "remove" ? 404 : 409);
      const current = await database.models.connection(id);
      if (action === "remove") assert.equal(current, undefined);
      else {
        assert.equal(current?.address, change.address);
        assert.equal(current?.version, version + 1);
        assert.equal(current?.health, undefined);
      }
      assert.deepEqual(await database.models.models(id), []);
      const events = await call("admin.event.list", { type: "models.connection.changed" });
      assert.deepEqual(events.body.map((event: { data: { change: string } }) => event.data.change).sort(), [
        "created",
        action === "remove" ? "removed" : "updated",
      ]);
    },
  );
}

test(
  "a provider refresh preserves corrections made while its catalog was in flight",
  { timeout: 10_000 },
  async (context) => {
    const { call, database, id } = await setup(context);
    const first = context.mock.method(globalThis, "fetch", catalog);
    assert.equal((await call("models.connection.test", { id })).body.ok, true);
    first.mock.restore();
    const provider = pauseProvider(context);
    const refresh = call("models.connection.test", { id });
    await provider.requested;
    const edits = {
      name: "Local model",
      enabled: false,
      capabilities: ["tools"],
      price: { input: 5, output: 12 },
      contextLength: 12_000,
    };
    assert.equal((await call("models.model.update", { connection: id, model: "gpt-4.1", ...edits })).status, 200);
    provider.answer(catalog());
    assert.equal((await refresh).body.ok, true);
    assert.deepEqual(await database.models.models(id, "gpt-4.1"), [
      { connection: id, model: "gpt-4.1", corrected: true, ...edits },
    ]);
  },
);

test("connection health retains safe diagnostics when a provider returns private text", async (context) => {
  const { call, database, id } = await setup(context);
  const marker = "fixture-key";
  const provider = context.mock.method(globalThis, "fetch", catalog);
  await call("models.connection.test", { id });
  const saved = await database.models.models(id);
  const faults: [() => Response, string][] = [
    [() => new Response("", { status: 400, statusText: marker }), "The provider did not accept the request (400)."],
    [() => new Response(marker), "The provider returned an invalid model list."],
    [() => Response.json({ error: marker }), "The provider returned an invalid model list."],
    [
      () => {
        throw new Error(marker);
      },
      "The provider could not be reached.",
    ],
  ];
  for (const [fault, message] of faults) {
    provider.mock.mockImplementation(fault);
    const tested = await call("models.connection.test", { id });
    assert.equal(tested.status, 200);
    assert.deepEqual(
      [tested.body.ok, tested.body.message, tested.body.connection.health.message],
      [false, message, message],
    );
    assert.equal((await database.models.connection(id))?.health?.message, message);
    assert.ok(!JSON.stringify((await call("models.connection.list")).body).includes(marker));
    assert.deepEqual(await database.models.models(id), saved);
  }
});

test("a rejected model call keeps provider error text out of its answer and usage", async (context) => {
  const { call, database, id } = await setup(context);
  const provider = context.mock.method(globalThis, "fetch", catalog);
  await call("models.connection.test", { id });
  assert.equal(
    (await call("models.default.set", { kind: "chat", model: { connection: id, model: "gpt-4.1" } })).status,
    200,
  );
  assert.equal(
    (await call("models.feature.enable", { feature: "modelsfixture.summaries", expectedVersion: 0 })).status,
    200,
  );
  const prompt = "private-fixture-prompt";
  provider.mock.mockImplementation(() =>
    Response.json({ error: { message: "fixture-key " + prompt, type: "invalid_request_error" } }, { status: 400 }),
  );
  const refused = await call("modelsfixture.text.summarize", { text: prompt });
  assert.equal(refused.status, 503);
  const safe = "The provider did not accept the request (400).";
  assert.ok(refused.body.message.endsWith(safe));
  const usage = (await call("models.usage.list")).body;
  assert.equal(usage[0].detail, safe);
  assert.equal((await database.models.usage("default", { limit: 1 }))[0].detail, safe);
  for (const text of [prompt, "fixture-key"]) assert.ok(!JSON.stringify([refused.body, usage]).includes(text));
});

test("reading earlier connection health and failed usage exposes only recognizable diagnostics", async (context) => {
  const { call, database, id } = await setup(context);
  const connection = (await database.models.connection(id))!;
  const marker = "private-legacy-fixture";
  const failures = [
    [`The provider did not accept the request (422): ${marker}`, "The provider did not accept the request (422)."],
    [`The provider could not be reached: ${marker}`, "The provider could not be reached."],
    [marker, "The provider could not complete the request."],
    ["The provider refused the key (401).", "The provider refused the key (401)."],
    ["The provider failed (503).", "The provider failed (503)."],
  ];
  for (const [index, [detail, safe]] of failures.entries()) {
    await database.models.putConnection({ ...connection, health: { at: index, ok: false, message: detail } });
    await database.models.addUsage({
      id: String(index),
      workspace: "default",
      at: index,
      actor: { id: "ada", name: "Ada", kind: "person" },
      module: "modelsfixture",
      use: "modelsfixture.summary",
      connection: id,
      model: "gpt-4.1",
      operation: "generate",
      durationMs: 2,
      outcome: "failed",
      requestId: "fixture",
      attempt: 0,
      meter: "service",
      detail,
    });
    assert.equal((await call("models.connection.list")).body[0].health.message, safe);
    assert.equal((await call("models.usage.list", { outcome: "failed", limit: 1 })).body[0].detail, safe);
  }
});
