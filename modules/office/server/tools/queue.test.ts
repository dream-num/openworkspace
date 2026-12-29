import assert from "node:assert/strict";
import { test } from "node:test";
import { WorkspaceError } from "@open-workspace/core/errors";
import { contextFor, createRegistry } from "@open-workspace/server-core/capabilities";
import type { ResourceUse } from "@open-workspace/server-core/capabilities";
import { observeDocumentSave } from "@open-workspace/server-core/document-review";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Documents } from "@open-workspace/server-core/documents";
import { createTasks } from "@open-workspace/server-core/tasks";
import type { TaskRun } from "@open-workspace/server-core/tasks";
import { memoryTasks } from "@open-workspace/server-core/tasks/memory";
import type { Collaboration } from "../collaboration.ts";
import { memoryOffice } from "../locale/memory.ts";
import type { WorktreeEngine } from "../review/engine.ts";
import { documentReviews } from "../review/service.ts";
import { queuedTools } from "./queue.ts";
import { rangeTools } from "./range.tools.ts";
import { privateDiagnostics, resumeTool, submitToolChange } from "./recovery.ts";

test("a task retry targets only the exact draft or published file prepared before the SDK failure", async () => {
  const repository = memoryOffice();
  const unused = () => assert.fail("Unexpected operation");
  const file = { id: "quote", kind: "sheet" as const, name: "Quote", parentId: null, createdAt: 1, modifiedAt: 1 };
  const documents: Documents = {
    find: async () => file,
    allowed: async () => true,
    create: unused,
    read: unused,
    upload: unused,
    save: unused,
    capabilities: unused,
    entry: unused,
    mirror: unused,
  };
  const writes: [string, number][] = [];
  let held = true;
  let fail = true;
  const submit = (target: string, revision: number) => {
    writes.push([target, revision]);
    if (fail) throw Error("SDK temporarily unavailable");
    return revision + 1;
  };
  const main: Collaboration = {
    open: unused,
    read: async () => ({ snapshot: {}, revision: 7, kind: file.kind }),
    submit: async (_caller, _id, _mutations, revision) => submit("main", revision),
  };
  const engine: WorktreeEngine = {
    create: async () => ({ baseRevision: 7, revision: 1 }),
    read: async () => ({ snapshot: {}, revision: 7 }),
    submit: async (_caller, at, _mutations, revision) => submit(at.worktree, revision),
    ready: unused,
    reopen: unused,
    discard: unused,
    evaluate: unused,
    merge: unused,
  };
  const routed = documentReviews({
    repository,
    documents,
    collaboration: main,
    engine,
    offered: async () => true,
    holds: async () => held,
  }).routed(main);
  const base = contextFor(
    {
      user: { id: "ada", name: "Ada" },
      kind: "person",
      scopes: ["read", "write"],
      workspace: { id: "sales", name: "Sales", role: "member" },
    },
    "mcp",
  );
  let checkpoint: unknown;
  const run = async (taskId: string, abort?: "before-submit" | "before-retry") => {
    const controller = new AbortController();
    if (abort === "before-retry") controller.abort();
    const { context, result } = observeDocumentSave({ ...base, taskId }, file.id);
    const task: TaskRun = {
      context,
      checkpoint,
      signal: controller.signal,
      task: {
        id: taskId,
        kind: "office.sheet.write",
        queue: "office",
        state: "running",
        workspace: base.workspace,
        actor: base.actor,
        priority: "interactive",
        attempts: 1,
        maxAttempts: 3,
        createdAt: 1,
      },
      readCheckpoint: async () => checkpoint,
      saveCheckpoint: async (value) => {
        checkpoint = structuredClone(value);
      },
    };
    await privateDiagnostics(task, file.id, async () => {
      await resumeTool(task, documents, routed, async () => {
        const { revision } = await routed.read(callerOf(context), file.id);
        if (abort === "before-submit") controller.abort();
        return submitToolChange(
          routed,
          context,
          file.id,
          [{ id: "write", params: {} }],
          revision,
          { capability: task.task.kind, kind: file.kind },
          "Saved",
        );
      });
    });
    return result();
  };

  // A first edit branches from revision 7 but submits at the new draft's revision 1.
  await assert.rejects(run("cancelled", "before-submit"), { name: "AbortError" });
  assert.deepEqual(writes, []);
  await assert.rejects(run("first"), { code: "internal" });
  const draft = writes[0][0];
  assert.notEqual(draft, "main");
  await assert.rejects(run("first", "before-retry"), { name: "AbortError" });
  assert.equal(writes.length, 1);
  fail = false;
  assert.deepEqual(await run("first"), { file: file.id, worktree: draft, revision: 2 });
  assert.deepEqual(writes, [
    [draft, 1],
    [draft, 1],
  ]);

  // A later edit reads that existing draft at revision 7. Main has the same revision.
  checkpoint = undefined;
  fail = true;
  await assert.rejects(run("later"), { code: "internal" });
  assert.deepEqual(writes.at(-1), [draft, 7]);
  held = false;
  fail = false;
  await assert.rejects(run("later"), { code: "conflict" });
  held = true;
  const previous = await repository.worktree(base.workspace, draft);
  assert.ok(previous);
  await repository.moveWorktree({ ...previous, state: "discarded" }, ["written"]);
  await repository.addWorktree({ ...previous, id: "another" });
  await assert.rejects(run("later"), { code: "conflict" });
  assert.equal(writes.length, 3);

  checkpoint = undefined;
  held = false;
  fail = true;
  await assert.rejects(run("direct"), { code: "internal" });
  held = true;
  fail = false;
  await assert.rejects(run("direct"), { code: "conflict" });
  assert.equal(writes.length, 4);
  held = false;
  assert.deepEqual(await run("direct"), { file: file.id, revision: 8 });
});

test("a failed Office task without a checkpoint never advertises a pending job or a safe replay", async () => {
  const registry = createRegistry({ authorize: () => undefined });
  const tasks = createTasks({ repository: memoryTasks() });
  const unused = () => assert.fail("Checking a missing receipt must not touch a document.");
  const documents = {
    find: unused,
    read: unused,
    create: unused,
    upload: unused,
    save: unused,
    allowed: unused,
    capabilities: unused,
    entry: unused,
    mirror: unused,
  };
  const tools = rangeTools({ fileOf: unused, read: unused, change: unused });
  registry.register(
    queuedTools(
      tools,
      registry,
      {
        ...tasks,
        ownedTask: async (id) =>
          id === "lost" ? { kind: "office.range.append", state: "failed", checkpoint: undefined } : undefined,
      },
      documents,
      undefined,
    ),
  );
  const context = contextFor(
    {
      user: { id: "ada", name: "Ada" },
      kind: "person",
      scopes: ["read", "write"],
      workspace: { id: "sales", name: "Sales", role: "member" },
    },
    "mcp",
  );
  await assert.rejects(registry.execute("office.tool.result", { id: "lost" }, context), (error: unknown) => {
    assert.ok(error instanceof WorkspaceError);
    const body = error.toBody();
    assert.equal(body.code, "unavailable");
    assert.match(body.message, /failed without a confirmed result/);
    assert.equal(body.retryable, false);
    assert.deepEqual(body.detail, { task: "lost", writeState: "unknown" });
    return true;
  });
  await assert.rejects(registry.execute("office.tool.result", { id: "not-owned" }, context), { code: "not_found" });
});

test("queued submission checks the selected tool's document and access before running it", async () => {
  let uses: ResourceUse[] = [];
  const registry = createRegistry({
    authorize: (_context, _definition, resources) => {
      uses = resources;
    },
  });
  const tasks = createTasks({ repository: memoryTasks() });
  const unused = () => assert.fail("Checking submission should not open a document.");
  const documents = {
    find: unused,
    read: unused,
    create: unused,
    upload: unused,
    save: unused,
    allowed: unused,
    capabilities: unused,
    entry: unused,
    mirror: unused,
  };
  const tools = rangeTools({ fileOf: unused, read: unused, change: unused });
  registry.register(queuedTools(tools, registry, tasks, documents, undefined));
  const caller = contextFor(
    {
      user: { id: "ada", name: "Ada" },
      kind: "person",
      scopes: ["read", "write"],
      workspace: { id: "sales", name: "Sales", role: "member" },
    },
    "mcp",
  );
  async function check(capability: string, input: Record<string, unknown>) {
    const result = await registry.check("office.tool.submit", { capability, input }, caller);
    assert.equal(result.refusal, undefined);
    return uses;
  }

  assert.deepEqual(await check("office.range.read", { id: "quote-A", sheet: "tab", name: "costs" }), [
    { resource: { workspace: "sales", type: "drive.file", id: "quote-A" }, action: "read" },
  ]);
  assert.deepEqual(await check("office.range.append", { id: "quote-B", sheet: "tab", table: "sales" }), [
    { resource: { workspace: "sales", type: "drive.file", id: "quote-B" }, action: "edit" },
  ]);
  assert.deepEqual(await check("office.range.read", { sheet: "quote-A" }), []);
  assert.deepEqual(await check("uninstalled.tool.run", { id: "quote-A" }), []);
});
