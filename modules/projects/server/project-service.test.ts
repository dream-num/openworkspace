import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Authorization, ResourceResolver } from "@open-workspace/server-core/authorization";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { Documents } from "@open-workspace/server-core/documents";
import type { Events } from "@open-workspace/server-core/events";
import { productLocalization } from "@open-workspace/server-core/localization";
import type { ProjectInitiationPolicyPort } from "@open-workspace/server-core/projects";
import type { RetentionPort } from "@open-workspace/server-core/retention";
import { memoryProjectGovernanceRepository } from "./governance-repository.ts";
import { memoryProjectPoliciesRepository } from "./policy-repository.ts";
import { createPoliciesService } from "./policy-service.ts";
import { createGoalAdvisorService } from "./project-advisor-service.ts";
import { createGoalPassageSource } from "./project-knowledge.ts";
import { memoryProjectsRepository } from "./project-repository.ts";
import { createProjectsService } from "./project-service.ts";
import { createGoalWatchService } from "./project-watch-service.ts";
import { memoryProjectRecordsRepository } from "./repository.ts";

function ctx(userId: string, role: "owner" | "admin" | "member" | "guest" = "member"): ExecutionContext {
  return {
    workspace: "ws-1",
    role,
    actor: { kind: "person", id: userId, name: userId },
    scopes: ["read", "write"],
    channel: "http",
    requestId: `req-${userId}`,
  };
}

function buildHarness(
  allowedInitiators: Set<string>,
  orgProfiles?: Map<
    string,
    { userId: string; name: string; email?: string; title?: string; managerId?: string | null }
  >,
  extra?: {
    isManagerVisibilityEnabled?: (workspace: string) => Promise<boolean>;
    onProfiles?: () => void;
    canDelete?: (app: string, id: string) => boolean;
    released?: string[];
    copies?: string[];
    tasks?: Parameters<typeof createGoalWatchService>[0]["tasks"];
    canReadFile?: () => boolean;
    capabilities?: {
      execute(cap: string, input: Record<string, unknown>, context?: ExecutionContext): Promise<unknown>;
    };
    models?: { generate(req: unknown, context: ExecutionContext): Promise<{ text: string }> };
  },
) {
  const published: Array<{ type: string; data: unknown }> = [];
  const events = {
    publish: async (_ctx: unknown, type: string, data: unknown) => {
      published.push({ type, data });
    },
    declare: () => {},
    listen: () => () => {},
  } as unknown as Events;

  let clock = 1_700_000_000_000;
  const now = () => clock;

  const projectRecordsRepository = memoryProjectRecordsRepository();
  const governanceRepository = memoryProjectGovernanceRepository();
  const policiesRepository = memoryProjectPoliciesRepository();
  const goalsRepository = memoryProjectsRepository();
  const mockMemberships = orgProfiles
    ? ({
        async people(_ws: string, ids: string[]) {
          return ids.map((id) => ({
            id,
            name: orgProfiles.get(id)?.name ?? id,
            email: orgProfiles.get(id)?.email,
          }));
        },
        async roles(_ws: string, ids: string[]) {
          return new Map(ids.filter((id) => orgProfiles.has(id)).map((id) => [id, "member"]));
        },
        async memberProfiles() {
          extra?.onProfiles?.();
          return orgProfiles;
        },
      } as unknown as Parameters<typeof createProjectsService>[0]["memberships"])
    : undefined;

  const policyService = createPoliciesService({
    policiesRepository,
    events,
    now,
  });

  const goalPolicy: ProjectInitiationPolicyPort = {
    async getPolicy() {
      return {
        workspaceId: "ws-1",
        mode: "scoped",
        groupIds: [],
        departmentIds: [],
        userIds: [...allowedInitiators],
        updatedBy: "admin",
        updatedAt: new Date(clock).toISOString(),
        version: 1,
      };
    },
    async setPolicy() {
      throw new Error("not used");
    },
    async canInitiateGoal(c) {
      return {
        allowed: allowedInitiators.has(c.actor.id),
        mode: "scoped",
        ...(allowedInitiators.has(c.actor.id) ? {} : { reason: "Only authorized initiators can create Projects." }),
      };
    },
  };

  const resolvers = new Map<string, ResourceResolver>();
  const authorization = {
    register(source: ResourceResolver) {
      resolvers.set(source.type, source);
    },
    async sharedWith() {
      return [];
    },
    async forget() {},
    async check(c: ExecutionContext, ref: { id: string; type: string }, action: string) {
      if (ref.type === "drive.file") {
        if (extra?.canReadFile?.() === false) throw new WorkspaceError("forbidden", "No file access.");
        return { role: "viewer" };
      }
      const placement = (await resolvers.get(ref.type)!.resolve(c.workspace, [ref.id], c)).get(ref.id);
      const role = placement?.owner === c.actor.id ? "manager" : placement?.boundary?.role;
      if (
        !role ||
        (action === "manage_access" && role !== "manager") ||
        (action === "edit" && role !== "manager" && role !== "editor") ||
        (action === "comment" && role === "viewer")
      )
        throw new WorkspaceError("forbidden", "No project access.");
      return { role, capabilities: { canComment: role !== "viewer", canManageAccess: role === "manager" } };
    },
  } as unknown as Authorization;
  const goalsService = createProjectsService({
    authorization,
    ...(extra?.copies
      ? {
          savedIds: async () => extra.copies!,
          async preserve(_context: ExecutionContext, binding: { id: string }) {
            extra.copies!.push(binding.id);
          },
        }
      : {}),
    async retentionTarget(_context, binding) {
      return { app: "drive", resourceId: binding.resource.id };
    },
    governanceRepository,
    retention: () =>
      ({
        async canDeleteByPolicy(_context: ExecutionContext, input: { app: string; resourceId: string }) {
          return { allowed: extra?.canDelete?.(input.app, input.resourceId) ?? true };
        },
      }) as unknown as RetentionPort,
    async release(_context, binding) {
      extra?.released?.push(binding.id);
    },
    documents: () =>
      ({
        async entry(_workspace: string, id: string) {
          return { id, owner: "ada" };
        },
        async find(_caller: unknown, id: string) {
          if (id === "terms") return { id, name: "Terms.pdf", kind: "upload", createdAt: 1, savedAt: 1710000000000 };
          return { id, name: "Quote.xlsx", kind: "sheet", createdAt: 1 };
        },
        async allowed() {
          return true;
        },
      }) as unknown as Documents,
    goalsRepository,
    projectRecordsRepository,
    events,
    memberships: mockMemberships,
    isManagerVisibilityEnabled: extra?.isManagerVisibilityEnabled,
    capabilities: () =>
      ({
        definitions: () =>
          ["office.version.current", "office.version.snapshot", "drive.file.versions", "approvals.request.get"].map(
            (id) => ({ id, kind: "query", effect: "none" }),
          ),
        grantAllows: async () => true,
        async execute(cap: string, input: Record<string, unknown>, c: ExecutionContext) {
          if (cap === "office.version.current") return { fileId: input.id, kind: "sheet", nativeRevision: 4 };
          if (cap === "office.version.snapshot")
            return {
              fileId: input.id,
              kind: "sheet",
              nativeRevision: input.nativeRevision,
              currentRevision: 4,
              snapshot: {},
            };
          if (cap === "approvals.request.get" && c.actor.id === "ada") return { id: input.id };
          return extra?.capabilities?.execute(cap, input, c);
        },
      }) as unknown as CapabilityRegistry,
    goalPolicy: () => goalPolicy,
    now,
  });

  const advisorService = createGoalAdvisorService({
    goalsRepository,
    goalsService,
    policyService,
    models: extra?.models
      ? () =>
          extra.models as unknown as ReturnType<NonNullable<Parameters<typeof createGoalAdvisorService>[0]["models"]>>
      : undefined,
    capabilities: extra?.capabilities
      ? () =>
          extra.capabilities as unknown as ReturnType<
            NonNullable<Parameters<typeof createGoalAdvisorService>[0]["capabilities"]>
          >
      : undefined,
    events,
    now,
  });

  const watchService = createGoalWatchService({
    tasks: extra?.tasks,
    goalsRepository,
    goalsService,
    advisorService,
    events,
    now,
  });

  goalsService.attachAdvisorHook(advisorService.recordAdvisorFinding);
  goalsService.attachWatchHook(watchService.onResourceChanged);

  return {
    published,
    governanceRepository,
    advanceClock(ms: number) {
      clock += ms;
    },
    goalsRepository,
    goalsService,
    advisorService,
    watchService,
  };
}

describe("ProjectsService + Advisor + Project Reminders (ADR 0122)", () => {
  it("resolves an earlier file field for Drive and for private views first opened after a team save", async () => {
    const { goalsService, goalsRepository } = buildHarness(new Set(["ada"]));
    const ada = ctx("ada");
    const project = await goalsService.createGoal(ada, {
      title: "Release files",
      bindings: [
        { resource: { workspace: ada.workspace, type: "drive.file", id: "terms" }, bindingRole: "supporting" },
      ],
    });
    const stored = await goalsRepository.getGoal(ada.workspace, project.id);
    assert.ok(stored);
    const view = {
      id: "mine",
      name: "Files",
      layout: "list" as const,
      group: "",
      query: "",
      scope: "",
      any: false,
      hidden: [],
      columns: [{ field: "children" }],
      filters: [],
      sorts: [],
    };
    await goalsRepository.savePersonal(ada.workspace, "ada", project.id, 0, JSON.stringify({ views: [view] }));
    await goalsRepository.updateGoal(
      {
        ...stored,
        plan: {
          milestones: [],
          dependencies: [],
          work: {
            fields: [{ id: "children", name: "Files", kind: "file", options: [] }],
            views: [],
            rows: [],
            stages: [],
          },
        },
      },
      stored.version,
    );
    const projected = await goalsService.getGoal(ada, project.id, undefined, {
      workFields: new Set(["custom:children"]),
    });
    assert.ok(projected.bindings.some((binding) => binding.resource.id === "terms"));
    assert.ok(projected.plan?.work);
    assert.ok(!("fieldAliases" in projected.plan.work));
    await goalsService.updateGoal(ada, {
      projectId: project.id,
      expectedVersion: projected.version,
      work: projected.plan.work,
    });
    const personal = await goalsService.preferences(ada, project.id);
    assert.equal(personal.value.views?.[0].columns[0].field, "custom:children");
    await goalsService.preferences(ada, project.id, { version: personal.version, value: { views: [view] } });
    const fresh = await goalsService.preferences(ada, project.id);
    assert.deepEqual(fresh.value, { views: [view] });
  });

  it("requires a manager to confirm progress and publishes at most once per version", async () => {
    const { goalsService } = buildHarness(new Set(["ada"]));
    const owner = ctx("ada");
    const project = await goalsService.createGoal(owner, { title: "Release" });
    const input = {
      action: "publish" as const,
      projectId: project.id,
      version: 0,
      health: "onTrack" as const,
      text: "Ready for review",
      tasks: [],
      confirm: true as const,
    };
    for (const channel of ["mcp", "automation"] as const) {
      await assert.rejects(goalsService.changeProgress({ ...owner, channel }, input), { code: "forbidden" });
    }
    const results = await Promise.allSettled([
      goalsService.changeProgress(owner, input),
      goalsService.changeProgress(owner, input),
    ]);
    assert.equal(results.filter((result) => result.status === "fulfilled").length, 1);
    const failed = results.find((result) => result.status === "rejected");
    assert.equal(failed?.reason.code, "precondition_failed");
    const { updates } = await goalsService.publishedProgress(owner, project.id);
    assert.equal(updates.length, 1);
    assert.equal(updates[0].text, input.text);
  });

  it("reindexes all project overviews after an upgrade, including tied rows past 500", async () => {
    const h = buildHarness(new Set(["ada"]));
    const actor = ctx("ada");
    const ids = new Set<string>();
    for (let i = 0; i < 503; i++) ids.add((await h.goalsService.createGoal(actor, { title: "Release " + i })).id);
    const source = createGoalPassageSource(h);
    assert.ok(source.projectionVersion);
    let cursor: string | undefined;
    do {
      const page = await source.existing(actor.workspace, cursor, 100);
      assert.ok(page.resources.length <= 100);
      for (const ref of page.resources) assert.ok(ids.delete(ref.id));
      cursor = page.nextCursor;
    } while (cursor);
    assert.equal(ids.size, 0);
  });

  it("searches and pages authorized cards past 200 results with tied timestamps", async () => {
    const h = buildHarness(new Set(["ada", "bob"]));
    const actor = ctx("ada");
    const pilot = await h.goalsService.createGoal(actor, { title: "Pilot", summary: "RÉSUMÉ 50%_1" });
    await h.goalsService.createGoal(ctx("bob"), { title: "Private result", summary: pilot.summary });
    for (let i = 0; i < 200; i++) await h.goalsService.createGoal(actor, { title: "Release " + i });
    const first = await h.goalsService.listGoalsWithMeta(actor, { cards: true, limit: 200 });
    assert.equal(first.cards?.length, 200);
    assert.ok(first.nextCursor);
    const last = await h.goalsService.listGoalsWithMeta(actor, {
      cards: true,
      limit: 200,
      suggestionCursor: first.nextCursor,
    });
    assert.equal(last.cards?.length, 1);
    assert.equal(last.nextCursor, undefined);
    assert.equal(new Set([...first.cards!, ...last.cards!].map((card) => card.id)).size, 201);
    const match = await h.goalsService.listGoalsWithMeta(actor, { cards: true, query: "résumé 50%_" });
    assert.deepEqual(
      match.cards?.map((card) => card.id),
      [pilot.id],
    );
    assert.equal(match.nextCursor, undefined);
  });

  it("continues tied project suggestions without rereading earlier pages or trusting recent ids", async () => {
    const h = buildHarness(new Set(["ada", "bob"]));
    const actor = ctx("ada");
    const ids: string[] = [];
    for (let i = 0; i < 43; i++) ids.push((await h.goalsService.createGoal(actor, { title: "Launch " + i })).id);
    const hidden = await h.goalsService.createGoal(ctx("bob"), { title: "Private launch" });
    const recentIds = [hidden.id, ids[9], ids[3]];
    const read = h.goalsRepository.suggestionPage.bind(h.goalsRepository);
    const batches: number[] = [];
    h.goalsRepository.suggestionPage = async (workspace, options) => {
      assert.equal(options.limit, 21);
      const rows = await read(workspace, options);
      batches.push(rows.length);
      return rows;
    };
    const page = (suggestionCursor?: { id: string; updatedAt: number }) =>
      h.goalsService.listGoalsWithMeta(actor, { suggest: true, recentIds, suggestionCursor, limit: 20 });
    const first = await page();
    assert.deepEqual(batches, [21]);
    assert.deepEqual(
      first.suggestions!.slice(0, 2).map((row) => row.id),
      [ids[9], ids[3]],
    );
    assert.ok(first.suggestions!.every((row) => row.ownerId === actor.actor.id));
    const second = await page(first.nextCursor);
    const last = await page(second.nextCursor);
    assert.deepEqual(batches, [21, 21, 3]);
    assert.equal(last.nextCursor, undefined);
    assert.deepEqual([first, second, last].flatMap((p) => p.suggestions!.map((row) => row.id)).sort(), ids.sort());
  });

  it("discovers common authorized links without disclosing a candidate record or enrolling contributors", async () => {
    const h = buildHarness(new Set(["ada"]));
    const actor = ctx("ada");
    const resource = { workspace: actor.workspace, type: "drive.file", id: "terms" };
    const one = await h.goalsService.createGoal(actor, {
      title: "Release",
      bindings: [{ resource, bindingRole: "supporting" }],
    });
    const two = await h.goalsService.createGoal(actor, {
      title: "Partner",
      summary: "Private details",
      bindings: [{ resource, bindingRole: "supporting" }],
    });
    await h.goalsService.setParticipants(actor, one.id, [{ userId: "bob", role: "contributor" }]);
    const found = await h.goalsService.listGoalsWithMeta(actor, { relatedTo: one.id, query: "PART" });
    assert.deepEqual(found.goals, []);
    assert.deepEqual(
      found.suggestions?.map((row) => [row.id, row.reasons]),
      [[two.id, ["resource"]]],
    );
    assert.equal(found.suggestions?.[0].ownerId, two.ownerId);
    assert.ok(!JSON.stringify(found).includes("Private details"));
    const page = (suggestionOffset: number) =>
      h.goalsService.listGoalsWithMeta(actor, { suggest: true, suggestionOffset, limit: 1 });
    const first = await page(0);
    const second = await page(1);
    assert.deepEqual([first, second].flatMap((p) => p.suggestions!.map((s) => s.id)).sort(), [one.id, two.id].sort());
    assert.deepEqual((await page(2)).suggestions, []);
    await assert.rejects(h.goalsService.listGoalsWithMeta(ctx("eve"), { relatedTo: one.id }));
  });

  it("localizes rule findings per reader without changing the stored rule or duplicating it", async () => {
    const h = buildHarness(new Set(["ada"]));
    const ada = ctx("ada");
    const zh = { ...ada, localization: { ...productLocalization, uiLocale: "zh-CN" } };
    const project = await h.goalsService.createGoal(ada, {
      title: "Launch",
      bindings: [
        { resource: { workspace: ada.workspace, type: "drive.file", id: "quote-1" }, bindingRole: "primary_artifact" },
      ],
    });
    const [current] = await h.goalsRepository.listBindings(ada.workspace, project.id);
    await h.goalsRepository.deleteBinding(
      ada.workspace,
      project.id,
      current.resourceType,
      current.resourceId,
      current.id,
    );
    await h.goalsRepository.upsertBinding({ ...current, pinnedRevision: null, pinnedNativeRevision: null });
    const run = await h.advisorService.runAdvisor(zh, project.id);
    const missing = run.created.find((row) => row.title === "主要文件尚未固定版本");
    assert.ok(missing);
    assert.equal(run.usedModel, false);
    const next = await h.advisorService.runAdvisor(ada, project.id);
    assert.deepEqual(next.created, []);
    assert.equal(next.findings.find((row) => row.id === missing.id)?.title, "Primary artifact has no pinned version");
    const updated = await h.advisorService.updateFindingStatus(zh, project.id, missing.id, "acknowledged");
    assert.equal(updated.title, missing.title);
  });

  it("keeps prior records in storage without reviving retired reminders or findings", async () => {
    const h = buildHarness(new Set(["ada"]));
    const ada = ctx("ada");
    const { id: projectId } = await h.goalsService.createGoal(ada, { title: "Existing project" });
    const base = { workspaceId: ada.workspace, projectId, createdAt: 1, updatedAt: 1 };
    await h.goalsRepository.insertFinding({
      ...base,
      id: "old-rule",
      kind: "missing_input",
      severity: "info",
      status: "open",
      sourcePath: "rule",
      title: "No separate decider assigned",
      summary: "Old prompt",
      anchorsJson: "[]",
      resolvedBy: null,
      resolvedAt: null,
    });
    await h.goalsRepository.insertWatch({
      ...base,
      id: "old-reminder",
      decisionId: "old-record",
      linkedReviewId: "old-review",
      kind: "date",
      targetJson: JSON.stringify({ triggerAtMs: 1 }),
      conditionSummary: "Old reminder",
      status: "watching",
      createdBy: ada.actor.id,
      triggeredAt: null,
      triggerDetailJson: null,
    });
    const project = await h.goalsService.getGoal(ada, projectId);
    assert.equal(project.activeWatchesCount, 0);
    assert.equal(project.openFindingsCount, 0);
    assert.deepEqual(await h.watchService.listWatches(ada, projectId), []);
    assert.deepEqual(await h.watchService.evaluateWatches(ada, projectId), { evaluated: 0, triggered: [] });
    assert.equal((await h.goalsRepository.getWatch(ada.workspace, "old-reminder"))?.status, "watching");
    assert.equal((await h.goalsRepository.listFindings(ada.workspace, projectId)).length, 1);
  });

  it("keeps approval findings private and stops advisor writes after archiving", async () => {
    const h = buildHarness(new Set(["ada"]));
    const ada = ctx("ada");
    const bob = ctx("bob");
    const project = await h.goalsService.createGoal(ada, {
      title: "Renewal",
      participants: [{ userId: "bob", role: "contributor" }],
    });
    const finding = await h.advisorService.recordAdvisorFinding(ada, {
      projectId: project.id,
      kind: "policy_breach",
      severity: "high",
      title: "Approval returned",
      summary: "Private justification",
      anchors: [
        {
          resource: { workspace: ada.workspace, type: "approvals.request", id: "secret" },
          anchor: { kind: "source", href: "#/approvals/secret" },
        },
      ],
    });
    assert.equal((await h.advisorService.listFindings(ada, project.id)).length, 1);
    assert.deepEqual(await h.advisorService.listFindings(bob, project.id), []);
    assert.equal((await h.goalsService.getGoal(bob, project.id)).openFindingsCount, 0);
    await assert.rejects(h.advisorService.updateFindingStatus(bob, project.id, finding.id, "resolved"), {
      code: "not_found",
    });
    await h.goalsService.archiveGoal(ada, project.id);
    await assert.rejects(h.advisorService.runAdvisor(ada, project.id), { code: "precondition_failed" });
    await assert.rejects(h.watchService.evaluateWatches(ada, project.id), { code: "precondition_failed" });
  });

  it("delivers only due project reminders and rechecks linked file access", async () => {
    let read = true;
    let deliver: (input: { watchId: string }, runtime: { context: ExecutionContext }) => Promise<void>;
    const scheduled: Array<{ watchId: string; due: number }> = [];
    const tasks = {
      defineQueue() {},
      define(task: { run: typeof deliver }) {
        deliver = task.run;
      },
      async enqueue(
        _kind: string,
        input: { watchId: string },
        _context: ExecutionContext,
        options: { runAfter: number },
      ) {
        scheduled.push({ watchId: input.watchId, due: options.runAfter });
      },
    } as unknown as Parameters<typeof createGoalWatchService>[0]["tasks"];
    const h = buildHarness(new Set(["ada"]), undefined, { tasks, canReadFile: () => read });
    const context = ctx("ada");
    const { id: projectId } = await h.goalsService.createGoal(context, {
      title: "Renewal",
      bindings: [
        { resource: { workspace: context.workspace, type: "drive.file", id: "terms" }, bindingRole: "supporting" },
      ],
    });
    const base = { projectId, conditionSummary: "Review terms" };
    const file = { ...base, kind: "file_change" as const, target: { fileId: "terms" } };
    const watches = h.watchService;
    await assert.rejects(watches.createWatch(context, { ...file, target: { fileId: "private" } }));
    await assert.rejects(watches.evaluateWatches(context, ""));
    await assert.rejects(watches.evaluateWatches(ctx("eve"), projectId));
    const linked = await watches.createWatch(context, file);
    const target = { triggerAtMs: 1_700_000_060_000 };
    const due = await watches.createWatch(context, { ...base, kind: "date", target });
    assert.deepEqual(scheduled, [{ watchId: due.id, due: target.triggerAtMs }]);
    const dismissed = await watches.createWatch(context, { ...base, kind: "date", target });
    await watches.dismissWatch(context, projectId, dismissed.id);
    read = false;
    assert.deepEqual(
      (await watches.listWatches(context, projectId, "watching")).map((row) => row.id),
      [due.id],
    );
    await assert.rejects(watches.dismissWatch(context, projectId, linked.id));
    h.advanceClock(61_000);
    for (const job of scheduled) await deliver!(job, { context });
    assert.deepEqual(
      (await watches.listWatches(context, projectId, "triggered")).map((row) => row.id),
      [due.id],
    );
    assert.equal((await watches.evaluateWatches(context, projectId)).evaluated, 0);
  });

  it("starts without a decision, transfers only to an active participant, and enforces retention before removal", async () => {
    let canDelete = false;
    const h = buildHarness(
      new Set(["ada"]),
      new Map([
        ["ada", { userId: "ada", name: "Ada" }],
        ["bob", { userId: "bob", name: "Bob" }],
      ]),
      { canDelete: () => canDelete },
    );
    const goal = await h.goalsService.createGoal(ctx("ada"), {
      title: "Renewal",
      participants: [{ userId: "bob", role: "contributor", responsibility: "Pricing" }],
    });
    assert.equal(goal.canManage, true);
    await assert.rejects(h.goalsService.transferGoal(ctx("ada"), goal.id, "eve"), { code: "invalid_input" });
    await assert.rejects(h.goalsService.transferGoal(ctx("bob"), goal.id, "bob"), { code: "forbidden" });
    await assert.rejects(h.goalsService.removeGoal(ctx("ada"), goal.id), { code: "precondition_failed" });
    const transferred = await h.goalsService.transferGoal(ctx("ada"), goal.id, "bob", goal.version);
    assert.equal(transferred.ownerId, "bob");
    assert.equal(transferred.canManage, false);
    assert.equal(transferred.canEdit, true);
    assert.equal(transferred.participants.find((p) => p.userId === "ada")?.role, "contributor");
    assert.equal(transferred.participants.find((p) => p.userId === "bob")?.responsibility, "Pricing");
    const archived = await h.goalsService.archiveGoal(ctx("bob"), goal.id);
    assert.equal(archived.canEdit, false);
    await assert.rejects(h.goalsService.removeGoal(ctx("ada"), goal.id), { code: "forbidden" });
    await assert.rejects(h.goalsService.removeGoal(ctx("bob"), goal.id), { code: "conflict" });
    canDelete = true;
    await assert.rejects(h.goalsService.removeGoal(ctx("bob"), goal.id, goal.version), { code: "precondition_failed" });
    assert.deepEqual(await h.goalsService.removeGoal(ctx("bob"), goal.id, archived.version), { id: goal.id });
    await assert.rejects(h.goalsService.getGoal(ctx("bob"), goal.id), { code: "not_found" });
  });

  it("submits only readable project pins matched to actual Drive saves", async () => {
    let readable = true;
    const submissions: unknown[] = [];
    const h = buildHarness(new Set(["ada"]), undefined, {
      canReadFile: () => readable,
      capabilities: {
        async execute(cap, input) {
          if (cap === "drive.file.versions") {
            if (input.id === "terms")
              return {
                fileId: "terms",
                fileName: "Terms.pdf",
                versions: [
                  { fileId: "terms", versionNumber: 3, contentRevision: 1710000000000 },
                  { fileId: "terms", versionNumber: 4, contentRevision: 1710000001000 },
                ],
              };
            return {
              fileId: "quote",
              fileName: "Quote.xlsx",
              versions: [
                { fileId: "quote", versionNumber: 4, contentRevision: 1710000000000, note: "collab:40" },
                { fileId: "quote", versionNumber: 6, contentRevision: 1710000001000 },
                {
                  fileId: "quote",
                  versionNumber: 9,
                  contentRevision: 1710000002000,
                  note: "collab:4 · by your secretary",
                },
              ],
            };
          }
          assert.equal(cap, "approvals.request.create");
          submissions.push(input.attachments);
          return { id: "approval-1", status: "pending" };
        },
      },
    });
    const ada = ctx("ada");
    const goal = await h.goalsService.createGoal(ada, {
      title: "Renewal",
      bindings: ["quote", "terms"].map((id) => ({
        resource: { workspace: ada.workspace, type: "drive.file", id },
        bindingRole: "supporting",
      })),
    });
    const start = (...attachments: Array<{ fileId: string; versionNumber?: number; name?: string }>) =>
      h.goalsService.startGoalApproval(ada, { projectId: goal.id, templateId: "pricing", formValues: {}, attachments });
    const quote = { fileId: "quote", versionNumber: 9, name: "Spoofed name" };
    await assert.rejects(start({ fileId: "quote" }), { code: "invalid_input" });
    await assert.rejects(start({ fileId: "unlinked", versionNumber: 9 }), { code: "not_found" });
    await assert.rejects(start({ fileId: "quote", versionNumber: 4 }), { code: "not_found" });
    await assert.rejects(start({ fileId: "quote", versionNumber: 6 }), { code: "not_found" });
    await assert.rejects(start(quote, { fileId: "terms", versionNumber: 4 }), { code: "not_found" });
    readable = false;
    await assert.rejects(start(quote), { code: "forbidden" });
    assert.deepEqual(submissions, []);
    readable = true;
    await start(quote, { fileId: "terms", versionNumber: 3 });
    assert.deepEqual(submissions, [
      [
        { fileId: "quote", versionNumber: 9, name: "Quote.xlsx" },
        { fileId: "terms", versionNumber: 3, name: "Terms.pdf" },
      ],
    ]);
  });

  it("preserves material and approval links across unlink attempts, reopening and project removal", async () => {
    for (const protection of ["report", "approval", "project hold", "source hold"]) {
      const released: string[] = [];
      let readable = true;
      const h = buildHarness(new Set(["ada"]), undefined, {
        released,
        canReadFile: () => readable,
        canDelete: (app, id) => !(protection === "source hold" && app === "drive" && id === "quote"),
      });
      const ada = ctx("ada");
      const resource = { workspace: ada.workspace, type: "drive.file", id: "quote" };
      const goal = await h.goalsService.createGoal(ada, {
        title: "Renewal",
        bindings: [{ resource, bindingRole: "supporting" }],
      });
      const projectId = goal.id;
      if (protection === "approval") {
        const approval = await h.goalsService.bindResource(ada, projectId, {
          resource: { workspace: ada.workspace, type: "approvals.request", id: "request" },
          bindingRole: "approval",
        });
        await assert.rejects(h.goalsService.unbindResource(ada, projectId, approval.resource), { code: "conflict" });
      } else if (protection === "report") {
        await h.goalsRepository.insertReport({
          id: "report",
          workspaceId: ada.workspace,
          projectId,
          format: "doc",
          resourceType: "drive.file",
          resourceId: "recap",
          title: "Review",
          audience: null,
          prompt: null,
          companionReportIdsJson: "[]",
          evidenceRefsJson: "[]",
          generatedByKind: "template",
          href: "#/file/recap",
          createdBy: "ada",
          createdAt: 1,
        });
      } else if (protection === "project hold") {
        await h.governanceRepository.putRetentionHold({
          id: "prior-hold",
          workspaceId: ada.workspace,
          projectId,
          decisionId: null,
          holdId: null,
          retentionRuleId: null,
          reason: "Audit",
          placedBy: "admin",
          placedAt: 1,
          pinnedMaterialVersions: [],
          releasedAt: null,
          releasedBy: null,
        });
      }
      await assert.rejects(h.goalsService.unbindResource(ada, projectId, resource), { code: "conflict" });
      const archived = await h.goalsService.archiveGoal(ada, projectId);
      await assert.rejects(h.goalsService.removeGoal(ada, projectId, archived.version), { code: "conflict" });
      await h.goalsService.reopenGoal(ada, projectId);
      await assert.rejects(h.goalsService.unbindResource(ada, projectId, resource), { code: "conflict" });
      readable = false;
      const visible = async () =>
        (await h.goalsService.getGoal(ada, projectId)).bindings.some((item) => item.id === goal.bindings[0].id);
      assert.equal(await visible(), false);
      readable = true;
      assert.equal(await visible(), true);
      assert.deepEqual(released, []);
    }
  });

  it("checks holds on legacy pointers and fills missing copies only on an authorized re-link", async () => {
    const copies: string[] = [];
    let held = true;
    const h = buildHarness(new Set(["ada"]), undefined, { copies, canDelete: (app) => app !== "drive" || !held });
    const ada = ctx("ada");
    const project = await h.goalsService.createGoal(ada, { title: "Renewal" });
    const legacy = {
      id: "pin",
      projectId: project.id,
      workspaceId: ada.workspace,
      resourceType: "drive.file",
      resourceId: "quote",
      bindingRole: "supporting" as const,
      pinnedRevision: "collab:4",
      pinnedNativeRevision: 4,
      title: null,
      addedAt: 1,
      addedBy: "ada",
    };
    const resource = { type: legacy.resourceType, id: legacy.resourceId, workspace: ada.workspace };
    await h.goalsRepository.upsertBinding(legacy);
    await assert.rejects(h.goalsService.unbindResource(ada, project.id, resource), { code: "conflict" });
    held = false;
    assert.deepEqual(await h.goalsService.unbindResource(ada, project.id, resource), { removed: true });
    await h.goalsRepository.upsertBinding(legacy);
    const link = () =>
      h.goalsService.bindResource(ada, project.id, { resource, bindingRole: "supporting", pinnedNativeRevision: 4 });
    assert.equal((await link()).id, legacy.id);
    await link();
    assert.deepEqual(copies, [legacy.id]);
    assert.equal((await h.goalsService.getGoal(ada, project.id)).bindings[0].retained, true);
  });

  it("pins separate readable revisions and redacts revoked source data even in archives", async () => {
    let canReadFile = true;
    const h = buildHarness(new Set(["ada"]), undefined, { canReadFile: () => canReadFile });
    const ada = ctx("ada");
    const resource = { workspace: ada.workspace, type: "drive.file", id: "quote" };
    const binding = { resource, bindingRole: "primary_artifact" as const, title: "Untrusted title" };
    const goal = await h.goalsService.createGoal(ada, { title: "Renewal", bindings: [binding] });
    assert.equal(goal.bindings[0].pinnedRevision, "collab:4");
    assert.equal(goal.bindings[0].title, "Quote.xlsx");
    await assert.rejects(h.goalsService.bindResource(ada, goal.id, { ...binding, pinnedNativeRevision: 5 }), {
      code: "not_found",
    });
    const earlier = await h.goalsService.bindResource(ada, goal.id, { ...binding, pinnedNativeRevision: 1 });
    assert.equal((await h.goalsService.getGoal(ada, goal.id)).bindings.length, 2);
    await assert.rejects(h.goalsService.unbindResource(ada, goal.id, resource), { code: "invalid_input" });
    await h.goalsService.unbindResource(ada, goal.id, resource, earlier.id);
    const archived = await h.goalsService.archiveGoal(ada, goal.id);
    assert.deepEqual(
      archived.bindings.map((item) => item.pinnedNativeRevision),
      [4],
    );
    canReadFile = false;
    const hidden = await h.goalsService.getGoal(ada, goal.id);
    assert.deepEqual(hidden.bindings, []);
    assert.deepEqual(hidden.archiveSnapshot?.bindings, []);
  });

  it("enforces initiation policy, computes shared ProjectIdentity, detects consistency mismatches, triggers watches, and archives", async () => {
    const h = buildHarness(new Set(["ada"]));

    // Non-initiator bob is blocked from creating a goal and has zero project access.
    const bobBefore = await h.goalsService.identityFor(ctx("bob"));
    assert.equal(bobBefore.canInitiateGoal, false);
    assert.equal(bobBefore.hasActiveCollectorIdentity, false);
    assert.equal(bobBefore.activeGoals.length, 0);

    await assert.rejects(
      () => h.goalsService.createGoal(ctx("bob"), { title: "Unauthorized goal" }),
      (err: unknown) => err instanceof WorkspaceError && err.code === "forbidden",
    );

    // Initiator ada creates a Project with bob as decider and carol as contributor.
    const goal = await h.goalsService.createGoal(ctx("ada"), {
      title: "Approve Q4 Acme Enterprise Quote",
      summary: "Finalize pricing for Acme with a 10% discount and Net 30 terms.",
      participants: [
        { userId: "bob", role: "decider" },
        { userId: "carol", role: "contributor" },
        { userId: "dan", role: "observer" },
      ],
      bindings: [
        {
          resource: { workspace: "ws-1", type: "drive.file", id: "quote-sheet-1" },
          bindingRole: "primary_artifact",
          title: "Acme Q4 Quote.xlsx",
          pinnedRevision: "collab:4",
          pinnedNativeRevision: 4,
        },
      ],
    });
    assert.equal(goal.participants.length, 4);

    // Check live ProjectIdentity for each role + outsider eve.
    const bobId = await h.goalsService.identityFor(ctx("bob"));
    assert.equal(bobId.hasActiveCollectorIdentity, true);
    assert.equal(bobId.hasActiveDeciderIdentity, true);
    assert.equal(bobId.activeGoals[0]?.myRole, "decider");

    const danId = await h.goalsService.identityFor(ctx("dan"));
    assert.equal(danId.hasActiveCollectorIdentity, false);
    assert.equal(danId.hasActiveDeciderIdentity, false);
    assert.equal(danId.activeGoals[0]?.myRole, "observer");

    const eveId = await h.goalsService.identityFor(ctx("eve"));
    assert.equal(eveId.activeGoals.length, 0);
    assert.equal(eveId.hasActiveCollectorIdentity, false);

    await h.advisorService.recordAdvisorFinding(ctx("ada"), {
      projectId: goal.id,
      kind: "attending_agent_recap",
      severity: "info",
      title: "Meeting recap from Acme Pricing Call",
      summary: "Sales promised 15% discount and Net 60 payment terms during the customer call.",
      sourcePath: "attending_agent",
    });

    // Run advisor -> should detect consistency mismatch (15% vs 10%, Net 60 missing from option).
    const advisorRes = await h.advisorService.runAdvisor(ctx("ada"), goal.id);
    const mismatch = advisorRes.findings.find((f) => f.kind === "consistency_mismatch");
    assert.ok(mismatch, "expected consistency_mismatch finding");
    assert.equal(mismatch.severity, "high");

    await h.watchService.createWatch(ctx("ada"), {
      projectId: goal.id,
      kind: "file_change",
      target: { resourceType: "drive.file", resourceId: "quote-sheet-1" },
      conditionSummary: "Monitor quote changes",
    });
    h.advanceClock(60_000);
    await h.goalsService.identityPort.onResourceChanged(
      "ws-1",
      { workspace: "ws-1", type: "drive.file", id: "quote-sheet-1" },
      {
        versionNumber: 3,
        nativeRevision: 7,
        actorId: "carol",
        eventType: "drive.file.approval.unlocked",
        summary: "Approved quote sheet was unlocked and edited to v3.",
      },
    );

    const watches = await h.watchService.listWatches(ctx("ada"), goal.id, "triggered");
    assert.equal(watches.length, 1);
    assert.equal(watches[0]?.status, "triggered");

    const reminder = async (localization = productLocalization) =>
      (await h.advisorService.listFindings({ ...ctx("ada"), localization }, goal.id)).find(
        (finding) => finding.kind === "watch_triggered",
      );
    assert.equal((await reminder())?.title, "Project follow-up due");
    const zh = { ...productLocalization, uiLocale: "zh-CN" };
    assert.equal((await reminder(zh))?.title, "项目跟进到期");
    // One that was stored in the language of whoever set it is told in the reader's too.
    const [kept] = (await h.goalsRepository.listFindings("ws-1", goal.id)).filter(
      (finding) => finding.kind === "watch_triggered",
    );
    await h.goalsRepository.insertFinding({ ...kept, title: "Seguimiento pendiente", summary: "Revisa." });
    assert.equal((await reminder())?.title, "Project follow-up due");

    // Archive goal -> freezes snapshot and clears active identity.
    const archived = await h.goalsService.archiveGoal(ctx("bob"), goal.id, "Closing Q4 quote goal.");
    assert.equal(archived.state, "archived");
    assert.ok(archived.archiveSnapshot);

    const bobAfterArchive = await h.goalsService.identityFor(ctx("bob"));
    assert.equal(bobAfterArchive.activeGoals.length, 0);
    assert.equal(bobAfterArchive.hasActiveCollectorIdentity, false);
  });

  it("supports org-chart manager read-only team visibility, per-person filtering, and explicit goal sharing", async () => {
    const orgProfiles = new Map([
      ["vp", { userId: "vp", name: "VP Ops", email: "vp@acme.test", title: "VP Operations", managerId: null }],
      ["ada", { userId: "ada", name: "Ada Lovelace", email: "ada@acme.test", title: "Deal Lead", managerId: "vp" }],
      [
        "junior",
        { userId: "junior", name: "Junior Analyst", email: "junior@acme.test", title: "Analyst", managerId: "ada" },
      ],
      ["katherine", { userId: "katherine", name: "Katherine Johnson", email: "katherine@acme.test", managerId: null }],
      ["eve", { userId: "eve", name: "Eve Outsider", email: "eve@acme.test", managerId: null }],
    ]);
    const h = buildHarness(new Set(["ada", "junior"]), orgProfiles);

    const adaGoal = await h.goalsService.createGoal(ctx("ada"), { title: "Ada Q4 Enterprise Pricing" });
    const juniorGoal = await h.goalsService.createGoal(ctx("junior"), { title: "Junior Vendor Renewal" });

    // VP sees both direct report (ada) and skip-level report (junior) under scope="team" & can filter by memberId.
    const vpTeam = await h.goalsService.listGoalsWithMeta(ctx("vp"), { scope: "team" });
    assert.equal(vpTeam.teamMembers.length, 2);
    assert.equal(vpTeam.goals.length, 2);

    const vpOnlyAda = await h.goalsService.listGoalsWithMeta(ctx("vp"), { scope: "team", memberId: "ada" });
    assert.equal(vpOnlyAda.goals.length, 1);
    assert.equal(vpOnlyAda.goals[0]?.id, adaGoal.id);

    // Manager can read subordinate goal read-only, but CANNOT mutate or archive it.
    const vpRead = await h.goalsService.getGoal(ctx("vp"), juniorGoal.id);
    assert.equal(vpRead.title, "Junior Vendor Renewal");
    await assert.rejects(
      () => h.goalsService.archiveGoal(ctx("vp"), juniorGoal.id),
      (err: unknown) => err instanceof WorkspaceError && err.code === "forbidden",
    );

    // Unrelated peer Eve sees zero goals even if passing memberId="ada", and cannot open getGoal.
    const eveList = await h.goalsService.listGoalsWithMeta(ctx("eve"), { scope: "all", memberId: "ada" });
    assert.equal(eveList.goals.length, 0);
    assert.equal(eveList.teamMembers.length, 0);
    await assert.rejects(
      () => h.goalsService.getGoal(ctx("eve"), adaGoal.id),
      (err: unknown) => err instanceof WorkspaceError && err.code === "forbidden",
    );

    // Sharing adaGoal with Katherine as observer makes it appear in Katherine's "shared" scope.
    await h.goalsService.setParticipants(ctx("ada"), adaGoal.id, [{ userId: "katherine", role: "observer" }]);
    const kathShared = await h.goalsService.listGoalsWithMeta(ctx("katherine"), { scope: "shared" });
    assert.equal(kathShared.goals.length, 1);
    assert.equal(kathShared.goals[0]?.id, adaGoal.id);
    const kathMine = await h.goalsService.listGoalsWithMeta(ctx("katherine"), { scope: "mine" });
    assert.equal(kathMine.goals.length, 0);

    // Knowledge / Ontology PassageSource enforces live read permissions fail-closed.
    const passageSource = createGoalPassageSource({
      goalsRepository: h.goalsRepository,
      goalsService: h.goalsService,
    });
    const goalRef = { workspace: "ws-1", type: "projects.project", id: adaGoal.id };
    const [vpRev, eveRev, kathRev] = await Promise.all([
      passageSource.readableRevisions(ctx("vp"), [goalRef]),
      passageSource.readableRevisions(ctx("eve"), [goalRef]),
      passageSource.readableRevisions(ctx("katherine"), [goalRef]),
    ]);
    assert.ok(vpRev[0], "manager should read goal in Knowledge/Ontology");
    assert.equal(eveRev[0], undefined, "outsider must not read goal in Knowledge/Ontology");
    assert.ok(kathRev[0], "shared observer should read goal in Knowledge/Ontology");
    const snapshot = await passageSource.read(goalRef);
    assert.ok(snapshot && snapshot.passages[0]?.text.includes("Ada Q4 Enterprise Pricing"));
    assert.equal(snapshot.revision, vpRev[0]);
    const history = (await passageSource.retainedVersions!(ctx("vp"), [goalRef])).get(goalRef.id);
    assert.ok(history && history !== "all");
    assert.equal(history.has(String(adaGoal.version)), false, "the archived overview still included a decision count");
    assert.equal(history.has(snapshot.revision), true);
    assert.doesNotMatch(snapshot.passages[0].text, /Linked decisions/i);
  });

  it("respects managerVisibility toggle, supports OA approval initiation + ontology events", async () => {
    const orgProfiles = new Map([
      ["vp", { userId: "vp", name: "VP Ops", managerId: null }],
      ["ada", { userId: "ada", name: "Ada Lovelace", managerId: "vp" }],
      ["eve", { userId: "eve", name: "Eve", managerId: null }],
    ]);
    let managerVisibility = true;
    const executed: Array<{ cap: string; input: Record<string, unknown> }> = [];
    const h = buildHarness(new Set(["ada"]), orgProfiles, {
      isManagerVisibilityEnabled: async () => managerVisibility,
      capabilities: {
        async execute(cap: string, input: Record<string, unknown>) {
          executed.push({ cap, input });
          if (cap === "approvals.request.create") {
            return { id: "apr-100", title: String(input.title ?? "Quote OA Approval"), status: "pending" };
          }
          return {};
        },
      },
    });

    const goal = await h.goalsService.createGoal(ctx("ada"), {
      title: "Q4 Deal Desk",
      bindings: [
        {
          resource: { workspace: "ws-1", type: "drive.file", id: "quote-1" },
          bindingRole: "primary_artifact",
          title: "Quote.xlsx",
        },
      ],
    });

    // Start OA approval directly from the Project -> binds approvals.request & emits ontology resource.bound event!
    const started = await h.goalsService.startGoalApproval(ctx("ada"), {
      projectId: goal.id,
      templateId: "tpl-discount",
      formValues: { discountPct: 12, amount: 88000 },
    });
    assert.equal(started.binding.resource.type, "approvals.request");
    assert.equal(started.binding.resource.id, "apr-100");
    assert.equal(started.binding.bindingRole, "approval");
    assert.ok(executed.some((c) => c.cap === "approvals.request.create" && c.input.attachments === undefined));
    assert.ok(
      h.published.some(
        (e) =>
          e.type === "projects.project.resource.bound" &&
          (e.data as Record<string, unknown>).resourceType === "approvals.request",
      ),
    );
    assert.ok(
      h.published.some(
        (e) =>
          e.type === "projects.project.approval.linked" &&
          (e.data as Record<string, unknown>).approvalRequestId === "apr-100",
      ),
    );

    // Turning OFF managerVisibility immediately blocks VP from the project!
    managerVisibility = false;
    await assert.rejects(
      () => h.goalsService.getGoal(ctx("vp"), goal.id),
      (err: unknown) => err instanceof WorkspaceError && err.code === "forbidden",
    );
  });

  it("auto-resolves stale rule findings once fixed and produces LLM-backed AI Advisor findings when models are configured", async () => {
    let modelCalls = 0;
    const h = buildHarness(new Set(["ada"]), undefined, {
      models: {
        async generate() {
          modelCalls += 1;
          return {
            text: JSON.stringify({
              findings: [
                {
                  kind: "counter_argument",
                  severity: "warning",
                  title: "Annual prepay clause lacks late-payment remedy",
                  summary:
                    "Confirm whether the 12% enterprise discount reverts to list price if annual prepay is delayed beyond 30 days.",
                },
              ],
            }),
          };
        },
      },
    });

    const goal = await h.goalsService.createGoal(ctx("ada"), {
      title: "Approve Acme Q4 Pricing",
      participants: [{ userId: "grace", role: "decider" }],
      bindings: [
        {
          resource: { workspace: "ws-1", type: "drive.file", id: "quote-1" },
          bindingRole: "primary_artifact",
          title: "Quote.xlsx",
        },
      ],
    });

    // Simulate a legacy association from before automatic version pinning.
    const [current] = await h.goalsRepository.listBindings("ws-1", goal.id);
    await h.goalsRepository.deleteBinding("ws-1", goal.id, current.resourceType, current.resourceId, current.id);
    await h.goalsRepository.upsertBinding({ ...current, pinnedRevision: null, pinnedNativeRevision: null });
    const first = await h.advisorService.runAdvisor(ctx("ada"), goal.id);
    assert.equal(first.usedModel, true);
    assert.equal(modelCalls, 1);
    assert.ok(first.findings.some((f) => f.title === "Primary artifact has no pinned version" && f.status === "open"));
    assert.ok(first.findings.some((f) => f.sourcePath === "model" && f.title.includes("late-payment remedy")));

    await h.goalsRepository.deleteBinding("ws-1", goal.id, current.resourceType, current.resourceId, current.id);
    await h.goalsService.bindResource(ctx("ada"), goal.id, {
      resource: { workspace: "ws-1", type: "drive.file", id: "quote-1" },
      bindingRole: "primary_artifact",
      title: "Quote.xlsx",
      pinnedRevision: "collab:1",
      pinnedNativeRevision: 1,
    });
    const second = await h.advisorService.runAdvisor(ctx("ada"), goal.id);
    const pinFinding = second.findings.find((f) => f.title === "Primary artifact has no pinned version");
    assert.equal(pinFinding?.status, "resolved");
    // Does not spam duplicate LLM findings while an open model finding already exists.
    assert.equal(modelCalls, 1);
  });
});
