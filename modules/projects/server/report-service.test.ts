import assert from "node:assert/strict";
import { test } from "node:test";
import { approvalRequestStatuses } from "@open-workspace/core/approvals";
import type { ExecutionContext } from "@open-workspace/core/context";
import {
  GOAL_ADVISOR_FINDING_KINDS,
  GOAL_ADVISOR_SEVERITIES,
  GOAL_ADVISOR_STATUSES,
  GOAL_REPORT_FORMATS,
  GOAL_WATCH_KINDS,
  GOAL_WATCH_STATUSES,
  PROJECT_STATES,
} from "@open-workspace/core/projects";
import { compareCatalogs } from "@open-workspace/intl/messages";
import type { Authorization } from "@open-workspace/server-core/authorization";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { Documents } from "@open-workspace/server-core/documents";
import type { Events } from "@open-workspace/server-core/events";
import { productLocalization } from "@open-workspace/server-core/localization";
import type { ModelService } from "@open-workspace/server-core/models";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import { createGoalAdvisorService } from "./project-advisor-service.ts";
import { memoryProjectsRepository } from "./project-repository.ts";
import { createProjectsService } from "./project-service.ts";
import { createGoalWatchService } from "./project-watch-service.ts";
import { createGoalReportService } from "./report-service.ts";
import { memoryProjectRecordsRepository } from "./repository.ts";

const asUser = (id: string, name: string): ExecutionContext => ({
  workspace: "ws-1",
  role: "member",
  actor: { id, name, kind: "person" },
  scopes: ["read", "write"],
  channel: "http",
  requestId: "req-rep-1",
});

test("retrospective templates cover approval and task states in both languages", async () => {
  assert.deepEqual(await compareCatalogs(english, chinese), []);
  for (const [group, values] of Object.entries({
    state: PROJECT_STATES,
    kind: [...GOAL_ADVISOR_FINDING_KINDS, ...GOAL_WATCH_KINDS],
    severity: GOAL_ADVISOR_SEVERITIES,
    status: [...GOAL_ADVISOR_STATUSES, ...GOAL_WATCH_STATUSES],
    format: GOAL_REPORT_FORMATS,
  })) {
    for (const value of values) {
      const id = `projects.report.${group}.${value}`;
      assert.ok(id in english && id in chinese, id);
    }
  }
  for (const status of [
    ...approvalRequestStatuses,
    "task.pending",
    "task.open",
    "task.done",
    "task.dismissed",
  ] as const) {
    const key = `projects.review.${status}` as const;
    assert.ok(english[key], key);
    assert.ok(chinese[key], key);
  }
});

test("GoalReportService generates SmartDoc, Slides, and Briefing Site with companion links, verified [E#] anchors, and fail-closed resource lookup", async () => {
  const publishedEvents: Array<{ type: string; data: Record<string, unknown> }> = [];
  const events = {
    async publish(_ctx: ExecutionContext, type: string, data: Record<string, unknown>) {
      publishedEvents.push({ type, data });
    },
  } as unknown as Events;

  const projectRecordsRepository = memoryProjectRecordsRepository();
  const goalsRepository = memoryProjectsRepository();
  const hidden = new Set<string>();
  const goalsService = createProjectsService({
    goalsRepository,
    projectRecordsRepository,
    events,
    authorization: {
      register() {},
      async check(ctx: ExecutionContext, _source: unknown, action: string) {
        if (ctx.actor.id === "viewer" && action === "read") return { role: "viewer", capabilities: {} };
        if (ctx.actor.id !== "ada") throw new Error("Access denied");
        return { role: "manager", capabilities: { canManageAccess: true } };
      },
    } as unknown as Authorization,
    documents: () =>
      ({
        async find(_caller: unknown, id: string) {
          if (hidden.has(id)) return undefined;
          return { id, name: "Acme Q4 Quote.xlsx", kind: "sheet", createdAt: 1 };
        },
        async allowed() {
          return true;
        },
      }) as unknown as Documents,
    capabilities: () =>
      ({
        definitions: () =>
          ["office.version.snapshot", "sites.project.get", "approvals.request.get"].map((id) => ({
            id,
            kind: "query",
            effect: "none",
          })),
        grantAllows: async () => true,
        async execute(id: string, input: { site?: string; id?: string }) {
          if (id === "approvals.request.get") return { id: input.id };
          if (id === "sites.project.get") return { id: input.site };
          assert.equal(id, "office.version.snapshot");
          return { fileId: "sheet-acme", kind: "sheet", nativeRevision: 14, currentRevision: 14, snapshot: {} };
        },
      }) as unknown as CapabilityRegistry,
    goalPolicy: () => ({
      async getPolicy() {
        return {
          workspaceId: "ws-1",
          mode: "everyone",
          groupIds: [],
          departmentIds: [],
          userIds: [],
          updatedBy: "ada",
          updatedAt: new Date().toISOString(),
          version: 1,
        };
      },
      async setPolicy() {
        return {
          workspaceId: "ws-1",
          mode: "everyone" as const,
          groupIds: [],
          departmentIds: [],
          userIds: [],
          updatedBy: "ada",
          updatedAt: new Date().toISOString(),
          version: 1,
        };
      },
      async canInitiateGoal() {
        return { allowed: true, mode: "everyone" as const };
      },
    }),
  });
  const advisorService = createGoalAdvisorService({
    goalsRepository,
    goalsService,
    policyService: undefined as unknown as Parameters<typeof createGoalAdvisorService>[0]["policyService"],
    events,
  });
  const watchService = createGoalWatchService({
    goalsRepository,
    goalsService,
    advisorService,
    events,
  });

  const executedCalls: Array<{ cap: string; input: Record<string, unknown>; idempotencyKey?: string }> = [];
  let seq = 0;
  const registry = {
    async execute(cap: string, input: Record<string, unknown>, ctx?: ExecutionContext) {
      executedCalls.push({ cap, input, idempotencyKey: ctx?.idempotencyKey });
      seq += 1;
      if (cap === "approvals.request.get" && input.id === "budget")
        return { id: input.id, title: "Media budget", status: "returned" };
      if (cap === "sites.project.create") return { id: `site-${seq}` };
      if (cap === "office.document.create") return { id: `file-${seq}` };
      throw new Error(`Unexpected capability: ${cap}`);
    },
  } as unknown as CapabilityRegistry;

  let modelCalled = false;
  let modelResponse: string | undefined;
  const models = {
    async configured() {
      return true;
    },
    async generate() {
      modelCalled = true;
      if (modelResponse !== undefined) return { text: modelResponse };
      return {
        text: JSON.stringify({
          executiveSummary: "Acme Q4 Quote v2 was approved by Bob under standard enterprise terms [E1].",
          keyHighlights: ["Quote sheet v2 pinned and approved [E1]"],
          risksAndConditions: ["Monitor post-approval unlock events on Acme Quote [E1]"],
          nextSteps: ["Share Briefing Site with Finance leadership"],
        }),
      };
    },
  } as unknown as ModelService;

  const reportService = createGoalReportService({
    goalsRepository,
    goalsService,
    advisorService,
    watchService,
    capabilities: () => registry,
    models: () => models,
    events,
  });

  const ada = asUser("ada", "Ada");
  const outsider = asUser("eve", "Eve");

  const goal = await goalsService.createGoal(ada, {
    title: "Approve Q4 Acme Quote",
    summary: "Finalize enterprise discount tier for Acme Corp.",
    bindings: [
      {
        resource: { workspace: "ws-1", type: "drive.file", id: "sheet-acme" },
        bindingRole: "primary_artifact",
        title: "Acme Q4 Quote.xlsx",
        pinnedRevision: "collab:14",
        pinnedNativeRevision: 14,
      },
    ],
  });

  await assert.rejects(
    reportService.generateReport(asUser("viewer", "Viewer"), {
      projectId: goal.id,
      format: "smartdoc",
    }),
    /Access denied/,
  );
  assert.equal(executedCalls.length, 0);

  // 1. Smart Doc report (model-synthesized, with outer idempotencyKey derived for nested artifact call)
  const docReport = await reportService.generateReport(
    { ...ada, idempotencyKey: "copilot.run:r1:call1" },
    {
      projectId: goal.id,
      format: "smartdoc",
      audience: "VP Sales",
      prompt: "Highlight approved pricing and audit trail",
    },
  );
  assert.equal(modelCalled, true);
  assert.equal(docReport.format, "smartdoc");
  assert.equal(docReport.resource.type, "drive.file");
  assert.equal(docReport.href, `#/file/${docReport.resource.id}`);
  assert.equal(docReport.evidenceRefs.length, 1);
  assert.equal(docReport.evidenceRefs[0]?.tag, "E1");
  assert.match(docReport.evidenceRefs[0]!.href, /viewSnapshot=1.*nativeRevision=14/);

  const docCall = executedCalls.find((c) => c.cap === "office.document.create" && c.input.kind === "smartdoc");
  assert.ok(docCall);
  assert.equal(docCall.idempotencyKey, "copilot.run:r1:call1:report-artifact");
  assert.match(String(docCall.input.text), /Acme Q4 Quote v2 was approved/);
  assert.match(String(docCall.input.text), /\[E1\]/);

  // 2. Slide deck report
  const slideReport = await reportService.generateReport(ada, {
    projectId: goal.id,
    format: "slide",
    title: "Acme Quote Board Deck",
  });
  assert.equal(slideReport.format, "slide");
  const slideCall = executedCalls.find((c) => c.cap === "office.document.create" && c.input.kind === "slide");
  assert.ok(slideCall);
  assert.ok(Array.isArray(slideCall.input.slides) && (slideCall.input.slides as unknown[]).length >= 4);

  // 3. Briefing Site auto-linking companion SmartDoc & Slides
  const siteReport = await reportService.generateReport(ada, {
    projectId: goal.id,
    format: "site",
    audience: "Executive Committee",
  });
  assert.equal(siteReport.format, "site");
  assert.equal(siteReport.resource.type, "sites.site");
  assert.equal(siteReport.href, `#/file/${siteReport.resource.id}`);
  assert.deepEqual(new Set(siteReport.companionReportIds), new Set([docReport.id, slideReport.id]));

  const siteCall = executedCalls.find((c) => c.cap === "sites.project.create");
  assert.ok(siteCall);
  const siteFiles = siteCall.input.files as Array<{ path: string; content: string }>;
  const html = siteFiles.find((f) => f.path === "index.html")?.content ?? "";
  assert.match(html, /Companion Materials/);
  assert.match(html, /Acme Quote Board Deck/);
  assert.match(html, /viewSnapshot=1/);

  // 4. List reports & lookup by resource (fail-closed for outsiders)
  const listed = await reportService.listReports(ada, goal.id);
  assert.equal(listed.length, 3);

  const adaLookup = await reportService.reportForResource(ada, { type: "drive.file", id: docReport.resource.id });
  assert.equal(adaLookup.report?.id, docReport.id);

  const eveLookup = await reportService.reportForResource(outsider, { type: "drive.file", id: docReport.resource.id });
  assert.equal(eveLookup.report, undefined);

  hidden.add("sheet-acme");
  const redacted = await reportService.reportForResource(ada, docReport.resource);
  assert.deepEqual(redacted.report?.evidenceRefs, []);
  hidden.add(docReport.resource.id);
  assert.deepEqual(await reportService.reportForResource(ada, docReport.resource), {});
  const remaining = await reportService.listReports(ada, goal.id);
  assert.ok(
    !remaining.some((report) => report.id === docReport.id || report.companionReportIds.includes(docReport.id)),
  );
  hidden.clear();

  // 5. Smart Doc escapes colon-prefixed tokens (`14:30`, `1:2`) so remark-directive never rejects reports
  await reportService.generateReport(ada, {
    projectId: goal.id,
    format: "smartdoc",
    title: "Q4 Review 14:30 Ratio 1:2",
  });
  const escapedCall = executedCalls
    .filter((c) => c.cap === "office.document.create" && c.input.kind === "smartdoc")
    .at(-1);
  assert.ok(escapedCall);
  assert.match(String(escapedCall.input.text), /14\\:30/);
  assert.match(String(escapedCall.input.text), /1\\:2/);

  const reviewService = createGoalReportService({
    goalsRepository,
    goalsService,
    advisorService,
    watchService,
    capabilities: () => registry,
    events,
  });
  const launch = await goalsService.createGoal(ada, {
    title: "Launch",
    summary: "Prepare a launch checklist",
    bindings: ["budget", "revoked"].map((id) => ({
      bindingRole: "approval" as const,
      resource: { workspace: ada.workspace, type: "approvals.request", id },
    })),
  });
  for (const uiLocale of ["en-US", "zh-CN"]) {
    const report = await reviewService.generateReport(
      { ...ada, localization: { ...productLocalization, uiLocale } },
      {
        projectId: launch.id,
        format: "doc",
        useModel: false,
        prompt: "Internal drafting instructions",
        reviewNotes:
          uiLocale === "zh-CN"
            ? "总结：已上线 9 家。请简要总结。"
            : "Draft approved yesterday. Please summarize briefly.",
      },
    );
    const body = String(executedCalls.at(-1)?.input.text);
    assert.ok(body.includes("Prepare a launch checklist"));
    assert.ok(body.includes(uiLocale === "zh-CN" ? "总结：已上线 9 家。" : "Draft approved yesterday."));
    assert.doesNotMatch(body, /Please summarize|请简要总结/);
    assert.doesNotMatch(body, /Internal drafting instructions|No decisions|revoked|Executive Summary/);
    assert.ok(
      body.includes(
        uiLocale === "zh-CN" ? "已退回修改 · Media budget [E1]" : "Returned for changes · Media budget [E1]",
      ),
    );
    assert.deepEqual(
      report.evidenceRefs.map((ref) => ref.href),
      ["#/approvals/budget"],
    );
  }

  modelCalled = false;
  for (const format of ["doc", "smartdoc", "slide", "site"] as const) {
    const report = await reportService.generateReport(
      { ...ada, localization: { ...productLocalization, uiLocale: "zh-CN" } },
      {
        projectId: launch.id,
        format,
        purpose: "progress",
        useModel: false,
        audience: "Marketing",
        prompt: "Do not copy",
      },
    );
    const output = JSON.stringify(executedCalls.at(-1)?.input);
    assert.equal(report.generatedByKind, "template");
    assert.equal(report.modelFallback, false);
    assert.equal(modelCalled, false);
    assert.match(output, /进度汇报/);
    assert.match(output, /Marketing/);
    assert.match(output, /Media budget/);
    assert.doesNotMatch(output, /Do not copy|revoked|Executive Summary/);
    assert.deepEqual(
      report.evidenceRefs.map((ref) => ref.href),
      ["#/approvals/budget"],
    );
    assert.equal(report.href, `#/file/${report.resource.id}`);
  }
  for (const format of ["doc", "smartdoc", "slide", "site"] as const) {
    await reportService.generateReport(
      { ...ada, localization: { ...productLocalization, uiLocale: "zh-CN" } },
      {
        projectId: launch.id,
        format,
        useModel: false,
        title: "OpenAI / Microsoft",
      },
    );
    const output = JSON.stringify(executedCalls.at(-1)?.input);
    assert.match(output, /OpenAI \/ Microsoft/);
    assert.match(output, /执行摘要/);
    assert.doesNotMatch(output, /Executive Summary|Project Sources|Project Briefing/);
    if (format === "site") assert.ok(output.includes('lang=\\"zh-CN\\"'));
  }
  await assert.rejects(
    reportService.generateReport(ada, {
      projectId: launch.id,
      format: "slide",
      purpose: "retrospective",
    }),
    { code: "invalid_input" },
  );
  for (modelResponse of ["{}", "not JSON", JSON.stringify({ executiveSummary: "Unverified [E999]" })]) {
    const fallback = await reportService.generateReport(ada, {
      projectId: launch.id,
      format: "doc",
      purpose: "progress",
      useModel: true,
    });
    assert.equal(fallback.generatedByKind, "template");
    assert.equal(fallback.modelFallback, true);
    const body = String(executedCalls.at(-1)?.input.text);
    assert.match(body, /Media budget \[E1\]/);
    assert.doesNotMatch(body, /Unverified/);
  }
  for (const purpose of ["retrospective", "progress"] as const) {
    modelResponse = JSON.stringify(
      purpose === "progress" ? { awaitingApproval: "E1" } : { N1: "outcome", N2: "gap", N3: "improvement" },
    );
    const result = await reportService.generateReport(ada, {
      projectId: launch.id,
      format: "doc",
      purpose,
      useModel: true,
      ...(purpose === "retrospective" && {
        reviewNotes:
          "We finished the pilot. We used an old price list. Next time, use a checklist. Please summarize briefly.",
      }),
    });
    assert.equal(result.generatedByKind, "model");
    assert.equal(result.modelFallback, false);
    const text = String(executedCalls.at(-1)?.input.text);
    assert.equal(text.split("Returned for changes · Media budget [E1]").length, 2);
    assert.doesNotMatch(text, /Please summarize/);
    if (purpose === "retrospective") {
      assert.match(text, /We used an old price list/);
      assert.match(text, /## Summary\n\n• We finished the pilot\./);
      assert.match(text, /What to change next time/);
      assert.doesNotMatch(text, /Progress at a glance/);
    } else {
      assert.match(text, /Needs approval/);
      assert.doesNotMatch(text, /What to change next time/);
    }
  }
  modelResponse = JSON.stringify({ N1: "improvement" });
  const misclassified = await reportService.generateReport(ada, {
    projectId: launch.id,
    format: "doc",
    purpose: "retrospective",
    reviewNotes: "We finished the pilot.",
  });
  assert.equal(misclassified.modelFallback, true);
  assert.doesNotMatch(String(executedCalls.at(-1)?.input.text), /What to change next time/);
  await goalsService.archiveGoal(ada, goal.id);
  const count = executedCalls.length;
  await assert.rejects(
    reportService.generateReport(ada, {
      projectId: goal.id,
      format: "smartdoc",
    }),
    { code: "precondition_failed" },
  );
  assert.equal(executedCalls.length, count);
  assert.equal(publishedEvents.filter((e) => e.type === "projects.project.report.generated").length, 20);

  const empty = await goalsService.createGoal(ada, { title: "Planning" });
  modelCalled = false;
  const noChoices = await reportService.generateReport(ada, {
    projectId: empty.id,
    format: "doc",
    purpose: "retrospective",
    useModel: true,
  });
  assert.equal(modelCalled, false);
  assert.equal(noChoices.generatedByKind, "template");
  assert.equal(noChoices.modelFallback, false);

  const weekly = createGoalReportService({
    goalsRepository,
    advisorService,
    watchService,
    capabilities: () => registry,
    events,
    now: () => Date.parse("2026-10-12T16:00:00Z"),
    goalsService: {
      ...goalsService,
      async getGoal() {
        return {
          ...launch,
          progress: {
            version: 3,
            pending: [],
            updates: [
              {
                id: "1",
                author: "ada",
                at: "2026-09-30T15:00:00Z",
                text: "Outside the window",
                health: "onTrack" as const,
              },
              {
                id: "2",
                author: "ada",
                at: "2026-10-10T15:00:00Z",
                text: "One task finished",
                help: "Old help request",
                health: "atRisk" as const,
              },
            ],
          },
          bindings: ["2026-09-20T12:00:00Z", "2026-10-12T12:00:00Z", undefined].map((completedAt, i) => ({
            ...launch.bindings[0],
            id: String(i),
            title: "Work " + i,
            bindingRole: "supporting" as const,
            resource: { workspace: ada.workspace, type: "todos.item", id: String(i) },
            taskSchedule: { state: completedAt ? ("done" as const) : ("open" as const), overdue: false, completedAt },
          })),
        };
      },
    },
  });
  for (const uiLocale of ["en-US", "zh-CN"]) {
    const report = await weekly.generateReport(
      { ...ada, localization: { ...productLocalization, uiLocale } },
      {
        projectId: launch.id,
        format: "doc",
        weekly: true,
        purpose: "progress",
        useModel: false,
      },
    );
    const output = String(executedCalls.at(-1)?.input.text);
    const zh = uiLocale === "zh-CN";
    assert.ok(report.title.includes(zh ? "周报" : "Weekly report"));
    assert.equal(output.split(zh ? "## 项目概况" : "## Project overview").length, 2);
    assert.ok(output.includes(zh ? "已完成 2 项，共 3 项任务" : "2 of 3 tasks completed"));
    const [current, history] = output.split(zh ? "## 本期分享记录" : "## Previously shared updates");
    assert.doesNotMatch(current, /One task finished|Old help request/);
    assert.match(history, /2026.*One task finished.*Old help request/);
    assert.doesNotMatch(output, /Outside the window|Work 0/);
    assert.deepEqual(
      report.evidenceRefs.map((ref) => ref.resource.id),
      ["1", "2"],
    );
  }

  const largeProject = createGoalReportService({
    goalsRepository,
    advisorService,
    watchService,
    capabilities: () => registry,
    events,
    goalsService: {
      ...goalsService,
      async getGoal() {
        return {
          ...launch,
          title: "📊".repeat(120),
          bindings: Array.from({ length: 500 }, (_, i) => ({
            ...launch.bindings[0],
            id: String(i),
            title: `Task ${i}`,
            bindingRole: "supporting" as const,
            resource: { workspace: ada.workspace, type: "todos.item", id: String(i) },
            taskSchedule: { state: "open" as const, overdue: false },
          })),
        };
      },
    },
  });
  for (const format of ["doc", "site", "slide"] as const) {
    const report = await largeProject.generateReport(
      { ...ada, localization: { ...productLocalization, uiLocale: "en-US" } },
      {
        projectId: launch.id,
        format,
        purpose: format === "doc" ? "retrospective" : "progress",
      },
    );
    const artifact = executedCalls.at(-1)!.input;
    assert.equal(report.title, artifact.name);
    assert.ok(report.title.length <= 200);
    assert.match(report.title, format === "doc" ? /^(?:📊)+… · Project review$/ : /^(?:📊)+… · Progress report$/);
    if (format === "slide") {
      assert.ok(Array.isArray(artifact.slides) && artifact.slides.length <= 100);
      assert.equal(JSON.stringify(artifact.slides).match(/\[E\d+\]/g)?.length, 500);
    }
  }
});
