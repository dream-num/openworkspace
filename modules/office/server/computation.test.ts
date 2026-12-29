import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { text } from "node:stream/consumers";
import { test } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { checkOfficeCapacity } from "./capacity.ts";
import { createOfficeExecutor } from "./computation.ts";
import { openBase, readTable } from "./tools/bases.ts";
import { kinds } from "./tools/define.ts";
import { withUniver } from "./tools/headless.ts";

const available = () => 4 * 1024 ** 3;

test("pressure sheds cover draws and conversions before interactive creation and editing", () => {
  for (const [operation, reserve] of [
    ["cover", 1024],
    ["exchange", 768],
    ["create", 512],
    ["editor", 384],
  ] as const) {
    assert.throws(() => checkOfficeCapacity(operation, () => reserve * 1024 ** 2 - 1), { code: "rate_limited" });
    checkOfficeCapacity(operation, () => reserve * 1024 ** 2);
  }
});
const license = readConfig({ WORKSPACE_DATA: "/tmp/workspace-unused" }).browserLicense;
const file = { id: "stock", name: "Supplies", kind: "base" as const };
const base = {
  fields: [{ name: "SKU" }, { name: "Stock", type: "number" as const }],
  records: [{ values: { SKU: "0007", Stock: 0 } }],
};
const csv = {
  type: "sheet" as const,
  name: "orders.csv",
  format: "csv" as const,
  bytes: Buffer.from("Item,Qty\nA,3\n"),
};

test(
  "Smart Doc creation excludes network diagnostics in the Linux computation child",
  { skip: process.platform !== "linux" || process.env.UNIVER_NODE_SDK_RUNTIME_DIR_OVERRIDE !== undefined },
  async (context) => {
    let diagnostics!: Promise<string>;
    const executor = createOfficeExecutor({
      available,
      start() {
        const child = fork(new URL("./computation.ts", import.meta.url), [], {
          serialization: "advanced",
          execArgv: ["--import", new URL("./__tests__/formula-probe.mjs", import.meta.url).href],
          stdio: ["ignore", "pipe", "ignore", "ipc"],
        });
        diagnostics = text(child.stdout!);
        return child;
      },
    });
    context.after(() => executor.close());
    const created = await executor.prepare(license)(
      { ...file, kind: "smartdoc" },
      { text: "# Friday\n\nReady for review." },
    );
    assert.match(created.preview, /Ready for review\./);
    await executor.close();
    assert.deepEqual((await diagnostics).match(/network-exclusion=[^\n]+/g), ["network-exclusion=true,false"]);
  },
);

test("a killed computation fails once and its queued successor starts in a clean process", async (context) => {
  let crash = true;
  const executor = createOfficeExecutor({
    available,
    start() {
      const child = fork(new URL("./computation.ts", import.meta.url), [], {
        serialization: "advanced",
        execArgv: [],
        windowsHide: true,
        stdio: ["ignore", "ignore", "ignore", "ipc"],
      });
      if (crash) child.once("spawn", () => child.kill("SIGKILL"));
      crash = false;
      return child;
    },
  });
  context.after(() => executor.close());
  const convert = executor.converter(() => undefined);
  const failed = convert(csv);
  const next = convert(csv);
  await assert.rejects(failed, { code: "unavailable" });
  assert.ok(JSON.parse((await next).toString()).sheetOrder.length);
  assert.equal(executor.measures().computation_starts, 2);
  assert.equal(executor.measures().computation_interrupted, 1);
});

test("the same process creates separate native documents and keeps smart table types on reopen", async (context) => {
  const executor = createOfficeExecutor({ available, maxJobs: 2 });
  context.after(() => executor.close());
  const prepare = executor.prepare(() => license);
  const first = await prepare(file, { base });
  const second = await prepare(
    { ...file, kind: "sheet", id: "other" },
    {
      rows: [
        ["Region", "Sales"],
        ["North", 300],
      ],
    },
  );
  assert.equal(executor.measures().computation_starts, 1);
  assert.match(first.preview, /0007/);
  assert.match(second.preview, /North/);
  assert.doesNotMatch(second.preview, /0007/);
  await executor.converter(() => undefined)(csv);
  assert.equal(executor.measures().computation_starts, 2);
  await withUniver(license, { id: file.id, type: kinds.base }, (api) => {
    const table = readTable(openBase(api, file.id, file.name, first.snapshot), undefined);
    assert.deepEqual(
      table.fields.map((field) => field.type),
      ["text", "number"],
    );
    assert.deepEqual(table.records[0].values, base.records[0].values);
  });
});

test("a cancelled Office computation is replaced before the next job can run", async (context) => {
  const executor = createOfficeExecutor({ available });
  context.after(() => executor.close());
  const convert = executor.converter(() => undefined);
  const cancelled = convert(csv, AbortSignal.timeout(1));
  const pending = convert(csv);
  await assert.rejects(cancelled, { name: "TimeoutError" });
  const result = JSON.parse((await pending).toString("utf8"));
  assert.ok(result.sheetOrder.length);
  assert.equal(executor.measures().computation_starts, 2);
  assert.equal(executor.measures().computation_interrupted, 1);
});

test("memory loss during import reaps the child and work resumes after capacity returns", async (context) => {
  let remaining = available();
  const executor = createOfficeExecutor({ available: () => remaining });
  context.after(() => executor.close());
  const convert = executor.converter(() => undefined);
  const first = convert(csv);
  remaining = 0;
  await assert.rejects(first, { code: "rate_limited" });
  remaining = available();
  assert.ok(JSON.parse((await convert(csv)).toString()).sheetOrder.length);
  assert.equal(executor.measures().computation_starts, 2);
});

test("capacity is reserved for creation and queued work is cancelled independently", async (context) => {
  let memory = 0;
  const executor = createOfficeExecutor({ available: () => memory });
  context.after(() => executor.close());
  const convert = executor.converter(() => undefined);
  await assert.rejects(convert(csv), { code: "rate_limited" });
  assert.equal(executor.measures().computation_starts, 0);
  memory = available();
  const first = convert(csv);
  const queued = convert(csv, AbortSignal.timeout(1));
  const others = [convert(csv), convert(csv)];
  await assert.rejects(convert(csv), { code: "rate_limited" });
  const foreground = executor.prepare(license)(file, { base });
  await assert.rejects(queued, { name: "TimeoutError" });
  assert.equal(executor.measures().computation_waiting, 3);
  await first;
  await foreground;
  await Promise.all(others);
  assert.equal(executor.measures().computation_starts, 1);
});

test("a conversion queued behind cold creation keeps its execution budget", async (context) => {
  context.mock.timers.enable({ apis: ["Date", "setTimeout"] });
  const executor = createOfficeExecutor({ available });
  context.after(() => executor.close());
  const creation = executor.prepare(license)(file, { base });
  const pending = executor.converter(() => undefined)(csv);
  context.mock.timers.tick(24_422);
  await creation;
  context.mock.timers.tick(1_250);
  assert.ok(JSON.parse((await pending).toString()).sheetOrder.length);
  assert.equal(executor.measures().computation_longest_wait_ms, 24_422);
  assert.equal(executor.measures().computation_expired, 0);
  assert.equal(executor.measures().computation_starts, 1);
});

test("a queue expiry leaves creation running and recovery waits through a second memory dip", async (context) => {
  context.mock.timers.enable({ apis: ["Date", "setTimeout"] });
  let free = available();
  const executor = createOfficeExecutor({ available: () => free });
  context.after(() => executor.close());
  const convert = executor.converter(() => undefined);
  const creation = executor.prepare(license)(file, { base });
  const expired = assert.rejects(convert(csv), { code: "rate_limited" });
  context.mock.timers.tick(25_000);
  await expired;
  await creation;
  assert.equal(executor.measures().computation_queue_expired, 1);
  const retry = convert(csv);
  context.mock.timers.tick(250);
  free = 334 * 1024 ** 2;
  context.mock.timers.tick(250);
  free = available();
  context.mock.timers.tick(250);
  context.mock.timers.tick(250);
  assert.equal(executor.measures().computation_waiting, 1);
  context.mock.timers.tick(250);
  assert.ok(JSON.parse((await retry).toString()).sheetOrder.length);
  assert.equal(executor.measures().computation_starts, 1);
});

test("a deadline or shutdown releases the child, its queue and all waiters", async () => {
  const executor = createOfficeExecutor({ available, timeoutMs: 1 });
  const convert = executor.converter(() => undefined);
  try {
    await assert.rejects(convert(csv), { code: "unavailable" });
    assert.equal(executor.measures().computation_expired, 1);
    const pending = Promise.all(
      [convert(csv), convert(csv)].map((job) => assert.rejects(job, { code: "unavailable" })),
    );
    await executor.close();
    await pending;
    assert.equal(executor.measures().computation_active, 0);
    assert.equal(executor.measures().computation_waiting, 0);
    await assert.rejects(convert(csv), { code: "unavailable" });
  } finally {
    await executor.close();
  }
});
