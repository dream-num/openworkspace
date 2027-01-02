import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { Worker } from "node:worker_threads";
import { compose } from "../../apps/api/src/server.ts";
import { withCalendarOffset } from "../../modules/automation/contracts/calendar.ts";
import { flowDslVersion } from "../../modules/automation/contracts/index.ts";
import type {
  FlowDocument,
  FlowFunction,
  FlowRunView,
  FlowStarter,
  FlowView,
} from "../../modules/automation/contracts/index.ts";
import { withSheetWatch } from "../../modules/automation/contracts/sheet-ranges.ts";
import { checkIfTask, exportAs, insertTask, readFlow } from "../../modules/automation/contracts/tree.ts";
import { sample } from "../../modules/automation/server/verify.ts";
import { readConfig } from "../../platform/server-core/src/config.ts";
import type { FailureSample, ShardResult } from "./flow-100m-worker.ts";

interface LayerSummary {
  layer: number;
  name: string;
  combinations: number;
  passed: number;
  failed: number;
  durationMs: number;
  combosPerSec: number;
  failureCountsByCategory: Record<string, number>;
  sampleFailures: FailureSample[];
}

const LAYER_NAMES: Record<number, string> = {
  1: "Layer 1: Full-Catalog Composite Event × Filter × Condition × Action1 × Action2 (571 × 1,053 × 68)",
  2: "Layer 2: Deep Multi-Branch Decision Trees, Compound Conditions & 3-Stage jq Pipelines",
  3: "Layer 3: Composite Spreadsheet Range × Multi-Rect × Threshold & Table Multi-Condition Queries",
  4: "Layer 4: Composite Calendar Cron × 24 IANA Zones × DST × Business Cal × Chained Durations × Offsets",
  5: "Layer 5: Composite Flow Tree Mutations, Variable Scoping, Schema & Webhook/CloudEvents Safety",
  6: "Layer 6: Real In-Memory Engine Multi-Step Execution (50,400+ Live Composite Runs & Replay Probes)",
  7: "Layer 7: Live 52-Module Full-Stack E2E Composite Workflows (HTTP + MCP + All 571 Starters & 949 Functions)",
};

const head = (name: string, title = name): FlowDocument["document"] => ({
  dsl: flowDslVersion,
  namespace: "default",
  name,
  version: "1.0.0",
  title,
});

const waitUntil = async (what: string, done: () => Promise<boolean>, maxTries = 240) => {
  for (let tries = 0; tries < maxTries; tries++) {
    if (await done()) return;
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
  throw new Error(`Timed out waiting for ${what}`);
};

function runParallelLayer(
  layer: number,
  workerCount: number,
  extra: { starters?: FlowStarter[]; functions?: FlowFunction[] } = {},
): Promise<LayerSummary> {
  const started = performance.now();
  const workerUrl = new URL("./flow-100m-worker.ts", import.meta.url);
  const promises: Promise<ShardResult>[] = [];
  for (let shardIndex = 0; shardIndex < workerCount; shardIndex++) {
    promises.push(
      new Promise<ShardResult>((resolve, reject) => {
        const worker = new Worker(workerUrl, {
          execArgv: ["--experimental-strip-types"],
          workerData: { layer, shardIndex, shardCount: workerCount, ...extra },
        });
        let settled = false;
        worker.on("message", (msg: ShardResult) => {
          settled = true;
          resolve(msg);
        });
        worker.on("error", (err) => {
          if (!settled) {
            settled = true;
            reject(err);
          }
        });
        worker.on("exit", (code) => {
          if (!settled && code !== 0) {
            settled = true;
            reject(new Error(`Worker ${layer}/${shardIndex} exited with code ${code}`));
          }
        });
      }),
    );
  }
  return Promise.all(promises).then((shards) => {
    const durationMs = Math.round(performance.now() - started);
    let combinations = 0;
    let passed = 0;
    let failed = 0;
    const failureCountsByCategory: Record<string, number> = {};
    const sampleFailures: FailureSample[] = [];
    for (const shard of shards) {
      combinations += shard.combinations;
      passed += shard.passed;
      failed += shard.failed;
      for (const [cat, count] of Object.entries(shard.failureCountsByCategory)) {
        failureCountsByCategory[cat] = (failureCountsByCategory[cat] ?? 0) + count;
      }
      for (const f of shard.sampleFailures) {
        if (sampleFailures.filter((item) => item.category === f.category).length < 5 && sampleFailures.length < 80) {
          sampleFailures.push(f);
        }
      }
    }
    return {
      layer,
      name: LAYER_NAMES[layer],
      combinations,
      passed,
      failed,
      durationMs,
      combosPerSec: durationMs > 0 ? Math.round((combinations / durationMs) * 1000) : combinations,
      failureCountsByCategory,
      sampleFailures,
    };
  });
}

async function runLayer7Live(
  starters: FlowStarter[],
  functions: FlowFunction[],
  ok: <T>(id: string, input?: object) => Promise<T>,
  mcp: (name: string, input: object) => Promise<{ error: boolean; text: string; body: unknown }>,
  verifyDef: (
    definition: FlowDocument,
  ) => Promise<{ findings: { severity: string; code: string; message: string; pointer?: string }[] }>,
): Promise<LayerSummary> {
  const started = performance.now();
  let combinations = 0;
  let passed = 0;
  let failed = 0;
  const failureCountsByCategory: Record<string, number> = {};
  const sampleFailures: FailureSample[] = [];
  const record = (pass: boolean, category?: string, caseId?: string, detail?: string) => {
    combinations++;
    if (pass) {
      passed++;
      return;
    }
    failed++;
    const key = category ?? "unknown";
    failureCountsByCategory[key] = (failureCountsByCategory[key] ?? 0) + 1;
    if (sampleFailures.filter((item) => item.category === key).length < 5 && sampleFailures.length < 60) {
      sampleFailures.push({ category: key, caseId: caseId ?? String(combinations), detail: detail ?? "failed" });
    }
  };

  const fnName = (id: string) => {
    const entry = functions.find((f) => f.id === id);
    if (!entry) throw new Error(`Missing function ${id}`);
    return entry.name;
  };
  const waitRuns = async (flow: string, minCount: number) => {
    let runs: FlowRunView[] = [];
    await waitUntil(`flow ${flow} to finish ${minCount} run(s)`, async () => {
      runs = await ok<FlowRunView[]>("automation.run.list", { flow, limit: 20, format: "document" });
      return (
        runs.length >= minCount &&
        runs.every((r) => r.state === "done" || r.state === "failed" || r.state === "suppressed")
      );
    });
    return runs;
  };

  // 7A. Live verify all 949 ready functions (literal + expression-wired) and all 571 starters
  const readyFunctions = functions.filter((f) => f.availability.state === "ready");
  const expectedRuntimeRefusals = new Set([
    "step_not_found",
    "step_forbidden",
    "connection_not_found",
    "connector_not_found",
    "dataconnection_missing",
    "table_missing",
    "function_restricted",
  ]);
  for (let i = 0; i < readyFunctions.length; i += 20) {
    const batch = readyFunctions.slice(i, i + 20);
    const literalDoc: FlowDocument = {
      document: head("l7-lit"),
      do: batch.map((fn, idx) => {
        const s = sample(fn.input as Record<string, unknown>);
        return {
          [`s${idx}`]: {
            call: fn.name,
            with: s && typeof s === "object" && !Array.isArray(s) ? (s as Record<string, unknown>) : {},
          },
        };
      }),
    };
    const res = await verifyDef(literalDoc);
    for (let idx = 0; idx < batch.length; idx++) {
      const fn = batch[idx];
      const prefix = `/do/${idx}/s${idx}`;
      const bad = res.findings.filter(
        (f) => f.severity === "error" && f.pointer?.startsWith(prefix) && !expectedRuntimeRefusals.has(f.code),
      );
      record(bad.length === 0, "l7_verify_fn_literal", fn.id, bad.map((b) => `${b.code}:${b.message}`).join(" | "));
    }

    const exprDoc: FlowDocument = {
      document: head("l7-expr"),
      input: { schema: { format: "json", document: { type: "object", properties: { val: { type: "string" } } } } },
      do: batch.map((fn, idx) => {
        const s = sample(fn.input as Record<string, unknown>);
        const obj = s && typeof s === "object" && !Array.isArray(s) ? { ...(s as Record<string, unknown>) } : {};
        const props = ((fn.input as Record<string, unknown>).properties ?? {}) as Record<
          string,
          Record<string, unknown>
        >;
        for (const [k, p] of Object.entries(props)) {
          if (p && p.type === "string" && !p.enum && !p.const) {
            obj[k] = "${ $workflow.input.val }";
            break;
          }
        }
        return { [`e${idx}`]: { call: fn.name, with: obj } };
      }),
    };
    const exprRes = await verifyDef(exprDoc);
    for (let idx = 0; idx < batch.length; idx++) {
      const fn = batch[idx];
      const prefix = `/do/${idx}/e${idx}`;
      const bad = exprRes.findings.filter(
        (f) =>
          f.pointer?.startsWith(prefix) &&
          (f.code === "input_check" ||
            f.code === "input_invalid" ||
            f.code === "step_invalid_input" ||
            f.code === "type_mismatch"),
      );
      record(bad.length === 0, "l7_verify_fn_expr", fn.id, bad.map((b) => `${b.code}:${b.message}`).join(" | "));
    }
  }

  const specialized = new Set([
    "files.folder.item.added",
    "files.folder.item.edited",
    "office.sheet.range.edited",
    "office.sheet.range.changed",
    "calendar.occurrence.due",
    "automation.table.record.added",
  ]);
  for (const starter of starters) {
    const seen =
      starter.type === "chat.organizationgoal.addressed"
        ? "${ $workflow.input.goal }"
        : "${ $workflow.input[0].subject }";
    const res = await verifyDef({
      document: head("l7-starter"),
      schedule: { on: { one: { with: { type: starter.type } } } },
      do: [{ step: { set: { seen } } }],
    });
    const errs = res.findings.filter((f) => f.severity === "error");
    const valid = specialized.has(starter.type) ? errs.length > 0 : errs.length === 0;
    record(valid, "l7_verify_starter", starter.type, errs.map((e) => `${e.code}:${e.message}`).join(" | "));
  }

  // 7B. Full-Stack 6-Step Composite Escalation Workflow:
  // Sheet Range (`A2:D10`) Changed -> office.sheet.read -> Nested Check If -> Meet + Calendar + Chat + Todo + Prep Doc!
  const space = await ok<{ id: string }>("chat.conversation.create", {
    kind: "space",
    name: "100M Composite Alerts",
    people: [],
  });
  {
    const sheet = await ok<{ id: string }>("office.document.create", {
      kind: "sheet",
      name: "Composite Escalation Sheet",
      rows: [
        ["Topic", "Severity", "Budget", "Owner"],
        ["Baseline", "P2", 500, "Ada"],
      ],
    });
    const { id: sheetId, name: sheetName } = (
      await ok<{ sheets: { id: string; name: string }[] }>("office.range.list", { id: sheet.id })
    ).sheets[0];

    let def: FlowDocument = withSheetWatch(
      { document: head("composite-sheet-6step", "6-Step Sheet Escalation"), do: [] },
      "office.sheet.range.changed",
      { file: sheet.id, sheet: sheetId, address: "A2:D10" },
    );
    def = insertTask(def, "/do", 0, "readSheet", {
      call: fnName("office.sheet.read"),
      with: { id: "${ $workflow.input[0].data.id }", sheetId: "${ $workflow.input[0].data.sheetId }", range: "A1:D5" },
      export: exportAs("readSheet"),
    }).document;
    const br = checkIfTask(
      def,
      { yes: "Escalate", no: "Ignore" },
      '${ $context.readSheet.values[1][1] == "P0" and $context.readSheet.values[1][2] >= 10000 }',
    );
    def = insertTask(def, "/do", 1, br.name, br.task).document;
    const [, brNode] = readFlow(def);
    if (brNode.kind === "branch") {
      def = insertTask(def, brNode.paths[0].sequence, 0, "createMeet", {
        call: fnName("meet.meeting.create"),
        with: { title: '${ "P0 War Room: " + $context.readSheet.values[1][0] }' },
        export: exportAs("createMeet"),
      }).document;
      def = insertTask(def, brNode.paths[0].sequence, 1, "createCal", {
        call: fnName("calendar.event.create"),
        with: {
          title: '${ "P0 War Room: " + $context.readSheet.values[1][0] }',
          description: '${ "Join: " + $context.createMeet.meeting.link }',
          time: { kind: "instant", start: "2027-01-10T10:00:00.000Z", end: "2027-01-10T10:30:00.000Z" },
        },
        export: exportAs("createCal"),
      }).document;
      def = insertTask(def, brNode.paths[0].sequence, 2, "createDoc", {
        call: fnName("office.document.create"),
        with: { kind: "doc", name: '${ "Incident Brief: " + $context.readSheet.values[1][0] }' },
        export: exportAs("createDoc"),
      }).document;
      def = insertTask(def, brNode.paths[0].sequence, 3, "createTodo", {
        call: fnName("todos.item.create"),
        with: { title: '${ "Follow up: " + $context.readSheet.values[1][0] }' },
        export: exportAs("createTodo"),
      }).document;
      def = insertTask(def, brNode.paths[0].sequence, 4, "notifyChat", {
        call: fnName("chat.message.send"),
        with: {
          conversation: space.id,
          text: '${ "Escalated! Meet=" + $context.createMeet.meeting.link + " Cal=" + $context.createCal.id }',
        },
        export: exportAs("notifyChat"),
      }).document;
    }

    const flow = await ok<FlowView>("automation.flow.create", { name: "6-Step Sheet Escalation", definition: def });
    await ok("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });

    // Edit identical value inside range -> changed MUST NOT fire!
    await ok("office.sheet.write", {
      id: sheet.id,
      sheet: sheetName,
      cell: "A2",
      rows: [["Baseline", "P2", 500, "Ada"]],
    });
    await new Promise((r) => setTimeout(r, 250));
    const noopRuns = await ok<FlowRunView[]>("automation.run.list", { flow: flow.id, limit: 10, format: "document" });
    record(noopRuns.length === 0, "l7_sheet_changed_ignores_noop", "same_value_rewrite", `runs=${noopRuns.length}`);

    // Real P0 value change -> fires full 6-step chain!
    await ok("office.sheet.write", {
      id: sheet.id,
      sheet: sheetName,
      cell: "A2",
      rows: [["Core Outage", "P0", 50000, "Ada"]],
    });
    const runs = await waitRuns(flow.id, 1);
    const detail = await ok<FlowRunView>("automation.run.get", { id: runs[0].id });
    const meetOk = Boolean(
      (detail.steps.find((s) => s.name === "createMeet")?.outputValue as { meeting?: { link?: string } })?.meeting
        ?.link,
    );
    const calOk = Boolean((detail.steps.find((s) => s.name === "createCal")?.outputValue as { id?: string })?.id);
    const docOk = Boolean((detail.steps.find((s) => s.name === "createDoc")?.outputValue as { id?: string })?.id);
    const todoOk = Boolean((detail.steps.find((s) => s.name === "createTodo")?.outputValue as { id?: string })?.id);
    const chatOk = Boolean((detail.steps.find((s) => s.name === "notifyChat")?.outputValue as { id?: string })?.id);
    record(
      detail.state === "done" && meetOk && calOk && docOk && todoOk && chatOk,
      "l7_composite_6step_escalation",
      "sheet_to_meet_cal_doc_todo_chat",
      `state=${detail.state} meet=${meetOk} cal=${calOk} doc=${docOk} todo=${todoOk} chat=${chatOk}`,
    );

    // YAML export -> import -> MCP verification
    const exported = await ok<{ format: string; content: string }>("automation.flow.export", {
      id: flow.id,
      format: "yaml",
    });
    const imported = await ok<{ flow: FlowView }>("automation.flow.import", {
      format: "yaml",
      content: exported.content,
      name: "Imported 6-Step Escalation",
    });
    const mcpFlow = await mcp("automation_flow_get", { id: imported.flow.id });
    record(
      !mcpFlow.error,
      "l7_yaml_mcp_roundtrip",
      "6step_export_import_mcp",
      mcpFlow.error ? mcpFlow.text : undefined,
    );
  }

  // 7C. Smart Scheduling + Calendar Offset + Cron Today-Bounds Digest
  {
    const primaryCal = (await ok<{ id: string }[]>("calendar.calendar.list", {}))[0].id;
    const offsetDef = withCalendarOffset(
      {
        document: head("l7-offset", "Offset -15m"),
        do: [
          {
            notify: {
              call: fnName("chat.message.send"),
              with: { conversation: space.id, text: '${ "Due: " + $workflow.input[0].data.event }' },
            },
          },
        ],
      },
      { calendar: primaryCal, anchor: "start", minutes: -15 },
    );
    const offsetFlow = await ok<FlowView>("automation.flow.create", { name: "Offset -15m", definition: offsetDef });
    await ok("automation.flow.turnon", { id: offsetFlow.id, revision: offsetFlow.draftRevision });
    record(true, "l7_offset_enable", "calendar_occurrence_due");

    const digestDef: FlowDocument = {
      document: { ...head("l7-digest", "Cron Digest"), metadata: { schedule: { timeZone: "Asia/Shanghai" } } },
      schedule: { cron: "0 9 * * 1-5" },
      do: [
        {
          listToday: {
            call: fnName("calendar.event.list"),
            with: { from: "${ $workflow.input.schedule.today.start }", to: "${ $workflow.input.schedule.today.end }" },
            export: exportAs("listToday"),
          },
        },
        {
          post: {
            call: fnName("chat.message.send"),
            with: {
              conversation: space.id,
              text: '${ "Meetings: " + ($context.listToday.occurrences | length | tostring) }',
            },
          },
        },
      ],
    };
    const digestFlow = await ok<FlowView>("automation.flow.create", { name: "Cron Digest", definition: digestDef });
    await ok("automation.flow.turnon", { id: digestFlow.id, revision: digestFlow.draftRevision });
    const startedDigest = await ok<{ run: string }>("automation.flow.run", { id: digestFlow.id, mode: "live" });
    let digestDetail!: FlowRunView;
    await waitUntil("l7 digest run", async () => {
      digestDetail = await ok<FlowRunView>("automation.run.get", { id: startedDigest.run });
      return digestDetail.state === "done" || digestDetail.state === "failed";
    });
    record(digestDetail.state === "done", "l7_cron_digest_exec", "today_bounds_digest", digestDetail.error?.message);
  }

  const durationMs = Math.round(performance.now() - started);
  return {
    layer: 7,
    name: LAYER_NAMES[7],
    combinations,
    passed,
    failed,
    durationMs,
    combosPerSec: durationMs > 0 ? Math.round((combinations / durationMs) * 1000) : combinations,
    failureCountsByCategory,
    sampleFailures,
  };
}

async function main() {
  const totalStart = performance.now();
  const workerCount = Math.max(2, Math.min(10, cpus().length - 1));
  const dataDir = mkdtempSync(join(tmpdir(), "ow-flow-100m-"));
  const config = readConfig({
    WORKSPACE_DATA: dataDir,
    WORKSPACE_EXCHANGE_UNIT_RUNTIME: "in-process",
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  const composed = await compose(config);
  const host = `127.0.0.1:${config.port}`;
  const call = async (id: string, input: object = {}) => {
    const response = await composed.app.inject({
      method: "POST",
      url: `/workspace-api/capabilities/${id}`,
      payload: input,
    });
    return { status: response.statusCode, body: response.json() };
  };
  const ok = async <T>(id: string, input: object = {}): Promise<T> => {
    const answer = await call(id, input);
    if (answer.status !== 200) throw new Error(`${id} failed (${answer.status}): ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const mcp = async (name: string, input: object) => {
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
    if (!parsed.result) return { error: true, text: parsed.error?.message ?? "no result", body: undefined };
    const text = parsed.result.content[0].text;
    return { error: Boolean(parsed.result.isError), text, body: parsed.result.isError ? undefined : JSON.parse(text) };
  };

  try {
    const starters = await ok<FlowStarter[]>("automation.starter.list", {});
    const functions = await ok<FlowFunction[]>("automation.function.list", {});
    const readyCount = functions.filter((f) => f.availability.state === "ready").length;
    console.log(
      `[100M Composite Suite] Catalog loaded: ${starters.length} starters, ${functions.length} functions (${readyCount} ready) | Workers: ${workerCount}`,
    );

    let scratchFlow = await ok<FlowView>("automation.flow.create", {
      name: "100M Scratch Verifier",
      definition: { document: head("scratch"), do: [{ noop: { set: { ok: true } } }] },
    });
    const verifyDef = async (definition: FlowDocument) => {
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

    const layersFlagIdx = process.argv.indexOf("--layers");
    const selected = new Set(
      layersFlagIdx !== -1 && process.argv[layersFlagIdx + 1]
        ? process.argv[layersFlagIdx + 1].split(",").map((s) => Number(s.trim()))
        : [1, 2, 3, 4, 5, 6, 7],
    );

    const summaries: LayerSummary[] = [];
    const logLayer = (s: LayerSummary) => {
      summaries.push(s);
      console.log(
        `[${s.failed === 0 ? "PASS" : "FAIL"}] ${s.name}\n  combos=${s.combinations.toLocaleString("en")} pass=${s.passed.toLocaleString("en")} fail=${s.failed.toLocaleString("en")} time=${(s.durationMs / 1000).toFixed(2)}s (${s.combosPerSec.toLocaleString("en")}/s)`,
      );
      if (s.failed > 0) {
        console.log(`  categories=${JSON.stringify(s.failureCountsByCategory)}`);
        for (const f of s.sampleFailures) {
          console.log(`    - [${f.category}] ${f.caseId}: ${f.detail}`);
        }
      }
    };

    if (selected.has(1)) logLayer(await runParallelLayer(1, workerCount, { starters, functions }));
    if (selected.has(2)) logLayer(await runParallelLayer(2, workerCount));
    if (selected.has(3)) logLayer(await runParallelLayer(3, workerCount));
    if (selected.has(4)) logLayer(await runParallelLayer(4, workerCount));
    if (selected.has(5)) logLayer(await runParallelLayer(5, workerCount));
    if (selected.has(6)) logLayer(await runParallelLayer(6, workerCount));
    if (selected.has(7)) logLayer(await runLayer7Live(starters, functions, ok, mcp, verifyDef));

    const totalCombinations = summaries.reduce((acc, s) => acc + s.combinations, 0);
    const totalPassed = summaries.reduce((acc, s) => acc + s.passed, 0);
    const totalFailed = summaries.reduce((acc, s) => acc + s.failed, 0);
    const totalDurationMs = Math.round(performance.now() - totalStart);
    const overallRate =
      totalDurationMs > 0 ? Math.round((totalCombinations / totalDurationMs) * 1000) : totalCombinations;

    console.log("\n======================================================================");
    console.log(`OPEN WORKSPACE 100M+ COMPOSITE FLOW COMBINATORIAL MATRIX SUMMARY`);
    console.log(
      `Total combinations: ${totalCombinations.toLocaleString("en")} | Passed: ${totalPassed.toLocaleString("en")} | Failed: ${totalFailed.toLocaleString("en")} | Time: ${(totalDurationMs / 1000).toFixed(2)}s (${overallRate.toLocaleString("en")}/s)`,
    );
    console.log("======================================================================");

    const jsonFlagIdx = process.argv.indexOf("--json");
    if (jsonFlagIdx !== -1 && process.argv[jsonFlagIdx + 1]) {
      writeFileSync(
        process.argv[jsonFlagIdx + 1],
        JSON.stringify(
          {
            workers: workerCount,
            starters: starters.length,
            functions: functions.length,
            readyFunctions: readyCount,
            totalCombinations,
            totalPassed,
            totalFailed,
            totalDurationMs,
            overallRate,
            summaries,
          },
          null,
          2,
        ),
      );
    }
    if (selected.size === 7 && totalCombinations < 100_000_000) {
      console.error(`ERROR: Expected at least 100,000,000 combinations, got ${totalCombinations}`);
      process.exitCode = 1;
    }
    if (totalFailed > 0) process.exitCode = 1;
  } finally {
    await composed.close();
    rmSync(dataDir, { recursive: true, force: true });
  }
}

await main();
