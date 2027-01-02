/* oxlint-disable unicorn/no-thenable -- Open Workflow DSL documents require then for transitions and switch cases. */
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
const { stringify: stringifyYaml, parse: parseYaml } = createRequire(
  new URL("../../modules/automation/server/package.json", import.meta.url),
)("yaml") as { stringify: (value: unknown) => string; parse: (source: string) => unknown };
import { compose } from "../../apps/api/src/server.ts";
import {
  OPERATORS,
  joinRules,
  previewPath,
  readCondition,
  readRules,
  writeCondition,
} from "../../modules/automation/client/conditions.ts";
import type { Operator } from "../../modules/automation/client/conditions.ts";
import { terminalPaths } from "../../modules/automation/client/terminal-paths.ts";
import { withCalendarOffset } from "../../modules/automation/contracts/calendar.ts";
import { durableEvents } from "../../modules/automation/contracts/durable.ts";
import {
  ExpressionError,
  conditionParts,
  evaluate,
  expressionBody,
  parse,
  pathOf,
  piecesOf,
  references,
  resolve,
  valueOf,
  writePath,
} from "../../modules/automation/contracts/expression.ts";
import { flowDslVersion, flowEvents } from "../../modules/automation/contracts/index.ts";
import type {
  FlowDocument,
  FlowFunction,
  FlowRunView,
  FlowStarter,
  FlowTask,
  FlowView,
} from "../../modules/automation/contracts/index.ts";
import { withSheetWatch } from "../../modules/automation/contracts/sheet-ranges.ts";
import {
  addPath,
  checkIfTask,
  exportAs,
  holds,
  insertTask,
  isAvailable,
  kindOf,
  listFilterOf,
  listFilterTask,
  listenTask,
  loopTask,
  moveTask,
  namesOf,
  readFlow,
  removePath,
  removeTask,
  replaceTask,
  schemaOfValue,
  setPathCondition,
  slotOf,
  stepCount,
  taskAt,
  tryTask,
  uniqueName,
  variablesAt,
  waitTask,
  walk,
  withListFilter,
} from "../../modules/automation/contracts/tree.ts";
import { startDurable } from "../../modules/automation/server/durable.ts";
import { filled, matches } from "../../modules/automation/server/engine.ts";
import { memoryAutomation } from "../../modules/automation/server/memory.ts";
import { matchesFilter, startRunner } from "../../modules/automation/server/runner.ts";
import { scheduleFindings } from "../../modules/automation/server/schedule.ts";
import { workflowSchemaError } from "../../modules/automation/server/schema.ts";
import { sample, verifyFlow } from "../../modules/automation/server/verify.ts";
import type { CapabilityDefinition, JsonSchema } from "../../platform/core/src/capability.ts";
import type { ExecutionContext } from "../../platform/core/src/context.ts";
import { WorkspaceError } from "../../platform/core/src/errors.ts";
import type { EventDefinition, EventEnvelope } from "../../platform/core/src/event.ts";
import { createTimeService } from "../../platform/intl/src/time.ts";
import { createRegistry } from "../../platform/server-core/src/capabilities.ts";
import type { Capability } from "../../platform/server-core/src/capabilities.ts";
import { readConfig } from "../../platform/server-core/src/config.ts";
import { createEvents } from "../../platform/server-core/src/events/bus.ts";
import { memoryOutbox } from "../../platform/server-core/src/events/repository.ts";
import { memoryTasks } from "../../platform/server-core/src/tasks/memory.ts";
import { createTasks } from "../../platform/server-core/src/tasks/queue.ts";

/*
 * Exhaustive >=3x Complex Composite Flow Verification Suite
 *
 * Enforces that EVERY SINGLE workspace event/starter, automation capability/action,
 * DSL task node kind, schedule/trigger mode, jq built-in function, jq operator/AST node,
 * condition operator, tree helper, and deep cross-node durability pattern is exercised
 * AT LEAST 3 TIMES inside complex multi-node workflows — and fails if any item has < 3 uses
 * or any invariant fails.
 */

const MIN_USES = 3;

interface FailureSample {
  category: string;
  caseId: string;
  detail: string;
}

class AuditTracker {
  checks = 0;
  passed = 0;
  failed = 0;
  failureCountsByCategory: Record<string, number> = {};
  sampleFailures: FailureSample[] = [];
  ledger: Record<string, Map<string, number>> = {};

  register(group: string, keys: readonly string[]) {
    let map = this.ledger[group];
    if (!map) {
      map = new Map<string, number>();
      this.ledger[group] = map;
    }
    for (const key of keys) {
      if (!map.has(key)) map.set(key, 0);
    }
  }

  use(group: string, key: string, count = 1) {
    let map = this.ledger[group];
    if (!map) {
      map = new Map<string, number>();
      this.ledger[group] = map;
    }
    map.set(key, (map.get(key) ?? 0) + count);
  }

  record(ok: boolean, category: string, caseId: string, detail = "") {
    this.checks++;
    if (ok) {
      this.passed++;
      return;
    }
    this.failed++;
    this.failureCountsByCategory[category] = (this.failureCountsByCategory[category] ?? 0) + 1;
    const catSamples = this.sampleFailures.filter((s) => s.category === category).length;
    if (catSamples < 8 && this.sampleFailures.length < 120) {
      this.sampleFailures.push({ category, caseId, detail });
    }
  }

  auditLedger() {
    const summary: Record<string, { total: number; minUses: number; underCovered: string[] }> = {};
    for (const [group, map] of Object.entries(this.ledger)) {
      let minUses = Number.POSITIVE_INFINITY;
      const underCovered: string[] = [];
      for (const [key, count] of map.entries()) {
        if (count < minUses) minUses = count;
        if (count < MIN_USES) {
          underCovered.push(`${key}=${count}`);
          this.record(false, `coverage_under_3x_${group}`, key, `used=${count} required>=${MIN_USES}`);
        } else {
          this.record(true, `coverage_ok_${group}`, key);
        }
      }
      summary[group] = {
        total: map.size,
        minUses: Number.isFinite(minUses) ? minUses : 0,
        underCovered: underCovered.slice(0, 20),
      };
    }
    return summary;
  }
}

const head = (name: string, title = name): FlowDocument["document"] => ({
  dsl: flowDslVersion,
  namespace: "default",
  name,
  version: "1.0.0",
  title,
});

const defaultContext: ExecutionContext = {
  workspace: "default",
  actor: { id: "user-ada", name: "Ada", kind: "person" },
  role: "admin",
  scopes: ["read", "write"],
  channel: "http",
  requestId: "req-exhaustive",
  correlationId: "corr-exhaustive",
};

const waitUntil = async (what: string, done: () => Promise<boolean>, maxTries = 240) => {
  for (let tries = 0; tries < maxTries; tries++) {
    if (await done()) return;
    await new Promise((r) => setTimeout(r, 35));
  }
  throw new Error(`Timed out waiting for ${what}`);
};

function buildSampleInput(schema: Record<string, unknown> | undefined): Record<string, unknown> {
  if (!schema || typeof schema !== "object") return {};
  const generated = sample(schema);
  if (generated && typeof generated === "object" && !Array.isArray(generated)) {
    return generated as Record<string, unknown>;
  }
  return {};
}

function buildStarterEvent(starter: FlowStarter, variant: number): EventEnvelope {
  const dataSchema = (starter.data ?? { type: "object" }) as Record<string, unknown>;
  const data = buildSampleInput(dataSchema);
  if (variant === 1) data._variant = "alpha";
  if (variant === 2) data._variant = "beta";
  return {
    specversion: "1.0",
    id: `evt-${starter.type}-${variant}`,
    source: "workspace://default",
    type: starter.type,
    time: "2026-06-15T10:00:00.000Z",
    workspace: "default",
    actorid: variant === 0 ? "user-ada" : variant === 1 ? "user-bob" : "user-chen",
    subject: `subj-${variant}-${starter.type.replace(/\./g, "-")}`,
    correlationid: `corr-${variant}`,
    data,
  };
}

// =================================================================================================
// In-Memory Full Durable Runner World (supports wait, listen, decision, try/catch, for, switch,
// set, raise, call, preview/confirm test mode, arbitrary mock-ready capability catalog!)
// =================================================================================================
interface WorldOptions {
  extraCapabilities?: Capability[];
  extraEvents?: EventDefinition[];
  sharedRegistry?: ReturnType<typeof createRegistry>;
  limits?: { steps?: number; loop?: number; aiSteps?: number };
  startMs?: number;
}

function createDurableWorld(opts: WorldOptions = {}) {
  let currentMs = opts.startMs ?? Date.parse("2026-06-15T09:00:00.000Z");
  const now = () => currentMs;
  const time = createTimeService(() => currentMs);
  const repository = memoryAutomation();
  const tasks = createTasks({ repository: memoryTasks(), now });
  tasks.defineQueue({
    name: "automation",
    concurrency: 16,
    organizationShare: 16,
    timeoutMs: 30_000,
    maxWaiting: 20_000,
    maxWaitingPerOrganization: 20_000,
  });
  const events = createEvents({ outbox: memoryOutbox(), tasks, now });
  events.declare("automation", [...Object.values(flowEvents), ...Object.values(durableEvents)]);
  events.declare("mock", [
    {
      type: "mock.order.created",
      version: 1,
      description: "Order created",
      data: {
        type: "object",
        properties: {
          priority: { type: "string" },
          amount: { type: "number" },
          items: {
            type: "array",
            items: { type: "object", properties: { name: { type: "string" }, score: { type: "number" } } },
          },
        },
      },
    },
    {
      type: "mock.reply.received",
      version: 1,
      description: "Reply received",
      data: {
        type: "object",
        properties: { ok: { type: "boolean" }, note: { type: "string" }, ticket: { type: "string" } },
      },
    },
    {
      type: "mock.signal.fired",
      version: 1,
      description: "Signal fired",
      data: { type: "object", properties: { tag: { type: "string" }, code: { type: "integer" } } },
    },
  ]);
  if (opts.extraEvents?.length) {
    const byMod = new Map<string, EventDefinition[]>();
    const existing = new Set(events.definitions().map((e) => e.type));
    for (const ev of opts.extraEvents) {
      if (existing.has(ev.type)) continue;
      existing.add(ev.type);
      const mod = ev.module ?? ev.type.split(".")[0];
      const list = byMod.get(mod) ?? [];
      list.push(ev);
      byMod.set(mod, list);
    }
    for (const [mod, list] of byMod.entries()) {
      events.declare(mod, list);
    }
  }

  let callCount = 0;
  const callLog: { id: string; input: unknown; preview: boolean }[] = [];
  const registry = opts.sharedRegistry ?? createRegistry();

  if (!opts.sharedRegistry) {
    const builtinCaps: Capability[] = [
      {
        definition: {
          acts: [{ act: "read", resource: "test.fixture" }],
          id: "mock.step.echo",
          version: 1,
          module: "mock",
          kind: "query",
          effect: "none",
          idempotent: true,
          channels: ["http", "mcp", "cli", "automation"],
          execution: "inline",
          openWorld: false,
          requires: { scopes: ["read"] },
          description: "Echo input",
          input: { type: "object", additionalProperties: true },
          output: { type: "object", properties: { echoed: { type: "object" }, seq: { type: "integer" } } },
        } as CapabilityDefinition,
        async run(input: unknown) {
          callCount++;
          callLog.push({ id: "mock.step.echo", input, preview: false });
          return { echoed: input, seq: callCount };
        },
      },
      {
        definition: {
          acts: [{ act: "edit", resource: "test.fixture" }],
          id: "mock.step.write",
          version: 1,
          module: "mock",
          kind: "command",
          effect: "write",
          idempotent: false,
          channels: ["http", "mcp", "cli", "automation"],
          execution: "inline",
          openWorld: false,
          requires: { scopes: ["write"] },
          description: "Non-previewable command",
          input: {
            type: "object",
            properties: { label: { type: "string" } },
            required: ["label"],
            additionalProperties: true,
          },
          output: { type: "object", properties: { saved: { type: "boolean" }, label: { type: "string" } } },
        } as CapabilityDefinition,
        async run(input: unknown) {
          callCount++;
          const rec = input as { label?: string };
          callLog.push({ id: "mock.step.write", input, preview: false });
          return { saved: true, label: rec.label ?? "" };
        },
      },
      {
        definition: {
          acts: [{ act: "edit", resource: "test.fixture" }],
          id: "mock.step.preview",
          version: 1,
          module: "mock",
          kind: "command",
          effect: "write",
          idempotent: false,
          preview: true,
          channels: ["http", "mcp", "cli", "automation"],
          execution: "inline",
          openWorld: false,
          requires: { scopes: ["write"] },
          description: "Previewable command",
          input: {
            type: "object",
            properties: { label: { type: "string" } },
            required: ["label"],
            additionalProperties: true,
          },
          output: { type: "object", properties: { previewed: { type: "boolean" }, label: { type: "string" } } },
        } as CapabilityDefinition,
        async run(input: unknown) {
          callCount++;
          const rec = input as { label?: string };
          callLog.push({ id: "mock.step.preview", input, preview: true });
          return { previewed: true, label: rec.label ?? "" };
        },
      },
      {
        definition: {
          acts: [{ act: "edit", resource: "test.fixture" }],
          id: "mock.step.fail",
          version: 1,
          module: "mock",
          kind: "command",
          effect: "write",
          idempotent: false,
          channels: ["http", "mcp", "cli", "automation"],
          execution: "inline",
          openWorld: false,
          requires: { scopes: ["write"] },
          description: "Always fails with requested error code",
          input: {
            type: "object",
            properties: { code: { type: "string" }, message: { type: "string" } },
            additionalProperties: true,
          },
          output: { type: "object" },
        } as CapabilityDefinition,
        async run(input: unknown) {
          callCount++;
          const rec = input as { code?: string; message?: string };
          callLog.push({ id: "mock.step.fail", input, preview: false });
          throw new WorkspaceError((rec.code as "conflict") ?? "conflict", rec.message ?? "Induced failure");
        },
      },
      {
        definition: {
          acts: [{ act: "read", resource: "test.fixture" }],
          id: "automation.ai.ask",
          version: 1,
          module: "automation",
          kind: "command",
          effect: "none",
          idempotent: false,
          channels: ["automation"],
          execution: "inline",
          openWorld: false,
          requires: { scopes: ["read"] },
          description: "Mock AI ask",
          input: { type: "object", properties: { prompt: { type: "string" } }, additionalProperties: true },
          output: { type: "object", properties: { answer: { type: "string" } } },
        } as CapabilityDefinition,
        async run(input: unknown) {
          callCount++;
          callLog.push({ id: "automation.ai.ask", input, preview: false });
          return { answer: `ai:${JSON.stringify(input)}` };
        },
      },
    ];
    const registeredIds = new Set<string>();
    const toRegister: Capability[] = [];
    for (const cap of [...builtinCaps, ...(opts.extraCapabilities ?? [])]) {
      if (registeredIds.has(cap.definition.id)) continue;
      registeredIds.add(cap.definition.id);
      toRegister.push(cap);
    }
    registry.register(toRegister);
  }

  let runnerRef!: ReturnType<typeof startRunner>;
  const durable = startDurable({
    repository,
    tasks,
    events,
    runner: {
      wake: (ws, id) => runnerRef.wake(ws, id),
      runContext: (run, cause) => runnerRef.runContext(run, cause),
      waitContext: (run, ctx) => runnerRef.waitContext(run, ctx),
      readableEvent: (ctx, ev, scoped) => runnerRef.readableEvent(ctx, ev, scoped),
      timeWait: (run, key, ctx, dl) => runnerRef.timeWait(run, key, ctx, dl),
    },
    waitDays: async () => 30,
    now,
  });
  if (!opts.sharedRegistry) {
    const existingCapIds = new Set(registry.definitions().map((d) => d.id));
    for (const cap of durable.capabilities) {
      if (!existingCapIds.has(cap.definition.id)) {
        existingCapIds.add(cap.definition.id);
        registry.register([cap]);
      }
    }
  }
  runnerRef = startRunner({
    repository,
    registry,
    events,
    tasks,
    time,
    now,
    steps: durable.steps,
    limits: async () => ({
      runsPerDay: 500_000,
      steps: opts.limits?.steps ?? 500,
      loop: opts.limits?.loop ?? 5000,
      aiSteps: opts.limits?.aiSteps ?? 50,
      branches: 20,
      maxDepth: 8,
      pauseAfterFailedRuns: 3,
      pauseAfterFailingDays: 0,
    }),
    blocked: async () => [],
    waitDays: async () => 30,
  });

  async function drain(passes = 3) {
    for (let p = 0; p < passes; p++) {
      await events.dispatch();
      await tasks.tick();
      await tasks.idle();
    }
  }

  async function startFlowRun(
    flowId: string,
    doc: FlowDocument,
    input: unknown,
    mode: "live" | "test" = "live",
    confirmed?: string[],
  ) {
    const owner = { id: "user-ada", name: "Ada" };
    await repository.putDocumentFlow({
      id: flowId,
      workspace: "default",
      name: flowId,
      owner,
      createdAt: now(),
      enabled: true,
      activeRevision: 1,
      enabledBy: owner,
    });
    await repository.putRevision({
      flow: flowId,
      workspace: "default",
      revision: 1,
      definition: doc,
      savedAt: now(),
      by: owner,
      verified: true,
    });
    const runId = randomUUID();
    await runnerRef.start(
      {
        id: runId,
        workspace: "default",
        flow: flowId,
        revision: 1,
        mode,
        actor: owner,
        state: "queued",
        at: now(),
        input,
        correlationId: randomUUID(),
        ...(confirmed ? { confirmed } : {}),
      },
      defaultContext,
    );
    await drain();
    const run = await repository.documentRun("default", runId);
    const steps = await repository.steps(runId);
    return { runId, run, steps };
  }

  return {
    repository,
    registry,
    events,
    tasks,
    runner: runnerRef,
    durable,
    time,
    now,
    advance: (ms: number) => {
      currentMs += ms;
    },
    drain,
    startFlowRun,
    getCalls: () => callCount,
    callLog,
    resetCalls: () => {
      callCount = 0;
      callLog.length = 0;
    },
  };
}

// =================================================================================================
// SECTION 1: Exhaustive jq Expressions — ALL 33 Built-ins & ALL 28 AST Nodes/Operators (each >= 3x)
// =================================================================================================
function runSection1JqExhaustive(tracker: AuditTracker) {
  const jqFunctions = [
    "not",
    "length",
    "keys",
    "values",
    "type",
    "tostring",
    "tonumber",
    "ascii_downcase",
    "ascii_upcase",
    "floor",
    "ceil",
    "round",
    "abs",
    "first",
    "last",
    "reverse",
    "sort",
    "unique",
    "add",
    "min",
    "max",
    "empty",
    "map",
    "select",
    "has",
    "contains",
    "startswith",
    "endswith",
    "ltrimstr",
    "rtrimstr",
    "test",
    "split",
    "join",
  ] as const;

  const jqOps = [
    "identity",
    "variable",
    "literal",
    "string_interp",
    "field",
    "field_optional",
    "index",
    "index_optional",
    "iterate",
    "array",
    "object",
    "pipe",
    "negate",
    "if_elif_else",
    "and",
    "or",
    "alt_coalesce",
    "eq",
    "neq",
    "lt",
    "lte",
    "gt",
    "gte",
    "plus",
    "minus",
    "mul",
    "div",
    "mod",
  ] as const;

  tracker.register("jq_functions", jqFunctions);
  tracker.register("jq_ops", jqOps);

  const evalExpr = (expr: string, input: unknown = null, variables: Record<string, unknown> = {}) =>
    evaluate(parse(expr), { input, variables });

  const fnCases: {
    fn: (typeof jqFunctions)[number];
    cases: {
      expr: string;
      input: unknown;
      vars?: Record<string, unknown>;
      check: (v: unknown) => boolean;
      expectError?: boolean;
    }[];
  }[] = [
    {
      fn: "not",
      cases: [
        { expr: "true | not", input: null, check: (v) => v === false },
        { expr: "false | not", input: null, check: (v) => v === true },
        { expr: "null | not", input: null, check: (v) => v === true },
        { expr: "0 | not", input: null, check: (v) => v === false },
      ],
    },
    {
      fn: "length",
      cases: [
        { expr: ". | length", input: [1, 2, 3], check: (v) => v === 3 },
        { expr: ". | length", input: { a: 1, b: 2 }, check: (v) => v === 2 },
        { expr: ". | length", input: "hello", check: (v) => v === 5 },
        { expr: ". | length", input: -42, check: (v) => v === 42 },
        { expr: ". | length", input: null, check: (v) => v === 0 },
      ],
    },
    {
      fn: "keys",
      cases: [
        { expr: ". | keys", input: { b: 2, a: 1 }, check: (v) => JSON.stringify(v) === '["a","b"]' },
        { expr: ". | keys", input: ["x", "y"], check: (v) => JSON.stringify(v) === "[0,1]" },
        { expr: ". | keys", input: {}, check: (v) => JSON.stringify(v) === "[]" },
      ],
    },
    {
      fn: "values",
      cases: [
        { expr: ". | values", input: { a: 1, b: 2 }, check: (v) => JSON.stringify(v) === "[1,2]" },
        { expr: ". | values", input: [10, 20], check: (v) => JSON.stringify(v) === "[10,20]" },
        { expr: ". | values", input: {}, check: (v) => JSON.stringify(v) === "[]" },
      ],
    },
    {
      fn: "type",
      cases: [
        { expr: ". | type", input: null, check: (v) => v === "null" },
        { expr: ". | type", input: [1], check: (v) => v === "array" },
        { expr: ". | type", input: { a: 1 }, check: (v) => v === "object" },
        { expr: ". | type", input: "str", check: (v) => v === "string" },
      ],
    },
    {
      fn: "tostring",
      cases: [
        { expr: "42 | tostring", input: null, check: (v) => v === "42" },
        { expr: "true | tostring", input: null, check: (v) => v === "true" },
        { expr: ". | tostring", input: { a: 1 }, check: (v) => v === '{"a":1}' },
      ],
    },
    {
      fn: "tonumber",
      cases: [
        { expr: '"12.5" | tonumber', input: null, check: (v) => v === 12.5 },
        { expr: "7 | tonumber", input: null, check: (v) => v === 7 },
        { expr: '" -99 " | tonumber', input: null, check: (v) => v === -99 },
        { expr: '"Infinity" | tonumber', input: null, check: () => false, expectError: true },
      ],
    },
    {
      fn: "ascii_downcase",
      cases: [
        { expr: '"HeLLo" | ascii_downcase', input: null, check: (v) => v === "hello" },
        { expr: '"" | ascii_downcase', input: null, check: (v) => v === "" },
        { expr: '"P0-URGENT" | ascii_downcase', input: null, check: (v) => v === "p0-urgent" },
      ],
    },
    {
      fn: "ascii_upcase",
      cases: [
        { expr: '"hello" | ascii_upcase', input: null, check: (v) => v === "HELLO" },
        { expr: '"p0_sync" | ascii_upcase', input: null, check: (v) => v === "P0_SYNC" },
        { expr: '"" | ascii_upcase', input: null, check: (v) => v === "" },
      ],
    },
    {
      fn: "floor",
      cases: [
        { expr: "3.9 | floor", input: null, check: (v) => v === 3 },
        { expr: "-3.1 | floor", input: null, check: (v) => v === -4 },
        { expr: "0 | floor", input: null, check: (v) => v === 0 },
      ],
    },
    {
      fn: "ceil",
      cases: [
        { expr: "3.1 | ceil", input: null, check: (v) => v === 4 },
        { expr: "-3.9 | ceil", input: null, check: (v) => v === -3 },
        { expr: "0 | ceil", input: null, check: (v) => v === 0 },
      ],
    },
    {
      fn: "round",
      cases: [
        { expr: "3.5 | round", input: null, check: (v) => v === 4 },
        { expr: "3.4 | round", input: null, check: (v) => v === 3 },
        { expr: "-2.6 | round", input: null, check: (v) => v === -3 },
      ],
    },
    {
      fn: "abs",
      cases: [
        { expr: "-7.5 | abs", input: null, check: (v) => v === 7.5 },
        { expr: "0 | abs", input: null, check: (v) => v === 0 },
        { expr: "42 | abs", input: null, check: (v) => v === 42 },
      ],
    },
    {
      fn: "first",
      cases: [
        { expr: "[10, 20, 30] | first", input: null, check: (v) => v === 10 },
        { expr: "[] | first", input: null, check: (v) => v === null },
        { expr: '["a"] | first', input: null, check: (v) => v === "a" },
      ],
    },
    {
      fn: "last",
      cases: [
        { expr: "[10, 20, 30] | last", input: null, check: (v) => v === 30 },
        { expr: "[] | last", input: null, check: (v) => v === null },
        { expr: '["z"] | last', input: null, check: (v) => v === "z" },
      ],
    },
    {
      fn: "reverse",
      cases: [
        { expr: "[1, 2, 3] | reverse", input: null, check: (v) => JSON.stringify(v) === "[3,2,1]" },
        { expr: '"abc" | reverse', input: null, check: (v) => v === "cba" },
        { expr: '"🚀✅" | reverse', input: null, check: (v) => v === "✅🚀" },
      ],
    },
    {
      fn: "sort",
      cases: [
        { expr: "[3, 1, 2] | sort", input: null, check: (v) => JSON.stringify(v) === "[1,2,3]" },
        { expr: '["b", "a", "c"] | sort', input: null, check: (v) => JSON.stringify(v) === '["a","b","c"]' },
        {
          expr: '[null, true, false, 1, "a", [], {}] | sort',
          input: null,
          check: (v) => JSON.stringify(v) === '[null,false,true,1,"a",[],{}]',
        },
      ],
    },
    {
      fn: "unique",
      cases: [
        { expr: "[2, 1, 2, 3, 1] | unique", input: null, check: (v) => JSON.stringify(v) === "[1,2,3]" },
        { expr: "[{a: 1, b: 2}, {b: 2, a: 1}] | unique | length", input: null, check: (v) => v === 1 },
        { expr: "[] | unique", input: null, check: (v) => JSON.stringify(v) === "[]" },
      ],
    },
    {
      fn: "add",
      cases: [
        { expr: "[1, 2, 3, 4] | add", input: null, check: (v) => v === 10 },
        { expr: '["a", "b", "c"] | add', input: null, check: (v) => v === "abc" },
        { expr: "[[1], [2, 3]] | add", input: null, check: (v) => JSON.stringify(v) === "[1,2,3]" },
        { expr: "[{a: 1}, {b: 2}] | add", input: null, check: (v) => JSON.stringify(v) === '{"a":1,"b":2}' },
      ],
    },
    {
      fn: "min",
      cases: [
        { expr: "[5, 2, 9] | min", input: null, check: (v) => v === 2 },
        { expr: "[] | min", input: null, check: (v) => v === null },
        { expr: '["z", "a", "m"] | min', input: null, check: (v) => v === "a" },
      ],
    },
    {
      fn: "max",
      cases: [
        { expr: "[5, 2, 9] | max", input: null, check: (v) => v === 9 },
        { expr: "[] | max", input: null, check: (v) => v === null },
        { expr: '["z", "a", "m"] | max', input: null, check: (v) => v === "z" },
      ],
    },
    {
      fn: "empty",
      cases: [
        { expr: "empty", input: 1, check: (v) => v === null },
        { expr: "[1, empty, 2]", input: null, check: (v) => JSON.stringify(v) === "[1,2]" },
        { expr: "empty // 42", input: null, check: (v) => v === 42 },
      ],
    },
    {
      fn: "map",
      cases: [
        { expr: "[1, 2, 3] | map(. * 10)", input: null, check: (v) => JSON.stringify(v) === "[10,20,30]" },
        { expr: "[1, 2, 3, 4] | map(select(. > 2))", input: null, check: (v) => JSON.stringify(v) === "[3,4]" },
        { expr: '[{n: "a"}, {n: "b"}] | map(.n)', input: null, check: (v) => JSON.stringify(v) === '["a","b"]' },
      ],
    },
    {
      fn: "select",
      cases: [
        { expr: "[1, 2, 3] | map(select(. % 2 == 1))", input: null, check: (v) => JSON.stringify(v) === "[1,3]" },
        { expr: "5 | select(. > 3)", input: null, check: (v) => v === 5 },
        { expr: "1 | select(. > 3)", input: null, check: (v) => v === null },
        {
          expr: "[true, false, true] | map(select(. and true))",
          input: null,
          check: (v) => JSON.stringify(v) === "[true,true]",
        },
      ],
    },
    {
      fn: "has",
      cases: [
        { expr: '{a: 1} | has("a")', input: null, check: (v) => v === true },
        { expr: '{a: 1} | has("toString")', input: null, check: (v) => v === false },
        { expr: "[10, 20] | has(1)", input: null, check: (v) => v === true },
        { expr: "[10, 20] | has(-1)", input: null, check: (v) => v === false },
        // Critical probe: non-integer float index in array MUST NOT be true!
        { expr: "[10, 20] | has(0.5)", input: null, check: (v) => v === false },
      ],
    },
    {
      fn: "contains",
      cases: [
        { expr: '"auto-meeting-P0" | contains("P0")', input: null, check: (v) => v === true },
        { expr: '{a: 1, b: {c: "hello"}} | contains({b: {c: "ell"}})', input: null, check: (v) => v === true },
        { expr: '["alpha", "beta"] | contains(["bet"])', input: null, check: (v) => v === true },
        // Critical probe: mixed-type array MUST NOT crash when first element has different type!
        { expr: '[1, "hello", true, null] | contains(["hello"])', input: null, check: (v) => v === true },
        { expr: '[1, "hello", {a: "x"}] | contains([{a: "x"}])', input: null, check: (v) => v === true },
        { expr: '[1, "hello"] | contains(["missing"])', input: null, check: (v) => v === false },
        // Prototype property MUST NOT be matched by contains!
        { expr: '{a: 1} | contains({toString: "x"})', input: null, check: (v) => v === false },
      ],
    },
    {
      fn: "startswith",
      cases: [
        { expr: '"P0: outage" | startswith("P0")', input: null, check: (v) => v === true },
        { expr: '"P1: minor" | startswith("P0")', input: null, check: (v) => v === false },
        { expr: '"" | startswith("")', input: null, check: (v) => v === true },
      ],
    },
    {
      fn: "endswith",
      cases: [
        { expr: '"report.xlsx" | endswith(".xlsx")', input: null, check: (v) => v === true },
        { expr: '"report.docx" | endswith(".xlsx")', input: null, check: (v) => v === false },
        { expr: '"abc" | endswith("")', input: null, check: (v) => v === true },
      ],
    },
    {
      fn: "ltrimstr",
      cases: [
        { expr: '"prefix_val" | ltrimstr("prefix_")', input: null, check: (v) => v === "val" },
        { expr: '"other" | ltrimstr("prefix_")', input: null, check: (v) => v === "other" },
        { expr: '"aaa" | ltrimstr("a")', input: null, check: (v) => v === "aa" },
      ],
    },
    {
      fn: "rtrimstr",
      cases: [
        { expr: '"file.yaml" | rtrimstr(".yaml")', input: null, check: (v) => v === "file" },
        { expr: '"file.json" | rtrimstr(".yaml")', input: null, check: (v) => v === "file.json" },
        { expr: '"abc" | rtrimstr("")', input: null, check: (v) => v === "abc" },
      ],
    },
    {
      fn: "test",
      cases: [
        { expr: '"P0-urgent" | test("^P0")', input: null, check: (v) => v === true },
        { expr: '"done-ok" | test("ok$")', input: null, check: (v) => v === true },
        { expr: '"exact" | test("^exact$")', input: null, check: (v) => v === true },
        { expr: '"exact" | test("xac")', input: null, check: (v) => v === true },
        { expr: '"abc" | test("a.*c")', input: null, check: () => false, expectError: true },
      ],
    },
    {
      fn: "split",
      cases: [
        { expr: '"a,b,c" | split(",")', input: null, check: (v) => JSON.stringify(v) === '["a","b","c"]' },
        { expr: '"one" | split(",")', input: null, check: (v) => JSON.stringify(v) === '["one"]' },
        { expr: '"a::b::c" | split("::")', input: null, check: (v) => JSON.stringify(v) === '["a","b","c"]' },
      ],
    },
    {
      fn: "join",
      cases: [
        { expr: '["a", "b", "c"] | join("-")', input: null, check: (v) => v === "a-b-c" },
        { expr: '[1, null, "x"] | join(",")', input: null, check: (v) => v === "1,,x" },
        { expr: '[] | join(",")', input: null, check: (v) => v === "" },
      ],
    },
  ];

  for (const group of fnCases) {
    for (const [idx, c] of group.cases.entries()) {
      tracker.use("jq_functions", group.fn);
      try {
        const res = evalExpr(c.expr, c.input, c.vars ?? {});
        if (c.expectError) {
          tracker.record(
            false,
            "s1_jq_fn_expected_error",
            `${group.fn}#${idx}`,
            `expr=${c.expr} got=${JSON.stringify(res)}`,
          );
        } else {
          tracker.record(c.check(res), "s1_jq_fn", `${group.fn}#${idx}`, `expr=${c.expr} got=${JSON.stringify(res)}`);
        }
      } catch (err) {
        if (c.expectError && err instanceof ExpressionError) {
          tracker.record(true, "s1_jq_fn_expected_error", `${group.fn}#${idx}`);
        } else {
          tracker.record(false, "s1_jq_fn_throw", `${group.fn}#${idx}`, `expr=${c.expr} err=${String(err)}`);
        }
      }
    }
  }

  // All 28 AST nodes & operators >= 3x each
  const opCases: { op: (typeof jqOps)[number]; tests: [string, unknown, Record<string, unknown>, unknown][] }[] = [
    {
      op: "identity",
      tests: [
        [".", 42, {}, 42],
        [".", "hi", {}, "hi"],
        ["if . then 1 else 2 end", true, {}, 1],
      ],
    },
    {
      op: "variable",
      tests: [
        ["$x", null, { x: 9 }, 9],
        ["$a.b", null, { a: { b: "ok" } }, "ok"],
        ["$item", null, { item: [1] }, [1]],
      ],
    },
    {
      op: "literal",
      tests: [
        ["null", null, {}, null],
        ["true", null, {}, true],
        ["3.14", null, {}, 3.14],
      ],
    },
    {
      op: "string_interp",
      tests: [
        ['"v=\\(.a)"', { a: 7 }, {}, "v=7"],
        ['"sum=\\(1 + 2)-\\(.tag)"', { tag: "P0" }, {}, "sum=3-P0"],
        ['"cjk=\\(.zh)-\\(empty)"', { zh: "自动拉会" }, {}, "cjk=自动拉会-null"],
      ],
    },
    {
      op: "field",
      tests: [
        [".a.b", { a: { b: 5 } }, {}, 5],
        [".toString", { a: 1 }, {}, null],
        [".missing", null, {}, null],
      ],
    },
    {
      op: "field_optional",
      tests: [
        [".a?", 123, {}, null],
        [".a?", "str", {}, null],
        [".a?", { a: "ok" }, {}, "ok"],
      ],
    },
    {
      op: "index",
      tests: [
        [".[0]", ["first", "second"], {}, "first"],
        [".[-1]", ["first", "second"], {}, "second"],
        ['.["a == b"]', { "a == b": 99 }, {}, 99],
      ],
    },
    {
      op: "index_optional",
      tests: [
        [".[0]?", 123, {}, null],
        ['.["k"]?', [1, 2], {}, null],
        [".[0]?", ["ok"], {}, "ok"],
      ],
    },
    {
      op: "iterate",
      tests: [
        ["[.[] | . * 2]", [1, 2, 3], {}, [2, 4, 6]],
        ["[.[]]", { a: 1, b: 2 }, {}, [1, 2]],
        ["[.[] | select(. > 1)]", [0, 1, 2, 3], {}, [2, 3]],
      ],
    },
    {
      op: "array",
      tests: [
        ["[1, 2]", null, {}, [1, 2]],
        ["[., . + 1]", 5, {}, [5, 6]],
        ["[]", null, {}, []],
      ],
    },
    {
      op: "object",
      tests: [
        ['{a: 1, b: "x"}', null, {}, { a: 1, b: "x" }],
        ["{(.k): .v}", { k: "dyn", v: 7 }, {}, { dyn: 7 }],
        ["{x: (1 + 2), y: empty}", null, {}, { x: 3, y: null }],
      ],
    },
    {
      op: "pipe",
      tests: [
        ["1 | . + 2 | . * 3", null, {}, 9],
        ['"a,b" | split(",") | length', null, {}, 2],
        ["[3, 1, 2] | sort | first", null, {}, 1],
      ],
    },
    {
      op: "negate",
      tests: [
        ["-5", null, {}, -5],
        ["-(2 + 3)", null, {}, -5],
        ["-(-4)", null, {}, 4],
      ],
    },
    {
      op: "if_elif_else",
      tests: [
        ['if . > 10 then "hi" elif . > 5 then "mid" else "lo" end', 12, {}, "hi"],
        ['if . > 10 then "hi" elif . > 5 then "mid" else "lo" end', 7, {}, "mid"],
        ['if . > 10 then "hi" elif . > 5 then "mid" else "lo" end', 1, {}, "lo"],
      ],
    },
    {
      op: "and",
      tests: [
        ["true and true", null, {}, true],
        ["true and false", null, {}, false],
        [". and true", 1, {}, true],
      ],
    },
    {
      op: "or",
      tests: [
        ["false or true", null, {}, true],
        ["false or false", null, {}, false],
        [". or false", "ok", {}, true],
      ],
    },
    {
      op: "alt_coalesce",
      tests: [
        ["null // 5", null, {}, 5],
        ["false // 9", null, {}, 9],
        ["0 // 9", null, {}, 0],
      ],
    },
    {
      op: "eq",
      tests: [
        ["1 == 1", null, {}, true],
        ["{a:1,b:2} == {b:2,a:1}", null, {}, true],
        ['"x" == "y"', null, {}, false],
      ],
    },
    {
      op: "neq",
      tests: [
        ["1 != 2", null, {}, true],
        ["1 != 1", null, {}, false],
        ["null != false", null, {}, true],
      ],
    },
    {
      op: "lt",
      tests: [
        ["1 < 2", null, {}, true],
        ["2 < 1", null, {}, false],
        ['"a" < "b"', null, {}, true],
      ],
    },
    {
      op: "lte",
      tests: [
        ["2 <= 2", null, {}, true],
        ["1 <= 2", null, {}, true],
        ["3 <= 2", null, {}, false],
      ],
    },
    {
      op: "gt",
      tests: [
        ["3 > 2", null, {}, true],
        ["2 > 2", null, {}, false],
        ['"z" > "a"', null, {}, true],
      ],
    },
    {
      op: "gte",
      tests: [
        ["2 >= 2", null, {}, true],
        ["3 >= 2", null, {}, true],
        ["1 >= 2", null, {}, false],
      ],
    },
    {
      op: "plus",
      tests: [
        ["2 + 3", null, {}, 5],
        ['"a" + "b"', null, {}, "ab"],
        ["[1] + [2]", null, {}, [1, 2]],
      ],
    },
    {
      op: "minus",
      tests: [
        ["5 - 2", null, {}, 3],
        ["[1, 2, 3] - [2]", null, {}, [1, 3]],
        ["0 - 7", null, {}, -7],
      ],
    },
    {
      op: "mul",
      tests: [
        ["3 * 4", null, {}, 12],
        ["-2 * 5", null, {}, -10],
        ["0.5 * 4", null, {}, 2],
      ],
    },
    {
      op: "div",
      tests: [
        ["10 / 4", null, {}, 2.5],
        ['"a/b/c" / "/"', null, {}, ["a", "b", "c"]],
        ["-9 / 3", null, {}, -3],
      ],
    },
    {
      op: "mod",
      tests: [
        ["10 % 3", null, {}, 1],
        ["9 % 3", null, {}, 0],
        ["-7 % 4", null, {}, -3],
      ],
    },
  ];

  for (const group of opCases) {
    for (const [idx, [expr, input, vars, expected]] of group.tests.entries()) {
      tracker.use("jq_ops", group.op);
      const got = evalExpr(expr, input, vars);
      tracker.record(
        JSON.stringify(got) === JSON.stringify(expected),
        "s1_jq_op",
        `${group.op}#${idx}`,
        `expr=${expr} got=${JSON.stringify(got)} expected=${JSON.stringify(expected)}`,
      );
    }
  }

  // piecesOf / valueOf / writePath / pathOf / references / resolve >= 3x
  const pieceSamples: (string | { variable: string; path: (string | number)[] })[][] = [
    [
      "Alert: ",
      { variable: "workflow", path: ["input", 0, "data", "title"] },
      " on ",
      { variable: "context", path: ["step1", "id"] },
    ],
    [{ variable: "item", path: ["name"] }],
    ["Prefix ", { variable: "context", path: ["step", "a == b"] }, " suffix"],
    ["Meeting for ", { variable: "error", path: ["title"] }, " (", { variable: "error", path: ["status"] }, ")"],
  ];
  for (const [idx, pieces] of pieceSamples.entries()) {
    const encoded = valueOf(pieces);
    const decoded = piecesOf(encoded);
    tracker.record(
      decoded !== undefined && JSON.stringify(decoded) === JSON.stringify(pieces),
      "s1_pieces_roundtrip",
      `pieces#${idx}`,
      `encoded=${encoded} decoded=${JSON.stringify(decoded)}`,
    );
    for (const p of pieces) {
      if (typeof p !== "string") {
        const w = writePath(p);
        const parsedRef = pathOf(parse(w));
        const refs = references(parse(w));
        tracker.record(
          parsedRef !== undefined &&
            parsedRef.variable === p.variable &&
            JSON.stringify(parsedRef.path) === JSON.stringify(p.path) &&
            refs.length === 1,
          "s1_path_roundtrip",
          `path#${idx}:${w}`,
          `parsed=${JSON.stringify(parsedRef)}`,
        );
      }
    }
  }

  // resolve() nested object/array test
  const resolved = resolve(
    {
      title: '${ "Meet: " + $workflow.input.topic }',
      nested: [{ ok: "${ $x > 0 }", literal: "plain" }],
    },
    { input: null, variables: { workflow: { input: { topic: "P0" } }, x: 3 } },
  );
  tracker.record(
    JSON.stringify(resolved) === JSON.stringify({ title: "Meet: P0", nested: [{ ok: true, literal: "plain" }] }),
    "s1_resolve_nested",
    "resolve_nested",
    `got=${JSON.stringify(resolved)}`,
  );
}

// =================================================================================================
// SECTION 2: Exhaustive Conditions, Rules, Terminal Paths & ALL 25 Tree Helpers (each >= 3x)
// =================================================================================================
function runSection2ConditionsAndTree(tracker: AuditTracker) {
  tracker.register("condition_ops", [
    ...OPERATORS,
    "directContains",
    "quoted",
    "rules_and",
    "rules_or",
    "previewPath",
    "terminalPaths",
  ]);
  const treeHelpers = [
    "kindOf",
    "readFlow",
    "walk",
    "stepCount",
    "namesOf",
    "uniqueName",
    "taskAt",
    "insertTask",
    "removeTask",
    "moveTask",
    "replaceTask",
    "checkIfTask",
    "addPath",
    "removePath",
    "setPathCondition",
    "loopTask",
    "listFilterTask",
    "withListFilter",
    "listFilterOf",
    "waitTask",
    "listenTask",
    "tryTask",
    "variablesAt",
    "slotOf",
    "schemaOfValue",
    "isAvailable",
    "holds",
  ] as const;
  tracker.register("tree_helpers", treeHelpers);

  // 2A. All 8 condition operators × multiple value types & paths (>= 3x each)
  const paths = [
    { variable: "workflow", path: ["input", "priority"] },
    { variable: "workflow", path: ["input", "a == b"] },
    { variable: "context", path: ["read", "score"] },
    { variable: "item", path: ["tag"] },
  ];

  for (const op of OPERATORS) {
    for (const [pIdx, left] of paths.entries()) {
      const isItem = left.variable === "item";
      const right =
        op === "empty"
          ? ""
          : op === ">" || op === ">=" || op === "<" || op === "<="
            ? String((pIdx + 1) * 100)
            : pIdx === 0
              ? "P0"
              : pIdx === 1
                ? "001"
                : pIdx === 2
                  ? "true"
                  : "自动拉会";
      const quoted =
        op !== "empty" && op !== ">" && op !== ">=" && op !== "<" && op !== "<=" && (pIdx === 1 || pIdx === 2);
      const directContains = op === "contains" && pIdx % 2 === 1;
      const cond = {
        left,
        operator: op as Operator,
        right,
        ...(quoted ? { quoted: true } : {}),
        ...(directContains ? { directContains: true } : {}),
      };
      const expr = writeCondition(cond, isItem);
      const parsed = readCondition(expr, isItem);
      tracker.use("condition_ops", op);
      if (directContains) tracker.use("condition_ops", "directContains");
      if (quoted) tracker.use("condition_ops", "quoted");
      const expectQuoted = op !== "empty" && op !== ">" && op !== ">=" && op !== "<" && op !== "<=";
      const ok =
        parsed !== undefined &&
        parsed.operator === op &&
        parsed.left.variable === left.variable &&
        JSON.stringify(parsed.left.path) === JSON.stringify(left.path) &&
        (op === "empty" || parsed.right === right) &&
        (!quoted || parsed.quoted === true) &&
        (!expectQuoted || parsed.quoted === true) &&
        Boolean(parsed.directContains) === Boolean(directContains);
      tracker.record(ok, "s2_cond_roundtrip", `${op}#${pIdx}`, `expr=${expr} parsed=${JSON.stringify(parsed)}`);
      // Also verify directContains >= 3x explicitly
      if (op === "contains" && !directContains) {
        const dcExpr = writeCondition({ ...cond, directContains: true }, isItem);
        const dcParsed = readCondition(dcExpr, isItem);
        tracker.use("condition_ops", "directContains");
        tracker.record(
          dcParsed?.directContains === true,
          "s2_cond_direct_contains",
          `${op}#${pIdx}`,
          `dcExpr=${dcExpr}`,
        );
      }
    }
  }

  // 2B. Compound rules (and / or) >= 3x each
  for (const join of ["and", "or"] as const) {
    for (let n = 2; n <= 4; n++) {
      const parts = Array.from({ length: n }, (_, i) =>
        expressionBody(
          writeCondition({
            left: { variable: "workflow", path: ["input", i === 1 ? "a == b" : `f${i}`] },
            operator: i % 2 === 0 ? "==" : ">=",
            right: i % 2 === 0 ? `val${i}` : String(i * 10),
          }),
        ),
      );
      const combined = joinRules(parts, join);
      const read = readRules(combined);
      const cparts = conditionParts(expressionBody(combined));
      tracker.use("condition_ops", join === "and" ? "rules_and" : "rules_or");
      tracker.record(
        read?.join === join && read.parts.length === n && cparts?.join === join && cparts.parts.length === n,
        "s2_rules_roundtrip",
        `${join}_${n}`,
        `combined=${combined} read=${JSON.stringify(read)}`,
      );
    }
  }

  // 2C. previewPath >= 3x
  {
    const baseDoc: FlowDocument = { document: head("preview-test"), do: [] };
    const branch = checkIfTask(baseDoc, { yes: "Urgent", no: "Normal" }, '${ $workflow.input.priority == "P0" }');
    let d: FlowDocument = { document: head("preview-test"), do: [{ [branch.name]: branch.task }] };
    d = addPath(d, `/do/0/${branch.name}`, "High", "${ $workflow.input.amount >= 5000 }");
    const first = readFlow(d)[0];
    const p1 = previewPath(first, { priority: "P0", amount: 100 });
    const p2 = previewPath(first, { priority: "P2", amount: 9000 });
    const p3 = previewPath(first, { priority: "P2", amount: 10 });
    tracker.use("condition_ops", "previewPath", 3);
    tracker.record(
      p1 === "Urgent" && p2 === "High" && p3 === "Normal",
      "s2_preview_path",
      "3_paths",
      `p1=${p1} p2=${p2} p3=${p3}`,
    );
  }

  // 2D. terminalPaths >= 3x (2, 3, 5 flat switch branches + approval route)
  for (const branchCount of [2, 3, 5]) {
    const cases: Record<string, { when?: string; then: string }>[] = [];
    const tasks: Record<string, FlowTask>[] = [
      {
        route: {
          call: "approvals.request.preview:1@default",
          with: { templateId: "tpl-1", formValues: "${ $workflow.input.values }" },
          export: exportAs("route"),
        },
      },
    ];
    const targets: Record<string, FlowTask>[] = [];
    for (let i = 0; i < branchCount; i++) {
      const isLast = i === branchCount - 1;
      const tName = `target${i}`;
      cases.push(
        isLast
          ? { [`c${i}`]: { then: tName } }
          : {
              [`c${i}`]: {
                when: `\${ $workflow.input.values.amount >= ${(i + 1) * 100} and $context.route.steps[0].mode == "any_one" }`,
                then: tName,
              },
            },
      );
      targets.push(
        isLast
          ? { [tName]: { set: { needsReview: true }, then: "exit" } }
          : {
              [tName]: {
                call: "approvals.request.create:1@default",
                with: {
                  templateId: "tpl-1",
                  expectedTemplateVersion: 1,
                  requireHumanReview: true,
                  formValues: "${ $workflow.input.values }",
                },
                then: "exit",
              },
            },
      );
    }
    tasks.push({ decide: { switch: cases } as FlowTask }, ...targets);
    const doc: FlowDocument = { document: head(`term-${branchCount}`), do: tasks };
    const nodes = readFlow(doc);
    const found = terminalPaths(nodes, "/do/1/decide");
    tracker.use("condition_ops", "terminalPaths");
    tracker.record(
      found !== undefined &&
        found.length === branchCount &&
        found[branchCount - 1].review === true &&
        found[0].approval !== undefined,
      "s2_terminal_paths",
      `branches_${branchCount}`,
      `found=${found?.length}`,
    );
  }

  // 2E. All 27 tree helpers exercised >= 3x in real mutation sequences
  for (let round = 0; round < 3; round++) {
    let doc: FlowDocument = {
      document: head(`tree-round-${round}`),
      input: {
        schema: {
          document: {
            type: "object",
            properties: {
              amount: { type: "number" },
              items: { type: "array", items: { type: "object", properties: { score: { type: "number" } } } },
            },
          },
        },
      },
      do: [],
    };
    const br = checkIfTask(doc, { yes: "Yes", no: "No" }, "${ $workflow.input.amount > 100 }");
    tracker.use("tree_helpers", "checkIfTask");
    let ins = insertTask(doc, "/do", 0, br.name, br.task);
    tracker.use("tree_helpers", "insertTask");
    doc = ins.document;
    const brPtr = ins.pointer;

    doc = addPath(doc, brPtr, "Medium", "${ $workflow.input.amount > 50 }");
    tracker.use("tree_helpers", "addPath");
    doc = setPathCondition(doc, brPtr, `${br.name}Yes`, "${ $workflow.input.amount > 500 }");
    tracker.use("tree_helpers", "setPathCondition");

    // Add a loop, listFilter, wait, listen, try, set, group inside paths
    const lp = loopTask(doc, "${ $workflow.input.items }");
    tracker.use("tree_helpers", "loopTask");
    const yesSeq = `${brPtr}/do/1/${br.name}Yes/do`;
    ins = insertTask(doc, yesSeq, 0, lp.name, lp.task);
    doc = ins.document;
    const lpPtr = ins.pointer;

    const lf = listFilterTask(doc, "${ $workflow.input.items }");
    tracker.use("tree_helpers", "listFilterTask");
    const updatedLf = withListFilter(lf.task, { list: "${ $workflow.input.items }", when: "${ .score >= 50 }" });
    tracker.use("tree_helpers", "withListFilter");
    const parsedLf = listFilterOf(updatedLf);
    tracker.use("tree_helpers", "listFilterOf");
    tracker.record(parsedLf?.when === "${ .score >= 50 }", "s2_list_filter", `round#${round}`);

    ins = insertTask(doc, "/do", 0, lf.name, updatedLf);
    doc = ins.document;

    const wt = waitTask(doc, "PT15M");
    tracker.use("tree_helpers", "waitTask");
    ins = insertTask(doc, `${lpPtr.replace("/do/0/", "/do/1/")}/do`, 0, wt.name, wt.task);
    doc = ins.document;
    const wtPtr = ins.pointer;

    const ls = listenTask(doc, "mock.reply.received");
    tracker.use("tree_helpers", "listenTask");
    const tr = tryTask(doc);
    tracker.use("tree_helpers", "tryTask");
    ins = insertTask(doc, "/do", 2, tr.name, tr.task);
    doc = ins.document;
    const trPtr = ins.pointer;

    ins = insertTask(doc, `${trPtr}/try`, 0, ls.name, ls.task);
    doc = ins.document;
    const lsPtr = ins.pointer;

    // Exercise taskAt, replaceTask, moveTask, removeTask, removePath
    const foundLs = taskAt(doc, lsPtr);
    tracker.use("tree_helpers", "taskAt");
    tracker.record(foundLs !== undefined && kindOf(foundLs.task) === "listen", "s2_task_at", `round#${round}`);
    tracker.use("tree_helpers", "kindOf");

    doc = replaceTask(doc, wtPtr, { wait: "PT30M" });
    tracker.use("tree_helpers", "replaceTask");

    // Move wait from loop into try/catch recovery
    const moved = moveTask(doc, wtPtr, `${trPtr}/catch/do`, 0);
    tracker.use("tree_helpers", "moveTask");
    doc = moved.document;

    // Remove the fallback path (tests last-path removal re-normalizing `then: "exit"`!)
    const updatedBrPtr = `/do/1/${br.name}`;
    const docBeforeRemove = doc;
    doc = removePath(doc, updatedBrPtr, round === 2 ? `${br.name}No` : `${br.name}Path`);
    tracker.use("tree_helpers", "removePath");
    const afterRemoveNodes = readFlow(doc);
    tracker.use("tree_helpers", "readFlow");
    const branchNode = afterRemoveNodes[1];
    tracker.record(
      branchNode?.kind === "branch" && branchNode.paths.length === 2 && branchNode.paths[1].when === undefined,
      "s2_remove_path",
      `round#${round}`,
      `kind=${branchNode?.kind} paths=${branchNode?.kind === "branch" ? branchNode.paths.length : 0}`,
    );

    // Count steps, walk, namesOf, uniqueName
    const allNodes = [...walk(afterRemoveNodes)];
    tracker.use("tree_helpers", "walk");
    const cnt = stepCount(doc);
    tracker.use("tree_helpers", "stepCount");
    const names = namesOf(doc);
    tracker.use("tree_helpers", "namesOf");
    const uName = uniqueName(doc, "checkIf");
    tracker.use("tree_helpers", "uniqueName");
    tracker.record(
      cnt === allNodes.length && names.has(br.name) && !names.has(uName),
      "s2_tree_invariants",
      `round#${round}`,
      `cnt=${cnt} walk=${allNodes.length} uName=${uName}`,
    );

    // variablesAt, slotOf, schemaOfValue, isAvailable, holds
    const slot = slotOf(`${trPtr}/catch/do/0/${wt.name}`);
    tracker.use("tree_helpers", "slotOf");
    const vars = variablesAt(doc, slot, () => undefined);
    tracker.use("tree_helpers", "variablesAt");
    const amtSchema = schemaOfValue("${ $workflow.input.amount }", vars);
    tracker.use("tree_helpers", "schemaOfValue");
    const errAvail = isAvailable({ variable: "error", path: ["code"] }, vars);
    tracker.use("tree_helpers", "isAvailable");
    const held = holds("${ $workflow.input.amount > 100 }", { workflow: { input: { amount: 200 } } });
    tracker.use("tree_helpers", "holds");
    tracker.record(
      amtSchema?.type === "number" && errAvail && held,
      "s2_vars_scope",
      `round#${round}`,
      `amtType=${amtSchema?.type} errAvail=${errAvail} held=${held}`,
    );

    // Remove a task cleanly
    const removed = removeTask(docBeforeRemove, `/do/0/${lf.name}`);
    tracker.use("tree_helpers", "removeTask");
    tracker.record(
      readFlow(removed).length === readFlow(docBeforeRemove).length - 1,
      "s2_remove_task",
      `round#${round}`,
    );
  }
}

// =================================================================================================
// SECTION 3: Exhaustive DSL Nodes, Durable Replay, Verifier Completeness & Schedule Modes (all >= 3x)
// =================================================================================================
async function runSection3DslAndDurable(tracker: AuditTracker) {
  const dslKinds = [
    "call",
    "do:branch",
    "do:group",
    "switch:standalone",
    "for",
    "set",
    "set:listFilter",
    "raise",
    "wait",
    "listen",
    "try/catch",
    "rejected:fork",
    "rejected:emit",
    "rejected:run",
  ] as const;
  tracker.register("dsl_task_kinds", dslKinds);

  const complexPatterns = [
    "set_without_export_consistency",
    "try_catch_prototype_filter",
    "switch_continue_with_then_replay",
    "for_while_verify_and_exec",
    "export_as_verify",
    "then_target_verify",
    "wait_zero_and_overflow_verify",
    "mega_9_node_durable_replay",
    "depth8_yaml_roundtrip_and_depth9_reject",
    "set_batch_flush_18_steps",
    "for_completed_before_later_wait_replay",
    "test_mode_preview_and_confirm",
    "decision_approve_decline_expire",
  ] as const;
  tracker.register("complex_patterns", complexPatterns);

  const scheduleModes = [
    "manual",
    "manual:schema",
    "event:one",
    "sheetRange:a1",
    "sheetRange:col",
    "sheetRange:row",
    "sheetRange:named",
    "table:recordAdded",
    "calendar:offset",
    "chat:message",
    "chat:reaction",
    "drive:folder",
    "cron:zoned",
    "every",
    "after",
    "agentStarter",
    "incomingWebhook",
    "connectorWatch",
    "agentOffered",
  ] as const;
  tracker.register("schedule_modes", scheduleModes);

  const wVerify = createDurableWorld();
  const baseVerifyOpts = {
    registry: wVerify.registry,
    events: () => wVerify.events.definitions(),
    limits: { steps: 500, loop: 5000, aiSteps: 50, branches: 20, maxDepth: 8 },
    blocked: [] as string[],
    time: wVerify.time,
    waitDays: 30,
  };

  // 3A. MEGA-FLOW: Single workflow combining ALL 9 supported node kinds + 4 consecutive durable pauses!
  // Run 3 distinct variants (different branches, loop lengths, listen received vs listen timeout->catch->wait)
  for (let variant = 0; variant < 3; variant++) {
    const w = createDurableWorld();
    const listenShouldTimeout = variant !== 1;
    const items =
      variant === 0
        ? [
            { n: "a", s: 80 },
            { n: "b", s: 90 },
          ]
        : variant === 1
          ? [
              { n: "x", s: 60 },
              { n: "y", s: 30 },
              { n: "z", s: 95 },
            ]
          : [{ n: "k", s: 70 }];
    const doc: FlowDocument = {
      document: head(`mega-9node-${variant}`),
      input: {
        schema: {
          document: {
            type: "object",
            properties: {
              tier: { type: "string" },
              items: {
                type: "array",
                items: { type: "object", properties: { n: { type: "string" }, s: { type: "number" } } },
              },
            },
          },
        },
      },
      do: [
        // 1. set (plain)
        { prep: { set: { tag: '${ "mega-" + $workflow.input.tier }' }, export: exportAs("prep") } },
        // 2. set (listFilter)
        {
          filterHigh: withListFilter(
            { set: {}, export: exportAs("filterHigh") },
            { list: "${ $workflow.input.items }", when: "${ .s >= 50 }" },
          ),
        },
        // 3. do:group
        {
          prepGroup: {
            do: [
              {
                groupEcho: {
                  call: "mock.step.echo:1@default",
                  with: { tag: "${ $context.prep.tag }", count: "${ $context.filterHigh.items | length }" },
                  export: exportAs("groupEcho"),
                },
              },
            ],
          },
        },
        // 4. do:branch (Check if)
        {
          routeTier: {
            do: [
              {
                routeCond: {
                  switch: [
                    { highPath: { when: '${ $workflow.input.tier == "P0" }', then: "highPath" } },
                    { medPath: { when: '${ $workflow.input.tier == "P1" }', then: "medPath" } },
                    { lowPath: { then: "lowPath" } },
                  ],
                },
              },
              {
                highPath: {
                  do: [
                    // 5. for loop with while + call + wait inside!
                    {
                      loopHigh: {
                        for: { each: "item", in: "${ $context.filterHigh.items }", at: "idx" },
                        while: "${ $idx < 5 }",
                        do: [
                          {
                            loopCall: {
                              call: "mock.step.echo:1@default",
                              with: { item: "${ $item.n }", idx: "${ $idx }" },
                              export: exportAs("lastLoop"),
                            },
                          },
                          // 6. wait inside loop!
                          { loopWait: { wait: "PT2M" } },
                        ],
                      },
                    },
                  ],
                  then: "exit",
                },
              },
              {
                medPath: {
                  do: [
                    {
                      medCall: {
                        call: "mock.step.echo:1@default",
                        with: { branch: "P1", n: "${ $context.filterHigh.items | length }" },
                        export: exportAs("lastLoop"),
                      },
                    },
                  ],
                  then: "exit",
                },
              },
              {
                lowPath: {
                  do: [
                    {
                      lowCall: {
                        call: "mock.step.echo:1@default",
                        with: { branch: "low" },
                        export: exportAs("lastLoop"),
                      },
                    },
                  ],
                },
              },
            ],
          },
        },
        // 7. try/catch wrapping 8. listen (with timeout) + 9. raise inside nested try/catch + wait in catch!
        {
          guardListen: {
            try: [
              {
                awaitReply: {
                  listen: { to: { one: { with: { type: "mock.reply.received" } } } },
                  timeout: { after: "PT5M" },
                  export: exportAs("reply"),
                },
              },
              {
                afterReply: {
                  call: "mock.step.echo:1@default",
                  with: { ok: "${ $context.reply[0].data.ok }" },
                  export: exportAs("finalRes"),
                },
              },
            ],
            catch: {
              errors: { with: { status: 408 } },
              as: "timeoutErr",
              do: [
                {
                  nestedGuard: {
                    try: [
                      {
                        raiseEsc: {
                          raise: {
                            error: {
                              type: "https://serverlessworkflow.io/spec/1.0.0/errors/runtime",
                              status: 409,
                              title: "Escalated after timeout",
                            },
                          },
                        },
                      },
                    ],
                    catch: {
                      errors: { with: { code: "conflict" } },
                      as: "escErr",
                      do: [
                        { catchWait: { wait: "PT1M" } },
                        {
                          catchCall: {
                            call: "mock.step.echo:1@default",
                            with: { recovered: "${ $escErr.code }", fromTimeout: "${ $timeoutErr.status }" },
                            export: exportAs("finalRes"),
                          },
                        },
                      ],
                    },
                  },
                },
              ],
            },
          },
        },
        // 10. standalone switch jumping to tail
        {
          finalSwitch: {
            switch: [{ toDone: { when: "${ true }", then: "finalCall" } }, { toSkip: { then: "end" } }],
          },
        },
        {
          finalCall: {
            call: "mock.step.echo:1@default",
            with: { done: true, tier: "${ $workflow.input.tier }" },
          },
        },
      ],
    };

    // YAML round-trip check
    const yaml = stringifyYaml(doc);
    const reparsed = parseYaml(yaml) as FlowDocument;
    const schemaErr = workflowSchemaError(reparsed);
    const verified = await verifyFlow(reparsed, defaultContext, baseVerifyOpts);
    const verifyErrors = verified.findings.filter((f) => f.severity === "error");

    const tier = variant === 0 ? "P0" : variant === 1 ? "P1" : "P2";
    const r = await w.startFlowRun(`mega-${variant}`, reparsed, { tier, items });
    // Advance through loop waits (for P0: 2 items = 2 waits)
    if (tier === "P0") {
      for (let i = 0; i < items.length; i++) {
        w.advance(130_000);
        await w.drain();
      }
    }
    // Now run should be waiting on `awaitReply` listen!
    if (listenShouldTimeout) {
      w.advance(310_000); // expire 5m listen timeout -> catch -> raise 409 -> catchWait 1m
      await w.drain();
      w.advance(70_000); // expire 1m catchWait -> catchCall -> finalSwitch -> finalCall!
      await w.drain();
    } else {
      await w.events.publish(defaultContext, "mock.reply.received", { ok: true, note: "approved", ticket: "T1" });
      await w.drain();
    }
    const fin = await w.repository.documentRun("default", r.runId);
    const steps = await w.repository.steps(r.runId);
    // Exact once-only call counts:
    // P0 (variant 0): groupEcho(1) + loopCall(2) + catchCall(1) + finalCall(1) = 5 calls
    // P1 (variant 1): groupEcho(1) + medCall(1) + afterReply(1) + finalCall(1) = 4 calls
    // P2 (variant 2): groupEcho(1) + lowCall(1) + catchCall(1) + finalCall(1) = 4 calls
    const expectedCalls = variant === 0 ? 5 : 4;
    const finalCallStep = steps.find((s) => s.name === "finalCall");
    tracker.use("complex_patterns", "mega_9_node_durable_replay");
    for (const k of [
      "call",
      "do:branch",
      "do:group",
      "switch:standalone",
      "for",
      "set",
      "set:listFilter",
      "raise",
      "wait",
      "listen",
      "try/catch",
    ] as const) {
      tracker.use("dsl_task_kinds", k);
    }
    tracker.record(
      !schemaErr &&
        verifyErrors.length === 0 &&
        fin?.state === "done" &&
        w.getCalls() === expectedCalls &&
        finalCallStep?.state === "done",
      "s3_mega_9node",
      `variant#${variant}`,
      `schemaErr=${schemaErr?.message ?? "none"} verifyErrs=${verifyErrors.map((e) => `${e.code}:${e.message}`).join(";")} state=${fin?.state} calls=${w.getCalls()}/${expectedCalls} err=${fin?.error?.message}`,
    );
  }

  // 3B. PROBE: `set` WITHOUT `export` — does `variablesAt` agree with `runner.ts`?! (3 variants)
  for (let i = 0; i < 3; i++) {
    const w = createDurableWorld();
    const doc: FlowDocument = {
      document: head(`set-no-export-${i}`),
      do: [
        { calc: { set: { answer: 40 + i } } }, // NOTE: NO `export` field!
        {
          useCalc: {
            call: "mock.step.echo:1@default",
            with: { val: "${ $context.calc.answer }" },
          },
        },
      ],
    };
    const verified = await verifyFlow(doc, defaultContext, baseVerifyOpts);
    const hasVarErr = verified.findings.some((f) => f.severity === "error" && f.code === "variable_unavailable");
    const r = await w.startFlowRun(`set-no-exp-${i}`, doc, {});
    const out = (r.steps.find((s) => s.name === "useCalc")?.output as { echoed?: { val?: unknown } })?.echoed?.val;
    tracker.use("complex_patterns", "set_without_export_consistency");
    // Consistency invariant: EITHER verifier rejects `$context.calc` when `set` has no export, OR runner populates `$context.calc.answer === 40 + i`!
    // Accepting it in verifyFlow while runtime gets `null` is a silent data-loss bug!
    const consistent = hasVarErr || out === 40 + i;
    tracker.record(
      consistent,
      "s3_set_no_export_consistency",
      `case#${i}`,
      `verifyRejected=${hasVarErr} runtimeVal=${JSON.stringify(out)} expected=${40 + i}`,
    );
  }

  // 3C. PROBE: `try`/`catch` `errors.with` prototype property & `when`/`exceptWhen` filtering! (3 variants)
  for (const [idx, protoProp] of (["toString", "constructor", "valueOf"] as const).entries()) {
    const w = createDurableWorld();
    const doc: FlowDocument = {
      document: head(`catch-proto-${protoProp}`),
      do: [
        {
          guard: {
            try: [{ boom: { call: "mock.step.fail:1@default", with: { code: "conflict" } } }],
            catch: {
              errors: { with: { [protoProp]: `[object Object]` } },
              as: "err",
              when: idx === 1 ? '${ $err.code == "conflict" }' : undefined,
              exceptWhen: idx === 2 ? '${ $err.code == "not_found" }' : undefined,
              do: [{ badCatch: { call: "mock.step.echo:1@default", with: { caught: true } } }],
            },
          },
        },
      ],
    };
    const r = await w.startFlowRun(`catch-proto-${protoProp}`, doc, {});
    tracker.use("complex_patterns", "try_catch_prototype_filter");
    // Must NOT match prototype property -> run must fail (uncaught) and badCatch must NOT run!
    tracker.record(
      r.run?.state === "failed" && !r.steps.some((s) => s.name === "badCatch"),
      "s3_catch_proto_leak",
      protoProp,
      `state=${r.run?.state} caught=${r.steps.some((s) => s.name === "badCatch")}`,
    );
  }

  // 3D. PROBE: `switch` `then: "continue"` + task-level `then` across durable `wait` replay! (3 variants)
  for (let i = 0; i < 3; i++) {
    const w = createDurableWorld();
    const doc: FlowDocument = {
      document: head(`switch-continue-replay-${i}`),
      do: [
        {
          sw: {
            switch: [{ go: { when: "${ true }", then: "continue" } }],
            then: "targetStep",
          } as FlowTask,
        },
        { skippedStep: { call: "mock.step.echo:1@default", with: { shouldNotRun: true } } },
        {
          targetStep: {
            do: [
              { beforeWait: { call: "mock.step.echo:1@default", with: { step: "before", i } } },
              { pause: { wait: "PT1M" } },
              { afterWait: { call: "mock.step.echo:1@default", with: { step: "after", i } } },
            ],
          },
        },
      ],
    };
    const r = await w.startFlowRun(`sw-cont-${i}`, doc, {});
    w.advance(70_000);
    await w.drain();
    const fin = await w.repository.documentRun("default", r.runId);
    const steps = await w.repository.steps(r.runId);
    const ranSkipped = steps.some((s) => s.name === "skippedStep");
    const ranAfter = steps.some((s) => s.name === "afterWait" && s.state === "done");
    tracker.use("complex_patterns", "switch_continue_with_then_replay");
    tracker.record(
      fin?.state === "done" && !ranSkipped && ranAfter && w.getCalls() === 2,
      "s3_switch_continue_replay",
      `case#${i}`,
      `state=${fin?.state} ranSkipped=${ranSkipped} ranAfter=${ranAfter} calls=${w.getCalls()}`,
    );
  }

  // 3E. PROBE: `verifyFlow` checks `for.while` invalid syntax & unavailable variables (3 variants)
  for (const [idx, whileExpr, wantCode] of [
    [0, "${ 1 + }", "expression_invalid"],
    [1, "${ $missingVar > 0 }", "variable_unavailable"],
    [2, "${ $context.ghost.x == 1 }", "variable_unavailable"],
  ] as const) {
    const doc: FlowDocument = {
      document: head(`for-while-verify-${idx}`),
      do: [
        {
          loop: {
            for: { each: "item", in: "${ [1, 2, 3] }", at: "idx" },
            while: whileExpr,
            do: [{ work: { call: "mock.step.echo:1@default", with: { v: "${ $item }" } } }],
          },
        },
      ],
    };
    const v = await verifyFlow(doc, defaultContext, baseVerifyOpts);
    tracker.use("complex_patterns", "for_while_verify_and_exec");
    tracker.record(
      v.findings.some((f) => f.severity === "error" && f.code === wantCode),
      "s3_verify_for_while",
      `case#${idx}`,
      `while=${whileExpr} findings=${v.findings.map((f) => `${f.code}@${f.pointer}`).join(",")}`,
    );
  }

  // 3F. PROBE: `verifyFlow` checks `task.export.as` invalid syntax & unavailable variables (3 variants)
  for (const [idx, asExpr, wantCode] of [
    [0, "${ $context + { bad: }", "expression_invalid"],
    [1, "${ $context + { bad: $nonexistent } }", "variable_unavailable"],
    [2, "${ $context + { bad: $context.ghost } }", "variable_unavailable"],
  ] as const) {
    const doc: FlowDocument = {
      document: head(`export-as-verify-${idx}`),
      do: [
        {
          step1: {
            call: "mock.step.echo:1@default",
            with: { a: 1 },
            export: { as: asExpr },
          },
        },
      ],
    };
    const v = await verifyFlow(doc, defaultContext, baseVerifyOpts);
    tracker.use("complex_patterns", "export_as_verify");
    tracker.record(
      v.findings.some((f) => f.severity === "error" && f.code === wantCode),
      "s3_verify_export_as",
      `case#${idx}`,
      `as=${asExpr} findings=${v.findings.map((f) => `${f.code}@${f.pointer}`).join(",")}`,
    );
  }

  // 3G. PROBE: `verifyFlow` checks nonexistent `switch` / `task.then` jump targets (3 variants)
  for (let idx = 0; idx < 3; idx++) {
    const doc: FlowDocument =
      idx === 0
        ? {
            document: head("bad-then-call"),
            do: [{ s1: { call: "mock.step.echo:1@default", with: {}, then: "noSuchStep" } }],
          }
        : idx === 1
          ? {
              document: head("bad-then-switch"),
              do: [{ sw: { switch: [{ c1: { when: "${ true }", then: "ghostTarget" } }] } as FlowTask }],
            }
          : {
              document: head("bad-then-set"),
              do: [{ s1: { set: { a: 1 }, then: "missingSibling" } }],
            };
    const v = await verifyFlow(doc, defaultContext, baseVerifyOpts);
    tracker.use("complex_patterns", "then_target_verify");
    tracker.record(
      v.findings.some((f) => f.severity === "error"),
      "s3_verify_then_target",
      `case#${idx}`,
      `findings=${v.findings.map((f) => `${f.code}:${f.message}`).join(",")}`,
    );
  }

  // 3H. PROBE: `wait` & `listen.timeout.after` with zero or overflow duration (3+ variants)
  for (const [idx, kind, dur] of [
    [0, "wait", "PT0S"],
    [1, "wait", "P9999999999999999D"],
    [2, "listen", "PT0S"],
    [3, "listen", "P9999999999999999D"],
  ] as const) {
    const doc: FlowDocument =
      kind === "wait"
        ? { document: head(`wait-bad-${idx}`), do: [{ w: { wait: dur } }] }
        : {
            document: head(`listen-bad-${idx}`),
            do: [
              {
                l: {
                  listen: { to: { one: { with: { type: "mock.reply.received" } } } },
                  timeout: { after: dur },
                },
              },
            ],
          };
    const v = await verifyFlow(doc, defaultContext, baseVerifyOpts);
    tracker.use("complex_patterns", "wait_zero_and_overflow_verify");
    tracker.record(
      v.findings.some((f) => f.severity === "error" && (f.code === "duration_invalid" || f.code === "wait_too_long")),
      "s3_verify_zero_overflow_wait",
      `${kind}:${dur}`,
      `findings=${v.findings.map((f) => `${f.code}:${f.message}`).join(",")}`,
    );
  }

  // 3I. PROBE: 8-level nested heterogeneous flow passes YAML + verify + run; 9-level rejected! (3 variants)
  for (let variant = 0; variant < 3; variant++) {
    const buildNested = (depth: number): FlowDocument => {
      let inner: Record<string, FlowTask>[] = [
        { leafCall: { call: "mock.step.echo:1@default", with: { depth, variant } } },
      ];
      for (let d = depth; d >= 1; d--) {
        const mode = (d + variant) % 4;
        if (mode === 0) {
          inner = [{ [`grp${d}`]: { do: inner } }];
        } else if (mode === 1) {
          inner = [{ [`lp${d}`]: { for: { each: `it${d}`, in: "${ [1] }", at: `ix${d}` }, do: inner } }];
        } else if (mode === 2) {
          inner = [
            { [`tr${d}`]: { try: inner, catch: { as: `err${d}`, do: [{ [`rec${d}`]: { set: { ok: false } } }] } } },
          ];
        } else {
          inner = [
            {
              [`br${d}`]: {
                do: [
                  {
                    [`sw${d}`]: {
                      switch: [{ [`y${d}`]: { when: "${ true }", then: `y${d}` } }, { [`n${d}`]: { then: `n${d}` } }],
                    },
                  },
                  { [`y${d}`]: { do: inner, then: "exit" } },
                  { [`n${d}`]: { do: [{ [`fb${d}`]: { set: { fb: d } } }] } },
                ],
              },
            },
          ];
        }
      }
      return { document: head(`nest-${depth}-${variant}`), do: inner };
    };
    const d8 = buildNested(8);
    const d8Yaml = parseYaml(stringifyYaml(d8)) as FlowDocument;
    const v8 = await verifyFlow(d8Yaml, defaultContext, baseVerifyOpts);
    const w8 = createDurableWorld();
    const r8 = await w8.startFlowRun(`nest8-${variant}`, d8Yaml, {});
    const d9 = buildNested(9);
    const v9 = await verifyFlow(d9, defaultContext, baseVerifyOpts);
    tracker.use("complex_patterns", "depth8_yaml_roundtrip_and_depth9_reject");
    tracker.record(
      v8.findings.filter((f) => f.severity === "error").length === 0 &&
        r8.run?.state === "done" &&
        w8.getCalls() === 1 &&
        v9.findings.some((f) => f.code === "nesting_too_deep"),
      "s3_depth8_vs_depth9",
      `variant#${variant}`,
      `v8Errs=${v8.findings
        .filter((f) => f.severity === "error")
        .map((f) => f.code)
        .join(",")} r8=${r8.run?.state} v9=${v9.findings.map((f) => f.code).join(",")}`,
    );
  }

  // 3J. PROBE: 18 consecutive `set` steps (crossing 16-step batch flush) + guarded `if` + durable wait resume (3 variants)
  for (let variant = 0; variant < 3; variant++) {
    const w = createDurableWorld();
    const tasks: Record<string, FlowTask>[] = [];
    for (let i = 0; i < 18; i++) {
      tasks.push({
        [`s${i}`]: {
          set: { v: i === 0 ? variant + 1 : `\${ $context.s${i - 1}.v + 1 }` },
          export: exportAs(`s${i}`),
        },
      });
    }
    tasks.push({ skippedSet: { set: { bad: true }, if: "${ false }", export: exportAs("skippedSet") } });
    tasks.push({ pauseAfterSets: { wait: "PT1M" } });
    tasks.push({ finalEcho: { call: "mock.step.echo:1@default", with: { total: "${ $context.s17.v }" } } });
    const doc: FlowDocument = { document: head(`sets18-${variant}`), do: tasks };
    const r = await w.startFlowRun(`sets18-${variant}`, doc, {});
    w.advance(70_000);
    await w.drain();
    const fin = await w.repository.documentRun("default", r.runId);
    const steps = await w.repository.steps(r.runId);
    const out = (steps.find((s) => s.name === "finalEcho")?.output as { echoed?: { total?: number } })?.echoed?.total;
    const skipStep = steps.find((s) => s.name === "skippedSet");
    tracker.use("complex_patterns", "set_batch_flush_18_steps");
    tracker.record(
      fin?.state === "done" &&
        out === variant + 18 &&
        skipStep?.state === "skipped" &&
        steps.filter((s) => s.name.startsWith("s")).length >= 18,
      "s3_set_batch_flush",
      `variant#${variant}`,
      `state=${fin?.state} total=${out} expected=${variant + 18} skip=${skipStep?.state}`,
    );
  }

  // 3K. PROBE: `for` loop completed BEFORE a later `wait` — replaying after wait MUST NOT re-enter `for` body or blow `limits.steps`! (3 variants)
  for (let variant = 0; variant < 3; variant++) {
    // Tight step limit: 1 (for) + 8 (8 iterations × 1 step) + 1 (wait) + 1 (tail) = 11 steps.
    // If replay re-runs the completed `for` loop, step count hits 1 + 8 + 1 + 1 + 8 = 19 > 14 -> FAILS!
    const w = createDurableWorld({ limits: { steps: 14 } });
    const items = Array.from({ length: 8 }, (_, idx) => idx + variant);
    const doc: FlowDocument = {
      document: head(`for-before-wait-${variant}`),
      do: [
        {
          batch: {
            for: { each: "x", in: "${ $workflow.input.items }", at: "i" },
            do: [{ work: { call: "mock.step.echo:1@default", with: { x: "${ $x }" }, export: exportAs("lastWork") } }],
          },
        },
        { afterLoopWait: { wait: "PT1M" } },
        { tail: { call: "mock.step.echo:1@default", with: { last: "${ $context.lastWork.echoed.x }" } } },
      ],
    };
    const r = await w.startFlowRun(`for-before-wait-${variant}`, doc, { items });
    w.advance(70_000);
    await w.drain();
    const fin = await w.repository.documentRun("default", r.runId);
    const steps = await w.repository.steps(r.runId);
    const lastOut = (steps.find((s) => s.name === "tail")?.output as { echoed?: { last?: number } })?.echoed?.last;
    tracker.use("complex_patterns", "for_completed_before_later_wait_replay");
    tracker.record(
      fin?.state === "done" && w.getCalls() === 9 && lastOut === 7 + variant,
      "s3_for_completed_replay",
      `variant#${variant}`,
      `state=${fin?.state} calls=${w.getCalls()}/9 last=${lastOut} err=${fin?.error?.message}`,
    );
  }

  // 3L. PROBE: Test-mode preview vs confirm wait + resume (3 variants)
  for (let variant = 0; variant < 3; variant++) {
    const w = createDurableWorld();
    const doc: FlowDocument = {
      document: head(`test-mode-${variant}`),
      do: [
        {
          prevStep: { call: "mock.step.preview:1@default", with: { label: `prev-${variant}` }, export: exportAs("p") },
        },
        { writeStep: { call: "mock.step.write:1@default", with: { label: `wr-${variant}` }, export: exportAs("w") } },
      ],
    };
    const r = await w.startFlowRun(`test-mode-${variant}`, doc, {}, "test");
    const waiting = r.run?.state === "waiting" && r.steps.find((s) => s.name === "writeStep")?.confirm === true;
    const prevMarked = r.steps.find((s) => s.name === "prevStep")?.preview === true;
    // Confirm the write step and resume!
    const currentRun = await w.repository.documentRun("default", r.runId);
    await w.repository.putDocumentRun({ ...currentRun!, confirmed: ["/do/1/writeStep"] });
    await w.runner.wake("default", r.runId);
    await w.drain();
    const fin = await w.repository.documentRun("default", r.runId);
    tracker.use("complex_patterns", "test_mode_preview_and_confirm");
    tracker.record(
      waiting && prevMarked && fin?.state === "done" && w.getCalls() === 2,
      "s3_test_mode_confirm",
      `variant#${variant}`,
      `waiting=${waiting} prev=${prevMarked} finalState=${fin?.state} calls=${w.getCalls()}`,
    );
  }

  // 3M. PROBE: Durable human decision (`automation.decision.ask`): approve, decline, expire (3 variants)
  for (const outcome of ["approve", "decline", "expire"] as const) {
    const w = createDurableWorld();
    const doc: FlowDocument = {
      document: head(`decision-${outcome}`),
      do: [
        {
          ask: {
            call: "automation.decision.ask:1@default",
            with: { message: `Approve ${outcome}?`, approvers: ["user-ada"], timeoutSeconds: 600 },
            export: exportAs("decision"),
          },
        },
        {
          after: {
            call: "mock.step.echo:1@default",
            with: { approved: "${ $context.decision.approved }" },
          },
        },
      ],
    };
    const r = await w.startFlowRun(`dec-${outcome}`, doc, {});
    const pendingWaits = await w.repository.waits("default", { kind: "decision", state: "pending" });
    const waitId = pendingWaits[0]?.id;
    if (outcome === "expire") {
      w.advance(700_000);
      await w.drain();
    } else if (waitId) {
      await w.registry.execute(
        "automation.decision.answer",
        { id: waitId, approved: outcome === "approve", note: `note-${outcome}` },
        defaultContext,
      );
      await w.drain();
    }
    const fin = await w.repository.documentRun("default", r.runId);
    const steps = await w.repository.steps(r.runId);
    const afterOut = (steps.find((s) => s.name === "after")?.output as { echoed?: { approved?: boolean } })?.echoed
      ?.approved;
    const expectedOk =
      outcome === "approve"
        ? fin?.state === "done" && afterOut === true
        : outcome === "decline"
          ? fin?.state === "done" && afterOut === false
          : fin?.state === "done" && afterOut === false;
    tracker.use("complex_patterns", "decision_approve_decline_expire");
    tracker.record(
      expectedOk,
      "s3_decision_lifecycle",
      outcome,
      `waitId=${waitId} state=${fin?.state} afterOut=${afterOut} err=${fin?.error?.message}`,
    );
  }

  // 3N. Rejected future DSL kinds (`fork`, `emit`, `run`) >= 3x each
  for (const kind of ["fork", "emit", "run"] as const) {
    for (let i = 0; i < 3; i++) {
      const task: FlowTask =
        kind === "fork"
          ? ({ fork: { branches: [{ b1: { set: { x: i } } }, { b2: { set: { y: i } } }] } } as unknown as FlowTask)
          : kind === "emit"
            ? ({
                emit: { event: { with: { source: "workspace://default", type: "mock.signal.fired", data: { i } } } },
              } as unknown as FlowTask)
            : ({ run: { script: { language: "js", code: `return ${i}` } } } as unknown as FlowTask);
      const doc: FlowDocument = { document: head(`rej-${kind}-${i}`), do: [{ [`step_${kind}`]: task }] };
      const v = await verifyFlow(doc, defaultContext, baseVerifyOpts);
      const hasTaskKindErr = v.findings.some(
        (f) => f.severity === "error" && (f.code === "task_kind" || f.code === "document_schema"),
      );
      const w = createDurableWorld();
      const r = await w.startFlowRun(`rej-${kind}-${i}`, doc, {});
      tracker.use("dsl_task_kinds", `rejected:${kind}`);
      tracker.record(
        hasTaskKindErr && r.run?.state === "failed" && r.run.error?.code === "unsupported",
        "s3_rejected_dsl_kind",
        `${kind}#${i}`,
        `verifyErr=${hasTaskKindErr} runState=${r.run?.state} errCode=${r.run?.error?.code}`,
      );
    }
  }

  // 3O. All 19 schedule / starter / trigger modes >= 3x each (schema + scheduleFindings / verifyFlow)
  const sampleStep: Record<string, FlowTask>[] = [{ echo: { call: "mock.step.echo:1@default", with: { ok: true } } }];
  for (let i = 0; i < 3; i++) {
    // manual
    const manualDoc: FlowDocument = { document: head(`sched-manual-${i}`), do: sampleStep };
    tracker.use("schedule_modes", "manual");
    tracker.record(
      (await verifyFlow(manualDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `manual#${i}`,
    );

    // manual:schema
    const manualSchemaDoc: FlowDocument = {
      document: head(`sched-mschema-${i}`),
      input: { schema: { document: { type: "object", properties: { k: { type: "string" } } } } },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "manual:schema");
    tracker.record(
      (await verifyFlow(manualSchemaDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `manual:schema#${i}`,
    );

    // event:one
    const eventDoc: FlowDocument = {
      document: head(`sched-ev-${i}`),
      schedule: { on: { one: { with: { type: "mock.order.created" } } } },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "event:one");
    tracker.record(
      (await verifyFlow(eventDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `event:one#${i}`,
    );

    // sheetRange: a1 / col / row / named
    for (const [mode, spec] of [
      ["sheetRange:a1", { address: `B${2 + i}:D${8 + i}` }],
      ["sheetRange:col", { address: `${["A", "C", "F"][i]}:${["A", "C", "F"][i]}` }],
      ["sheetRange:row", { address: `${i + 2}:${i + 4}` }],
      ["sheetRange:named", { name: `def-name-${i}` }],
    ] as const) {
      const slug = mode.replace(/[^a-zA-Z0-9-]/g, "-");
      const sheetDoc = withSheetWatch(
        {
          document: head(`sched-${slug}-${i}`),
          do: sampleStep,
        },
        "office.sheet.range.changed",
        { file: `file-${i}`, sheet: "sheet-1", ...spec },
      );
      tracker.use("schedule_modes", mode);
      const sheetErr = workflowSchemaError(sheetDoc);
      tracker.record(
        sheetErr === undefined,
        "s3_sched_mode",
        `${mode}#${i}`,
        `${sheetErr?.pointer}:${sheetErr?.message}`,
      );
    }

    // table:recordAdded
    const tableDoc: FlowDocument = {
      document: head(`sched-table-${i}`),
      schedule: {
        on: {
          one: { with: { type: "automation.table.record.added", subject: `file-${i}`, data: { tableId: `tbl-${i}` } } },
        },
      },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "table:recordAdded");
    tracker.record(workflowSchemaError(tableDoc) === undefined, "s3_sched_mode", `table#${i}`);

    // calendar:offset
    const calDoc = withCalendarOffset(
      {
        document: head(`sched-cal-${i}`),
        schedule: { on: { one: { with: { type: "calendar.occurrence.due" } } } },
        do: sampleStep,
      },
      { calendar: "primary:ada", anchor: i % 2 === 0 ? "start" : "end", minutes: [-15, 0, 10][i] },
    );
    tracker.use("schedule_modes", "calendar:offset");
    tracker.record(workflowSchemaError(calDoc) === undefined, "s3_sched_mode", `calendar:offset#${i}`);

    // chat:message & chat:reaction
    for (const [mode, evType] of [
      ["chat:message", "chat.message.created"],
      ["chat:reaction", i % 2 === 0 ? "chat.reaction.added" : "chat.reaction.removed"],
    ] as const) {
      const chatSlug = mode.replace(/[^a-zA-Z0-9-]/g, "-");
      const chatDoc: FlowDocument = {
        document: head(`sched-${chatSlug}-${i}`),
        schedule: { on: { one: { with: { type: evType, subject: `space-${i}` } } } },
        do: sampleStep,
      };
      tracker.use("schedule_modes", mode);
      const chatErr = workflowSchemaError(chatDoc);
      tracker.record(chatErr === undefined, "s3_sched_mode", `${mode}#${i}`, `${chatErr?.pointer}:${chatErr?.message}`);
    }

    // drive:folder
    const folderDoc: FlowDocument = {
      document: head(`sched-folder-${i}`),
      schedule: {
        on: {
          one: {
            with: {
              type: i % 2 === 0 ? "files.folder.item.added" : "files.folder.item.edited",
              subject: `folder-${i}`,
            },
          },
        },
      },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "drive:folder");
    tracker.record(workflowSchemaError(folderDoc) === undefined, "s3_sched_mode", `drive:folder#${i}`);

    // cron:zoned (different zones & DST policies)
    const cronDoc: FlowDocument = {
      document: {
        ...head(`sched-cron-${i}`),
        metadata: {
          schedule: {
            timeZone: ["America/New_York", "Europe/London", "Asia/Shanghai"][i],
            dst: {
              skipped: (["shiftForward", "skip", "shiftForward"] as const)[i],
              repeated: (["earlier", "later", "earlier"] as const)[i],
            },
            expired: i % 2 === 0 ? "keep" : "cancel",
          },
        },
      },
      schedule: { cron: ["0 9 * * 1-5", "30 2 * * *", "*/15 * * * *"][i] },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "cron:zoned");
    const cronFindings = scheduleFindings(cronDoc, wVerify.time);
    tracker.record(
      cronFindings.length === 0,
      "s3_sched_mode",
      `cron:zoned#${i}`,
      cronFindings.map((f) => `${f.code}:${f.message}`).join(";"),
    );

    // every & after
    const everyDoc: FlowDocument = {
      document: head(`sched-every-${i}`),
      schedule: { every: ["PT1M", "PT15M", "P1D"][i] },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "every");
    tracker.record(scheduleFindings(everyDoc, wVerify.time).length === 0, "s3_sched_mode", `every#${i}`);

    const afterDoc: FlowDocument = {
      document: head(`sched-after-${i}`),
      schedule: { after: ["PT1S", "PT5M", "P1D"][i] },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "after");
    tracker.record(scheduleFindings(afterDoc, wVerify.time).length === 0, "s3_sched_mode", `after#${i}`);

    // agentStarter
    const agentStarterDoc: FlowDocument = {
      document: {
        ...head(`sched-agent-${i}`),
        metadata: {
          agentStarter: {
            condition: `Notify when urgent issue #${i} appears`,
            window: { hours: 12 * (i + 1) },
          },
        },
      },
      schedule: { on: { any: [{ with: { type: "mock.order.created" } }] } },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "agentStarter");
    tracker.record(
      (await verifyFlow(agentStarterDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `agentStarter#${i}`,
    );

    // incomingWebhook
    const whDoc: FlowDocument = {
      document: {
        ...head(`sched-wh-${i}`),
        metadata: { incomingWebhook: { endpointId: `ep-${i}` } },
      },
      input: { schema: { document: { type: "object", properties: { event: { type: "string" } } } } },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "incomingWebhook");
    tracker.record(
      (await verifyFlow(whDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `incomingWebhook#${i}`,
    );

    // connectorWatch (schema & verifier behavior)
    const cwDoc: FlowDocument = {
      document: { ...head(`sched-cw-${i}`), metadata: { connectorWatch: "poll" } },
      schedule: { every: "PT15M" },
      do: [
        {
          poll: {
            call: "automation.connection.read:1@default",
            with: { connector: `conn-${i}`, operation: "listItems" },
          },
        },
      ],
    };
    tracker.use("schedule_modes", "connectorWatch");
    tracker.record(workflowSchemaError(cwDoc) === undefined, "s3_sched_mode", `connectorWatch#${i}`);

    // agentOffered (A2A)
    const aoDoc: FlowDocument = {
      document: {
        ...head(`sched-a2a-${i}`),
        metadata: { agent: { offered: true, description: `A2A flow ${i}`, examples: [`Run flow ${i}`] } },
      },
      do: sampleStep,
    };
    tracker.use("schedule_modes", "agentOffered");
    tracker.record(
      (await verifyFlow(aoDoc, defaultContext, baseVerifyOpts)).findings.filter((f) => f.severity === "error")
        .length === 0,
      "s3_sched_mode",
      `agentOffered#${i}`,
    );
  }
}

// =================================================================================================
// SECTIONS 4, 5 & 6: LIVE 52-Module Server — ALL 571 Starters (>=3x), ALL 1,053 Actions (>=3x)
// & Real Full-Stack Complex E2E Workflows (HTTP + MCP + YAML Export/Import)
// =================================================================================================
async function runLiveCatalogAndE2e(tracker: AuditTracker) {
  const dir = mkdtempSync(join(tmpdir(), "ow-flow-exhaustive-"));
  const config = readConfig({
    WORKSPACE_DATA: dir,
    WORKSPACE_EXCHANGE_UNIT_RUNTIME: "in-process",
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  const composed = await compose(config);
  const host = `127.0.0.1:${config.port}`;

  const capCall = async (id: string, input: object = {}) => {
    const response = await composed.app.inject({
      method: "POST",
      url: `/workspace-api/capabilities/${id}`,
      payload: input,
    });
    return { status: response.statusCode, body: response.json() };
  };
  const ok = async <T>(id: string, input: object = {}): Promise<T> => {
    const answer = await capCall(id, input);
    if (answer.status !== 200) throw new Error(`${id} failed (${answer.status}): ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const mcp = async <T>(name: string, input: object = {}): Promise<T> => {
    const response = await composed.app.inject({
      method: "POST",
      url: "/workspace-api/mcp",
      headers: { accept: "application/json, text/event-stream", host },
      payload: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: input } },
    });
    const parsed = response.json() as {
      result?: { isError?: boolean; content: { text: string }[] };
      error?: { message: string };
    };
    if (!parsed.result || parsed.result.isError) {
      throw new Error(`MCP ${name} failed: ${parsed.error?.message ?? parsed.result?.content?.[0]?.text ?? "unknown"}`);
    }
    return JSON.parse(parsed.result.content[0].text) as T;
  };

  try {
    const starters = await ok<FlowStarter[]>("automation.starter.list", {});
    const functions = await ok<FlowFunction[]>("automation.function.list", {});
    const readyFunctions = functions.filter((f) => f.availability.state === "ready");
    const nonReadyFunctions = functions.filter((f) => f.availability.state !== "ready");

    let scratchFlow = await ok<FlowView>("automation.flow.create", {
      name: "Exhaustive Scratch Verifier",
      definition: { document: head("scratch"), do: [{ noop: { set: { ok: true } } }] },
    });
    const verifyDefLive = async (definition: FlowDocument) => {
      scratchFlow = await ok<FlowView>("automation.flow.update", {
        id: scratchFlow.id,
        definition,
        expectedRevision: scratchFlow.draftRevision,
      });
      return ok<{ findings: { severity: string; code: string; message: string; pointer?: string }[] }>(
        "automation.flow.verify",
        { id: scratchFlow.id, revision: scratchFlow.draftRevision },
      );
    };

    tracker.register(
      "starters",
      starters.map((s) => s.type),
    );
    tracker.register(
      "functions",
      functions.map((f) => f.id),
    );

    // Build a mock-ready in-memory durable world containing ALL 571 starters + ALL 1,053 functions as ready capabilities!
    const allMockEvents: EventDefinition[] = starters.map((s) => ({
      type: s.type,
      version: 1,
      module: s.type.split(".")[0],
      description: s.description,
      data: (s.data ?? { type: "object" }) as JsonSchema,
    }));
    const allMockCaps: Capability[] = functions.map((fn) => ({
      definition: {
        acts: [{ act: fn.effect === "none" ? "read" : "edit", resource: "test.fixture" }],
        id: fn.id,
        version: fn.version,
        module: fn.id.split(".")[0],
        kind: fn.effect === "none" ? "query" : "command",
        effect: fn.effect,
        idempotent: fn.effect === "none",
        channels: ["automation"],
        execution: "inline",
        openWorld: false,
        requires: { scopes: ["read", "write"] },
        description: fn.description,
        input: (fn.input ?? { type: "object" }) as JsonSchema,
        output: (fn.output ?? { type: "object" }) as JsonSchema,
      } as CapabilityDefinition,
      async run(input: unknown) {
        const out = buildSampleInput(fn.output as Record<string, unknown> | undefined);
        return { ...out, _called: fn.id, _received: input };
      },
    }));

    let fullCatalogWorld = createDurableWorld({
      extraCapabilities: allMockCaps,
      extraEvents: allMockEvents,
    });
    const sharedRegistry = fullCatalogWorld.registry;
    const cachedCatalog = await sharedRegistry.catalog({ ...defaultContext, channel: "automation" });
    const fastVerifyRegistry = {
      ...sharedRegistry,
      catalog: async () => cachedCatalog,
    };
    const fullVerifyOpts = {
      registry: fastVerifyRegistry,
      events: () => fullCatalogWorld.events.definitions(),
      limits: { steps: 500, loop: 5000, aiSteps: 50, branches: 20, maxDepth: 8 },
      blocked: [] as string[],
      time: fullCatalogWorld.time,
      waitDays: 30,
    };
    const resetWorld = () => {
      fullCatalogWorld = createDurableWorld({
        sharedRegistry,
        extraEvents: allMockEvents,
      });
    };

    const safeReadyAction1 = readyFunctions.find((f) => f.id === "meet.meeting.create") ?? readyFunctions[0];
    const safeReadyAction2 = readyFunctions.find((f) => f.id === "chat.message.send") ?? readyFunctions[1];
    const safeReadyAction3 = readyFunctions.find((f) => f.id === "calendar.event.list") ?? readyFunctions[2];

    const callName = (fn: FlowFunction) => fn.name;
    const readyInput1 = buildSampleInput(safeReadyAction1.input as Record<string, unknown>);
    const readyInput2 = buildSampleInput(safeReadyAction2.input as Record<string, unknown>);
    const readyInput3 = buildSampleInput(safeReadyAction3.input as Record<string, unknown>);

    // ---------------------------------------------------------------------------------------------
    // SECTION 4: EVERY ONE of the 571 Starters × 3 DISTINCT Complex Multi-Node Composite Workflows!
    // ---------------------------------------------------------------------------------------------
    for (let sIdx = 0; sIdx < starters.length; sIdx++) {
      if (sIdx > 0 && sIdx % 50 === 0) resetWorld();
      const starter = starters[sIdx];
      const ev0 = buildStarterEvent(starter, 0);
      const ev1 = buildStarterEvent(starter, 1);
      const ev2 = buildStarterEvent(starter, 2);

      const isGoalStarter = starter.type === "chat.organizationgoal.addressed";
      // Composite #1: Starter -> set (jq derived) -> 2-way Check-if branch -> Action1 / Action2 -> YAML roundtrip + verify + filter/filled
      const flow1: FlowDocument = {
        document: head(`st1-${sIdx}`),
        schedule: { on: { one: { with: { type: starter.type, subject: ev0.subject } } } },
        do: [
          {
            derive: {
              set: isGoalStarter
                ? {
                    goal: "${ $workflow.input.goal }",
                    isAda: '${ $workflow.input.goal != "" }',
                  }
                : {
                    actor: "${ $workflow.input[0].actorid }",
                    subj: "${ $workflow.input[0].subject }",
                    isAda: '${ $workflow.input[0].actorid == "user-ada" }',
                  },
              export: exportAs("derive"),
            },
          },
          {
            checkActor: {
              do: [
                {
                  actorSwitch: {
                    switch: [
                      { adaPath: { when: "${ $context.derive.isAda == true }", then: "adaPath" } },
                      { otherPath: { then: "otherPath" } },
                    ],
                  },
                },
                {
                  adaPath: {
                    do: [{ act1: { call: callName(safeReadyAction1), with: readyInput1, export: exportAs("act1") } }],
                    then: "exit",
                  },
                },
                {
                  otherPath: {
                    do: [{ act2: { call: callName(safeReadyAction2), with: readyInput2, export: exportAs("act2") } }],
                  },
                },
              ],
            },
          },
        ],
      };

      const flow1Yaml = parseYaml(stringifyYaml(flow1)) as FlowDocument;
      const v1 = await verifyFlow(flow1Yaml, defaultContext, fullVerifyOpts);
      const v1Errs = v1.findings.filter((f) => f.severity === "error");
      const filterOk =
        matchesFilter({ type: starter.type, subject: ev0.subject }, ev0) &&
        !matchesFilter({ type: starter.type, subject: "wrong-subject" }, ev0) &&
        !matchesFilter({ toString: Object.prototype.toString }, ev0);
      const filledVal = filled({ who: "{{event.actorid}}", proto: "{{event.data.toString}}" }, ev0) as {
        who?: unknown;
        proto?: unknown;
      };
      const filledOk = filledVal.who === ev0.actorid && filledVal.proto === undefined;
      const mOk = matches(
        {
          id: `f-${sIdx}`,
          workspace: "default",
          name: "t",
          owner: "u",
          enabled: true,
          createdAt: 0,
          starter: { event: starter.type, where: { _variant: "alpha" } },
          step: { capability: safeReadyAction1.id, input: {} },
        },
        ev1,
      );
      tracker.use("starters", starter.type);
      tracker.record(
        v1Errs.length === 0 && filterOk && filledOk && mOk,
        "s4_starter_flow1",
        starter.type,
        `errs=${v1Errs.map((e) => `${e.code}:${e.message}`).join(";")} filter=${filterOk} filled=${filledOk} m=${mOk}`,
      );

      // Composite #2: Starter -> for loop (with while) -> try (call + catch) -> REAL engine run!
      const flow2: FlowDocument = {
        document: head(`st2-${sIdx}`),
        schedule: { on: { one: { with: { type: starter.type } } } },
        do: [
          {
            iterate: {
              for: { each: "it", in: "${ [1, 2] }", at: "idx" },
              while: "${ $idx < 2 }",
              do: [
                {
                  guarded: {
                    try: [
                      { stepA: { call: callName(safeReadyAction3), with: readyInput3, export: exportAs("stepA") } },
                    ],
                    catch: { as: "err", do: [{ fallback: { set: { recovered: "${ $err.code }" } } }] },
                  },
                },
              ],
            },
          },
        ],
      };
      const v2 = await verifyFlow(flow2, defaultContext, fullVerifyOpts);
      const v2Errs = v2.findings.filter((f) => f.severity === "error");
      const r2 = await fullCatalogWorld.startFlowRun(`st2-${sIdx}`, flow2, [ev1]);
      tracker.use("starters", starter.type);
      // chat.organizationgoal.addressed intentionally requires an approved space agent receipt at runtime.
      const r2Ok = isGoalStarter
        ? r2.run?.state === "failed" && r2.run.error?.code === "forbidden"
        : r2.run?.state === "done";
      tracker.record(
        v2Errs.length === 0 && r2Ok,
        "s4_starter_flow2_run",
        starter.type,
        `errs=${v2Errs.map((e) => e.code).join(",")} state=${r2.run?.state} err=${r2.run?.error?.message}`,
      );

      // Composite #3: Starter -> try(listen with timeout) / catch -> listFilter -> call -> verify + tree audit!
      const flow3: FlowDocument = {
        document: head(`st3-${sIdx}`),
        schedule: { on: { one: { with: { type: starter.type } } } },
        do: [
          {
            awaitFollowup: {
              try: [
                {
                  listenNext: {
                    listen: { to: { one: { with: { type: "mock.reply.received" } } } },
                    timeout: { after: "PT10M" },
                    export: exportAs("listenNext"),
                  },
                },
              ],
              catch: {
                errors: { with: { status: 408 } },
                as: "e",
                do: [{ onTimeout: { set: { timedOut: true, code: "${ $e.code }" }, export: exportAs("onTimeout") } }],
              },
            },
          },
          {
            filt: withListFilter(
              { set: {}, export: exportAs("filt") },
              { list: "${ [10, 20, 30] }", when: "${ . >= 20 }" },
            ),
          },
          {
            finish: {
              call: callName(safeReadyAction1),
              with: readyInput1,
              if: "${ ($context.filt.items | length) == 2 }",
            },
          },
        ],
      };
      const v3 = await verifyFlow(flow3, defaultContext, fullVerifyOpts);
      const v3Errs = v3.findings.filter((f) => f.severity === "error");
      const sc3 = stepCount(flow3);
      tracker.use("starters", starter.type);
      tracker.record(
        v3Errs.length === 0 && sc3 === 5 && workflowSchemaError(flow3) === undefined,
        "s4_starter_flow3",
        starter.type,
        `errs=${v3Errs.map((e) => `${e.code}:${e.message}`).join(";")} steps=${sc3} ev2=${ev2.id}`,
      );
    }

    console.log(
      `[Section 4: All ${starters.length} Starters (>=3x)] totalChecks=${tracker.checks} totalFailed=${tracker.failed}`,
    );
    resetWorld();
    // ---------------------------------------------------------------------------------------------
    // SECTION 5: EVERY ONE of the 1,053 Functions (949 ready + 104 non-ready) × 3 Complex Workflows!
    // ---------------------------------------------------------------------------------------------
    for (let fIdx = 0; fIdx < functions.length; fIdx++) {
      if (fIdx > 0 && fIdx % 50 === 0) resetWorld();
      const fn = functions[fIdx];
      const fnCall = callName(fn);
      const fnInput = buildSampleInput(fn.input as Record<string, unknown>);
      const isRestrictedApproval = fn.id === "automation.approvals.step";
      const metaForDoc = isRestrictedApproval ? { kind: "approval_template" } : undefined;
      const docHead = (tag: string): FlowDocument["document"] => ({
        ...head(tag),
        ...(metaForDoc ? { metadata: metaForDoc } : {}),
      });

      // Use #1: Producer -> export -> jq set -> Check-if branch -> downstream step (verified + executed in fullCatalogWorld!)
      const use1: FlowDocument = {
        document: docHead(`fn1-${fIdx}`),
        do: [
          {
            produce: {
              call: fnCall,
              with: fnInput,
              export: exportAs("produce"),
            },
          },
          {
            inspect: {
              set: {
                hasOut: "${ $context.produce != null }",
                outType: "${ $context.produce | type }",
              },
              export: exportAs("inspect"),
            },
          },
          {
            routeOut: {
              do: [
                {
                  sw: {
                    switch: [
                      { okBranch: { when: "${ $context.inspect.hasOut == true }", then: "okBranch" } },
                      { emptyBranch: { then: "emptyBranch" } },
                    ],
                  },
                },
                {
                  okBranch: {
                    do: [
                      {
                        ack: {
                          call: "mock.step.echo:1@default",
                          with: { fn: fn.id, t: "${ $context.inspect.outType }" },
                        },
                      },
                    ],
                    then: "exit",
                  },
                },
                {
                  emptyBranch: {
                    do: [{ fallback: { set: { empty: true } } }],
                  },
                },
              ],
            },
          },
        ],
      };
      const v1 = await verifyFlow(use1, defaultContext, fullVerifyOpts);
      const v1Errs = v1.findings.filter((f) => f.severity === "error");
      const isDecisionStep = fn.id === "automation.decision.ask";
      const isAnnouncementReview = fn.id === "automation.announcement.review";
      const runStateOk = (state: string | undefined, errCode?: string) =>
        isDecisionStep
          ? state === "waiting"
          : isAnnouncementReview
            ? state === "failed" && errCode === "forbidden"
            : state === "done";
      const run1 = await fullCatalogWorld.startFlowRun(`fn1-${fIdx}`, use1, {});
      tracker.use("functions", fn.id);
      tracker.record(
        v1Errs.length === 0 && runStateOk(run1.run?.state, run1.run?.error?.code),
        "s5_fn_use1_producer",
        fn.id,
        `errs=${v1Errs.map((e) => `${e.code}:${e.message}`).join(";")} runState=${run1.run?.state} runErr=${run1.run?.error?.message}`,
      );

      // Use #2: Inside 3-way Check-if branch + try/catch recovery + YAML export/import round-trip!
      const use2: FlowDocument = {
        document: docHead(`fn2-${fIdx}`),
        input: { schema: { format: "json", document: { type: "object", properties: { level: { type: "string" } } } } },
        do: [
          {
            decide: {
              do: [
                {
                  decideSw: {
                    switch: [
                      { p0: { when: '${ $workflow.input.level == "P0" }', then: "p0" } },
                      { p1: { when: '${ $workflow.input.level == "P1" }', then: "p1" } },
                      { other: { then: "other" } },
                    ],
                  },
                },
                {
                  p0: {
                    do: [
                      {
                        safeCall: {
                          try: [{ act: { call: fnCall, with: fnInput, export: exportAs("act") } }],
                          catch: { as: "err", do: [{ logErr: { set: { code: "${ $err.code }" } } }] },
                        },
                      },
                    ],
                    then: "exit",
                  },
                },
                { p1: { do: [{ noteP1: { set: { p1: true } } }], then: "exit" } },
                { other: { do: [{ noteOther: { set: { other: true } } }] } },
              ],
            },
          },
        ],
      };
      const use2Yaml = parseYaml(stringifyYaml(use2)) as FlowDocument;
      const v2 = await verifyFlow(use2Yaml, defaultContext, fullVerifyOpts);
      const v2Errs = v2.findings.filter((f) => f.severity === "error");
      const run2 = await fullCatalogWorld.startFlowRun(`fn2-${fIdx}`, use2Yaml, { level: "P0" });
      tracker.use("functions", fn.id);
      tracker.record(
        v2Errs.length === 0 && (isDecisionStep ? run2.run?.state === "waiting" : run2.run?.state === "done"),
        "s5_fn_use2_branch_try_yaml",
        fn.id,
        `errs=${v2Errs.map((e) => `${e.code}:${e.message}`).join(";")} runState=${run2.run?.state}`,
      );

      // Use #3: Inside `for` loop (with `while`) + `wait` + durable resume!
      const use3: FlowDocument = {
        document: docHead(`fn3-${fIdx}`),
        do: [
          {
            batch: {
              for: { each: "row", in: "${ [1, 2] }", at: "idx" },
              while: "${ $idx < 1 }",
              do: [
                { loopAct: { call: fnCall, with: fnInput, export: exportAs("loopAct") } },
                { pause: { wait: "PT1M" } },
              ],
            },
          },
          { summary: { set: { finished: true }, export: exportAs("summary") } },
        ],
      };
      const v3 = await verifyFlow(use3, defaultContext, fullVerifyOpts);
      const v3Errs = v3.findings.filter((f) => f.severity === "error");
      const run3 = await fullCatalogWorld.startFlowRun(`fn3-${fIdx}`, use3, {});
      fullCatalogWorld.advance(70_000);
      await fullCatalogWorld.drain();
      const fin3 = await fullCatalogWorld.repository.documentRun("default", run3.runId);
      tracker.use("functions", fn.id);
      tracker.record(
        v3Errs.length === 0 && runStateOk(fin3?.state, fin3?.error?.code),
        "s5_fn_use3_loop_wait_resume",
        fn.id,
        `errs=${v3Errs.map((e) => `${e.code}:${e.message}`).join(";")} finState=${fin3?.state} finErr=${fin3?.error?.message}`,
      );
    }
    console.log(
      `[Section 5: All ${functions.length} Functions (>=3x)] totalChecks=${tracker.checks} totalFailed=${tracker.failed}`,
    );

    // Live-verify ALL 104 non-ready functions against the REAL 52-module server!
    for (let i = 0; i < nonReadyFunctions.length; i += 20) {
      const batch = nonReadyFunctions.slice(i, i + 20);
      const doc: FlowDocument = {
        document: head(`live-gated-${i}`),
        do: batch.map((fn, idx) => ({
          [`g${idx}`]: { call: callName(fn), with: buildSampleInput(fn.input as Record<string, unknown>) },
        })),
      };
      const vr = await verifyDefLive(doc);
      for (let idx = 0; idx < batch.length; idx++) {
        const fn = batch[idx];
        const prefix = `/do/${idx}/g${idx}`;
        const expectedCode = `function_${fn.availability.state}`;
        const matched = vr.findings.some(
          (f) => f.severity === "error" && f.pointer?.startsWith(prefix) && f.code === expectedCode,
        );
        tracker.record(
          matched,
          "s5_live_nonready_verify",
          fn.id,
          `expected=${expectedCode} got=${vr.findings
            .filter((f) => f.pointer?.startsWith(prefix))
            .map((f) => f.code)
            .join(",")}`,
        );
      }
    }

    // ---------------------------------------------------------------------------------------------
    // SECTION 6: Live 52-Module Full-Stack E2E Complex Composite Workflows (HTTP + MCP + YAML)
    // ---------------------------------------------------------------------------------------------
    const fnById = (id: string) => {
      const f = readyFunctions.find((x) => x.id === id);
      if (!f) throw new Error(`Missing ready function ${id}`);
      return f.name;
    };

    // 6.1: Sheet Range Edit -> Branch -> Meet + Calendar + Chat + YAML Export/Import -> MCP Verify -> Live Run!
    {
      const sheetFile = await ok<{ id: string }>("office.document.create", {
        kind: "sheet",
        name: "Exhaustive Ops Board",
        rows: [
          ["Topic", "Severity", "Budget"],
          ["Baseline", "P2", 500],
        ],
      });
      const sheetList = await ok<{ sheets: { id: string; name: string }[] }>("office.range.list", {
        id: sheetFile.id,
      });
      const { id: sheetId, name: sheetName } = sheetList.sheets[0];
      const space = await ok<{ id: string }>("chat.conversation.create", {
        kind: "space",
        name: "Ops War Room",
        people: [],
      });

      const autoMeetDoc = withSheetWatch(
        {
          document: head("live-sheet-automeet", "Sheet Range Auto-Meeting"),
          do: [
            {
              tag: {
                set: { urgent: true, topic: "P0 Incident Bridge" },
                export: exportAs("tag"),
              },
            },
            {
              gate: {
                do: [
                  {
                    gateSw: {
                      switch: [
                        { yes: { when: "${ $context.tag.urgent == true }", then: "yes" } },
                        { no: { then: "no" } },
                      ],
                    },
                  },
                  {
                    yes: {
                      do: [
                        {
                          mkMeet: {
                            call: fnById("meet.meeting.create"),
                            with: { title: "${ $context.tag.topic }" },
                            export: exportAs("mkMeet"),
                          },
                        },
                        {
                          postChat: {
                            call: fnById("chat.message.send"),
                            with: {
                              conversation: space.id,
                              text: '${ "Join bridge: " + $context.mkMeet.meeting.link }',
                            },
                            export: exportAs("postChat"),
                          },
                        },
                      ],
                      then: "exit",
                    },
                  },
                  { no: { do: [{ skip: { set: { skipped: true } } }] } },
                ],
              },
            },
          ],
        },
        "office.sheet.range.changed",
        { file: sheetFile.id, sheet: sheetId, address: "A2:C10" },
      );

      const created = await ok<FlowView>("automation.flow.create", {
        name: "Sheet Range Auto-Meeting",
        definition: autoMeetDoc,
      });
      const exported = await ok<{ content: string }>("automation.flow.export", {
        id: created.id,
        format: "yaml",
      });
      const imported = await ok<{ flow: FlowView }>("automation.flow.import", {
        content: exported.content,
        format: "yaml",
        name: "Imported Sheet Auto-Meeting",
      });
      const mcpVerify = await mcp<{ findings: { severity: string; code: string }[] }>("automation_flow_verify", {
        id: imported.flow.id,
        revision: imported.flow.draftRevision,
      });
      const mcpErrs = (mcpVerify.findings ?? []).filter((f) => f.severity === "error");

      await ok("automation.flow.turnon", {
        id: imported.flow.id,
        revision: imported.flow.draftRevision,
      });

      await ok("office.sheet.write", {
        id: sheetFile.id,
        sheet: sheetName,
        cell: "A2",
        rows: [["DB Failover", "P0", 25000]],
      });

      let doneRunId = "";
      await waitUntil("live sheet auto-meeting run", async () => {
        const runs = await ok<FlowRunView[]>("automation.run.list", {
          flow: imported.flow.id,
          limit: 10,
          format: "document",
        });
        const hit = runs.find((r) => r.state === "done");
        if (hit) doneRunId = hit.id;
        return Boolean(hit);
      });
      const runDetail = await ok<FlowRunView>("automation.run.get", { id: doneRunId });
      const chatOut = runDetail.steps.find((s) => s.name === "postChat")?.outputValue as { id?: string } | undefined;
      tracker.record(
        mcpErrs.length === 0 && Boolean(chatOut?.id),
        "s6_live_sheet_automeet_yaml_mcp",
        "sheet_range_yaml_mcp",
        `mcpErrs=${mcpErrs.map((e) => e.code).join(",")} chatId=${chatOut?.id}`,
      );
    }

    // 6.2: Live Chat `/meet` trigger -> Auto-Meeting + EVT-06 loop suppression!
    {
      const space = await ok<{ id: string }>("chat.conversation.create", {
        kind: "space",
        name: "Standup Trigger Space",
        people: [],
      });
      const chatFlowDoc: FlowDocument = {
        document: {
          ...head("live-chat-meet", "Chat /meet Auto-Meeting"),
          metadata: { chatMessage: { contains: "/meet" } },
        },
        schedule: {
          on: {
            one: {
              with: {
                type: "chat.message.created",
                data: { conversation: space.id },
              },
            },
          },
        },
        do: [
          {
            mkMeet: {
              call: fnById("meet.meeting.create"),
              with: { title: "Instant Standup" },
              export: exportAs("mkMeet"),
            },
          },
          {
            reply: {
              call: fnById("chat.message.send"),
              with: { conversation: space.id, text: '${ "Started /meet " + $context.mkMeet.meeting.link }' },
            },
          },
        ],
      };
      const created = await ok<FlowView>("automation.flow.create", {
        name: "Chat /meet Auto-Meeting",
        definition: chatFlowDoc,
      });
      await ok("automation.flow.turnon", { id: created.id, revision: created.draftRevision });
      await ok("chat.message.send", { conversation: space.id, text: "Let's sync now /meet" });
      await waitUntil("chat /meet done + loop suppressed", async () => {
        const runs = await ok<FlowRunView[]>("automation.run.list", {
          flow: created.id,
          limit: 10,
          format: "document",
        });
        return runs.some((r) => r.state === "done") && runs.some((r) => r.state === "suppressed");
      });
      const runs = await ok<FlowRunView[]>("automation.run.list", { flow: created.id, limit: 10, format: "document" });
      const doneCount = runs.filter((r) => r.state === "done").length;
      const suppressedCount = runs.filter((r) => r.state === "suppressed").length;
      tracker.record(
        doneCount === 1 && suppressedCount >= 1,
        "s6_live_chat_evt06_loop",
        "chat_meet_evt06",
        `done=${doneCount} suppressed=${suppressedCount}`,
      );
    }

    // 6.3: Live Calendar Smart Scheduling (`calendar.scheduling.personal` -> `reserve`) + DST Schedule Preview via MCP!
    {
      const smartDoc: FlowDocument = {
        document: head("live-smart-sched", "Smart Schedule Auto-Reserve"),
        input: {
          schema: {
            format: "json",
            document: {
              type: "object",
              properties: {
                date: { type: "string" },
                title: { type: "string" },
              },
            },
          },
        },
        do: [
          {
            findSlots: {
              call: fnById("calendar.scheduling.personal"),
              with: { date: "${ $workflow.input.date }", durationMinutes: 30 },
              export: exportAs("findSlots"),
            },
          },
          {
            hasSlot: {
              do: [
                {
                  slotSw: {
                    switch: [
                      { book: { when: '${ $context.findSlots.state == "suggested" }', then: "book" } },
                      { none: { then: "none" } },
                    ],
                  },
                },
                {
                  book: {
                    do: [
                      {
                        reserve: {
                          call: fnById("calendar.scheduling.reserve"),
                          with: {
                            title: "${ $workflow.input.title }",
                            start: "${ $context.findSlots.start }",
                            end: "${ $context.findSlots.end }",
                          },
                          export: exportAs("reserve"),
                        },
                      },
                    ],
                    then: "exit",
                  },
                },
                { none: { do: [{ noSlots: { set: { booked: false } } }] } },
              ],
            },
          },
        ],
      };
      const vr = await verifyDefLive(smartDoc);
      const errs = vr.findings.filter((f) => f.severity === "error" || f.code === "input_check");

      // Live DST schedule.preview across 6 time zones via MCP
      const zones = [
        "America/New_York",
        "Europe/London",
        "Asia/Shanghai",
        "Australia/Sydney",
        "Pacific/Auckland",
        "UTC",
      ];
      let dstOk = true;
      for (const timeZone of zones) {
        const prev = await mcp<{ occurrences: unknown[] }>("automation_schedule_preview", {
          cron: "30 2 * * *",
          timeZone,
          count: 5,
          dst: { skipped: "shiftForward", repeated: "earlier" },
        });
        if (!Array.isArray(prev.occurrences) || prev.occurrences.length !== 5) dstOk = false;
      }
      tracker.record(
        errs.length === 0 && dstOk,
        "s6_live_smart_sched_and_dst",
        "smart_sched_dst",
        `errs=${errs.map((e) => `${e.code}:${e.message}`).join(";")} dstOk=${dstOk}`,
      );
    }

    // 6.4: Live Durable Human Approval (`automation.decision.ask` -> `list` -> `answer` over MCP)!
    {
      const decDoc: FlowDocument = {
        document: head("live-human-approval", "Human Approval Before Meet"),
        do: [
          {
            askAda: {
              call: fnById("automation.decision.ask"),
              with: {
                message: "Approve emergency bridge?",
                approvers: [scratchFlow.owner.id],
                timeoutSeconds: 3600,
              },
              export: exportAs("askAda"),
            },
          },
          {
            gate: {
              do: [
                {
                  sw: {
                    switch: [
                      { ok: { when: "${ $context.askAda.approved == true }", then: "ok" } },
                      { no: { then: "no" } },
                    ],
                  },
                },
                {
                  ok: {
                    do: [{ mk: { call: fnById("meet.meeting.create"), with: { title: "Approved Bridge" } } }],
                    then: "exit",
                  },
                },
                { no: { do: [{ decl: { set: { declined: true } } }] } },
              ],
            },
          },
        ],
      };
      const created = await ok<FlowView>("automation.flow.create", {
        name: "Human Approval Before Meet",
        definition: decDoc,
      });
      await ok("automation.flow.turnon", { id: created.id, revision: created.draftRevision });
      const started = await ok<{ run: string }>("automation.flow.run", {
        id: created.id,
        mode: "live",
        input: {},
      });
      await waitUntil("live decision pending", async () => {
        const decs = await mcp<{ id: string; state: string }[]>("automation_decision_list", {
          state: "pending",
        });
        return Array.isArray(decs) && decs.length > 0;
      });
      const decs = await mcp<{ id: string; state: string }[]>("automation_decision_list", {
        state: "pending",
      });
      const decId = decs[0].id;
      await mcp("automation_decision_answer", { id: decId, approved: true, note: "Approved via MCP" });
      await waitUntil("live decision flow done", async () => {
        const run = await ok<FlowRunView>("automation.run.get", { id: started.run });
        return run.state === "done";
      });
      const fin = await ok<FlowRunView>("automation.run.get", { id: started.run });
      tracker.record(
        fin.state === "done",
        "s6_live_decision_mcp",
        "decision_approve_mcp",
        `state=${fin.state} err=${fin.error?.message}`,
      );
    }

    return { starters: starters.length, functions: functions.length, readyFunctions: readyFunctions.length };
  } finally {
    await composed.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

// =================================================================================================
// MAIN COORDINATOR
// =================================================================================================
async function main() {
  const started = performance.now();
  const tracker = new AuditTracker();

  console.log("=== Exhaustive >=3x Complex Composite Flow Audit ===");
  runSection1JqExhaustive(tracker);
  console.log(`[Section 1: jq All 33 Built-ins & 28 Ops] checks=${tracker.checks} failed=${tracker.failed}`);

  const before2 = tracker.checks;
  runSection2ConditionsAndTree(tracker);
  console.log(
    `[Section 2: Conditions, Rules, TerminalPaths & 27 Tree Helpers] checks=${tracker.checks - before2} totalFailed=${tracker.failed}`,
  );

  const before3 = tracker.checks;
  await runSection3DslAndDurable(tracker);
  console.log(
    `[Section 3: All 14 DSL Kinds, Durable Replay, Verifier & 19 Schedule Modes] checks=${tracker.checks - before3} totalFailed=${tracker.failed}`,
  );

  const before4 = tracker.checks;
  const catalogStats = await runLiveCatalogAndE2e(tracker);
  console.log(
    `[Sections 4-6: Live 52-Mod Server — All ${catalogStats.starters} Starters (>=3x) + All ${catalogStats.functions} Functions (>=3x) + E2E] checks=${tracker.checks - before4} totalFailed=${tracker.failed}`,
  );

  const coverage = tracker.auditLedger();
  const durationMs = Math.round(performance.now() - started);

  const report = {
    minRequiredUsesPerNode: MIN_USES,
    catalog: catalogStats,
    totalChecks: tracker.checks,
    totalPassed: tracker.passed,
    totalFailed: tracker.failed,
    durationMs,
    coverage,
    failureCountsByCategory: tracker.failureCountsByCategory,
    sampleFailures: tracker.sampleFailures,
  };

  console.log("\n=== COVERAGE LEDGER (>=3x EVERY NODE) ===");
  for (const [group, stats] of Object.entries(coverage)) {
    console.log(
      `  ${group}: total=${stats.total}, minUses=${stats.minUses}, underCovered=${stats.underCovered.length}`,
    );
  }
  console.log(
    `\nTOTAL CHECKS: ${tracker.checks} | PASSED: ${tracker.passed} | FAILED: ${tracker.failed} | DURATION: ${(durationMs / 1000).toFixed(2)}s`,
  );
  if (tracker.failed > 0) {
    console.log("\nFAILURE CATEGORIES:", JSON.stringify(tracker.failureCountsByCategory, null, 2));
    console.log("\nSAMPLE FAILURES:", JSON.stringify(tracker.sampleFailures.slice(0, 40), null, 2));
  }

  const outPath = process.env.FLOW_EXHAUSTIVE_REPORT;
  if (outPath) writeFileSync(outPath, JSON.stringify(report, null, 2));
  if (tracker.failed > 0) process.exitCode = 1;
}

await main();
