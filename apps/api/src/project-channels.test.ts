import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";
import { promisify } from "node:util";
import { toolName } from "@open-workspace/core/capability";
import type { CatalogEntry } from "@open-workspace/core/capability";
import { PROJECT_CAPABILITIES as caps } from "@open-workspace/core/projects";
import type { GoalReportArtifact, ProjectRecord, ProjectWorkResult } from "@open-workspace/core/projects";
import { accountsServer } from "./testing.ts";

// Keep the old client IDs here so a registration from a different module also fails this test.
const retired = [
  "models.learning.datasets.decisionTraces.preview",
  "models.learning.datasets.decisionTraces.export",
  "projects.decision.create",
  "projects.decision.get",
  "projects.decision.list",
  "projects.decision.update",
  "projects.decision.withdraw",
  "projects.decision.reopen",
  "projects.option.add",
  "projects.option.update",
  "projects.option.remove",
  "projects.material.attach",
  "projects.material.detach",
  "projects.recommend",
  "projects.decide",
  "projects.action.link",
  "projects.proposal.list",
  "projects.proposal.confirm",
  "projects.proposal.decline",
  "projects.rights.whoDecides",
  "projects.agent.decide",
  "projects.agent.review",
  "projects.agent.reopen",
  "projects.agent.listUnreviewed",
  "projects.outcome.recordStep",
  "projects.outcome.withdrawStep",
  "projects.outcome.list",
  "projects.stance.propose",
  "projects.stance.set",
  "projects.stance.withdraw",
  "projects.stance.list",
  "projects.stance.measures",
  "projects.brief.generate",
  "projects.brief.get",
  "projects.brief.list",
  "projects.brief.share",
  "projects.rationale.draft",
  "projects.rationale.record",
  "projects.rationale.history",
  "projects.precedent.search",
  "projects.precedent.exceptionCount",
  "projects.condition.add",
  "projects.condition.list",
  "projects.type.list",
  "projects.type.get",
  "projects.type.upsert",
  "projects.type.delete",
  "projects.type.seedStarters",
  "projects.review.schedule",
  "projects.review.triggerDue",
  "projects.review.get",
  "projects.review.list",
  "projects.review.complete",
  "projects.context.completeness",
  "projects.measures.summary",
  "projects.governance.hold.place",
  "projects.governance.hold.release",
  "projects.governance.hold.list",
  "projects.governance.retention.check",
  "projects.time.set",
  "projects.time.get",
  "projects.time.checkDue",
  "projects.time.linkTask",
  "projects.evidence.add",
  "projects.evidence.update",
  "projects.evidence.withdraw",
  "projects.evidence.list",
  "projects.evidence.confirm",
  "projects.evidence.explain",
  "projects.evidence.mine",
  "projects.anchor.resolve",
  "projects.policy.pinToDecision",
  "projects.policy.listPins",
  "projects.policy.recordException",
  "projects.extraction.inbox",
  "copilot.projects.route",
  "knowledge.extraction.evidence.status",
  "authorization.decisionRights.list",
  "authorization.decisionRights.get",
  "authorization.decisionRights.upsert",
  "authorization.decisionRights.delete",
  "authorization.decisionRights.exportCsv",
  "authorization.decisionRights.importCsv",
  "authorization.decisionRights.delegation.list",
  "authorization.decisionRights.delegation.grant",
  "authorization.decisionRights.delegation.revoke",
  "knowledge.extraction.evidence.configure",
  "knowledge.extraction.evidence.run",
];

test("Projects expose the same operations to MCP and the CLI, including reports without a model", async (context) => {
  const api = await accountsServer(context, { WORKSPACE_WORKER: "embedded", WORKSPACE_WORKER_INTERVAL: "50" });
  const owner = await api.person("ada", "owner");
  for (const suiteId of ["policies", "ai.operations"]) {
    assert.equal((await api.capability("admin.featureSuites.set", { suiteId, enabled: true }, owner)).status, 200);
  }
  const reviewer = await api.person("bob", "member");
  const assistant = await api.app("Project assistant", owner, "read write administer");
  const server = await api.server.app.listen({ host: "127.0.0.1", port: 0 });
  const directory = join(api.data, "test-terminal");
  await mkdir(join(directory, "open-workspace"), { recursive: true });
  await writeFile(
    join(directory, "open-workspace", "cli.json"),
    JSON.stringify({
      server,
      clientId: assistant.client,
      accessToken: assistant.tokens.access_token,
      refreshToken: assistant.tokens.refresh_token,
      expiresAt: Date.now() + 600_000,
      scope: "read write administer",
    }),
    { mode: 0o600 },
  );

  async function terminal<T>(...args: string[]): Promise<T> {
    const invoke = () =>
      promisify(execFile)(
        process.execPath,
        ["--no-warnings", "--experimental-strip-types", "apps/cli/src/main.ts", ...args, "--json"],
        { env: { ...process.env, XDG_CONFIG_HOME: directory, WORKSPACE_SERVER: server }, maxBuffer: 32 * 1024 * 1024 },
      );
    const result = await invoke().catch(async (error) => {
      if (await api.confirm(JSON.parse(error.stderr), owner)) return invoke();
      throw error;
    });
    return JSON.parse(result.stdout) as T;
  }
  async function cli<T>(id: string, input: object): Promise<T> {
    return terminal<T>("call", id, JSON.stringify(input), "--no-wait", "--key", randomUUID());
  }
  async function tool<T>(id: string, input: object): Promise<T> {
    const invoke = () => api.mcp("tools/call", { name: toolName(id), arguments: input }, assistant.headers);
    let response = await invoke();
    if (response.body.result?.isError && (await api.confirm(response.body.result.structuredContent, owner)))
      response = await invoke();
    const result = response.body.result;
    assert.ok(response.status === 200 && result && !result.isError, `${id}: ${JSON.stringify(response.body)}`);
    return JSON.parse(result.content[0].text) as T;
  }

  const catalog = await terminal<CatalogEntry[]>("capabilities");
  const response = await api.call("GET", "/workspace-api/capabilities", undefined, assistant.headers);
  assert.equal(response.status, 200);
  const all = (response.body as CatalogEntry[]).filter(
    (entry) => entry.module === "projects" || entry.id.startsWith("authorization.project."),
  );
  const tools = new Map<string, { properties: object }>();
  let cursor: string | undefined;
  do {
    const { body } = await api.mcp("tools/list", cursor ? { cursor } : {}, assistant.headers);
    for (const entry of body.result.tools) tools.set(entry.name, entry.inputSchema);
    cursor = body.result.nextCursor;
  } while (cursor);
  const ids = Object.values(caps);
  for (const id of ids)
    assert.ok(
      all.some((entry) => entry.id === id),
      id,
    );
  const supported = new Set<string>([
    ...ids,
    ...["createDraft", "updateDraft", "approveAndLock", "inForce", "mine", "markOpened", "get", "answerForDate"].map(
      (action) => "projects.policy." + action,
    ),
  ]);
  assert.deepEqual(new Set(all.map((entry) => entry.id)), supported);
  for (const entry of catalog) {
    if (entry.id.startsWith("projects.")) assert.ok(supported.has(entry.id), entry.id);
    assert.ok(!entry.id.startsWith("authorization.decisionRights."), entry.id);
  }
  for (const path of ["/workspace-api/authorization/decision-rights", "/workspace-api/projects/agent/unreviewed"]) {
    assert.equal((await api.call("GET", path, undefined, owner)).status, 404, path);
  }
  for (const id of retired) {
    assert.equal(
      catalog.some((entry) => entry.id === id),
      false,
      id,
    );
    assert.equal((await api.capability(id, {}, owner)).status, 404, id);
    assert.equal(tools.has(toolName(id)), false, id);
    const rejected = await api.mcp("tools/call", { name: toolName(id), arguments: {} }, assistant.headers);
    assert.equal((rejected.body.error ?? rejected.body.result?.structuredContent)?.code, "not_found", id);
    await assert.rejects(cli(id, {}), (error: { stderr: string }) => JSON.parse(error.stderr).code === "not_found", id);
  }
  assert.equal(
    (await api.capability(caps.goalCreate, { title: "Old request", createPrimaryDecision: true }, owner)).status,
    400,
  );
  const ready = all.filter((entry) => entry.channels.includes("mcp") && entry.availability.state === "ready");
  context.diagnostic(
    `${all.length} Projects capabilities, ${ready.length} available MCP tools, ${supported.size} operations exercised on both channels`,
  );
  for (const entry of all) {
    const schema = tools.get(toolName(entry.id));
    const command = catalog.find((item) => item.id === entry.id);
    assert.equal(Boolean(command), entry.channels.includes("cli"), entry.id);
    if (command) {
      assert.deepEqual(command.input, entry.input, entry.id);
      assert.equal(command.availability.state, entry.availability.state, entry.id);
    }
    if (!entry.channels.includes("mcp") || entry.availability.state !== "ready") {
      assert.equal(schema, undefined, entry.id);
      continue;
    }
    assert.ok(schema, entry.id);
    // MCP carries the idempotency key in the input. The CLI offers --key separately.
    const fields = Object.keys(schema.properties ?? {}).filter((key) => key !== "idempotencyKey");
    assert.deepEqual(fields.sort(), Object.keys(entry.input.properties ?? {}).sort(), entry.id);
  }

  const template = (
    await api.capability(
      "approvals.template.create",
      {
        slug: "launch",
        name: "Launch review",
        description: "Review the launch",
        formSchema: { fields: [{ id: "note", label: "Purpose", type: "short_text", required: true }] },
        chainSpec: {
          nodes: [
            {
              id: "review",
              kind: "step",
              label: "Review",
              mode: "any_one",
              target: { kind: "users", userIds: ["bob"] },
            },
          ],
        },
      },
      owner,
    )
  ).body;
  assert.equal((await api.capability("approvals.template.publish", { id: template.id }, owner)).status, 200);
  const file = (
    await api.capability("office.document.create", { kind: "doc", name: "Plan", text: "Release checklist" }, owner)
  ).body;
  const resource = { workspace: "default", type: "drive.file", id: file.id };
  for (const run of [tool, cli]) {
    const called = new Set<string>();
    async function invoke<T>(id: string, input: object = {}) {
      const result = await run<T>(id, input);
      called.add(id);
      return result;
    }
    const slug = run === cli ? "travel-cli" : "travel-mcp";
    const asOf = "2026-04-20";
    const policy = await invoke<{ id: string }>("projects.policy.createDraft", {
      slug,
      title: "Travel policy",
      category: "finance",
      summary: "Hotel reimbursement rules",
      rulesText: "Hotel limit is $200/night for business trips.",
      policyLimits: { hotel_per_night: "$200/night" },
    });
    const policyId = policy.id;
    await invoke("projects.policy.updateDraft", { policyId, title: "Travel and hotels" });
    await invoke("projects.policy.approveAndLock", { policyId, effectiveFrom: "2026-01-01" });
    const active = await invoke<{ policies: { id: string }[] }>("projects.policy.inForce", { asOf, slug });
    assert.equal(active.policies[0].id, policyId);
    await invoke("projects.policy.get", { policyId });
    await invoke("projects.policy.markOpened", { policyId });
    await invoke("projects.policy.mine", { asOf });
    await invoke("projects.policy.answerForDate", { question: "What is the hotel limit per night?", asOf });
    await invoke(caps.policyGet);
    await invoke(caps.policySet, { mode: "everyone" });
    await invoke(caps.identityMe);
    const project = await invoke<ProjectRecord>(caps.goalCreate, { title: "Launch planning" });
    const projectId = project.id;
    const read = () => invoke<ProjectRecord>(caps.goalGet, { projectId });
    await invoke(caps.goalList);
    const personal = await invoke<{ version: number }>(caps.preferences, { scope: projectId });
    assert.equal(personal.version, 0);
    await invoke(caps.savePreferences, { scope: projectId, version: personal.version, value: { views: [] } });
    assert.deepEqual(await invoke(caps.actions, { projectId }), { actions: [] });
    if (run === cli) {
      const opened = await terminal<ProjectRecord>("projects", "project", "get", "--project-id", projectId);
      assert.equal(opened.id, projectId);
    }
    const update = await invoke<ProjectRecord>(caps.goalUpdate, {
      projectId,
      expectedVersion: project.version,
      title: "Launch",
    });
    assert.equal(update.title, "Launch");
    const task = await api.capability("todos.item.create", { title: "Check labels", list: project.scheduleId }, owner);
    assert.equal(task.status, 200);
    const taskId = task.body.id;
    const queued = await invoke<ProjectRecord>(caps.progressChange, {
      action: "submit",
      projectId,
      taskId,
      version: 0,
    });
    assert.equal(queued.progress?.pending[0].taskId, taskId);
    assert.deepEqual(await invoke(caps.progressGet, { projectId }), { title: "Launch", updates: [] });
    const room = await api.capability("chat.conversation.create", { kind: "space", name: slug, people: [] }, owner);
    assert.equal(room.status, 200);
    const conversation = room.body.id;
    const root = await api.capability("chat.message.send", { conversation, text: "Label check" }, owner);
    assert.equal(root.status, 200);
    const spaceBinding = {
      projectId,
      resource: { workspace: project.workspaceId, id: conversation, type: "chat.conversation" },
    };
    assert.equal(
      (await api.capability(caps.goalBind, { ...spaceBinding, bindingRole: "chat_space" }, owner)).status,
      200,
    );
    const attached = await invoke<ProjectRecord>(caps.attachThread, {
      projectId,
      taskId,
      conversation,
      root: root.body.id,
    });
    assert.equal(attached.threads?.[0].root, root.body.id);
    assert.equal((await api.capability(caps.goalUnbind, spaceBinding, owner)).status, 200);
    // The test organization has no configured model. Both adapters must refuse the private draft.
    await assert.rejects(
      () => run(caps.progressDraft, { projectId, version: 1 }),
      /forbidden|Check access|unavailable/i,
    );
    called.add(caps.progressDraft);
    const initial = await invoke<{ reasons: string[] }>(caps.workCheck, { projectId, taskId, stage: "active" });
    assert.deepEqual(initial.reasons, []);
    const search = await invoke<ProjectWorkResult>(caps.workQuery, {
      projectIds: [projectId],
      query: " CHECK lab ",
      fields: ["priority", "stage"],
    });
    assert.equal(search.total, 1);
    const match = search.items[0];
    assert.equal(match.taskId, taskId);
    assert.equal(match.stage, "planned");
    assert.deepEqual(match.fieldValues, [
      { fieldId: "priority", values: [] },
      { fieldId: "stage", values: [] },
    ]);
    const change = {
      projectId,
      expectedVersion: match.projectVersion,
      changes: [{ taskId, field: "priority", previous: match.fieldValues[0].values, values: ["high"] }],
    };
    await invoke(caps.workChange, change);
    const high = await invoke<ProjectWorkResult>(caps.workQuery, {
      projectIds: [projectId],
      query: taskId,
      fields: ["priority"],
      filters: [
        { field: "priority", value: "high" },
        { field: "stage", value: "planned" },
      ],
    });
    assert.equal(high.total, 1);
    assert.deepEqual(high.items[0].fieldValues, [{ fieldId: "priority", values: ["high"] }]);
    assert.ok(high.items[0].projectVersion > match.projectVersion);
    assert.equal((await api.capability(caps.workChange, change, owner)).status, 412);
    const stage = "qa";
    const board = await invoke<ProjectRecord>(caps.goalUpdate, {
      projectId,
      expectedVersion: (await read()).version,
      work: { rows: [], views: [], fields: [], stages: [{ id: stage, name: "QA", color: "blue" }] },
    });
    const check = await invoke<{ reasons: string[] }>(caps.workCheck, { projectId, taskId, stage });
    assert.deepEqual(check.reasons, []);
    const cell = { taskId, field: "stage", values: [stage], previous: [] };
    await invoke(caps.workChange, { projectId, expectedVersion: board.version, changes: [cell] });
    const found = await invoke<{ total: number; items: { taskId: string }[] }>(caps.workQuery, {
      projectIds: [projectId, projectId],
      stage,
    });
    assert.equal(found.total, 1);
    assert.equal(found.items[0].taskId, taskId);
    assert.equal(
      (await api.capability(caps.workChange, { projectId, expectedVersion: board.version, changes: [cell] }, owner))
        .status,
      412,
    );
    const subject = { kind: "user", id: "bob" };
    await invoke(caps.goalShareGrant, { projectId, subject, role: "viewer" });
    assert.equal((await api.capability(caps.goalGet, { projectId }, reviewer)).status, 200);
    await invoke(caps.goalShareList, { projectId });
    await invoke(caps.goalShareRevoke, { projectId, subject });
    assert.notEqual((await api.capability(caps.goalGet, { projectId }, reviewer)).status, 200);
    await invoke(caps.goalParticipantsSet, { projectId, participants: [{ userId: "bob", role: "contributor" }] });
    const binding = await invoke<{ id: string }>(caps.goalBind, {
      projectId,
      resource,
      bindingRole: "primary_artifact",
    });
    await invoke(caps.materialRead, { projectId, bindingId: binding.id });
    await invoke(caps.digest, { projectId });
    await invoke(caps.goalUnbind, { projectId, resource, bindingId: binding.id });
    await invoke(caps.goalApprovalStart, {
      projectId,
      title: "Release",
      templateId: template.id,
      formValues: { note: "Ready" },
    });
    await invoke(caps.advisorRun, { projectId });
    const watch = await invoke<{ id: string }>(caps.watchCreate, {
      projectId,
      kind: "date",
      target: { triggerAt: "2020-01-01T00:00:00Z" },
      conditionSummary: "Check release",
    });
    await invoke(caps.watchList, { projectId });
    await invoke(caps.watchEvaluate, { projectId });
    const { findings } = await invoke<{ findings: { id: string }[] }>(caps.advisorFindingsList, { projectId });
    assert.ok(findings.length);
    await invoke(caps.advisorFindingUpdate, { projectId, findingId: findings[0].id, status: "acknowledged" });
    await invoke(caps.watchDismiss, { projectId, watchId: watch.id });
    for (const purpose of ["progress", "retrospective"]) {
      const report = await invoke<GoalReportArtifact>(caps.reportGenerate, {
        projectId,
        purpose,
        useModel: false,
        format: "doc",
      });
      assert.match(report.title, purpose === "progress" ? /progress report/i : /project review/i);
      assert.equal(
        (await invoke<{ report: GoalReportArtifact }>(caps.reportForResource, { resource: report.resource })).report.id,
        report.id,
      );
    }
    assert.equal((await invoke<{ reports: unknown[] }>(caps.reportList, { projectId })).reports.length, 2);
    assert.equal(
      (await api.capability(caps.reportGenerate, { projectId, purpose: "retrospective", format: "site" }, owner))
        .status,
      400,
    );
    const transferred = await invoke<ProjectRecord>(caps.goalTransfer, {
      projectId,
      newOwnerId: "bob",
      expectedVersion: (await read()).version,
    });
    assert.equal(transferred.ownerId, "bob");
    assert.equal(
      (
        await api.capability(
          caps.goalTransfer,
          { projectId, newOwnerId: "ada", expectedVersion: transferred.version },
          reviewer,
        )
      ).status,
      200,
    );
    assert.equal((await invoke<ProjectRecord>(caps.goalArchive, { projectId, note: "Launched" })).state, "archived");
    assert.equal((await invoke<ProjectRecord>(caps.goalReopen, { projectId })).state, "active");
    // Submitted approvals retain the launch. Exercise removal on a project without retained records.
    const spare = await invoke<ProjectRecord>(caps.goalCreate, { title: "Unused plan" });
    const archived = await invoke<ProjectRecord>(caps.goalArchive, { projectId: spare.id });
    await invoke(caps.goalRemove, { projectId: spare.id, expectedVersion: archived.version });
    assert.deepEqual([...called].sort(), [...supported].sort());
  }
});
