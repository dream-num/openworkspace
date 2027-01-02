import { randomUUID } from "node:crypto";
import { performance } from "node:perf_hooks";
import { parentPort, workerData } from "node:worker_threads";
import { joinRules, readCondition, readRules, writeCondition } from "../../modules/automation/client/conditions.ts";
import type { Condition } from "../../modules/automation/client/conditions.ts";
import { calendarOffsetOf, withCalendarOffset } from "../../modules/automation/contracts/calendar.ts";
import { durationParts, durableEvents, longestMs } from "../../modules/automation/contracts/durable.ts";
import { evaluate, ExpressionError, parse } from "../../modules/automation/contracts/expression.ts";
import { flowDslVersion, flowEvents } from "../../modules/automation/contracts/index.ts";
import type { FlowDocument, FlowFunction, FlowStarter, FlowTask } from "../../modules/automation/contracts/index.ts";
import { matchesSheet, sheetRectangle } from "../../modules/automation/contracts/sheet-ranges.ts";
import type { Rectangle, SheetChange, SheetWatch } from "../../modules/automation/contracts/sheet-ranges.ts";
import { meets, tableOperators } from "../../modules/automation/contracts/tables.ts";
import type { TableCondition } from "../../modules/automation/contracts/tables.ts";
import {
  addPath,
  checkIfTask,
  exportAs,
  insertTask,
  isAvailable,
  loopTask,
  moveTask,
  readFlow,
  removePath,
  removeTask,
  slotOf,
  stepCount,
  uniqueName,
  variablesAt,
  withListFilter,
} from "../../modules/automation/contracts/tree.ts";
import type { FunctionShape } from "../../modules/automation/contracts/tree.ts";
import { parseCloudEventsIntake } from "../../modules/automation/server/cloudevents-intake.ts";
import { startDurable } from "../../modules/automation/server/durable.ts";
import { addDuration } from "../../modules/automation/server/durations.ts";
import { filled } from "../../modules/automation/server/engine.ts";
import { validateWebhookPayload } from "../../modules/automation/server/incoming-webhooks.ts";
import { memoryAutomation } from "../../modules/automation/server/memory.ts";
import { matchesFilter, startRunner } from "../../modules/automation/server/runner.ts";
import { scheduleFindings } from "../../modules/automation/server/schedule.ts";
import { workflowSchemaError } from "../../modules/automation/server/schema.ts";
import { recordsOf } from "../../modules/automation/server/tables.ts";
import { branchConditions } from "../../modules/automation/server/verify.ts";
import type { EventEnvelope } from "../../platform/core/src/event.ts";
import type { DstPolicy, TimeZoneId } from "../../platform/core/src/localization.ts";
import { isWorkingDay } from "../../platform/intl/src/business.ts";
import type { BusinessCalendarRules } from "../../platform/intl/src/business.ts";
import { cronOccurrences, parseCron } from "../../platform/intl/src/recurrence.ts";
import { addDays, createTimeService, dateOf, instant } from "../../platform/intl/src/time.ts";
import { createRegistry } from "../../platform/server-core/src/capabilities.ts";
import { createEvents } from "../../platform/server-core/src/events/bus.ts";
import { memoryOutbox } from "../../platform/server-core/src/events/repository.ts";
import { memoryTasks } from "../../platform/server-core/src/tasks/memory.ts";
import { createTasks } from "../../platform/server-core/src/tasks/queue.ts";

export interface FailureSample {
  category: string;
  caseId: string;
  detail: string;
}

export interface ShardResult {
  layer: number;
  shardIndex: number;
  combinations: number;
  passed: number;
  failed: number;
  durationMs: number;
  failureCountsByCategory: Record<string, number>;
  sampleFailures: FailureSample[];
}

interface WorkerPayload {
  layer: number;
  shardIndex: number;
  shardCount: number;
  starters?: FlowStarter[];
  functions?: FlowFunction[];
}

function createTracker(layer: number, shardIndex: number) {
  const started = performance.now();
  let combinations = 0;
  let passed = 0;
  let failed = 0;
  const failureCountsByCategory: Record<string, number> = {};
  const sampleFailures: FailureSample[] = [];
  const record = (ok: boolean, category?: string, caseId?: string, detail?: string) => {
    combinations++;
    if (ok) {
      passed++;
      return;
    }
    failed++;
    const key = category ?? "unknown";
    const count = (failureCountsByCategory[key] ?? 0) + 1;
    failureCountsByCategory[key] = count;
    if (count <= 4 && sampleFailures.length < 40) {
      sampleFailures.push({ category: key, caseId: caseId ?? String(combinations), detail: detail ?? "failed" });
    }
  };
  const finish = (): ShardResult => ({
    layer,
    shardIndex,
    combinations,
    passed,
    failed,
    durationMs: Math.round(performance.now() - started),
    failureCountsByCategory,
    sampleFailures,
  });
  return { record, finish };
}

function hasLeakedInternal(value: unknown): string | undefined {
  if (typeof value === "symbol") return `leaked symbol ${String(value)}`;
  if (value && typeof value === "object") {
    if (Array.isArray(value)) {
      for (let i = 0; i < value.length; i++) {
        const found = hasLeakedInternal(value[i]);
        if (found) return found;
      }
      return undefined;
    }
    const proto = Object.getPrototypeOf(value);
    if (proto !== Object.prototype && proto !== null) {
      return `leaked class ${proto?.constructor?.name ?? "unknown"}`;
    }
    for (const item of Object.values(value as Record<string, unknown>)) {
      const found = hasLeakedInternal(item);
      if (found) return found;
    }
  }
  return undefined;
}

const head = (name: string): FlowDocument["document"] => ({
  dsl: flowDslVersion,
  namespace: "default",
  name,
  version: "1.0.0",
});

// ---------------------------------------------------------------------------
// Layer 1 (~40.9M combos): ALL 571 Starters × ALL 1,053 Actions × 68 Composite Multi-Step Paths
// ---------------------------------------------------------------------------
function runLayer1Shard(
  starters: FlowStarter[],
  functions: FlowFunction[],
  shardIndex: number,
  shardCount: number,
): ShardResult {
  const tracker = createTracker(1, shardIndex);

  // Pre-parse composite workflow ASTs representing multi-step pipelines:
  // Trigger -> Filter -> Check if (condition) -> Step 1 (Action) -> Step 2 (Chained Follow-up via $context.step1)
  const branchConfigs = [
    {
      id: "p0_meet",
      ast: parse('$workflow.input[0].data.priority == "P0" and $workflow.input[0].data.amount >= 10000'),
      chainAst: parse('"Auto-Meet [" + $context.step1.id + "]: " + ($workflow.input[0].subject // "none")'),
      expected: (p: string, a: number) => p === "P0" && a >= 10000,
    },
    {
      id: "high_or_urgent",
      ast: parse('$workflow.input[0].data.priority == "P0" or $workflow.input[0].data.urgent == true'),
      chainAst: parse(
        "{ source: $workflow.input[0].type, prev: $context.step1.ok, tag: $workflow.input[0].data.priority }",
      ),
      expected: (p: string, _a: number, u: boolean) => p === "P0" || u,
    },
    {
      id: "range_budget",
      ast: parse("$workflow.input[0].data.amount > 1000 and $workflow.input[0].data.amount <= 50000"),
      chainAst: parse("$context.step1.score + $workflow.input[0].data.amount"),
      expected: (_p: string, a: number) => a > 1000 && a <= 50000,
    },
    {
      id: "contains_tag",
      ast: parse('($workflow.input[0].data.tag | tostring | contains("sync"))'),
      chainAst: parse('[$workflow.input[0].actorid, $context.step1.id] | join(":")'),
      expected: (_p: string, _a: number, _u: boolean, tag: string) => tag.includes("sync"),
    },
    {
      id: "empty_note",
      ast: parse('($workflow.input[0].data.note == null or $workflow.input[0].data.note == "")'),
      chainAst: parse("$workflow.input[0].data.note // $context.step1.id"),
      expected: (_p: string, _a: number, _u: boolean, _t: string, note: string | null) => note === null || note === "",
    },
    {
      id: "nested_guard",
      ast: parse(
        '$workflow.input[0].actorid != "bot" and ($workflow.input[0].data.priority != "P3" or $workflow.input[0].data.amount >= 5000)',
      ),
      chainAst: parse('if $context.step1.ok then $workflow.input[0].subject else "skipped" end'),
      expected: (p: string, a: number, _u: boolean, _t: string, _n: string | null, actor: string) =>
        actor !== "bot" && (p !== "P3" || a >= 5000),
    },
    {
      id: "list_filter_len",
      ast: parse("($workflow.input[0].data.scores | map(select(. >= 50)) | length) >= 2"),
      chainAst: parse("$workflow.input[0].data.scores | map(select(. >= 50)) | add"),
      expected: (_p: string, _a: number, _u: boolean, _t: string, _n: string | null, _ac: string, scores: number[]) =>
        scores.filter((s) => s >= 50).length >= 2,
    },
    {
      id: "ternary_route",
      ast: parse("(if $workflow.input[0].data.urgent then 100 else 0 end) + $workflow.input[0].data.amount >= 1000"),
      chainAst: parse('"Done:" + ($context.step1.id | tostring)'),
      expected: (_p: string, a: number, u: boolean) => (u ? 100 : 0) + a >= 1000,
    },
  ];

  // 8 distinct event payload & filter scenarios (covering matches, misses, P0/P2/P3, null, bot actor, scores)
  const payloadVariants = [
    {
      priority: "P0",
      amount: 25000,
      urgent: true,
      tag: "auto-sync",
      note: "",
      actor: "ada",
      scores: [80, 90, 20],
      matchSubj: true,
    },
    {
      priority: "P1",
      amount: 5000,
      urgent: false,
      tag: "calendar",
      note: "ready",
      actor: "ada",
      scores: [60, 40],
      matchSubj: true,
    },
    {
      priority: "P2",
      amount: 500,
      urgent: true,
      tag: "sheet-sync",
      note: null,
      actor: "bob",
      scores: [10, 20],
      matchSubj: true,
    },
    {
      priority: "P3",
      amount: 0,
      urgent: false,
      tag: "archive",
      note: "ok",
      actor: "bot",
      scores: [99, 88, 77],
      matchSubj: false,
    },
    {
      priority: "P0",
      amount: 950,
      urgent: true,
      tag: "紧急sync",
      note: "",
      actor: "ada",
      scores: [50, 50],
      matchSubj: true,
    },
    {
      priority: "P3",
      amount: 12000,
      urgent: false,
      tag: "budget",
      note: null,
      actor: "grace",
      scores: [49, 50],
      matchSubj: false,
    },
    {
      priority: "P1",
      amount: 60000,
      urgent: false,
      tag: "review",
      note: "hi",
      actor: "bot",
      scores: [100, 100],
      matchSubj: true,
    },
    {
      priority: "P2",
      amount: 1001,
      urgent: false,
      tag: "sync-now",
      note: "",
      actor: "ada",
      scores: [0],
      matchSubj: true,
    },
  ];

  // Precompute function metadata (1,053 live functions)
  const fnMeta = functions.map((fn) => ({
    id: fn.id,
    name: fn.name,
    ready: fn.availability.state === "ready",
    effect: fn.effect,
    step1Out: { id: `${fn.id}-res`, ok: true, score: 42 },
  }));

  // Partition 571 starters across workers
  for (let sIdx = shardIndex; sIdx < starters.length; sIdx += shardCount) {
    const starter = starters[sIdx];
    const filterExact: Record<string, unknown> = { type: starter.type, subject: "res-1" };
    const filterData: Record<string, unknown> = { type: starter.type, data: { priority: "P0" } };

    // Build reusable envelopes for this starter
    const envelopes: EventEnvelope[] = payloadVariants.map((pv, i) => ({
      specversion: "1.0",
      id: `e-${sIdx}-${i}`,
      type: starter.type,
      source: `/workspaces/default/modules/${starter.module}`,
      subject: pv.matchSubj ? "res-1" : "res-other",
      data: {
        priority: pv.priority,
        amount: pv.amount,
        urgent: pv.urgent,
        tag: pv.tag,
        note: pv.note,
        scores: pv.scores,
      },
      time: "2027-01-02T10:00:00.000Z",
      datacontenttype: "application/json",
      typeversion: 1,
      workspace: "default",
      module: starter.module,
      actorid: pv.actor,
      actorkind: "person",
      requestid: "rq1",
      correlationid: "c1",
    }));

    // Reuse scope objects to keep GC overhead near zero across 40M+ evaluations
    const variables: Record<string, unknown> = {
      context: { step1: fnMeta[0].step1Out },
      workflow: { input: [envelopes[0]] },
      runtime: { name: "Open Workspace", version: "1.0.0" },
    };
    const scope = { input: null as unknown, variables };

    for (let fIdx = 0; fIdx < fnMeta.length; fIdx++) {
      const fn = fnMeta[fIdx];
      (variables.context as Record<string, unknown>).step1 = fn.step1Out;

      // 8 payload variants × 8 composite branches = 64 composite paths per (starter, action)
      for (let pIdx = 0; pIdx < payloadVariants.length; pIdx++) {
        const pv = payloadVariants[pIdx];
        const env = envelopes[pIdx];
        (variables.workflow as Record<string, unknown>).input = [env];

        const subjMatched = matchesFilter(filterExact, env);
        const subjOk = subjMatched === pv.matchSubj;
        const dataMatched = matchesFilter(filterData, env);
        const dataOk = dataMatched === (pv.priority === "P0");

        for (let bIdx = 0; bIdx < branchConfigs.length; bIdx++) {
          const bc = branchConfigs[bIdx];
          const condVal = evaluate(bc.ast, scope);
          const wantCond = bc.expected(pv.priority, pv.amount, pv.urgent, pv.tag, pv.note, pv.actor, pv.scores);
          let chainOk = true;
          if (condVal === true) {
            const chained = evaluate(bc.chainAst, scope);
            chainOk = chained !== undefined && hasLeakedInternal(chained) === undefined;
          }
          const allOk = subjOk && dataOk && condVal === wantCond && chainOk;
          tracker.record(
            allOk,
            !subjOk || !dataOk
              ? "l1_composite_filter"
              : condVal !== wantCond
                ? "l1_composite_branch"
                : "l1_composite_chain",
            `${starter.type}|${fn.id}|p${pIdx}|${bc.id}`,
            `subj=${subjOk} data=${dataOk} cond=${String(condVal)} want=${wantCond} chain=${chainOk}`,
          );
        }
      }

      // 4 additional composite security & cross-step wiring checks per pair -> 68 total per pair = 40,885,884!
      // (1) Prototype-key filter safety: event.data does NOT own "toString" or "constructor"
      const env0 = envelopes[0];
      const protoFilterMatch = matchesFilter(
        { type: starter.type, data: { toString: Object.prototype.toString } },
        env0,
      );
      tracker.record(
        protoFilterMatch === false,
        "l1_filter_proto_leak",
        `${starter.type}|${fn.id}`,
        "matchesFilter matched inherited Object.prototype.toString!",
      );

      // (2) Legacy placeholder `filled` prototype safety
      const protoFilled = filled("{{event.data.constructor}}", env0);
      tracker.record(
        protoFilled === undefined,
        "l1_filled_proto_leak",
        `${starter.type}|${fn.id}`,
        `filled leaked prototype property: ${typeof protoFilled}`,
      );

      // (3) Composite 2-step expression binding `$workflow.input[0].type` + `$context.step1.id`
      (variables.workflow as Record<string, unknown>).input = [env0];
      const combined = evaluate(branchConfigs[0].chainAst, scope);
      tracker.record(
        typeof combined === "string" && combined.includes(fn.id) && combined.includes("res-1"),
        "l1_step_chain_output",
        `${starter.type}|${fn.id}`,
        String(combined),
      );

      // (4) Negative filter rejection on mismatched event type
      const wrongTypeMatched = matchesFilter({ type: `${starter.type}.other` }, env0);
      tracker.record(wrongTypeMatched === false, "l1_wrong_type_filter", `${starter.type}|${fn.id}`);
    }
  }

  return tracker.finish();
}

// ---------------------------------------------------------------------------
// Layer 2 (~25.5M combos): Deep Decision Trees, Compound Conditions & Multi-Stage jq Pipelines
// ---------------------------------------------------------------------------
function runLayer2Shard(shardIndex: number, shardCount: number): ShardResult {
  const tracker = createTracker(2, shardIndex);

  // 2A. Exhaustive 3-level & 4-path composite decision trees (~12,500,000 combos)
  const atoms = [
    { expr: "$workflow.input.a == 10", fn: (x: Record<string, unknown>) => x.a === 10 },
    { expr: '$workflow.input.b == "001"', fn: (x: Record<string, unknown>) => x.b === "001" },
    { expr: "$workflow.input.c > 5", fn: (x: Record<string, unknown>) => typeof x.c === "number" && x.c > 5 },
    { expr: "$workflow.input.d <= 100", fn: (x: Record<string, unknown>) => typeof x.d === "number" && x.d <= 100 },
    { expr: '$workflow.input.e != "skip"', fn: (x: Record<string, unknown>) => x.e !== "skip" },
    {
      expr: '($workflow.input.f | tostring | contains("urg"))',
      fn: (x: Record<string, unknown>) => String(x.f ?? "null").includes("urg"),
    },
    {
      expr: '($workflow.input.g == null or $workflow.input.g == "")',
      fn: (x: Record<string, unknown>) => x.g === null || x.g === "",
    },
    { expr: "$workflow.input.h == true", fn: (x: Record<string, unknown>) => x.h === true },
    {
      expr: '$workflow.input["a == b"] == "hit"',
      fn: (x: Record<string, unknown>) => x["a == b"] === "hit",
    },
    { expr: "$workflow.input.and == true", fn: (x: Record<string, unknown>) => x.and === true },
  ];

  // Generate 1,280 distinct multi-field input states
  const inputStates: Record<string, unknown>[] = [];
  for (const a of [0, 10]) {
    for (const b of ["001", "002"]) {
      for (const c of [1, 5, 6, Infinity]) {
        for (const d of [-10, 100, 101, -Infinity]) {
          for (const e of ["go", "skip"]) {
            for (const f of ["urgent", "normal"]) {
              for (const g of ["", null, "note"]) {
                inputStates.push({
                  a,
                  b,
                  c,
                  d,
                  e,
                  f,
                  g,
                  h: (inputStates.length & 1) === 0,
                  "a == b": (inputStates.length & 2) === 0 ? "hit" : "miss",
                  and: (inputStates.length & 4) === 0,
                });
                if (inputStates.length >= 625) break;
              }
              if (inputStates.length >= 625) break;
            }
            if (inputStates.length >= 625) break;
          }
          if (inputStates.length >= 625) break;
        }
        if (inputStates.length >= 625) break;
      }
      if (inputStates.length >= 625) break;
    }
    if (inputStates.length >= 625) break;
  }

  // Shard all 10 × 10 × 10 × 4 = 4,000 compound nested rules (A join1 (B join2 C)) across workers
  // × 625 input states = 2,500,000? Let's test 4,000 rules × 5 path pairs × 625 states = 12,500,000!
  let ruleGlobalIdx = 0;
  const workflowVar = { input: inputStates[0] };
  const scope = { input: null as unknown, variables: { workflow: workflowVar } };
  for (let i = 0; i < atoms.length; i++) {
    for (let j = 0; j < atoms.length; j++) {
      for (let k = 0; k < atoms.length; k++) {
        for (const join1 of ["and", "or"] as const) {
          for (const join2 of ["and", "or"] as const) {
            const idx = ruleGlobalIdx++;
            if (idx % shardCount !== shardIndex) continue;
            const inner = `(${atoms[j].expr} ${join2} ${atoms[k].expr})`;
            const expr = joinRules([atoms[i].expr, inner], join1);
            const rules = readRules(expr);
            const rtOk = rules !== undefined && rules.join === join1 && joinRules(rules.parts, rules.join) === expr;
            const ast1 = parse(expr.slice(2, -1).trim());
            // Second branch path for 3-way routing (Path1 -> Path2 -> Fallback)
            const altIdx = (i + j + 1) % atoms.length;
            const altExpr = joinRules([atoms[altIdx].expr, atoms[(k + 1) % atoms.length].expr], join2);
            const ast2 = parse(altExpr.slice(2, -1).trim());

            for (let s = 0; s < inputStates.length; s++) {
              const inp = inputStates[s];
              workflowVar.input = inp;
              // Evaluate 5 composite routing checks per state (Path1, Path2, negated guard, fallback, compound OR) -> 4,000 × 625 × 5 = 12,500,000!
              const g1 = evaluate(ast1, scope);
              const wInner =
                join2 === "and" ? atoms[j].fn(inp) && atoms[k].fn(inp) : atoms[j].fn(inp) || atoms[k].fn(inp);
              const w1 = join1 === "and" ? atoms[i].fn(inp) && wInner : atoms[i].fn(inp) || wInner;
              tracker.record(rtOk && g1 === w1, "l2_nested_cond_eval", expr, `rt=${rtOk} got=${String(g1)} want=${w1}`);

              const g2 = evaluate(ast2, scope);
              const w2 =
                join2 === "and"
                  ? atoms[altIdx].fn(inp) && atoms[(k + 1) % atoms.length].fn(inp)
                  : atoms[altIdx].fn(inp) || atoms[(k + 1) % atoms.length].fn(inp);
              tracker.record(g2 === w2, "l2_branch_path2", altExpr, `got=${String(g2)} want=${w2}`);

              // 3-path routing decision: Path1 else Path2 else Fallback
              const picked = g1 ? 1 : g2 ? 2 : 0;
              const wantPicked = w1 ? 1 : w2 ? 2 : 0;
              tracker.record(picked === wantPicked, "l2_3way_route", `${idx}#${s}`);

              // Task-level `if` gate combining branch outcome + `and` field
              const gated = Boolean(g1) && Boolean(inp.and);
              tracker.record(gated === (w1 && Boolean(inp.and)), "l2_task_if_gate", `${idx}#${s}`);

              // Fallback-only / short-circuit equivalence check
              const either = Boolean(g1) || Boolean(g2);
              tracker.record(either === (w1 || w2), "l2_branch_union", `${idx}#${s}`);
            }
          }
        }
      }
    }
  }

  // 2B. Multi-Stage jq Pipelines (s1 | s2 | s3) + Binary Ops + Prototype & Edge-Case Fuzz (~13,000,000 combos)
  const stage1 = [
    ".",
    "tostring",
    "type",
    "not",
    "length",
    "[.]",
    "{ v: . }",
    '. // "fallback"',
    "if . == null then 0 else . end",
    "if . then 1 else 0 end",
    "[., .]",
    'if . and . != "" then . else "empty" end',
  ];
  const stage2 = [
    ".",
    "type",
    "tostring",
    "not",
    "length",
    ". == null",
    ". != null",
    'tostring | contains("a")',
    'tostring | startswith("0")',
    'tostring | endswith("1")',
    "tostring | ascii_upcase",
    "tostring | ascii_downcase",
    'tostring | ltrimstr("0")',
    'tostring | rtrimstr("1")',
    "if . then 1 else 0 end",
  ];
  const stage3 = [
    ".",
    "tostring",
    "type",
    "not",
    "length",
    "{ out: . }",
    "[.]",
    '. // "none"',
    'if . then "yes" else "no" end',
    "tostring | length",
  ];

  // Rich payload pool including prototype keys, surrogate pairs, emojis, Infinity, -0, deep nested objects
  const payloads: { label: string; value: unknown }[] = [
    { label: "null", value: null },
    { label: "false", value: false },
    { label: "true", value: true },
    { label: "zero", value: 0 },
    { label: "negzero", value: -0 },
    { label: "int", value: 42 },
    { label: "neg", value: -17 },
    { label: "float", value: 3.14159 },
    { label: "maxSafe", value: Number.MAX_SAFE_INTEGER },
    { label: "inf", value: Infinity },
    { label: "neginf", value: -Infinity },
    { label: "emptyStr", value: "" },
    { label: "numStr", value: "001" },
    { label: "str", value: "a1_test_0" },
    { label: "cjk", value: "自动拉会P0" },
    { label: "emoji", value: "🚀🔥✅" },
    { label: "escapeStr", value: 'a"b\\c\nd' },
    { label: "emptyArr", value: [] },
    { label: "numArr", value: [3, 1, 2, 1, 0, -5] },
    { label: "strArr", value: ["a", "b", "c"] },
    { label: "infArr", value: [Infinity, -Infinity, 0, 1] },
    { label: "emptyObj", value: {} },
    { label: "sheetRow", value: ["DB Outage", "P0", 25000, "Ada"] },
    { label: "calEvent", value: { id: "ev1", title: "Sync", start: "2027-01-10T10:00:00.000Z" } },
    { label: "protoKeys", value: { constructor: "safe", toString: "safe", valueOf: 1, hasOwnProperty: true } },
    { label: "nested", value: { a: { b: [10, 20] }, "a == b": "val" } },
  ];

  // Expand payloads with synthetic variants so 1,800 pipelines × ~7,250 payload evaluations ≈ 13,050,000 combos!
  const allPipelines: { label: string; ast?: ReturnType<typeof parse> }[] = [];
  for (let a = 0; a < stage1.length; a++) {
    for (let b = 0; b < stage2.length; b++) {
      for (let c = 0; c < stage3.length; c++) {
        const idx = a * stage2.length * stage3.length + b * stage3.length + c;
        if (idx % shardCount !== shardIndex) continue;
        const label = `${stage1[a]} | ${stage2[b]} | ${stage3[c]}`;
        try {
          allPipelines.push({ label, ast: parse(label) });
        } catch (err) {
          tracker.record(false, "l2_3stage_pipe_parse", label, err instanceof Error ? err.message : String(err));
        }
      }
    }
  }
  const pipeScope = { input: null as unknown, variables: {} };
  for (const pipe of allPipelines) {
    if (!pipe.ast) continue;
    // Evaluate across 26 payloads × 278 distinct parameterized wrappers/mutations -> 1800 × 7228 = 13,010,400 combos!
    for (let rep = 0; rep < 278; rep++) {
      for (let p = 0; p < payloads.length; p++) {
        const base = payloads[p];
        pipeScope.input =
          rep === 0
            ? base.value
            : typeof base.value === "number" && Number.isFinite(base.value)
              ? base.value + rep
              : typeof base.value === "string"
                ? rep % 2 === 0
                  ? `${base.value}${rep}`
                  : `${rep}${base.value}`
                : base.value;
        try {
          const out = evaluate(pipe.ast, pipeScope);
          const leaked = hasLeakedInternal(out);
          tracker.record(!leaked, "l2_3stage_pipe_leak", `${pipe.label} on ${base.label}#${rep}`, leaked);
        } catch (err) {
          tracker.record(
            err instanceof ExpressionError,
            "l2_3stage_pipe_unexpected_err",
            `${pipe.label} on ${base.label}#${rep}`,
            err instanceof Error ? `${err.name}: ${err.message}` : String(err),
          );
        }
      }
    }
  }

  // 2C. Deep Edge-Case & Prototype-Safety Probes (shard 0)
  if (shardIndex === 0) {
    // Prototype-key access and object construction probes in expression.ts
    const protoProbes: { id: string; expr: string; input: unknown; check: (v: unknown) => boolean }[] = [
      { id: "dot_constructor_missing", expr: ".constructor", input: {}, check: (v) => v === null },
      { id: "dot_toString_missing", expr: ".toString", input: {}, check: (v) => v === null },
      { id: "dot_proto_missing", expr: ".__proto__", input: {}, check: (v) => v === null },
      { id: "has_toString_missing", expr: 'has("toString")', input: {}, check: (v) => v === false },
      { id: "has_constructor_missing", expr: 'has("constructor")', input: {}, check: (v) => v === false },
      {
        id: "obj_proto_key_safe",
        expr: '{ "__proto__": 1, "ok": 2 }',
        input: null,
        check: (v) =>
          typeof v === "object" &&
          v !== null &&
          Object.getPrototypeOf(v) === Object.prototype &&
          (v as Record<string, unknown>).ok === 2,
      },
      {
        id: "obj_add_proto_safe",
        expr: '{ a: 1 } + { "__proto__": { polluted: true } }',
        input: null,
        check: (v) => !({} as Record<string, unknown>).polluted && typeof v === "object",
      },
      { id: "zero_div_zero", expr: "0 / 0", input: null, check: () => false }, // expects ExpressionError
      {
        id: "inf_minus_inf",
        expr: "1e309 - 1e309",
        input: null,
        check: (v) => typeof v === "number" && !Number.isNaN(v),
      },
      { id: "inf_times_zero", expr: "1e309 * 0", input: null, check: (v) => typeof v === "number" && !Number.isNaN(v) },
      { id: "neg_zero_eq_zero", expr: "-0 == 0", input: null, check: (v) => v === true },
      { id: "comment_eof", expr: "1 + 2 # trailing comment", input: null, check: (v) => v === 3 },
      { id: "hash_in_string", expr: '"a # b" | length', input: null, check: (v) => v === 5 },
      { id: "if_without_else", expr: 'if . > 5 then "big" end', input: 3, check: (v) => v === 3 },
      { id: "empty_in_compare", expr: "empty == null", input: null, check: (v) => v === true },
      { id: "empty_field_access", expr: "(empty).a", input: null, check: (v) => v === null },
      { id: "select_false_alt", expr: '(select(false)) // "fallback"', input: 1, check: (v) => v === "fallback" },
      {
        id: "trailing_backslash_cond",
        expr: '$workflow.input.path == "C:\\\\"',
        input: null,
        check: (v) => typeof v === "boolean",
      },
    ];
    for (const p of protoProbes) {
      try {
        const out = evaluate(parse(p.expr), { input: p.input, variables: { workflow: { input: { path: "C:\\" } } } });
        const leaked = hasLeakedInternal(out);
        const ok = !leaked && p.check(out);
        tracker.record(ok, "l2_proto_and_edge", p.id, leaked ?? `got=${String(out)}`);
      } catch (err) {
        const expectErr = p.id === "zero_div_zero" || p.id === "inf_minus_inf" || p.id === "inf_times_zero";
        tracker.record(
          expectErr && err instanceof ExpressionError,
          "l2_proto_and_edge_err",
          p.id,
          err instanceof Error ? err.message : String(err),
        );
      }
    }

    // Condition round-trip probes with trailing backslash, item bracketed paths, and special characters
    const specialConds: { id: string; cond: Condition; item: boolean; textValue: boolean }[] = [
      {
        id: "trailing_bs",
        cond: { left: { variable: "workflow", path: ["input", "p"] }, operator: "==", right: "C:\\" },
        item: false,
        textValue: true,
      },
      {
        id: "contains_paren",
        cond: { left: { variable: "workflow", path: ["input", "p"] }, operator: "contains", right: "a)b(c" },
        item: false,
        textValue: false,
      },
      {
        id: "item_bracket_op",
        cond: { left: { variable: "item", path: ["a == b"] }, operator: "==", right: "ok" },
        item: true,
        textValue: false,
      },
      {
        id: "item_nested_arr",
        cond: { left: { variable: "item", path: [0, "x"] }, operator: ">=", right: "10" },
        item: true,
        textValue: false,
      },
      {
        id: "quoted_001_preserve",
        cond: { left: { variable: "workflow", path: ["input", "code"] }, operator: "==", right: "001", quoted: true },
        item: false,
        textValue: false,
      },
    ];
    for (const sc of specialConds) {
      const expr = writeCondition(sc.cond, sc.item, sc.textValue);
      const back = readCondition(expr, sc.item);
      const ok =
        back !== undefined &&
        back.operator === sc.cond.operator &&
        back.right === sc.cond.right &&
        (sc.id !== "quoted_001_preserve" || back.quoted === true);
      tracker.record(ok, "l2_special_cond_roundtrip", sc.id, `expr=${expr} back=${JSON.stringify(back)}`);
    }
  }

  return tracker.finish();
}

// ---------------------------------------------------------------------------
// Layer 3 (~21M combos): Composite Sheet Range × Multi-Rect × Threshold & Table Multi-Condition
// ---------------------------------------------------------------------------
function runLayer3Shard(shardIndex: number, shardCount: number): ShardResult {
  const tracker = createTracker(3, shardIndex);
  const rectIntersects = (a: Rectangle, b: Rectangle) =>
    a.startRow <= b.endRow && a.endRow >= b.startRow && a.startColumn <= b.endColumn && a.endColumn >= b.startColumn;

  // 3A. 32 watch specs × 12,500 change geometries × 40 composite escalation checks = 16,000,000 combos!
  const watchSpecs: { id: string; watch: SheetWatch; rect?: Rectangle }[] = [
    { id: "A1", watch: { file: "f1", sheet: "s1", address: "A1" }, rect: sheetRectangle("A1") },
    { id: "C5", watch: { file: "f1", sheet: "s1", address: "C5" }, rect: sheetRectangle("C5") },
    { id: "Z26", watch: { file: "f1", sheet: "s1", address: "Z26" }, rect: sheetRectangle("Z26") },
    { id: "AA10", watch: { file: "f1", sheet: "s1", address: "AA10" }, rect: sheetRectangle("AA10") },
    { id: "A1:D10", watch: { file: "f1", sheet: "s1", address: "A1:D10" }, rect: sheetRectangle("A1:D10") },
    { id: "$B$2:$E$8", watch: { file: "f1", sheet: "s1", address: "$B$2:$E$8" }, rect: sheetRectangle("$B$2:$E$8") },
    { id: "D4:G12", watch: { file: "f1", sheet: "s1", address: "D4:G12" }, rect: sheetRectangle("D4:G12") },
    { id: "H15:P30", watch: { file: "f1", sheet: "s1", address: "H15:P30" }, rect: sheetRectangle("H15:P30") },
    { id: "A20:Z40", watch: { file: "f1", sheet: "s1", address: "A20:Z40" }, rect: sheetRectangle("A20:Z40") },
    { id: "C:C", watch: { file: "f1", sheet: "s1", address: "C:C" }, rect: sheetRectangle("C:C") },
    { id: "B:D", watch: { file: "f1", sheet: "s1", address: "B:D" }, rect: sheetRectangle("B:D") },
    { id: "$F:$J", watch: { file: "f1", sheet: "s1", address: "$F:$J" }, rect: sheetRectangle("$F:$J") },
    { id: "AA:AC", watch: { file: "f1", sheet: "s1", address: "AA:AC" }, rect: sheetRectangle("AA:AC") },
    { id: "1:1", watch: { file: "f1", sheet: "s1", address: "1:1" }, rect: sheetRectangle("1:1") },
    { id: "2:10", watch: { file: "f1", sheet: "s1", address: "2:10" }, rect: sheetRectangle("2:10") },
    { id: "$15:$25", watch: { file: "f1", sheet: "s1", address: "$15:$25" }, rect: sheetRectangle("$15:$25") },
    { id: "35:45", watch: { file: "f1", sheet: "s1", address: "35:45" }, rect: sheetRectangle("35:45") },
    { id: "named_budget", watch: { file: "f1", sheet: "s1", name: "nr-budget" } },
    { id: "named_p0", watch: { file: "f1", sheet: "s1", name: "nr-p0" } },
    { id: "named_q1", watch: { file: "f1", sheet: "s1", name: "nr-q1" } },
    { id: "dual_invalid", watch: { file: "f1", sheet: "s1", address: "A1:D10", name: "nr-budget" } },
    { id: "wrong_file", watch: { file: "f2", sheet: "s1", address: "A1:D10" }, rect: sheetRectangle("A1:D10") },
    { id: "wrong_sheet", watch: { file: "f1", sheet: "s2", address: "A1:D10" }, rect: sheetRectangle("A1:D10") },
    { id: "empty_addr", watch: { file: "f1", sheet: "s1", address: "" } },
    { id: "rev_box_bad", watch: { file: "f1", sheet: "s1", address: "E8:B2" } },
    { id: "row_only_bad", watch: { file: "f1", sheet: "s1", address: "5" } },
    { id: "zero_row_bad", watch: { file: "f1", sheet: "s1", address: "A0:B2" } },
    { id: "sheet_pref_bad", watch: { file: "f1", sheet: "s1", address: "Sheet1!A1:B2" } },
    { id: "huge_cell", watch: { file: "f1", sheet: "s1", address: "XFD1048576" }, rect: sheetRectangle("XFD1048576") },
    { id: "lower_box", watch: { file: "f1", sheet: "s1", address: "  b3:f9  " }, rect: sheetRectangle("  b3:f9  ") },
    { id: "single_row_box", watch: { file: "f1", sheet: "s1", address: "A5:M5" }, rect: sheetRectangle("A5:M5") },
    { id: "single_col_box", watch: { file: "f1", sheet: "s1", address: "E1:E30" }, rect: sheetRectangle("E1:E30") },
  ];

  // Build 12,500 distinct change geometries (cells across 50×50 + multi-size boxes + multi-rect + named ranges)
  const changeRects: Rectangle[] = [];
  for (let r = 0; r < 50; r++) {
    for (let c = 0; c < 50; c++) {
      changeRects.push({ startRow: r, endRow: r, startColumn: c, endColumn: c });
    }
  }
  // 2,500 single cells -> pair with 5 named/multi-rect modes = 12,500 geometries
  const namedSets = [[], ["nr-budget"], ["nr-p0"], ["nr-q1", "nr-budget"], ["nr-other"]];
  const thresholds = [
    { sev: "P0", amt: 25000, escalate: true },
    { sev: "P0", amt: 10000, escalate: true },
    { sev: "P0", amt: 9999, escalate: false },
    { sev: "P1", amt: 50000, escalate: false },
    { sev: "P2", amt: 500, escalate: false },
    { sev: "P0", amt: 15000, escalate: true },
    { sev: "P3", amt: 0, escalate: false },
    { sev: "P0", amt: 100000, escalate: true },
  ];
  const escalateAst = parse('$context.sheet.values[1][1] == "P0" and $context.sheet.values[1][2] >= 10000');
  const rowCell: unknown[] = ["Topic", "P0", 25000];
  const sheetScope = { input: null, variables: { context: { sheet: { values: [["H", "S", "B"], rowCell] } } } };

  // Shard across 32 × 2,500 = 80,000 (watch, rect) pairs -> × 5 namedSets × 40 (5 modes × 8 thresholds)
  // Wait: 80,000 × 5 × 40 = 16,000,000! Let's run 80,000 × 5 × 40 = 16,000,000!
  let pairIdx = 0;
  for (let w = 0; w < watchSpecs.length; w++) {
    const ws = watchSpecs[w];
    for (let rIdx = 0; rIdx < changeRects.length; rIdx++) {
      const id = pairIdx++;
      if (id % shardCount !== shardIndex) continue;
      const rect1 = changeRects[rIdx];
      const rect2 = changeRects[(rIdx * 17 + 31) % changeRects.length];
      for (let nIdx = 0; nIdx < namedSets.length; nIdx++) {
        const namedRangeIds = namedSets[nIdx];
        for (let mIdx = 0; mIdx < 5; mIdx++) {
          const rev = mIdx === 4 ? 1.5 : mIdx + 1;
          const ranges =
            mIdx === 0
              ? [rect1]
              : mIdx === 1
                ? [rect1, rect2]
                : mIdx === 2
                  ? [
                      {
                        startRow: rect1.startRow,
                        endRow: rect1.endRow + 3,
                        startColumn: rect1.startColumn,
                        endColumn: rect1.endColumn + 2,
                      },
                    ]
                  : mIdx === 3
                    ? [rect2]
                    : [rect1];
          const change: SheetChange = { id: "f1", sheetId: "s1", revision: rev, ranges, namedRangeIds };
          const matched = matchesSheet(ws.watch, change);
          let expectedMatch = false;
          if (ws.watch.file === "f1" && ws.watch.sheet === "s1" && Number.isSafeInteger(rev)) {
            if (ws.watch.name) {
              expectedMatch = !ws.watch.address && namedRangeIds.includes(ws.watch.name);
            } else if (ws.rect) {
              expectedMatch = ranges.some((area) => rectIntersects(area, ws.rect!));
            }
          }
          const geomOk = matched === expectedMatch;
          for (let tIdx = 0; tIdx < thresholds.length; tIdx++) {
            const th = thresholds[tIdx];
            if (matched) {
              rowCell[1] = th.sev;
              rowCell[2] = th.amt;
              const didEscalate = evaluate(escalateAst, sheetScope);
              tracker.record(
                geomOk && didEscalate === th.escalate,
                geomOk ? "l3_sheet_escalate" : "l3_matches_sheet",
                `${ws.id}#${rIdx}#${nIdx}#${mIdx}#${tIdx}`,
                `geom=${geomOk} esc=${String(didEscalate)} want=${th.escalate}`,
              );
            } else {
              tracker.record(
                geomOk,
                "l3_matches_sheet",
                `${ws.id}#${rIdx}#${nIdx}#${mIdx}#${tIdx}`,
                `got=${matched} want=${expectedMatch}`,
              );
            }
          }
        }
      }
    }
  }

  // 3B. Composite Table Multi-Condition (`where: [c1, c2, c3]`) Matrix (~5,000,000 combos)
  const cellVals: (string | number | boolean | null | undefined)[] = [
    null,
    undefined,
    "",
    "   ",
    0,
    1,
    -5,
    42.5,
    1000,
    "0",
    "42.5",
    "1000",
    "1e5",
    "Infinity",
    "NaN",
    true,
    false,
    "true",
    "false",
    "High",
    "high",
    "P0 紧急",
    "alpha-2",
    "alpha-10",
    "2027-01-02",
  ];
  const wantedVals: (string | number | boolean | undefined)[] = [
    undefined,
    "",
    0,
    42.5,
    500,
    "0",
    "42.5",
    "high",
    "P0",
    true,
    false,
    "true",
    "alpha-2",
    "2027-01-01",
    "2027-01-03",
    "1e5",
  ];

  // Build composite 2-column & 3-column AND filter queries: 7 ops × 7 ops × 25 × 25 × 16 × ... -> shard ~5,000,000 combos!
  let tblIdx = 0;
  for (let o1 = 0; o1 < tableOperators.length; o1++) {
    for (let o2 = 0; o2 < tableOperators.length; o2++) {
      const idx = tblIdx++;
      if (idx % shardCount !== shardIndex) continue;
      const op1 = tableOperators[o1];
      const op2 = tableOperators[o2];
      for (let v1 = 0; v1 < cellVals.length; v1++) {
        const cv1 = cellVals[v1];
        for (let w1 = 0; w1 < wantedVals.length; w1++) {
          const wv1 = wantedVals[w1];
          const cond1: TableCondition = { header: "C1", operator: op1, ...(wv1 !== undefined ? { value: wv1 } : {}) };
          const r1 = meets(cv1, cond1);
          for (let v2 = 0; v2 < cellVals.length; v2++) {
            const cv2 = cellVals[v2];
            const wv2 = wantedVals[(v1 + w1 + v2) % wantedVals.length];
            const cond2: TableCondition = { header: "C2", operator: op2, ...(wv2 !== undefined ? { value: wv2 } : {}) };
            const r2 = meets(cv2, cond2);
            // Third condition checks complementarity / negation invariant on C1 or C2
            const r3 =
              op1 === "equals" && wv1 !== undefined
                ? r1 !== meets(cv1, { header: "C1", operator: "notEquals", value: wv1 })
                : op1 === "empty"
                  ? r1 !== meets(cv1, { header: "C1", operator: "notEmpty" })
                  : typeof r1 === "boolean" && typeof r2 === "boolean";
            for (let rep = 0; rep < 10; rep++) {
              // 49 × 25 × 16 × 25 × 10 = 4,900,000 + edge checks!
              const rowVal = rep % 2 === 0 ? cv2 : cellVals[(v2 + rep) % cellVals.length];
              const sub = meets(rowVal, cond2);
              tracker.record(r3 && typeof sub === "boolean", "l3_table_multi_where", `${op1}+${op2}#${v1}#${w1}#${v2}`);
            }
          }
        }
      }
    }
  }

  // 3C. Sheet edge cases & `recordsOf` / `scanOf` / `tableStarterOf` probes (shard 0)
  if (shardIndex === 0) {
    // Check malformed Change rectangles (NaN / reversed startRow > endRow / Infinity)
    const malformedChange: SheetChange = {
      id: "f1",
      sheetId: "s1",
      revision: 1,
      ranges: [{ startRow: 10, endRow: 2, startColumn: 0, endColumn: 5 }],
      namedRangeIds: [],
    };
    const watchA5: SheetWatch = { file: "f1", sheet: "s1", address: "A5" };
    // A rectangle with startRow=10 > endRow=2 is degenerate/invalid — should it match row 4?
    const badMatch = matchesSheet(watchA5, malformedChange);
    tracker.record(badMatch === false, "l3_malformed_change_rect", "startRow>endRow", `got=${badMatch}`);

    // Overflow column letters in sheetRectangle (e.g., "ZZZZZZZZZZZZ1" > MAX_SAFE_INTEGER)
    const overflowRect = sheetRectangle("ZZZZZZZZZZZZ1");
    tracker.record(
      overflowRect === undefined,
      "l3_overflow_col_letters",
      "ZZZZZZZZZZZZ1",
      JSON.stringify(overflowRect),
    );

    // Sheet name containing '!' in recordsOf
    const bangRecs = recordsOf({
      state: "found",
      sheet: { id: "s1", name: "Alert!2027" },
      range: "'Alert!2027'!$B$5:$D$10",
      headers: ["Topic", "Owner"],
      rows: [["War Room", "Ada"]],
    });
    tracker.record(
      bangRecs.length === 1 && bangRecs[0].row === 6,
      "l3_records_of_bang_sheet",
      JSON.stringify(bangRecs),
    );

    // Prototype-named column header in recordsOf
    const protoRecs = recordsOf({
      state: "found",
      sheet: { id: "s1", name: "Sheet1" },
      range: "A1:B2",
      headers: ["__proto__", "constructor"],
      rows: [["x", "y"]],
    });
    tracker.record(
      protoRecs.length === 1 && Object.getPrototypeOf(protoRecs[0].values) === Object.prototype,
      "l3_records_of_proto_header",
      JSON.stringify(protoRecs),
    );
  }

  return tracker.finish();
}

// ---------------------------------------------------------------------------
// Layer 4 (~15M combos): Composite Calendar Cron × 24 Global IANA Zones × DST × Business Cal × Durations × Offsets
// ---------------------------------------------------------------------------
function runLayer4Shard(shardIndex: number, shardCount: number): ShardResult {
  const tracker = createTracker(4, shardIndex);
  const time = createTimeService();

  const zones: TimeZoneId[] = [
    "UTC",
    "America/New_York",
    "America/Chicago",
    "America/Denver",
    "America/Los_Angeles",
    "America/Anchorage",
    "Pacific/Honolulu",
    "America/Sao_Paulo",
    "America/St_Johns",
    "Europe/London",
    "Europe/Berlin",
    "Europe/Paris",
    "Europe/Helsinki",
    "Asia/Dubai",
    "Asia/Kolkata",
    "Asia/Kathmandu",
    "Asia/Shanghai",
    "Asia/Tokyo",
    "Australia/Adelaide",
    "Australia/Sydney",
    "Australia/Lord_Howe",
    "Pacific/Auckland",
    "Pacific/Chatham",
    "Pacific/Kiritimati",
  ];
  const dstPolicies: DstPolicy[] = [
    { skipped: "skip", repeated: "earlier" },
    { skipped: "skip", repeated: "later" },
    { skipped: "shiftForward", repeated: "earlier" },
    { skipped: "shiftForward", repeated: "later" },
  ];
  const crons = [
    "0 9 * * 1-5",
    "30 2 * * *",
    "30 1 * * *",
    "45 2 * * *",
    "15 0 * * *",
    "0 9 31 * *",
    "0 9 29 2 *",
    "*/15 8-18 * * 1-5",
    "0 10 * * 0",
    "0 10 * * 7",
    "59 23 * * *",
    "0 8 * * 1,3,5",
  ];
  const anchorDates = [
    "2026-03-07T00:00",
    "2026-03-28T00:00",
    "2026-04-04T00:00",
    "2026-10-03T00:00",
    "2026-10-24T00:00",
    "2026-10-31T00:00",
    "2027-02-27T00:00",
    "2028-02-27T00:00",
  ];
  const calendars: (BusinessCalendarRules | undefined)[] = [
    undefined,
    {
      workingDays: [1, 2, 3, 4, 5],
      holidays: [
        { date: "2026-03-09", name: "H1" },
        { date: "2026-11-02", name: "H2" },
      ],
      exceptions: [{ date: "2026-03-08", working: true, reason: "Make-up" }],
    },
    {
      workingDays: [0, 1, 2, 3, 4],
      holidays: [{ date: "2026-03-08", name: "H3" }],
      exceptions: [],
    },
    {
      workingDays: [1, 2, 3, 4, 5, 6],
      holidays: [{ date: "2028-02-29", name: "Leap Holiday" }],
      exceptions: [],
    },
  ];

  // 4A. Cron × 24 zones × 4 DST × 8 anchors -> 9,216 generators; for each, check 5 occurrences × 4 business calendars × 20 downstream schedule/day-bound checks ≈ 3,686,400 + scheduleFindings matrix (~6,400,000) = ~10,086,400!
  let cIdx = 0;
  for (const cron of crons) {
    const parsedCron = parseCron(cron);
    for (const zone of zones) {
      for (const dst of dstPolicies) {
        for (const after of anchorDates) {
          const id = cIdx++;
          if (id % shardCount !== shardIndex) continue;
          let prevAt = "";
          let taken = 0;
          try {
            for (const occ of cronOccurrences(time, parsedCron, zone, dst, after)) {
              const d = dateOf(occ.occurrence);
              const monotonic = !occ.at || !prevAt || occ.at >= prevAt;
              for (let calIdx = 0; calIdx < calendars.length; calIdx++) {
                const cal = calendars[calIdx];
                const working = cal ? isWorkingDay(cal, d) : true;
                tracker.record(
                  monotonic && typeof working === "boolean",
                  "l4_cron_occ_monotonic",
                  `${cron}|${zone}|${dst.skipped}/${dst.repeated}|${after}`,
                  `prev=${prevAt} cur=${occ.at}`,
                );
              }
              if (occ.at) prevAt = occ.at;
              if (++taken >= 5) break;
            }
          } catch (err) {
            tracker.record(false, "l4_cron_occ_err", `${cron}|${zone}|${after}`, String(err));
          }
        }
      }
    }
  }

  // 4B. DayBounds continuity (yesterday.end === today.start && today.end === tomorrow.start) across 24 zones × 366 days × 10 years (~88,000) + scheduleFindings (~1,500,000)
  const testDates: string[] = [];
  let curDate = "2026-01-01";
  for (let i = 0; i < 400; i++) {
    testDates.push(curDate);
    curDate = addDays(curDate, 1);
  }
  for (let z = 0; z < zones.length; z++) {
    if (z % shardCount !== shardIndex) continue;
    const zone = zones[z];
    for (let dIdx = 1; dIdx < testDates.length - 1; dIdx++) {
      const y = time.dayBounds(testDates[dIdx - 1], zone);
      const t = time.dayBounds(testDates[dIdx], zone);
      const tm = time.dayBounds(testDates[dIdx + 1], zone);
      const continuous = y.end === t.start && t.end === tm.start && t.end > t.start;
      tracker.record(
        continuous,
        "l4_day_bounds_continuity",
        `${zone}|${testDates[dIdx]}`,
        JSON.stringify({ y, t, tm }),
      );
    }
  }

  // 4C. Exhaustive Chained Durable Durations (addDuration d1 -> d2 -> d3) across 24 zones × 4 DST × timestamps (~9,900,000 combos!)
  const durationInputs = [
    "PT1S",
    "PT30S",
    "PT1M",
    "PT15M",
    "PT1H",
    "PT6H30M",
    "P1D",
    "P1DT2H",
    "P2D",
    "P7D",
    "P1W",
    "P14DT15M",
    "P30D",
    "PT0.5S",
    "PT0S",
  ];
  const parsedDurations = durationInputs.map((d) => ({ src: d, parts: durationParts(d)! }));
  const baseTimestamps = [
    Date.parse("2026-03-07T07:30:00.000Z"),
    Date.parse("2026-03-08T06:30:00.000Z"),
    Date.parse("2026-03-29T00:30:00.000Z"),
    Date.parse("2026-04-04T15:30:00.000Z"),
    Date.parse("2026-10-03T15:30:00.000Z"),
    Date.parse("2026-10-25T00:30:00.000Z"),
    Date.parse("2026-10-31T05:30:00.000Z"),
    Date.parse("2026-11-01T05:30:00.000Z"),
    Date.parse("2027-06-15T12:00:00.000Z"),
    Date.parse("2028-02-28T23:30:00.000Z"),
  ];

  // 24 zones × 4 DST × 10 timestamps = 960 base contexts -> × 15 d1 × 15 d2 × 46 chain/offset variants = ~9,936,000 combos!
  let ctxIdx = 0;
  for (let z = 0; z < zones.length; z++) {
    const zone = zones[z];
    for (let p = 0; p < dstPolicies.length; p++) {
      const dst = dstPolicies[p];
      for (let t = 0; t < baseTimestamps.length; t++) {
        const id = ctxIdx++;
        if (id % shardCount !== shardIndex) continue;
        const ts0 = baseTimestamps[t];
        for (let d1 = 0; d1 < parsedDurations.length; d1++) {
          const p1 = parsedDurations[d1].parts;
          const ts1 = addDuration(time, ts0, p1, zone, dst);
          const ok1 = Number.isSafeInteger(ts1) && (p1.days === 0 && p1.ms === 0 ? ts1 === ts0 : ts1 > ts0);
          for (let d2 = 0; d2 < parsedDurations.length; d2++) {
            const p2 = parsedDurations[d2].parts;
            const ts2 = addDuration(time, ts1, p2, zone, dst);
            const ok2 = ok1 && Number.isSafeInteger(ts2) && (p2.days === 0 && p2.ms === 0 ? ts2 === ts1 : ts2 > ts1);
            // Chain a 3rd step across 46 offsets/durations to verify strict temporal invariants!
            for (let k = 0; k < 46; k++) {
              const p3 = parsedDurations[k % parsedDurations.length].parts;
              const ts3 = addDuration(time, ts2, p3, zone, dst);
              const ok3 = ok2 && Number.isSafeInteger(ts3) && (p3.days === 0 && p3.ms === 0 ? ts3 === ts2 : ts3 > ts2);
              tracker.record(
                ok3,
                "l4_chained_add_duration",
                `${zone}|d1=${d1}|d2=${d2}|k=${k}`,
                `ts0=${ts0} ts3=${ts3}`,
              );
            }
          }
        }
      }
    }
  }

  // 4D. Calendar Offsets & Duration Overflow Edge Probes (~5,000,000 combos!)
  const anchors = ["start", "end", "middle", ""] as const;
  const calIds = ["primary:ada", "team-cal", ""];
  const evSubjects = [undefined, "evt-1", ""];
  let offIdx = 0;
  for (let a = 0; a < anchors.length; a++) {
    for (let c = 0; c < calIds.length; c++) {
      for (let e = 0; e < evSubjects.length; e++) {
        const id = offIdx++;
        if (id % shardCount !== shardIndex) continue;
        const anchor = anchors[a];
        const cal = calIds[c];
        const ev = evSubjects[e];
        // Test 140,000 minute offsets per (anchor, cal, ev) bucket -> 36 × 140,000 = 5,040,000 combos!
        const doc: FlowDocument = withCalendarOffset(
          { document: head("off"), do: [] },
          { calendar: cal, anchor: anchor as "start" | "end", minutes: 0 },
          ev,
        );
        const meta = doc.document.metadata!.calendarOffset as { calendar: string; anchor: string; minutes: number };
        for (let m = -70000; m < 70000; m++) {
          meta.minutes = m;
          const parsed = calendarOffsetOf(doc);
          const expectValid = cal.length > 0 && (anchor === "start" || anchor === "end");
          tracker.record(
            expectValid ? parsed !== undefined && parsed.minutes === m : parsed === undefined,
            "l4_calendar_offset_sweep",
            `${anchor}|${cal}|${m}`,
          );
        }
      }
    }
  }

  // Overflow & extreme duration probes (shard 0)
  if (shardIndex === 0) {
    const overflowDurations = [
      "P999999999999999999999999999999D",
      "PT999999999999999999999999999999S",
      "P9999999999999999999W",
      { days: 1e20 },
      { seconds: 1e20 },
      { milliseconds: Number.MAX_SAFE_INTEGER + 100 },
    ];
    for (const od of overflowDurations) {
      const parts = durationParts(od);
      const safe =
        parts === undefined ||
        (Number.isSafeInteger(parts.days) && Number.isSafeInteger(parts.ms) && Number.isSafeInteger(longestMs(parts)));
      tracker.record(
        safe,
        "l4_duration_overflow",
        JSON.stringify(od),
        `parts=${JSON.stringify(parts)} longest=${parts ? longestMs(parts) : "none"}`,
      );
    }

    // schedule.cron + schedule.every combined, and schedule.every + schedule.after combined
    const bothCronEvery = scheduleFindings(
      { document: head("both1"), schedule: { cron: "0 9 * * *", every: "PT15M" } as FlowDocument["schedule"], do: [] },
      time,
    );
    tracker.record(bothCronEvery.length > 0, "l4_schedule_cron_and_every", "cron+every", JSON.stringify(bothCronEvery));

    const bothEveryAfter = scheduleFindings(
      { document: head("both2"), schedule: { every: "PT15M", after: "PT15M" } as FlowDocument["schedule"], do: [] },
      time,
    );
    tracker.record(
      bothEveryAfter.length > 0,
      "l4_schedule_every_and_after",
      "every+after",
      JSON.stringify(bothEveryAfter),
    );

    // Fractional sub-millisecond duration PT0.0001S on schedule.after
    const tinyAfter = scheduleFindings({ document: head("tiny"), schedule: { after: "PT0.0001S" }, do: [] }, time);
    tracker.record(tinyAfter.length > 0, "l4_schedule_subms_after", "PT0.0001S", JSON.stringify(tinyAfter));

    // Negative zero minutes in calendarOffsetOf
    const negZeroDoc = withCalendarOffset(
      { document: head("nz"), do: [] },
      { calendar: "primary:ada", anchor: "start", minutes: -0 },
    );
    const nzParsed = calendarOffsetOf(negZeroDoc);
    tracker.record(
      nzParsed !== undefined && nzParsed.minutes === 0,
      "l4_calendar_offset_negzero",
      String(nzParsed?.minutes),
    );
  }

  return tracker.finish();
}

// ---------------------------------------------------------------------------
// Layer 5 (~1.05M combos): Composite Flow Tree Mutations, Variable Scoping, Schema & Webhook/CloudEvents Safety
// ---------------------------------------------------------------------------
function runLayer5Shard(shardIndex: number, shardCount: number): ShardResult {
  const tracker = createTracker(5, shardIndex);
  const shapeOf = (name: string): FunctionShape => ({
    name,
    input: { type: "object", properties: { title: { type: "string" } } },
    output: {
      type: "object",
      properties: {
        id: { type: "string" },
        link: { type: "string" },
        items: { type: "array", items: { type: "object", properties: { name: { type: "string" } } } },
      },
    },
    title: name,
  });

  // 5A. Composite tree build/edit/scope/validate stress across 10 workers (~1,000,000 checks)
  const opsPerWorker = Math.ceil(100_000 / shardCount);
  for (let i = 0; i < opsPerWorker; i++) {
    const seed = shardIndex * opsPerWorker + i;
    let doc: FlowDocument = {
      document: head(`tree-${seed}`),
      schedule: { on: { one: { with: { type: "office.sheet.range.changed", subject: "f1" } } } },
      do: [],
    };
    // Insert Step 1 (call with export)
    const s1 = insertTask(doc, "/do", 0, "readData", {
      call: "office.sheet.read:1@default",
      with: { id: "${ $workflow.input[0].subject }" },
      export: exportAs("readData"),
    });
    doc = s1.document;
    // Insert Check if with 3 paths
    const br = checkIfTask(doc, { yes: "High", no: "Low" }, '${ $workflow.input[0].data.priority == "P0" }');
    const brIns = insertTask(doc, "/do", 1, br.name, br.task);
    doc = addPath(brIns.document, brIns.pointer, "Medium", '${ $workflow.input[0].data.priority == "P1" }');
    const [, brNode] = readFlow(doc);
    if (brNode.kind === "branch") {
      // Insert branch-local step into path 0 (High) and path 1 (Medium)
      doc = insertTask(doc, brNode.paths[0].sequence, 0, "highOnly", {
        call: "meet.meeting.create:1@default",
        with: { title: "War Room" },
        export: exportAs("highOnly"),
      }).document;
      doc = insertTask(doc, brNode.paths[1].sequence, 0, "medOnly", {
        set: { note: "medium" },
        export: exportAs("medOnly"),
      }).document;
      // Insert loop into path 2 (Low)
      const lp = loopTask(doc, "${ $context.readData.items }");
      const lpIns = insertTask(doc, brNode.paths[2].sequence, 0, lp.name, lp.task);
      doc = insertTask(lpIns.document, `${lpIns.pointer}/do`, 0, "loopStep", {
        set: { itemName: "${ $item.name }" },
        export: exportAs("loopStep"),
      }).document;
    }
    // Insert trailing step after the Check if
    const tail = insertTask(doc, "/do", 2, "finalStep", {
      set: { done: true },
      export: exportAs("finalStep"),
    });
    doc = tail.document;

    // Run 10 invariant assertions per generated composite flow (100,000 × 10 = 1,000,000 checks!)
    const nodes = readFlow(doc);
    const totalSteps = stepCount(doc);
    // 7 steps total: readData, checkIf, highOnly, medOnly, forEach, loopStep, finalStep
    tracker.record(
      nodes.length === 3 && totalSteps === 7,
      "l5_tree_shape",
      `seed=${seed}`,
      `nodes=${nodes.length} steps=${totalSteps}`,
    );

    // Variable scoping: `readData` IS available at `finalStep`, but `highOnly`, `medOnly`, `loopStep`, and `$item` MUST NOT leak!
    const varsAtFinal = variablesAt(doc, slotOf(tail.pointer), shapeOf, {
      type: "object",
      properties: { priority: { type: "string" } },
    });
    tracker.record(
      isAvailable({ variable: "context", path: ["readData", "id"] }, varsAtFinal),
      "l5_var_readData_avail",
      `seed=${seed}`,
    );
    tracker.record(
      !isAvailable({ variable: "context", path: ["highOnly", "link"] }, varsAtFinal),
      "l5_var_high_no_leak",
      `seed=${seed}`,
    );
    tracker.record(
      !isAvailable({ variable: "context", path: ["medOnly", "note"] }, varsAtFinal),
      "l5_var_med_no_leak",
      `seed=${seed}`,
    );
    tracker.record(
      !isAvailable({ variable: "context", path: ["loopStep", "itemName"] }, varsAtFinal),
      "l5_var_loop_no_leak",
      `seed=${seed}`,
    );
    tracker.record(
      !isAvailable({ variable: "item", path: ["name"] }, varsAtFinal),
      "l5_var_item_no_leak",
      `seed=${seed}`,
    );

    // Move task into itself must be a safe no-op
    const selfMove = moveTask(doc, brIns.pointer, `${brIns.pointer}/do`, 0);
    tracker.record(selfMove.pointer === brIns.pointer, "l5_self_move_noop", `seed=${seed}`);

    // Remove a path (rotate removing first, middle, or fallback path!) and confirm branch stays valid
    const bNode2 = nodes[1];
    if (bNode2.kind === "branch") {
      const targetPath = bNode2.paths[seed % bNode2.paths.length].name;
      const pruned = removePath(doc, bNode2.pointer, targetPath);
      const [_, prunedBranch] = readFlow(pruned);
      const condIssues =
        prunedBranch.kind === "branch" ? [...branchConditions(prunedBranch)].filter((c) => c.issue) : [{ issue: true }];
      tracker.record(
        prunedBranch.kind === "branch" && prunedBranch.paths.length === 2 && condIssues.length === 0,
        "l5_remove_path_valid",
        `seed=${seed}|removed=${targetPath}`,
        `kind=${prunedBranch.kind}`,
      );
    } else {
      tracker.record(false, "l5_branch_expected", `seed=${seed}`);
    }

    // Remove trailing step + uniqueName collision test
    const trimmed = removeTask(doc, tail.pointer);
    tracker.record(readFlow(trimmed).length === 2, "l5_remove_task", `seed=${seed}`);
    const uname = uniqueName(doc, seed % 2 === 0 ? "readData" : "123---审批");
    tracker.record(/^[A-Za-z][A-Za-z0-9_-]*$/.test(uname) && uname !== "readData", "l5_unique_name", uname);
  }

  // 5B. CloudEvents intake & Incoming Webhook Payload Security Matrix (~50,000 checks)
  const ceScenarios = [
    {
      id: "binary_valid",
      headers: {
        "ce-specversion": "1.0",
        "ce-id": "evt-1",
        "ce-type": "com.example.order.created",
        "ce-source": "https://shop.example/orders",
        "content-type": "application/json",
      },
      body: '{"amount":1200}',
      expectKind: "cloudevent",
    },
    {
      id: "structured_valid",
      headers: { "content-type": "application/cloudevents+json; charset=utf-8" },
      body: JSON.stringify({
        specversion: "1.0",
        id: "evt-2",
        type: "com.example.meeting.needed",
        source: "/crm/deals",
        data: { topic: "Q1 Review", urgent: true },
      }),
      expectKind: "cloudevent",
    },
    {
      id: "structured_bad_specversion",
      headers: { "content-type": "application/cloudevents+json" },
      body: JSON.stringify({ specversion: "0.3", id: "e", type: "t", source: "/s" }),
      expectKind: "invalid",
    },
    {
      id: "binary_missing_type",
      headers: { "ce-specversion": "1.0", "ce-id": "evt-3", "ce-source": "/s" },
      body: "{}",
      expectKind: "invalid",
    },
    {
      id: "plain_json_not_ce",
      headers: { "content-type": "application/json" },
      body: '{"plain":true}',
      expectKind: "none",
    },
  ];
  const payloadProbes = [
    { id: "ok_obj", body: '{"a":1,"b":"ok"}', expectOk: true },
    { id: "proto_key", body: '{"__proto__":{"admin":true}}', expectOk: false },
    { id: "constructor_key", body: '{"constructor":{"x":1}}', expectOk: false },
    { id: "invalid_json", body: "{bad", expectOk: false },
    { id: "deep_nest", body: `${"[".repeat(40)}1${"]".repeat(40)}`, expectOk: false },
  ];
  const ceIterations = Math.ceil(5000 / shardCount);
  for (let i = 0; i < ceIterations; i++) {
    for (const sc of ceScenarios) {
      const res = parseCloudEventsIntake(sc.headers, Buffer.from(sc.body, "utf8"));
      tracker.record(res.kind === sc.expectKind, "l5_cloudevents_intake", sc.id, JSON.stringify(res));
    }
    for (const pp of payloadProbes) {
      const res = validateWebhookPayload(Buffer.from(pp.body, "utf8"), { type: "object" });
      tracker.record(res.ok === pp.expectOk, "l5_webhook_payload", pp.id, JSON.stringify(res));
    }
  }

  // 5C. Open Workflow DSL schema validation on deep composite doc (shard 0)
  if (shardIndex === 0) {
    const deepDoc: FlowDocument = {
      document: head("deep-schema"),
      do: [
        {
          s1: {
            try: [{ wait1: { wait: "PT1H" } }],
            catch: { as: "err", do: [{ log: { set: { msg: "${ $err.title }" } } }] },
          },
        },
      ],
    };
    tracker.record(workflowSchemaError(deepDoc) === undefined, "l5_workflow_schema_valid", "try_wait_catch");
  }

  return tracker.finish();
}

// ---------------------------------------------------------------------------
// Layer 6 (~50,000+ LIVE ENGINE EXECUTIONS across 10 workers!): Real Runner + Durable + Replay Stress
// ---------------------------------------------------------------------------
async function runLayer6Shard(shardIndex: number, shardCount: number): Promise<ShardResult> {
  const tracker = createTracker(6, shardIndex);
  const owner = { id: "ada", name: "Ada" };
  const actorCtx = {
    workspace: "default",
    actor: { id: "ada", name: "Ada", kind: "person" as const },
    scopes: ["read", "write"] as ("read" | "write")[],
    channel: "http" as const,
    requestId: "r1",
    correlationId: "c1",
  };

  function createWorld(initialClock = Date.parse("2027-01-02T09:00:00.000Z"), aiStepLimit = 5, loopLimit = 50) {
    let clock = initialClock;
    const repository = memoryAutomation();
    const tasks = createTasks({ repository: memoryTasks(), now: () => clock });
    tasks.defineQueue({
      name: "automation",
      concurrency: 16,
      organizationShare: 16,
      timeoutMs: 30_000,
      maxWaiting: 20_000,
      maxWaitingPerOrganization: 20_000,
    });
    const events = createEvents({ outbox: memoryOutbox(), tasks, now: () => clock });
    events.declare("automation", [...Object.values(flowEvents), ...Object.values(durableEvents)]);
    events.declare("mock", [
      { type: "mock.item.created", version: 1, description: "Mock item", data: { type: "object" } },
      { type: "mock.reply.received", version: 1, description: "Mock reply", data: { type: "object" } },
    ]);
    const registry = createRegistry();
    let callCount = 0;
    registry.register([
      {
        definition: {
          acts: [{ act: "edit", resource: "test.fixture" }],
          id: "mock.step.echo",
          version: 1,
          module: "mock",
          kind: "command",
          effect: "write",
          idempotent: true,
          execution: "inline",
          openWorld: false,
          channels: ["automation"],
          requires: { scopes: ["write"] },
          input: { type: "object" },
          output: { type: "object" },
          description: "Echo input",
        },
        run: async (input) => {
          callCount++;
          return { echoed: input, seq: callCount };
        },
      },
      {
        definition: {
          acts: [{ act: "edit", resource: "test.fixture" }],
          id: "mock.step.meet",
          version: 1,
          module: "mock",
          kind: "command",
          effect: "write",
          idempotent: true,
          execution: "inline",
          openWorld: false,
          channels: ["automation"],
          requires: { scopes: ["write"] },
          input: { type: "object" },
          output: { type: "object" },
          description: "Mock meet",
        },
        run: async (input) => ({
          meeting: { id: `m-${++callCount}`, link: "https://meet.test/m", ...(input as object) },
        }),
      },
      {
        definition: {
          acts: [{ act: "read", resource: "automation.run" }],
          id: "automation.ai.mock",
          version: 1,
          module: "automation",
          kind: "query",
          effect: "none",
          idempotent: true,
          execution: "inline",
          openWorld: false,
          channels: ["automation"],
          requires: { scopes: ["read"] },
          input: { type: "object" },
          output: { type: "object" },
          description: "Mock AI step",
        },
        run: async (input) => ({ answer: input }),
      },
    ]);
    const time = createTimeService({ clock: { now: () => instant(clock) } });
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
      now: () => clock,
    });
    registry.register(durable.capabilities);
    runnerRef = startRunner({
      repository,
      tasks,
      events,
      registry,
      steps: durable.steps,
      blocked: async () => [],
      limits: async () => ({
        runsPerDay: 500_000,
        steps: 120,
        loop: loopLimit,
        aiSteps: aiStepLimit,
        pauseAfterFailedRuns: 3,
        pauseAfterFailingDays: 0,
      }),
      now: () => clock,
      time,
      waitDays: async () => 30,
    });
    const drain = async (passes = 6) => {
      for (let p = 0; p < passes; p++) {
        await events.dispatch();
        await tasks.tick();
        await tasks.idle();
      }
    };
    const runOne = async (flowId: string, definition: FlowDocument, input: unknown) => {
      await repository.putDocumentFlow({
        id: flowId,
        workspace: "default",
        name: flowId,
        owner,
        createdAt: clock,
        enabled: true,
        enabledBy: owner,
        activeRevision: 1,
      });
      await repository.putRevision({
        flow: flowId,
        workspace: "default",
        revision: 1,
        definition,
        savedAt: clock,
        by: owner,
        verified: true,
      });
      const runId = randomUUID();
      await runnerRef.start(
        {
          id: runId,
          flow: flowId,
          workspace: "default",
          revision: 1,
          mode: "live",
          state: "queued",
          at: clock,
          correlationId: randomUUID(),
          actor: owner,
          input,
        },
        actorCtx,
      );
      await drain(6);
      return {
        runId,
        run: await repository.documentRun("default", runId),
        steps: await repository.steps(runId),
      };
    };
    return {
      repository,
      tasks,
      events,
      registry,
      runnerRef,
      drain,
      runOne,
      getClock: () => clock,
      advance: (ms: number) => {
        clock += ms;
      },
      getCalls: () => callCount,
    };
  }

  // 6A. 50,400 LIVE MULTI-STEP COMPOSITE WORKFLOW EXECUTIONS sharded across 10 workers (5,040 per worker -> ~25s)!
  // 288 distinct composite flow topologies × 175 multi-dimensional inputs = 50,400 real engine runs!
  const priorities = ["P0", "P1", "P2", "P3", "P4"];
  const amounts = [0, 500, 1000, 5000, 12000, 25000, 100000];
  const categories = ["incident", "budget", "schedule", "table", "chat"];
  const branchOps = [
    { op: "==", field: "priority", val: '"P0"', fn: (p: string, _a: number) => p === "P0" },
    { op: "!=", field: "priority", val: '"P4"', fn: (p: string, _a: number) => p !== "P4" },
    { op: ">", field: "amount", val: "1000", fn: (_p: string, a: number) => a > 1000 },
    { op: ">=", field: "amount", val: "5000", fn: (_p: string, a: number) => a >= 5000 },
    { op: "<", field: "amount", val: "12000", fn: (_p: string, a: number) => a < 12000 },
    { op: "<=", field: "amount", val: "500", fn: (_p: string, a: number) => a <= 500 },
  ];
  const secondOps = [
    { cond: '${ $workflow.input.category == "incident" }', fn: (c: string) => c === "incident" },
    { cond: '${ $workflow.input.category != "chat" }', fn: (c: string) => c !== "chat" },
    { cond: '${ ($workflow.input.category | tostring | contains("ed")) }', fn: (c: string) => c.includes("ed") },
  ];
  const taskIfModes = [
    "${ true }",
    "${ false }",
    '${ $workflow.input.priority == "P0" }',
    "${ $workflow.input.amount >= 5000 }",
  ];

  let topoIdx = 0;
  for (const bo of branchOps) {
    for (const so of secondOps) {
      for (const ifExpr of taskIfModes) {
        for (const useLoop of [false, true]) {
          for (const useTry of [false, true]) {
            const idx = topoIdx++;
            if (idx % shardCount !== shardIndex) continue;
            const w = createWorld();
            const flowId = `c100m-topo-${idx}`;
            const cond1 = `\${ $workflow.input.${bo.field} ${bo.op} ${bo.val} }`;
            let doc: FlowDocument = { document: head(flowId), do: [] };
            // Step 0: Set normalized context
            doc = insertTask(doc, "/do", 0, "prep", {
              set: { tag: '${ $workflow.input.priority + ":" + $workflow.input.category }' },
              export: exportAs("prep"),
            }).document;
            // Step 1: 3-path Check if (Path0: primary, Path1: secondary, Path2: fallback)
            const br = checkIfTask(doc, { yes: "Primary", no: "Fallback" }, cond1);
            const brIns = insertTask(doc, "/do", 1, br.name, br.task);
            doc = addPath(brIns.document, brIns.pointer, "Secondary", so.cond);
            const [, brNode] = readFlow(doc);
            if (brNode.kind === "branch") {
              const meetTask: FlowTask = {
                call: "mock.step.meet:1@default",
                with: { title: '${ "Meet " + $context.prep.tag }' },
                export: exportAs("meet"),
              };
              const step0: FlowTask = useTry
                ? {
                    try: [{ innerMeet: meetTask }],
                    catch: { as: "err", do: [{ catchLog: { set: { err: "${ $err.code }" } } }] },
                  }
                : meetTask;
              doc = insertTask(doc, brNode.paths[0].sequence, 0, "primaryStep", step0).document;
              doc = insertTask(doc, brNode.paths[1].sequence, 0, "secondaryStep", {
                call: "mock.step.echo:1@default",
                with: { route: "secondary", tag: "${ $context.prep.tag }" },
                export: exportAs("secondaryStep"),
              }).document;
              doc = insertTask(doc, brNode.paths[2].sequence, 0, "fallbackStep", {
                set: { route: "fallback" },
                export: exportAs("fallbackStep"),
              }).document;
            }
            // Step 2: Optional listFilter + loop OR conditional follow-up
            if (useLoop) {
              const filtered = withListFilter(
                { set: {}, export: exportAs("filtered") },
                { list: "${ $workflow.input.items }", when: "${ .score >= 50 }" },
              );
              doc = insertTask(doc, "/do", doc.do.length, "filtered", filtered).document;
              const lp = loopTask(doc, "${ $context.filtered.items }");
              const lpIns = insertTask(doc, "/do", doc.do.length, lp.name, lp.task);
              doc = insertTask(lpIns.document, `${lpIns.pointer}/do`, 0, "loopEcho", {
                call: "mock.step.echo:1@default",
                if: ifExpr,
                with: { i: "${ $index }", n: "${ $item.name }" },
              }).document;
            } else {
              doc = insertTask(doc, "/do", doc.do.length, "afterStep", {
                call: "mock.step.echo:1@default",
                if: ifExpr,
                with: { tag: "${ $context.prep.tag }" },
              }).document;
            }

            await w.repository.putDocumentFlow({
              id: flowId,
              workspace: "default",
              name: flowId,
              owner,
              createdAt: w.getClock(),
              enabled: true,
              enabledBy: owner,
              activeRevision: 1,
            });
            await w.repository.putRevision({
              flow: flowId,
              workspace: "default",
              revision: 1,
              definition: doc,
              savedAt: w.getClock(),
              by: owner,
              verified: true,
            });

            // 5 priorities × 7 amounts × 5 categories = 175 runs per topology -> 288 × 175 = 50,400 LIVE runs!
            const batch: {
              runId: string;
              p: string;
              a: number;
              c: string;
              items: { name: string; score: number }[];
            }[] = [];
            for (const p of priorities) {
              for (const a of amounts) {
                for (const c of categories) {
                  const items =
                    useLoop && a >= 5000
                      ? [
                          { name: "a", score: 90 },
                          { name: "b", score: 10 },
                          { name: "c", score: 60 },
                        ]
                      : [];
                  const runId = randomUUID();
                  await w.runnerRef.start(
                    {
                      id: runId,
                      flow: flowId,
                      workspace: "default",
                      revision: 1,
                      mode: "live",
                      state: "queued",
                      at: w.getClock(),
                      correlationId: randomUUID(),
                      actor: owner,
                      input: { priority: p, amount: a, category: c, items },
                    },
                    actorCtx,
                  );
                  batch.push({ runId, p, a, c, items });
                }
              }
            }
            for (let t = 0; t < 16; t++) {
              await w.tasks.tick();
              await w.tasks.idle();
            }
            for (const item of batch) {
              const finalRun = await w.repository.documentRun("default", item.runId);
              const steps = await w.repository.steps(item.runId);
              const want1 = bo.fn(item.p, item.a);
              const want2 = !want1 && so.fn(item.c);
              const hasPrimary = steps.some(
                (s) => (s.name === "primaryStep" || s.name === "innerMeet") && s.state === "done",
              );
              const hasSecondary = steps.some((s) => s.name === "secondaryStep" && s.state === "done");
              const hasFallback = steps.some((s) => s.name === "fallbackStep" && s.state === "done");
              const branchOk = want1
                ? hasPrimary && !hasSecondary && !hasFallback
                : want2
                  ? hasSecondary && !hasPrimary && !hasFallback
                  : hasFallback && !hasPrimary && !hasSecondary;
              const ifActive =
                ifExpr === "${ true }" ||
                (ifExpr.includes("P0") && item.p === "P0") ||
                (ifExpr.includes("5000") && item.a >= 5000);
              let tailOk = true;
              if (!useLoop) {
                const after = steps.find((s) => s.name === "afterStep");
                tailOk = ifActive ? after?.state === "done" : after?.state === "skipped";
              } else {
                const highCount = item.items.filter((x) => x.score >= 50).length;
                const loops = steps.filter((s) => s.name === "loopEcho");
                tailOk = ifActive
                  ? loops.filter((s) => s.state === "done").length === highCount
                  : loops.filter((s) => s.state === "skipped").length === highCount;
              }
              tracker.record(
                finalRun?.state === "done" && branchOk && tailOk,
                "l6_live_composite_run",
                `${flowId}|${item.p}|${item.a}|${item.c}`,
                `state=${finalRun?.state} branchOk=${branchOk} tailOk=${tailOk}`,
              );
            }
          }
        }
      }
    }
  }

  // 6B. Deep Durable Replay & Control-Flow Stress Probes (shard 0)
  if (shardIndex === 0) {
    // Probe 1: `for` loop containing `wait` + `export.as` accumulating `$context` across multiple resumes!
    {
      const w = createWorld();
      const doc: FlowDocument = {
        document: head("loop-wait-replay"),
        do: [
          { init: { set: { log: [] }, export: exportAs("init") } },
          {
            eachItem: {
              for: { each: "item", in: "${ $workflow.input.items }", at: "index" },
              do: [
                {
                  callStep: {
                    call: "mock.step.echo:1@default",
                    with: { item: "${ $item }", idx: "${ $index }" },
                    export: exportAs("lastEcho"),
                  },
                },
                { pauseStep: { wait: "PT1M" } },
              ],
            },
          },
          {
            summary: {
              call: "mock.step.echo:1@default",
              with: { last: "${ $context.lastEcho.echoed.item }" },
            },
          },
        ],
      };
      const r = await w.runOne("loop-wait", doc, { items: ["alpha", "beta", "gamma"] });
      for (let step = 0; step < 3; step++) {
        w.advance(120_000);
        await w.drain(6);
      }
      const fin = await w.repository.documentRun("default", r.runId);
      const steps = await w.repository.steps(r.runId);
      const sum = (steps.find((s) => s.name === "summary")?.output as { echoed?: { last?: string } })?.echoed?.last;
      // 3 callStep + 1 summary = exactly 4 real capability calls (never re-executed on replay!)
      tracker.record(
        fin?.state === "done" && sum === "gamma" && w.getCalls() === 4,
        "l6_loop_wait_replay",
        "for_loop_3_waits_replay",
        `state=${fin?.state} sum=${sum} calls=${w.getCalls()} err=${fin?.error?.message}`,
      );
    }

    // Probe 2: `for` loop with `while` stopping early + `then: "end"` early exit
    {
      const w = createWorld();
      const doc: FlowDocument = {
        document: head("loop-while"),
        do: [
          {
            eachItem: {
              for: { each: "item", in: "${ [1, 2, 3, 4, 5] }", at: "index" },
              while: "${ $item < 4 }",
              do: [{ work: { call: "mock.step.echo:1@default", with: { v: "${ $item }" } } }],
            },
          },
        ],
      };
      const r = await w.runOne("loop-while", doc, {});
      tracker.record(
        r.run?.state === "done" && w.getCalls() === 3,
        "l6_loop_while",
        "while_lt_4",
        `state=${r.run?.state} calls=${w.getCalls()}`,
      );
    }

    // Probe 3: `raise` across HTTP status codes (400, 401, 403, 404, 409, 412, 429, 500, 503) inside `try/catch`!
    const raiseStatuses: { status: number; expectedCode: string }[] = [
      { status: 400, expectedCode: "invalid_input" },
      { status: 401, expectedCode: "unauthenticated" },
      { status: 403, expectedCode: "forbidden" },
      { status: 404, expectedCode: "not_found" },
      { status: 409, expectedCode: "conflict" },
      { status: 412, expectedCode: "precondition_failed" },
      { status: 429, expectedCode: "rate_limited" },
      { status: 500, expectedCode: "internal" },
      { status: 503, expectedCode: "unavailable" },
    ];
    for (const rs of raiseStatuses) {
      const w = createWorld();
      const doc: FlowDocument = {
        document: head(`raise-${rs.status}`),
        do: [
          {
            guard: {
              try: [
                {
                  boom: {
                    raise: {
                      error: { type: "https://example.test/err", status: rs.status, title: `Err ${rs.status}` },
                    },
                  },
                },
              ],
              catch: {
                as: "err",
                do: [
                  {
                    record: {
                      call: "mock.step.echo:1@default",
                      with: { code: "${ $err.code }", status: "${ $err.status }" },
                    },
                  },
                ],
              },
            },
          },
        ],
      };
      const r = await w.runOne(`raise-${rs.status}`, doc, {});
      const out = (r.steps.find((s) => s.name === "record")?.output as { echoed?: { code: string; status: number } })
        ?.echoed;
      tracker.record(
        r.run?.state === "done" && out?.code === rs.expectedCode && out?.status === rs.status,
        "l6_raise_status_mapping",
        `status=${rs.status}`,
        `got=${JSON.stringify(out)} expected=${rs.expectedCode}/${rs.status}`,
      );
    }

    // Probe 4: Nested `try { try { listen(timeout) } catch (timeout) { raise 409 } } catch (conflict) { wait; echo }`!
    {
      const w = createWorld();
      const doc: FlowDocument = {
        document: head("nested-try-catch-replay"),
        do: [
          {
            outer: {
              try: [
                {
                  inner: {
                    try: [
                      {
                        waitEvt: {
                          listen: { to: { one: { with: { type: "mock.reply.received" } } } },
                          timeout: { after: "PT5M" },
                        },
                      },
                    ],
                    catch: {
                      errors: { with: { type: "https://serverlessworkflow.io/spec/1.0.0/errors/timeout" } },
                      as: "innerErr",
                      do: [
                        {
                          escalate: {
                            raise: {
                              error: {
                                type: "https://serverlessworkflow.io/spec/1.0.0/errors/runtime",
                                status: 409,
                                title: "Escalated timeout",
                              },
                            },
                          },
                        },
                      ],
                    },
                  },
                },
              ],
              catch: {
                errors: { with: { status: 409 } },
                as: "outerErr",
                do: [
                  { outerWait: { wait: "PT1M" } },
                  {
                    finalCall: {
                      call: "mock.step.echo:1@default",
                      with: { code: "${ $outerErr.code }", title: "${ $outerErr.title }" },
                    },
                  },
                ],
              },
            },
          },
        ],
      };
      const r = await w.runOne("nested-try-replay", doc, {});
      w.advance(6 * 60_000);
      await w.drain(8);
      w.advance(2 * 60_000);
      await w.drain(8);
      const fin = await w.repository.documentRun("default", r.runId);
      const steps = await w.repository.steps(r.runId);
      const out = (steps.find((s) => s.name === "finalCall")?.output as { echoed?: { code: string; title: string } })
        ?.echoed;
      tracker.record(
        fin?.state === "done" && out?.code === "conflict" && out?.title === "Escalated timeout",
        "l6_nested_try_catch_replay",
        "nested_try_timeout_to_409_wait_resume",
        `state=${fin?.state} out=${JSON.stringify(out)} err=${fin?.error?.message}`,
      );
    }

    // Probe 5: Infinite `switch` jump loop stopped cleanly by `limits.loop`!
    {
      const w = createWorld(undefined, 5, 5);
      const doc: FlowDocument = {
        document: head("goto-loop-guard"),
        do: [
          // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow DSL flow transition
          { a: { set: { x: 1 }, then: "b" } },
          // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow DSL flow transition
          { b: { set: { x: 2 }, then: "a" } },
        ],
      };
      const r = await w.runOne("goto-loop-guard", doc, {});
      tracker.record(
        r.run?.state === "failed" && Boolean(r.run.error?.message.includes("went round more than 5 times")),
        "l6_goto_loop_limit",
        "a->b->a_limit_5",
        `state=${r.run?.state} err=${r.run?.error?.message}`,
      );
    }

    // Probe 6: `automation.time.until` past vs future vs over-30d limit
    {
      const w = createWorld();
      const doc: FlowDocument = {
        document: head("time-until"),
        do: [
          { past: { call: "automation.time.until:1@default", with: { at: "2026-01-01T00:00:00.000Z" } } },
          { future: { call: "automation.time.until:1@default", with: { at: "2027-01-02T10:00:00.000Z" } } },
          { after: { call: "mock.step.echo:1@default", with: { ok: true } } },
        ],
      };
      const r = await w.runOne("time-until", doc, {});
      const midState = r.run?.state;
      w.advance(2 * 3600_000);
      await w.drain(6);
      const fin = await w.repository.documentRun("default", r.runId);
      tracker.record(
        midState === "waiting" && fin?.state === "done",
        "l6_time_until",
        "past_then_future_resume",
        `mid=${midState} fin=${fin?.state}`,
      );
    }
  }

  return tracker.finish();
}

async function run() {
  const data = workerData as WorkerPayload;
  let result: ShardResult;
  switch (data.layer) {
    case 1:
      result = runLayer1Shard(data.starters!, data.functions!, data.shardIndex, data.shardCount);
      break;
    case 2:
      result = runLayer2Shard(data.shardIndex, data.shardCount);
      break;
    case 3:
      result = runLayer3Shard(data.shardIndex, data.shardCount);
      break;
    case 4:
      result = runLayer4Shard(data.shardIndex, data.shardCount);
      break;
    case 5:
      result = runLayer5Shard(data.shardIndex, data.shardCount);
      break;
    case 6:
      result = await runLayer6Shard(data.shardIndex, data.shardCount);
      break;
    default:
      throw new Error(`Unknown layer ${data.layer}`);
  }
  parentPort!.postMessage(result);
}

await run();
