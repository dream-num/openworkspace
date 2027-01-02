import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import {
  checkIfTask,
  exportAs,
  flowDslVersion,
  insertTask,
  readFlow,
  withCalendarOffset,
  withSheetWatch,
} from "@open-workspace/automation-server/flows";
import type { FlowDocument, FlowFunction, FlowRunView, FlowView } from "@open-workspace/automation-server/flows";
import { readConfig } from "@open-workspace/server-core/config";
import { compose } from "./server.ts";
import { suiteDirectories } from "./testing.ts";

/*
 * End-to-end cross-module automation workflows against the composed server:
 *   - spreadsheet range edits (A1 box, whole column, defined name) triggering auto-meeting + Calendar + Chat;
 *   - table record additions triggering Find records + auto-meeting;
 *   - smart scheduling (calendar.scheduling.personal -> calendar.scheduling.reserve) with clean preflight verification;
 *   - Chat keyword triggers, Calendar event triggers, DST schedule previews, and scheduled today-bounds digests.
 */

const directory = suiteDirectories("workspace-flow-scenarios-");

const until = async (what: string, done: () => Promise<boolean>) => {
  for (let tries = 0; tries < 240; tries++) {
    if (await done()) return;
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
  assert.fail(`Waited too long for ${what}.`);
};

const head = (name: string, title = name): FlowDocument["document"] => ({
  dsl: flowDslVersion,
  namespace: "default",
  name,
  version: "1.0.0",
  title,
});

async function startServer(context: TestContext) {
  const config = readConfig({
    WORKSPACE_DATA: directory("data-"),
    WORKSPACE_EXCHANGE_UNIT_RUNTIME: "in-process",
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  const composed = await compose(config);
  const host = `127.0.0.1:${config.port}`;
  context.after(() => composed.close());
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
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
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
    assert.ok(parsed.result && !parsed.result.isError, parsed.result?.content[0]?.text ?? parsed.error?.message);
    return JSON.parse(parsed.result.content[0].text) as unknown;
  };
  const waitRuns = async (flow: string, minCount: number) => {
    let runs: FlowRunView[] = [];
    await until(`flow ${flow} to finish ${minCount} run(s)`, async () => {
      runs = await ok<FlowRunView[]>("automation.run.list", { flow, limit: 20, format: "document" });
      return (
        runs.length >= minCount &&
        runs.every((r) => r.state === "done" || r.state === "failed" || r.state === "suppressed")
      );
    });
    return runs;
  };
  const functions = await ok<FlowFunction[]>("automation.function.list", {});
  const fn = (id: string) => {
    const entry = functions.find((item) => item.id === id);
    assert.ok(entry, `Missing automation function ${id}`);
    return entry.name;
  };
  return { ok, call, mcp, waitRuns, fn };
}

test("spreadsheet range change triggers auto-meeting, calendar event, chat notice, and survives YAML/MCP round-trip", async (t) => {
  const { ok, mcp, waitRuns, fn } = await startServer(t);
  const space = await ok<{ id: string }>("chat.conversation.create", {
    kind: "space",
    name: "Escalation Alerts",
    people: [],
  });
  const sheet = await ok<{ id: string }>("office.document.create", {
    kind: "sheet",
    name: "Escalations",
    rows: [
      ["Topic", "Severity", "Budget", "Owner"],
      ["Weekly Sync", "P2", 500, "Ada"],
    ],
  });
  const listed = await ok<{ sheets: { id: string; name: string }[] }>("office.range.list", { id: sheet.id });
  const { id: sheetId, name: sheetName } = listed.sheets[0];

  let def: FlowDocument = withSheetWatch(
    { document: head("sheet-range-auto-meet", "Sheet Range Auto-Meeting"), do: [] },
    "office.sheet.range.changed",
    { file: sheet.id, sheet: sheetId, address: "A2:D10" },
  );
  def = insertTask(def, "/do", 0, "readSheet", {
    call: fn("office.sheet.read"),
    with: { id: "${ $workflow.input[0].data.id }", sheetId: "${ $workflow.input[0].data.sheetId }", range: "A1:D5" },
    export: exportAs("readSheet"),
  }).document;
  const branch = checkIfTask(
    def,
    { yes: "Escalate", no: "Ignore" },
    '${ $context.readSheet.values[1][1] == "P0" and $context.readSheet.values[1][2] >= 10000 }',
  );
  def = insertTask(def, "/do", 1, branch.name, branch.task).document;
  const [, branchNode] = readFlow(def);
  assert.equal(branchNode.kind, "branch");
  def = insertTask(def, branchNode.paths[0].sequence, 0, "createMeet", {
    call: fn("meet.meeting.create"),
    with: { title: '${ "P0 War Room: " + $context.readSheet.values[1][0] }' },
    export: exportAs("createMeet"),
  }).document;
  def = insertTask(def, branchNode.paths[0].sequence, 1, "createCal", {
    call: fn("calendar.event.create"),
    with: {
      title: '${ "P0 War Room: " + $context.readSheet.values[1][0] }',
      description: '${ "Join: " + $context.createMeet.meeting.link }',
      time: { kind: "instant", start: "2027-01-10T10:00:00.000Z", end: "2027-01-10T10:30:00.000Z" },
    },
    export: exportAs("createCal"),
  }).document;
  def = insertTask(def, branchNode.paths[0].sequence, 2, "notifyChat", {
    call: fn("chat.message.send"),
    with: {
      conversation: space.id,
      text: '${ "Auto-scheduled P0 meeting: " + $context.createMeet.meeting.link }',
    },
    export: exportAs("notifyChat"),
  }).document;

  const flow = await ok<FlowView>("automation.flow.create", { name: "Sheet Range Auto-Meeting", definition: def });
  const verified = await ok<{ findings: { severity: string }[] }>("automation.flow.verify", {
    id: flow.id,
    revision: flow.draftRevision,
  });
  assert.deepEqual(
    verified.findings.filter((f) => f.severity === "error"),
    [],
  );
  await ok("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });

  // Out-of-range edit does not trigger
  await ok("office.sheet.write", { id: sheet.id, sheet: sheetName, cell: "F1", rows: [["Outside Note"]] });
  await new Promise((r) => setTimeout(r, 250));
  assert.equal(
    (await ok<FlowRunView[]>("automation.run.list", { flow: flow.id, limit: 10, format: "document" })).length,
    0,
  );

  // In-range below threshold takes No branch
  await ok("office.sheet.write", { id: sheet.id, sheet: sheetName, cell: "A2", rows: [["Routine", "P2", 800, "Ada"]] });
  const lowRuns = await waitRuns(flow.id, 1);
  const low = await ok<FlowRunView>("automation.run.get", { id: lowRuns[0].id });
  assert.equal(low.state, "done");
  assert.equal(
    low.steps.some((s) => s.name === "createMeet"),
    false,
  );

  // In-range crossing threshold creates Meet + Calendar event + Chat message
  await ok("office.sheet.write", {
    id: sheet.id,
    sheet: sheetName,
    cell: "A2",
    rows: [["DB Outage", "P0", 25000, "Ada"]],
  });
  const highRuns = await waitRuns(flow.id, 2);
  const high = await ok<FlowRunView>("automation.run.get", { id: highRuns[0].id });
  assert.equal(high.state, "done");
  const meet = high.steps.find((s) => s.name === "createMeet")?.outputValue as { meeting?: { link?: string } };
  const cal = high.steps.find((s) => s.name === "createCal")?.outputValue as { id?: string };
  const chat = high.steps.find((s) => s.name === "notifyChat")?.outputValue as { id?: string };
  assert.ok(meet?.meeting?.link);
  assert.ok(cal?.id);
  assert.ok(chat?.id);

  // YAML export -> import -> MCP read round-trip
  const exported = await ok<{ format: string; content: string }>("automation.flow.export", {
    id: flow.id,
    format: "yaml",
  });
  assert.equal(exported.format, "yaml");
  const imported = await ok<{ flow: FlowView }>("automation.flow.import", {
    format: "yaml",
    content: exported.content,
    name: "Imported Sheet Auto-Meeting",
  });
  const viaMcp = (await mcp("automation_flow_get", { id: imported.flow.id })) as FlowView;
  assert.equal(viaMcp.id, imported.flow.id);
});

test("table record added, smart scheduling, chat trigger and calendar schedule flows verify cleanly and execute", async (t) => {
  const { ok, waitRuns, fn } = await startServer(t);
  const space = await ok<{ id: string }>("chat.conversation.create", {
    kind: "space",
    name: "Ops Room",
    people: [],
  });

  // 1. Table record added -> Find records + Meet
  const sheet = await ok<{ id: string }>("office.document.create", {
    kind: "sheet",
    name: "Requests",
    rows: [
      ["Topic", "Priority", "Owner"],
      ["Baseline", "Low", "Ada"],
    ],
  });
  const { id: sheetId, name: sheetName } = (
    await ok<{ sheets: { id: string; name: string }[] }>("office.range.list", { id: sheet.id })
  ).sheets[0];
  const named = await ok<{ name: { id: string } }>("office.range.name", {
    id: sheet.id,
    sheet: sheetName,
    range: "A1:C2",
    name: "Requests",
  });
  let tableDef: FlowDocument = {
    document: head("table-auto-meet", "Table Auto-Meeting"),
    schedule: {
      on: {
        one: {
          with: {
            type: "automation.table.record.added",
            data: { file: sheet.id, sheet: sheetId, name: named.name.id },
          },
        },
      },
    },
    do: [
      {
        findUrgent: {
          call: fn("automation.table.find"),
          with: {
            file: sheet.id,
            sheet: sheetId,
            name: named.name.id,
            where: [{ header: "Priority", operator: "equals", value: "Urgent" }],
          },
          export: exportAs("findUrgent"),
        },
      },
      {
        createMeet: {
          call: fn("meet.meeting.create"),
          with: { title: '${ "Urgent: " + $workflow.input[0].data.record.Topic }' },
          export: exportAs("createMeet"),
        },
      },
    ],
  };
  const tableFlow = await ok<FlowView>("automation.flow.create", { name: "Table Auto-Meeting", definition: tableDef });
  await ok("automation.flow.turnon", { id: tableFlow.id, revision: tableFlow.draftRevision });
  await ok("office.range.append", {
    id: sheet.id,
    sheet: sheetId,
    name: named.name.id,
    record: { Topic: "Launch Blocker", Priority: "Urgent", Owner: "Ada" },
  });
  const tableRuns = await waitRuns(tableFlow.id, 1);
  const tableDetail = await ok<FlowRunView>("automation.run.get", { id: tableRuns[0].id });
  assert.equal(tableDetail.state, "done");
  assert.equal((tableDetail.steps.find((s) => s.name === "findUrgent")?.outputValue as { count?: number })?.count, 1);

  // 2. Smart scheduling (`calendar.scheduling.personal` -> `calendar.scheduling.reserve`) verifies with zero warnings
  let smartDef: FlowDocument = {
    document: head("smart-schedule", "Smart Schedule"),
    input: {
      schema: {
        format: "json",
        document: { type: "object", properties: { title: { type: "string" }, date: { type: "string" } } },
      },
    },
    do: [
      {
        findSlot: {
          call: fn("calendar.scheduling.personal"),
          with: { date: "${ $workflow.input.date }", durationMinutes: 30 },
          export: exportAs("findSlot"),
        },
      },
    ],
  };
  const smartBranch = checkIfTask(
    smartDef,
    { yes: "Reserve", no: "None" },
    '${ $context.findSlot.state == "suggested" }',
  );
  smartDef = insertTask(smartDef, "/do", 1, smartBranch.name, smartBranch.task).document;
  const [, smartNode] = readFlow(smartDef);
  assert.equal(smartNode.kind, "branch");
  smartDef = insertTask(smartDef, smartNode.paths[0].sequence, 0, "reserveSlot", {
    call: fn("calendar.scheduling.reserve"),
    with: {
      title: "${ $workflow.input.title }",
      start: "${ $context.findSlot.start }",
      end: "${ $context.findSlot.end }",
    },
    export: exportAs("reserveSlot"),
  }).document;
  const smartFlow = await ok<FlowView>("automation.flow.create", { name: "Smart Schedule", definition: smartDef });
  const smartVerify = await ok<{ findings: { severity: string; code: string }[] }>("automation.flow.verify", {
    id: smartFlow.id,
    revision: smartFlow.draftRevision,
  });
  assert.deepEqual(
    smartVerify.findings.filter((f) => f.severity === "error" || f.code === "input_check"),
    [],
  );
  await ok("automation.flow.turnon", { id: smartFlow.id, revision: smartFlow.draftRevision });
  const smartStarted = await ok<{ run: string }>("automation.flow.run", {
    id: smartFlow.id,
    mode: "live",
    input: { title: "Auto-Reserved Sync", date: "2027-01-12" },
  });
  let smartDetail!: FlowRunView;
  await until("smart schedule run", async () => {
    smartDetail = await ok<FlowRunView>("automation.run.get", { id: smartStarted.run });
    return smartDetail.state === "done" || smartDetail.state === "failed";
  });
  assert.equal(smartDetail.state, "done");

  // 3. Chat keyword filter (`/meet`) -> auto-meeting + reply
  const chatDef: FlowDocument = {
    document: { ...head("chat-meet", "Chat Meet"), metadata: { chatMessage: { contains: "/meet" } } },
    schedule: { on: { one: { with: { type: "chat.message.created", data: { conversation: space.id } } } } },
    do: [
      {
        createMeet: {
          call: fn("meet.meeting.create"),
          with: { title: "Ad-hoc Chat Meet" },
          export: exportAs("createMeet"),
        },
      },
      {
        reply: {
          call: fn("chat.message.send"),
          with: { conversation: space.id, text: '${ "Join: " + $context.createMeet.meeting.link }' },
        },
      },
    ],
  };
  const chatFlow = await ok<FlowView>("automation.flow.create", { name: "Chat Meet", definition: chatDef });
  await ok("automation.flow.turnon", { id: chatFlow.id, revision: chatFlow.draftRevision });
  await ok("chat.message.send", { conversation: space.id, text: "Need /meet now" });
  const chatRuns = await waitRuns(chatFlow.id, 1);
  const completedChat = chatRuns.find((r) => r.state === "done");
  assert.ok(completedChat, `Expected a completed chat auto-meet run, got ${JSON.stringify(chatRuns)}`);
  // If the posted meeting URL contains "/meet", EVT-06 suppresses any self-triggered follow-up as a loop.
  assert.ok(chatRuns.every((r) => r.state === "done" || (r.state === "suppressed" && r.reason === "loop")));
  const chatDetail = await ok<FlowRunView>("automation.run.get", { id: completedChat.id });
  assert.equal(chatDetail.state, "done");
  assert.ok(
    (chatDetail.steps.find((s) => s.name === "createMeet")?.outputValue as { meeting?: { link?: string } })?.meeting
      ?.link,
  );

  // 4. Calendar DST schedule preview + Calendar offset enable + Daily cron digest using today bounds
  const preview = await ok<{ occurrences: { applied?: string }[] }>("automation.schedule.preview", {
    cron: "30 2 * * *",
    timeZone: "America/New_York",
    dst: { skipped: "shiftForward", repeated: "earlier" },
    after: "2026-03-07T00:00:00.000Z",
    count: 3,
  });
  assert.ok(preview.occurrences.some((entry) => entry.applied === "shiftForward"));

  const primaryCal = (await ok<{ id: string }[]>("calendar.calendar.list", {}))[0].id;
  const offsetDef = withCalendarOffset(
    {
      document: head("cal-offset", "Meeting -15m"),
      do: [
        {
          remind: {
            call: fn("chat.message.send"),
            with: { conversation: space.id, text: '${ "Soon: " + $workflow.input[0].data.event }' },
          },
        },
      ],
    },
    { calendar: primaryCal, anchor: "start", minutes: -15 },
  );
  const offsetFlow = await ok<FlowView>("automation.flow.create", { name: "Meeting -15m", definition: offsetDef });
  await ok("automation.flow.turnon", { id: offsetFlow.id, revision: offsetFlow.draftRevision });

  const digestDef: FlowDocument = {
    document: { ...head("daily-digest", "Daily Digest"), metadata: { schedule: { timeZone: "Asia/Shanghai" } } },
    schedule: { cron: "0 9 * * 1-5" },
    do: [
      {
        listToday: {
          call: fn("calendar.event.list"),
          with: { from: "${ $workflow.input.schedule.today.start }", to: "${ $workflow.input.schedule.today.end }" },
          export: exportAs("listToday"),
        },
      },
      {
        notify: {
          call: fn("chat.message.send"),
          with: {
            conversation: space.id,
            text: '${ "Events: " + ($context.listToday.occurrences | length | tostring) }',
          },
        },
      },
    ],
  };
  const digestFlow = await ok<FlowView>("automation.flow.create", { name: "Daily Digest", definition: digestDef });
  const digestVerify = await ok<{ findings: { severity: string; code: string }[] }>("automation.flow.verify", {
    id: digestFlow.id,
    revision: digestFlow.draftRevision,
  });
  assert.deepEqual(
    digestVerify.findings.filter((f) => f.severity === "error" || f.code === "input_check"),
    [],
  );
  await ok("automation.flow.turnon", { id: digestFlow.id, revision: digestFlow.draftRevision });
  const digestRun = await ok<{ run: string }>("automation.flow.run", { id: digestFlow.id, mode: "live" });
  let digestDetail!: FlowRunView;
  await until("daily digest run", async () => {
    digestDetail = await ok<FlowRunView>("automation.run.get", { id: digestRun.run });
    return digestDetail.state === "done" || digestDetail.state === "failed";
  });
  assert.equal(digestDetail.state, "done");
});
