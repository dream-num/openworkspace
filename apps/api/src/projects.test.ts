import assert from "node:assert/strict";
import { test } from "node:test";
import { routes } from "@open-workspace/core/api";
import { PROJECT_CAPABILITIES as caps } from "@open-workspace/core/projects";
import type {
  GoalBinding,
  ProjectIdentitySnapshot,
  ProjectRecord,
  ProjectWorkResult,
} from "@open-workspace/core/projects";
import { accountsServerOn } from "./testing.ts";
import type { Headers } from "./testing.ts";

interface ProjectList {
  goals: ProjectRecord[];
}
interface ProjectMaterial {
  nativeRevision: number;
  snapshot: unknown;
}

const change = ({ id, version }: ProjectRecord) => ({ projectId: id, expectedVersion: version });

for (const engine of ["sqlite", "postgres"] as const) {
  test(`${engine}: projects retain readable Office versions and enforce ownership and access over HTTP and MCP`, async (context) => {
    const api = await accountsServerOn(context, engine, {
      WORKSPACE_WORKER: "embedded",
      WORKSPACE_WORKER_INTERVAL: "50",
    });
    const owner = await api.person("ada", "member");
    const colleague = await api.person("grace", "owner");
    const participant = await api.person("bob", "member");
    const guest = await api.person("guest", "guest");
    await api.organization("neighbor", "Neighbor");
    const outsider = await api.person("linus", "owner", "neighbor");
    const assistant = await api.app("Project assistant", owner);

    async function http<T>(id: string, input: object, who: Headers = owner): Promise<T> {
      const response = await api.capability(id, input, who);
      assert.equal(response.status, 200, `${id}: ${JSON.stringify(response.body)}`);
      return response.body as T;
    }
    async function tool<T>(id: string, input: object): Promise<T> {
      const invoke = () =>
        api.mcp("tools/call", { name: id.replaceAll(".", "_"), arguments: input }, assistant.headers);
      let response = await invoke();
      if (response.body.result?.isError && (await api.confirm(response.body.result.structuredContent, owner))) {
        response = await invoke();
      }
      const result = response.body.result;
      assert.ok(response.status === 200 && result && !result.isError, `${id}: ${JSON.stringify(response.body)}`);
      return JSON.parse(result.content[0].text) as T;
    }
    async function assertDenied(id: string, input: object, who: Headers) {
      const response = await api.capability(id, input, who);
      assert.ok(
        response.status === 403 || response.status === 404,
        `${id}: ${response.status} ${JSON.stringify(response.body)}`,
      );
    }
    assert.equal((await http<ProjectIdentitySnapshot>(caps.identityMe, {}, guest)).canInitiateGoal, false);
    assert.equal((await api.capability(caps.goalCreate, { title: "Guest project" }, guest)).status, 501);
    await http(caps.policySet, { mode: "scoped", userIds: ["grace"] }, colleague);
    assert.equal((await http<ProjectIdentitySnapshot>(caps.identityMe, {})).canInitiateGoal, false);
    assert.equal((await api.capability(caps.goalCreate, { title: "Restricted" }, owner)).status, 403);
    await http(caps.policySet, { mode: "everyone" }, colleague);
    assert.equal((await api.capability(caps.goalCreate, { title: "   " }, owner)).status, 400);

    assert.equal((await http<ProjectIdentitySnapshot>(caps.identityMe, {})).canInitiateGoal, true);

    // Open the sheet as its author before writing. Pin the first populated revision, then advance the live one.
    const made = await api.call(
      "POST",
      routes.files,
      { kind: "sheet", name: "Renewal terms", parentId: null },
      colleague,
    );
    assert.equal(made.status, 201, JSON.stringify(made.body));
    const fileId = made.body.id as string;
    assert.equal((await api.call("POST", `/workspace-api/files/${fileId}/unit`, {}, colleague)).status, 200);
    const write = (value: string) => http("office.sheet.write", { id: fileId, cell: "A1", rows: [[value]] }, colleague);
    await write("First offer");
    const { nativeRevision: revision } = await http<{ nativeRevision: number }>(
      "office.version.current",
      { id: fileId },
      colleague,
    );
    assert.ok(Number.isInteger(revision) && revision > 0);
    await write("Revised offer");
    const snapshot = { id: fileId, nativeRevision: revision };
    const historical = await http<{ nativeRevision: number; currentRevision: number; snapshot: unknown }>(
      "office.version.snapshot",
      snapshot,
      colleague,
    );
    assert.equal(historical.nativeRevision, revision);
    assert.ok(historical.currentRevision > revision);
    assert.match(JSON.stringify(historical.snapshot), /First offer/);
    const share = { id: fileId, subject: { kind: "user", id: "ada" } };
    const grant = () => http("drive.access.grant", { ...share, role: "viewer" }, colleague);

    for (const run of [http, tool]) {
      const project = await run<ProjectRecord>(caps.goalCreate, { title: "Annual renewal", summary: "Review terms" });
      const projectId = project.id;
      const get = () => run<ProjectRecord>(caps.goalGet, { projectId });
      assert.equal(project.ownerId, "ada");
      assert.equal(project.state, "active");
      assert.equal(project.canManage, true);
      assert.ok(!("primaryDecisionId" in project) && !("decisionIds" in project));
      assert.deepEqual(project.bindings, []);
      assert.deepEqual(await run(caps.digest, { projectId }), { signals: [], partial: false });
      await assertDenied(caps.digest, { projectId }, participant);
      assert.deepEqual(
        (await run<ProjectList>(caps.goalList, { scope: "mine" })).goals.map((row) => row.id),
        [projectId],
      );

      for (const who of [participant, outsider]) {
        assert.deepEqual((await http<ProjectList>(caps.goalList, {}, who)).goals, []);
        await assertDenied(caps.goalGet, { projectId }, who);
        await assertDenied(caps.goalUpdate, { projectId, title: "Other" }, who);
      }
      assert.equal((await api.capability(caps.goalRemove, change(project), owner)).status, 412);
      const edited = await run<ProjectRecord>(caps.goalUpdate, {
        ...change(project),
        title: "Annual terms",
        summary: "Review quote",
      });
      assert.equal(edited.version, project.version + 1);
      assert.equal(edited.title, "Annual terms");
      assert.equal(edited.summary, "Review quote");
      assert.equal((await api.capability(caps.goalUpdate, { ...change(project), title: "Stale" }, owner)).status, 412);

      const participants = [{ userId: "bob", role: "contributor", responsibility: "Pricing" }];
      const shared = await run<ProjectRecord>(caps.goalParticipantsSet, { projectId, participants });
      assert.equal(shared.participants.find((p) => p.userId === "bob")?.responsibility, "Pricing");
      const joined = await http<ProjectRecord>(caps.goalGet, { projectId }, participant);
      assert.equal(joined.canEdit, true);
      assert.equal(joined.canManage, false);
      await assertDenied(caps.goalTransfer, { ...change(shared), newOwnerId: "bob" }, participant);
      assert.equal(
        (await api.capability(caps.goalTransfer, { ...change(shared), newOwnerId: "grace" }, owner)).status,
        400,
      );

      // A project grant does not convey read access to Drive or the retained copy.
      const resource = { workspace: project.workspaceId, type: "drive.file", id: fileId };
      const pin = { projectId, resource, bindingRole: "primary_artifact", pinnedNativeRevision: revision };
      await assertDenied(caps.goalBind, pin, owner);
      await grant();
      await assertDenied(caps.goalBind, { ...pin, pinnedNativeRevision: historical.currentRevision + 1 }, owner);
      const original = await run<GoalBinding>(caps.goalBind, pin);
      const identity = async (input: object) =>
        (await run<ProjectIdentitySnapshot>(caps.identityMe, input)).activeGoals.find((goal) => goal.id === projectId)
          ?.boundResources;
      assert.deepEqual(await identity({ bindingTargets: [] }), []);
      assert.deepEqual(await identity({ bindingTargets: [{ type: resource.type, id: fileId }] }), await identity({}));
      assert.equal((await identity({}))?.[0].id, fileId);
      assert.deepEqual(await identity({ bindingTargets: [{ type: resource.type, id: "missing" }] }), []);
      assert.equal(original.pinnedRevision, `collab:${revision}`);
      assert.equal((await run<GoalBinding>(caps.goalBind, pin)).id, original.id);
      const latest = await run<GoalBinding>(caps.goalBind, { projectId, resource, bindingRole: "supporting" });
      assert.equal(latest.pinnedNativeRevision, historical.currentRevision);
      assert.notEqual(latest.id, original.id);
      const linked = await get();
      assert.equal(linked.bindings.length, 2);
      assert.ok(linked.bindings.every((binding) => binding.retained));
      const read = { projectId, bindingId: original.id };
      const stored = await run<ProjectMaterial>(caps.materialRead, read);
      assert.equal(stored.nativeRevision, revision);
      assert.match(JSON.stringify(stored.snapshot), /First offer/);
      assert.doesNotMatch(JSON.stringify(stored.snapshot), /Revised offer/);
      assert.match(
        JSON.stringify((await run<ProjectMaterial>(caps.materialRead, { projectId, bindingId: latest.id })).snapshot),
        /Revised offer/,
      );
      assert.deepEqual((await http<ProjectRecord>(caps.goalGet, { projectId }, participant)).bindings, []);
      await assertDenied(caps.materialRead, read, participant);
      assert.equal((await api.capability(caps.goalUnbind, { projectId, resource }, owner)).status, 400);
      const assetTask = await http<{ id: string }>("todos.item.create", { title: "Check the offer" });
      const source = { workspace: project.workspaceId, type: "todos.item", id: assetTask.id };
      await run(caps.goalBind, { projectId, resource: source, bindingRole: "supporting" });
      const asset = { fieldId: "asset", values: [fileId] };
      await run(caps.goalUpdate, {
        ...change(await get()),
        work: {
          fields: [{ id: "asset", kind: "file", name: "Offer", options: [] }],
          stages: [],
          views: [],
          rows: [{ taskId: assetTask.id, values: [asset] }],
        },
      });
      const assets = () => run<ProjectWorkResult>(caps.workQuery, { projectIds: [projectId], fields: ["asset"] });
      const byFile = () =>
        run<ProjectWorkResult>(caps.workQuery, {
          projectIds: [projectId],
          filters: [{ field: "asset", value: fileId }],
        });
      assert.deepEqual((await assets()).items[0].fieldValues, [asset]);
      assert.equal((await byFile()).total, 1);
      await http("drive.access.revoke", share, colleague);
      assert.deepEqual((await assets()).items[0].fieldValues, [{ fieldId: "asset", values: [] }]);
      assert.equal((await byFile()).total, 0);
      await grant();
      assert.deepEqual(await run(caps.goalUnbind, { projectId, resource, bindingId: latest.id }), { removed: true });
      await assertDenied(caps.materialRead, { projectId, bindingId: latest.id }, owner);
      assert.deepEqual((await get()).plan?.work?.rows[0]?.values, [asset]);
      await run(caps.goalUnbind, { projectId, resource: source });
      const unlinked = await get();
      assert.deepEqual(
        unlinked.bindings.map((b) => b.id),
        [original.id],
      );

      // Transferring ownership does not expose a file the successor cannot read.
      const transferred = await run<ProjectRecord>(caps.goalTransfer, { ...change(unlinked), newOwnerId: "bob" });
      assert.equal(transferred.ownerId, "bob");
      assert.equal(transferred.canManage, false);
      assert.equal(transferred.participants.find((p) => p.userId === "ada")?.role, "contributor");
      const asOwner = await http<ProjectRecord>(caps.goalGet, { projectId }, participant);
      assert.equal(asOwner.canManage, true);
      assert.deepEqual(asOwner.bindings, []);
      await assertDenied(caps.materialRead, read, participant);
      await http(caps.goalTransfer, { ...change(asOwner), newOwnerId: "ada" }, participant);

      const archived = await run<ProjectRecord>(caps.goalArchive, { projectId });
      assert.equal(archived.state, "archived");
      assert.equal(archived.canEdit, false);
      assert.equal((await api.capability(caps.goalBind, pin, owner)).status, 412);
      assert.equal((await api.capability(caps.goalRemove, change(project), owner)).status, 412);
      await assertDenied(caps.goalRemove, change(archived), participant);
      await http("drive.access.revoke", share, colleague);
      const hidden = await get();
      assert.deepEqual(hidden.bindings, []);
      assert.deepEqual(hidden.archiveSnapshot?.bindings, []);
      assert.doesNotMatch(
        JSON.stringify((await run<ProjectList>(caps.goalList, { state: "archived" })).goals),
        /Renewal terms/,
      );
      await assertDenied(caps.materialRead, read, owner);
      await grant();
      assert.deepEqual(await run(caps.materialRead, read), stored);
      const reopened = await run<ProjectRecord>(caps.goalReopen, { projectId });
      assert.equal(reopened.state, "active");
      const final = await run<ProjectRecord>(caps.goalArchive, { projectId });
      assert.deepEqual(await run(caps.goalRemove, change(final)), { id: projectId });
      assert.equal((await api.capability(caps.goalGet, { projectId }, owner)).status, 404);
      await assertDenied(caps.materialRead, read, owner);
      assert.deepEqual((await run<ProjectList>(caps.goalList, {})).goals, []);
      await http("drive.access.revoke", share, colleague);
    }
    assert.equal((await api.capability("office.version.snapshot", snapshot, colleague)).status, 200);

    const first = await http<ProjectRecord>(caps.goalCreate, { title: "Migration 50%", summary: "Not a suggestion" });
    const second = await http<ProjectRecord>(caps.goalCreate, { title: "Migration 75%" });
    const hidden = await http<ProjectRecord>(caps.goalCreate, { title: "Migration private" }, colleague);
    type Cards = { cards: { id: string; summary?: string }[]; nextCursor?: object };
    const cardQuery = { cards: true, state: "active", limit: 1, query: "MIGRATION" };
    const front = await http<Cards>(caps.goalList, cardQuery);
    assert.ok(front.nextCursor);
    const back = await tool<Cards>(caps.goalList, { ...cardQuery, suggestionCursor: front.nextCursor });
    assert.deepEqual([...front.cards, ...back.cards].map((c) => c.id).sort(), [first.id, second.id].sort());
    assert.equal(back.nextCursor, undefined);
    assert.deepEqual(
      (await http<Cards>(caps.goalList, { ...cardQuery, query: "not A Suggestion" })).cards.map((c) => c.id),
      [first.id],
    );
    const query = { suggest: true, recentIds: [hidden.id, first.id], limit: 1, query: "MIGRATION" };
    type Page = { suggestions: { id: string; owner?: string }[]; nextCursor?: object };
    const start = await http<Page>(caps.goalList, query);
    assert.deepEqual(
      start.suggestions.map((item) => item.id),
      [first.id],
    );
    assert.ok(start.nextCursor);
    assert.doesNotMatch(JSON.stringify(start), /Not a suggestion|Migration private/);
    const last = await tool<Page>(caps.goalList, { ...query, suggestionCursor: start.nextCursor });
    assert.deepEqual(
      last.suggestions.map((item) => item.id),
      [second.id],
    );
    assert.equal(last.nextCursor, undefined);
    assert.deepEqual(
      (await tool<Page>(caps.goalList, { suggest: true, query: "50%" })).suggestions.map((s) => s.id),
      [first.id],
    );
    assert.ok(start.suggestions[0].owner);
    const byOwner = await http<Page>(caps.goalList, { suggest: true, query: start.suggestions[0].owner });
    assert.deepEqual(byOwner.suggestions.map((s) => s.id).sort(), [first.id, second.id].sort());

    const review = await http<ProjectRecord>(caps.goalCreate, { title: "Renewal review" });
    const template = await http<{ id: string }>(
      "approvals.template.create",
      {
        slug: "renewal-check",
        name: "Check renewal",
        description: "Review the proposed terms",
        formSchema: { fields: [{ id: "note", label: "Purpose", type: "short_text", required: true }] },
        chainSpec: {
          nodes: [
            {
              id: "review",
              kind: "step",
              label: "Review",
              mode: "any_one",
              target: { kind: "users", userIds: ["grace"] },
            },
          ],
        },
      },
      colleague,
    );
    await http("approvals.template.publish", { id: template.id }, colleague);
    const submitted = [];
    for (const title of ["Renewal budget", "Final contract"]) {
      const { approval, binding } = await http<{ approval: { id: string }; binding: GoalBinding }>(
        caps.goalApprovalStart,
        {
          projectId: review.id,
          title,
          templateId: template.id,
          formValues: { note: title },
        },
      );
      assert.equal(binding.resource.id, approval.id);
      assert.equal(binding.resource.type, "approvals.request");
      submitted.push(approval.id);
    }
    assert.notEqual(submitted[0], submitted[1]);
    const updated = await http<ProjectRecord>(caps.goalGet, { projectId: review.id });
    assert.deepEqual(updated.bindings.map((row) => row.resource.id).sort(), submitted.sort());
    await http(caps.goalShareGrant, { projectId: review.id, subject: { kind: "user", id: "bob" }, role: "commenter" });
    const identity = await http<ProjectIdentitySnapshot>(caps.identityMe, {}, participant);
    assert.equal(identity.activeGoals.find((item) => item.id === review.id)?.canCollectEvidence, true);
    const safe = await http<ProjectRecord>(caps.goalGet, { projectId: review.id }, participant);
    assert.deepEqual(safe.bindings, []);
    const value = { portfolios: [{ id: "launch", name: "Launches", projects: [review.id] }] };
    const preferences = { scope: "home", version: 0, value };
    assert.deepEqual(await tool(caps.savePreferences, preferences), { value, version: 1 });
    assert.deepEqual(await http(caps.preferences, { scope: "home" }), { value, version: 1 });
    assert.deepEqual(await http(caps.preferences, { scope: "home" }, participant), { version: 0, value: {} });
    assert.equal((await api.capability(caps.savePreferences, preferences, owner)).status, 412);
    const only = { projectId: review.id, subject: { kind: "user", id: "bob" }, progressOnly: true };
    await http(caps.goalShareGrant, { ...only, role: "viewer" });
    await http(caps.goalShareRevoke, { projectId: review.id, subject: only.subject });
    assert.notEqual((await api.capability(caps.goalGet, { projectId: review.id }, participant)).status, 200);
    assert.deepEqual(await http(caps.progressGet, { projectId: review.id }, participant), {
      title: review.title,
      updates: [],
    });
    await http(caps.goalShareRevoke, only);
    assert.notEqual((await api.capability(caps.progressGet, { projectId: review.id }, participant)).status, 200);
    await http(caps.goalShareGrant, { projectId: review.id, subject: only.subject, role: "commenter" });

    const personal = { views: [], pinnedTabs: ["graph", "people"] };
    await http(caps.savePreferences, { scope: review.id, version: 0, value: personal });
    assert.deepEqual(await tool(caps.preferences, { scope: review.id }), { value: personal, version: 1 });
    assert.deepEqual(await http(caps.preferences, { scope: review.id }, participant), { value: {}, version: 0 });
    for (const pinnedTabs of [["overview"], ["people", "people"], ["unknown"]]) {
      assert.equal(
        (await api.capability(caps.savePreferences, { scope: review.id, version: 1, value: { pinnedTabs } }, owner))
          .status,
        400,
      );
    }
    assert.equal(
      (await api.capability(caps.savePreferences, { scope: "home", version: 1, value: personal }, owner)).status,
      400,
    );

    const reviewTask = await http<{ id: string }>("todos.item.create", {
      list: review.scheduleId,
      title: "Ready to sign",
    });
    const currentReview = () => http<ProjectRecord>(caps.goalGet, { projectId: review.id });
    const delivery = {
      rows: [],
      fields: [],
      views: [],
      stages: [{ id: "sign", name: "Sign", color: "blue" }],
      gates: [{ stage: "sign", approval: submitted[0], owner: review.ownerId }],
    };
    const gated = await http<ProjectRecord>(caps.goalUpdate, { ...change(await currentReview()), work: delivery });
    const masked = await http<ProjectRecord>(caps.goalGet, { projectId: review.id }, participant);
    assert.equal(masked.plan?.work?.gates?.[0].approval, "unavailable");
    const transition = { ...delivery, rows: [{ taskId: reviewTask.id, stage: "sign", values: [] }] };
    assert.equal((await api.capability(caps.goalUpdate, { ...change(gated), work: transition }, owner)).status, 412);
    const signal = { projectId: review.id, action: "submit", taskId: reviewTask.id, version: 0 };
    const queued = await http<ProjectRecord>(caps.progressChange, signal);
    assert.equal(queued.progress?.pending[0].taskId, reviewTask.id);
    const publish = {
      projectId: review.id,
      action: "publish",
      version: 1,
      confirm: true,
      tasks: [reviewTask.id],
      text: "Review in progress",
      health: "atRisk",
      help: "Waiting for signature",
    };
    await assert.rejects(tool(caps.progressChange, publish));
    const published = await http<ProjectRecord>(caps.progressChange, publish);
    assert.equal(published.progress?.updates[0].author, review.ownerId);
    assert.equal(published.progress?.updates[0].health, "atRisk");
    assert.equal(published.progress?.pending.length, 0);
    assert.equal(published.version, gated.version);
    assert.equal((await api.capability(caps.progressChange, publish, owner)).status, 412);
    const origin = {
      type: "projects.project",
      id: review.id,
      anchor: { kind: "update", id: published.progress!.updates[0].id },
    };
    const follow = { title: "Review signature", list: review.scheduleId, source: origin, oncePerSource: true };
    const [left, right] = await Promise.all([
      http<{ id: string }>("todos.item.create", follow),
      tool<{ id: string }>("todos.item.create", follow),
    ]);
    assert.equal(left.id, right.id);
    const another = await http<{ id: string }>("todos.item.create", { ...follow, oncePerSource: false });
    assert.notEqual(another.id, left.id);

    const work = await http<ProjectRecord>(caps.goalCreate, {
      title: "Launch plan",
      plan: { objective: "Launch", criteria: "Pass review", milestones: [], dependencies: [] },
    });
    const tasks = [];
    for (const title of ["Draft", "Review", "Publish"]) {
      const item = await http<{ id: string }>("todos.item.create", { title });
      const resource = { workspace: work.workspaceId, type: "todos.item", id: item.id };
      await http(caps.goalBind, { projectId: work.id, bindingRole: "supporting", resource });
      tasks.push(item.id);
    }
    const [a, b, c] = tasks;
    const board = {
      fields: [{ id: "score", kind: "percent", name: "Score", options: [] }],
      stages: [{ id: "qa", name: "QA", color: "blue" }],
      rows: [{ taskId: a, stage: "qa", values: [{ fieldId: "score", values: ["82"] }] }],
      views: [],
    };
    const beforeBoard = await http<ProjectRecord>(caps.goalGet, { projectId: work.id });
    await tool(caps.goalUpdate, { ...change(beforeBoard), work: board });
    assert.deepEqual((await http<ProjectRecord>(caps.goalGet, { projectId: work.id })).plan?.work, board);
    assert.equal((await api.capability(caps.goalUpdate, { ...change(beforeBoard), work: board }, owner)).status, 412);
    assert.equal((await api.capability("todos.item.update", { item: a, projectAssignee: "bob" }, owner)).status, 400);
    const step = await http<{ id: string }>("todos.item.create", { parent: a, title: "First pass" });
    const selection = { ids: [a, a, b, "absent"], timeZone: "UTC" };
    const batch = await http<{ items: { id: string; steps: { total: number } }[] }>("todos.item.list", selection);
    assert.deepEqual(batch.items.map((item) => item.id).sort(), [a, b].sort());
    assert.equal(batch.items.find((item) => item.id === a)?.steps.total, 1);
    const selectedStep = await tool<{ items: { id: string }[] }>("todos.item.list", { ids: [step.id] });
    assert.deepEqual(
      selectedStep.items.map((item) => item.id),
      [step.id],
    );
    const denied = await http<{ items: unknown[] }>("todos.item.list", selection, participant);
    assert.deepEqual(denied.items, []);
    const cards = await http<{ goals: unknown[]; cards: { id: string; title: string }[] }>(caps.goalList, {
      cards: true,
    });
    assert.deepEqual(cards.goals, []);
    const card = cards.cards.find((item) => item.id === work.id)!;
    assert.equal(card.title, work.title);
    assert.deepEqual(Object.keys(card).sort(), ["id", "title", "updatedAt"]);
    const readWork = () => http<ProjectRecord>(caps.goalGet, { projectId: work.id, scheduleZone: "UTC" });
    const bound = await readWork();
    const plan = {
      ...bound.plan!,
      milestones: [{ id: "gate", title: "Review", date: "2027-06-02", taskIds: [a, b], done: false }],
      dependencies: [
        { before: a, after: b },
        { before: b, after: c },
      ],
    };
    const savedPlan = await tool<ProjectRecord>(caps.goalUpdate, { ...change(bound), plan });
    assert.deepEqual((await readWork()).plan, plan);
    assert.ok((await readWork()).bindings.every((row) => row.taskSchedule?.editable && row.taskSchedule.version));
    for (const edge of [
      { before: a, after: a },
      { before: c, after: a },
      { before: a, after: b },
      { before: "missing", after: a },
    ]) {
      assert.equal(
        (
          await api.capability(
            caps.goalUpdate,
            {
              ...change(savedPlan),
              plan: {
                ...plan,
                dependencies: [...plan.dependencies, edge],
              },
            },
            owner,
          )
        ).status,
        400,
      );
    }
    await http(caps.goalShareGrant, { projectId: work.id, subject: { kind: "user", id: "bob" }, role: "viewer" });
    const restricted = await http<ProjectRecord>(caps.goalGet, { projectId: work.id }, participant);
    assert.deepEqual(restricted.plan?.dependencies, []);
    assert.deepEqual(restricted.plan?.milestones[0].taskIds, []);
    await assertDenied(caps.goalUpdate, { ...change(restricted), plan }, participant);
    await http(caps.goalUnbind, {
      projectId: work.id,
      resource: { workspace: work.workspaceId, type: "todos.item", id: b },
    });
    const cleaned = await readWork();
    assert.deepEqual(cleaned.plan?.dependencies, []);
    assert.deepEqual(cleaned.plan?.milestones[0].taskIds, [a]);

    const gatedBoard = { ...board, gates: [{ stage: "qa", dependencies: true }] };
    const withRule = await http<ProjectRecord>(caps.goalUpdate, {
      ...change(cleaned),
      plan: { ...cleaned.plan, dependencies: [{ before: a, after: c }], work: gatedBoard },
    });
    const next = { ...gatedBoard, rows: [...gatedBoard.rows, { taskId: c, stage: "qa", values: [] }] };
    assert.equal((await api.capability(caps.goalUpdate, { ...change(withRule), work: next }, owner)).status, 412);
    await http("todos.item.complete", { item: a, steps: "complete" });
    const accepted = await tool<ProjectRecord>(caps.goalUpdate, { ...change(await readWork()), work: next });
    assert.equal(accepted.plan?.work?.rows.find((row) => row.taskId === c)?.stage, "qa");

    const reviewProject = await http<ProjectRecord>(caps.goalCreate, {
      title: "Design review",
      participants: [{ userId: "bob", role: "contributor" }],
    });
    const { id: taskId } = await http<{ id: string }>("todos.item.create", {
      title: "Proof",
      list: reviewProject.scheduleId,
    });
    const target = { projectId: reviewProject.id, taskId, stage: "qa" };
    const check = () => http<{ reasons: string[] }>(caps.workCheck, target, participant);
    const reviewBoard = {
      fields: [{ id: "area", kind: "text", name: "Area", options: [], defaults: ["Design"] }],
      stages: board.stages,
      views: [],
      rows: [{ taskId, values: [] }],
      gates: [{ taskId, stage: "qa", required: ["area"] }],
    };
    const current = await http<ProjectRecord>(caps.goalGet, { projectId: reviewProject.id });
    const initial = await http<ProjectRecord>(caps.goalUpdate, { ...change(current), work: reviewBoard });
    const unlink = {
      projectId: reviewProject.id,
      resource: { workspace: reviewProject.workspaceId, type: "todos.item", id: taskId },
    };
    await assertDenied(caps.goalUnbind, unlink, participant);
    assert.deepEqual((await check()).reasons, []);
    const cleared = await http<ProjectRecord>(caps.goalUpdate, {
      ...change(initial),
      work: {
        ...reviewBoard,
        rows: [{ taskId, values: [{ fieldId: "area", values: [] }] }],
      },
    });
    assert.deepEqual((await check()).reasons, ["fields"]);
    await tool(caps.goalUpdate, {
      ...change(cleared),
      work: { ...reviewBoard, rows: [{ taskId, stage: "qa", values: [] }] },
    });
    assert.deepEqual(await http(caps.goalUnbind, unlink), { removed: true });
  });
}

for (const engine of ["sqlite", "postgres"] as const) {
  test(`${engine}: project calendars follow membership and keep the task baseline independent`, async (context) => {
    const api = await accountsServerOn(context, engine);
    const owner = await api.person("ada", "member");
    const editor = await api.person("bob", "member");
    const reader = await api.person("grace", "member");
    const other = await api.person("eve", "member");
    async function read<T>(id: string, input: object, who: Headers = owner): Promise<T> {
      const response = await api.capability(id, input, who);
      assert.equal(response.status, 200, id + " " + JSON.stringify(response.body).slice(0, 500));
      return response.body as T;
    }
    async function denied(id: string, input: object, who: Headers) {
      const response = await api.capability(id, input, who);
      assert.ok([403, 404].includes(response.status), id + " " + JSON.stringify(response.body).slice(0, 300));
    }
    const participants = [
      { userId: "bob", role: "contributor" },
      { userId: "grace", role: "observer" },
    ];
    const project = await read<ProjectRecord>(caps.goalCreate, { title: "April launch", participants });
    const calendar = project.scheduleId!;
    const reassigned = await read<{ id: string; version: number }>("todos.item.create", {
      title: "Delegate",
      list: calendar,
    });
    const handover = { item: reassigned.id, expectedVersion: reassigned.version, projectAssignee: "bob" };
    await denied("todos.item.update", handover, reader);
    assert.equal(
      (await api.capability("todos.item.update", { ...handover, projectAssignee: "eve" }, editor)).status,
      400,
    );
    await read("todos.item.update", handover, editor);
    assert.equal((await read<{ owner: { id: string } }>("todos.item.get", { item: reassigned.id })).owner.id, "bob");
    const direct = await read<{ id: string }>("todos.item.create", {
      title: "Review",
      list: calendar,
      projectAssignee: "bob",
    });
    const assigned = (actor: Headers) =>
      read<{ items: { id: string }[] }>("todos.item.list", { view: "assigned" }, actor);
    assert.deepEqual((await assigned(editor)).items.map((item) => item.id).sort(), [direct.id, reassigned.id].sort());
    assert.deepEqual((await assigned(owner)).items, []);
    await read("todos.item.delete", { item: direct.id });
    await read("todos.item.delete", { item: reassigned.id });
    const projectId = project.id;
    assert.ok(calendar);
    const calendars = (actor: Headers) => read<{ id: string; access: string }[]>("calendar.calendar.list", {}, actor);
    assert.equal((await calendars(editor)).find((item) => item.id === calendar)?.access, "write");
    assert.equal((await calendars(reader)).find((item) => item.id === calendar)?.access, "read");
    assert.ok(!(await calendars(other)).some((item) => item.id === calendar));
    const time = { kind: "instant", start: "2030-04-03T08:00:00.000Z", end: "2030-04-03T09:00:00.000Z" };
    const input = { calendar, title: "Review", time };
    await denied("calendar.event.create", input, reader);
    type Result = {
      id: string;
      version: number;
      scheduleChanges: { by: string }[];
      busy: boolean;
      owner: { id: string };
    };
    const meeting = await read<Result>("calendar.event.create", { ...input, attendees: ["grace"] }, editor);
    const check = { people: ["bob", "grace"], from: time.start, to: time.end };
    type Availability = { calendars: { busy: object[] }[] };
    const busy = await read<Availability>("calendar.freebusy.query", check, other);
    assert.deepEqual(
      busy.calendars.map((person) => person.busy.length),
      [1, 1],
    );
    const reschedule = await read<Availability>(
      "calendar.freebusy.query",
      { ...check, excludeEventId: meeting.id },
      editor,
    );
    assert.deepEqual(
      reschedule.calendars.map((person) => person.busy.length),
      [0, 0],
    );
    const event = meeting.id;
    await read("calendar.event.update", { event, expectedVersion: meeting.version, title: "Final review" });
    const saved = await read<Result>("calendar.event.get", { event }, reader);
    assert.deepEqual(
      saved.scheduleChanges.map((entry) => entry.by),
      ["bob", "ada"],
    );
    await denied("calendar.event.get", { event }, other);
    const planned = { start: "2030-04-01T09:00", end: "2030-04-04T17:00", timeZone: "UTC" };
    const task = { title: "Publish", list: calendar, planned };
    await denied("todos.item.create", task, reader);
    const first = await read<Result>("todos.item.create", { ...task, projectAssignee: "ada" }, editor);
    assert.equal(first.owner.id, "ada");
    assert.equal(first.busy, false);
    const item = first.id;
    const data = await read<ProjectRecord>(caps.goalGet, { projectId, scheduleZone: "UTC" }, editor);
    assert.ok(data.bindings.some((binding) => binding.resource.id === event));
    const schedule = data.bindings.find((binding) => binding.resource.id === item)?.taskSchedule;
    assert.ok(schedule?.editable);
    assert.equal(schedule.assignee?.id, "ada");
    assert.equal(schedule.createdBy?.kind, "person");
    assert.equal(schedule.createdBy?.id, "bob");
    const plan = {
      milestones: [],
      dependencies: [],
      featuredEvents: [event],
      discussions: [{ taskId: item, type: "calendar.event", id: event }],
      baselines: [{ taskId: item, start: "2030-04-01", end: "2030-04-02" }],
    };
    await read(caps.goalUpdate, { ...change(data), plan }, editor);
    await denied(caps.goalUpdate, { projectId, plan: { ...plan, objective: "Changed" } }, editor);
    await denied(caps.goalUpdate, { projectId, plan }, reader);
    const shift = { item, ...planned, end: "2030-04-05T15:00" };
    await denied("todos.item.schedule", shift, reader);
    await read("todos.item.schedule", shift);
    const after = await read<Result>("todos.item.get", { item }, reader);
    assert.deepEqual(
      after.scheduleChanges.map((entry) => entry.by),
      ["bob", "ada"],
    );
    const result = await read<ProjectRecord>(caps.goalGet, { projectId, scheduleZone: "UTC" });
    assert.deepEqual(result.plan?.baselines, plan.baselines);
    assert.deepEqual(result.plan?.discussions, plan.discussions);
    assert.deepEqual(result.plan?.featuredEvents, [event]);
    const own = await read<Result>("calendar.event.create", { title: "Personal", time }, editor);
    await read("calendar.event.update", { event: own.id, expectedVersion: own.version, title: "Private" }, editor);
    assert.deepEqual(
      (await read<Result>("calendar.event.get", { event: own.id }, editor)).scheduleChanges.map((entry) => entry.by),
      ["bob", "bob"],
    );
    const personal = await read<Result>("todos.item.create", { title: "Personal task" }, editor);
    await read("todos.item.schedule", { ...shift, item: personal.id }, editor);
    assert.deepEqual(
      (await read<Result>("todos.item.get", { item: personal.id }, editor)).scheduleChanges.map((entry) => entry.by),
      ["bob", "bob"],
    );
    assert.equal(
      result.bindings.find((binding) => binding.resource.id === item)?.taskSchedule?.planned?.endAt,
      "2030-04-05T15:00:00.000Z",
    );
    const hidden = await read<Result>(
      "calendar.event.create",
      {
        ...input,
        attendees: ["grace", "ada"],
        guestPermissions: { seeList: false, invite: false, modify: false },
      },
      editor,
    );
    await read("calendar.event.update", { event: hidden.id, expectedVersion: hidden.version, title: "Private roster" });
    const restricted = await read<Result>("calendar.event.get", { event: hidden.id }, reader);
    assert.deepEqual(
      restricted.scheduleChanges.map((change) => change.by),
      ["bob"],
    );

    const weekly = await read<Result>("calendar.event.create", {
      ...input,
      time: { kind: "zoned", start: "2030-04-03T08:00", end: "2030-04-03T09:00", timeZone: "UTC" },
      recurrence: "FREQ=WEEKLY",
    });
    const load = () => read<ProjectRecord>(caps.goalGet, { projectId });
    await read(caps.goalUpdate, {
      ...change(await load()),
      plan: {
        ...plan,
        featuredEvents: [weekly.id],
        discussions: [{ taskId: item, type: "calendar.event", id: weekly.id }],
        milestones: [{ id: "gate", title: "Review", date: "2030-04-09", taskIds: [item], done: false }],
      },
    });
    const split = await read<{ event: Result }>("calendar.event.update", {
      event: weekly.id,
      expectedVersion: weekly.version,
      scope: "following",
      recurrenceId: "2030-04-10T08:00:00",
      title: "Review II",
    });
    const scheduled = await load();
    assert.deepEqual(scheduled.plan?.featuredEvents, [weekly.id, split.event.id]);
    assert.deepEqual(
      scheduled.plan?.discussions?.map((link) => link.id),
      [weekly.id, split.event.id],
    );
    await read("calendar.event.delete", { event: split.event.id, expectedVersion: split.event.version });
    assert.deepEqual((await load()).plan?.featuredEvents, [weekly.id]);
    const second = await read<Result>("todos.item.create", task, editor);
    await read(caps.goalParticipantsSet, { projectId, participants: [participants[1]] });
    await denied("todos.item.get", { item: second.id }, editor);
    await denied("todos.item.schedule", shift, editor);
    await denied("calendar.event.get", { event }, editor);
    assert.ok(!(await calendars(editor)).some((item) => item.id === calendar));
    await read("todos.item.delete", { item });
    const deleted = await load();
    assert.deepEqual(deleted.plan?.milestones[0].taskIds, []);
    assert.ok(!deleted.plan?.discussions?.length && !deleted.plan?.baselines?.length);
    const archived = await read<ProjectRecord>(caps.goalArchive, { projectId });
    assert.equal((await api.capability(caps.goalRemove, change(archived), owner)).status, 409);
  });

  test(`${engine}: a project's dates leave their maker free, and its tasks say who does them`, async (context) => {
    const api = await accountsServerOn(context, engine);
    const owner = await api.person("ada", "owner");
    const editor = await api.person("bob", "member");
    const assistant = await api.app("Project assistant", owner);
    async function http<T>(id: string, input: object, who: Headers = owner): Promise<T> {
      const response = await api.capability(id, input, who);
      assert.equal(response.status, 200, `${id}: ${JSON.stringify(response.body)}`);
      return response.body as T;
    }
    async function tool<T>(id: string, input: object): Promise<T> {
      const { body } = await api.mcp(
        "tools/call",
        { name: id.replaceAll(".", "_"), arguments: input },
        assistant.headers,
      );
      assert.ok(body.result && !body.result.isError, `${id}: ${JSON.stringify(body)}`);
      return JSON.parse(body.result.content[0].text) as T;
    }
    const participants = [{ userId: "bob", role: "contributor" }];
    const project = await http<ProjectRecord>(caps.goalCreate, { title: "April launch", participants });
    const calendar = project.scheduleId!;
    const now = Date.now();
    const time = {
      kind: "instant",
      start: new Date(now - 600_000).toISOString(),
      end: new Date(now + 1_800_000).toISOString(),
    };
    // Working hours are not looked at here: only whether the person is taken for being in a meeting.
    const meeting = async (who = owner) =>
      (await http<{ busyReason?: string }>("notifications.attention.nextcard", {}, who)).busyReason === "meeting";
    const team = await http<{ id: string }>("calendar.calendar.create", { name: "Launches", kind: "team" });
    for (const shared of [calendar, team.id])
      await http("calendar.event.create", { calendar: shared, title: "Launch window", time });
    assert.equal(await meeting(), false);
    const review = await http<{ id: string; version: number }>("calendar.event.create", {
      calendar,
      title: "Review",
      time,
      attendees: ["bob"],
    });
    assert.deepEqual([await meeting(), await meeting(editor)], [true, true]);
    await http("calendar.event.delete", { event: review.id, expectedVersion: review.version });
    assert.deepEqual([await meeting(), await meeting(editor)], [false, false]);
    await http("calendar.event.create", { title: "Interview", time });
    assert.equal(await meeting(), true);

    const { id } = await http<{ id: string }>("todos.item.create", {
      title: "Publish",
      list: calendar,
      projectAssignee: "bob",
    });
    for (const run of [http, tool]) {
      const read = await run<ProjectRecord>(caps.goalGet, { projectId: project.id });
      const task = read.bindings.find((binding) => binding.resource.id === id);
      assert.deepEqual([task?.taskSchedule?.assignee?.id, task?.taskSchedule?.state], ["bob", "open"]);
      const [listed] = (await run<ProjectList>(caps.goalList, { scope: "mine" })).goals;
      assert.deepEqual(
        listed.bindings.filter((binding) => binding.resource.id === id).map((binding) => binding.taskSchedule),
        [undefined],
      );
    }
  });
}
