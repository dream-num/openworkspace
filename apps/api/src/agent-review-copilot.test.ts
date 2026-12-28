import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { after, before, beforeEach } from "node:test";
import { fileURLToPath } from "node:url";
import { routes } from "@open-workspace/core/api";
import { WORKTREES_OFFERED } from "@open-workspace/core/office-review";
import type { DocumentWorktree, WorktreePreview } from "@open-workspace/core/office-review";
import fastify from "fastify";
import { copilotScenario } from "./copilot-testing.ts";
import { png } from "./media-testing.ts";
import { accountsServer, turnOnWithDefaults } from "./testing.ts";
import type { Headers } from "./testing.ts";

/*
 * "Agent changes need review" with the workspace's own agent (AP5, AGP-051 to AGP-053, AGP-AT-04): a Copilot run is the
 * person's Workspace Agent, so its edit of a document whose agent changes need review lands in the agent's worktree,
 * the agent submits it and cannot merge it, and the person looks at the merge and merges it. The model is the
 * stand-in of tests/support, told what to call; nothing stands in for the Univer SDK's Worktree service.
 */

const KEY = "stub-key-for-tests";
const root = fileURLToPath(new URL("../../../", import.meta.url));
let stub: { port: number; url: string; stop(): void };
before(async () => {
  const child = spawn(process.execPath, [join(root, "tests/support/model-stub.mjs")], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  const [line] = await new Promise<string[]>((resolve) =>
    createInterface({ input: child.stdout! }).once("line", (text) => resolve([text])),
  );
  const { port } = JSON.parse(line) as { port: number };
  stub = { port, url: `http://127.0.0.1:${port}/v1`, stop: () => child.kill() };
});
after(() => stub.stop());
beforeEach(() => fetch(`http://127.0.0.1:${stub.port}/stub/reset`, { method: "POST" }));
const script = (responses: object[]) =>
  fetch(`http://127.0.0.1:${stub.port}/stub/script`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model: "gpt-4.1", responses }),
  });

interface Run {
  state: string;
  answer?: string;
  steps: {
    capability: string;
    outcome: string;
    at: number;
    endedAt: number;
    reason?: string;
    outputFile?: string;
    outputWorktree?: string;
  }[];
}

copilotScenario(
  "a Copilot run's edit of a reviewed sheet lands in its agent's worktree, the agent submits it and cannot merge it, and the person merges it (AGP-AT-04)",
  async (context, db) => {
    const covers = fastify();
    const sheetPreviews: string[] = [];
    covers.post("/cover/sheet", (request, reply) => {
      sheetPreviews.push(JSON.stringify(request.body));
      return reply.type("image/png").send(png(2, 2));
    });
    const address = await covers.listen({ host: "127.0.0.1", port: 0 });
    context.after(() => covers.close());
    const { capability, mcp, person, database, server } = await accountsServer(context, {
      ...db,
      WORKSPACE_COVERS_URL: address,
      WORKSPACE_TESTING: "1",
      WORKSPACE_WORKER: "embedded",
      WORKSPACE_WORKER_INTERVAL: "50",
      WORKSPACE_MODULES: "files,drive,office,exchange,covers,admin,organization,authorization,models,copilot",
    });
    await database.accounts.addAdministrator("ada@example.com", Date.now());
    const ada = await person("ada", "owner");
    await database.accounts.claimAdministrator("ada@example.com", "ada");
    const ok = async (id: string, input: object, who: Headers = ada) => {
      const answer = await capability(id, input, who);
      assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
      return answer.body;
    };
    const made = await ok("models.connection.create", {
      preset: "openai-compatible",
      name: "Stand-in",
      address: stub.url,
      key: KEY,
    });
    await ok("models.connection.test", { id: made.id });
    await ok("models.default.set", { kind: "chat", model: { connection: made.id, model: "gpt-4.1" } });
    await turnOnWithDefaults((id, input) => capability(id, input, ada));
    await ok("admin.setting.change", { key: WORKTREES_OFFERED, value: true, expectedVersion: 0 });

    const quote = (
      await ok("office.document.create", {
        kind: "sheet",
        name: "Quote",
        rows: [
          ["Item", "Price"],
          ["Desk", 100],
        ],
      })
    ).id as string;
    await ok("office.review.update", { id: quote, expectedVersion: 0, enabled: true });
    const values = async () => JSON.stringify((await ok("office.sheet.read", { id: quote })).values);
    const sheet = {
      schemaVersion: 1,
      contextId: "quote",
      workspaceId: "default",
      moduleId: "office",
      surfaceId: `sheet:${quote}`,
      capturedAt: Date.now(),
      providerId: "office.sheet",
      resources: [{ workspace: "default", type: "drive.file", id: quote }],
    };
    async function ran(prompt: string, current = true) {
      const started = await ok("copilot.run.start", { prompt, ...(current && { context: sheet }) });
      for (let tries = 0; tries < 400; tries++) {
        const { run } = (await ok("copilot.run.read", { id: started.id })) as { run: Run };
        if (["done", "failed", "cancelled"].includes(run.state)) return run;
        await new Promise((resolve) => setTimeout(resolve, 25));
      }
      assert.fail("the run did not end");
    }

    // Copilot, as Ada's Workspace Agent, adds a lamp: the run succeeds, and the lamp is in a worktree, not in the quote.
    await script([
      { toolCalls: [{ name: "office_sheet_write", arguments: { id: quote, cell: "A3", rows: [["Lamp", 40]] } }] },
      { text: "The lamp is added, for your review." },
    ]);
    const wrote = await ran("Add a lamp at 40.");
    assert.deepEqual(
      [wrote.state, wrote.steps.map((step) => [step.capability, step.outcome])],
      ["done", [["office.sheet.write", "done"]]],
      JSON.stringify(wrote),
    );
    assert.doesNotMatch(await values(), /Lamp/);
    const [kept] = (await ok("office.worktree.list", { id: quote })) as DocumentWorktree[];
    assert.deepEqual([wrote.steps[0].outputFile, wrote.steps[0].outputWorktree], [quote, kept.id]);
    assert.deepEqual(
      [kept.state, kept.written.by.id, Boolean(kept.written.by.agent), kept.canMerge],
      ["written", "ada", true, false],
    );

    // A Drive viewer may see the published file, never the private worktree cover.
    const vera = await person("vera", "member");
    await ok("drive.access.grant", { id: quote, subject: { kind: "user", id: "vera" }, role: "viewer" });
    const cover = (id: string, worktree: string, headers: Headers) =>
      server.app.inject({
        method: "GET",
        url: routes.fileCover(id) + "?worktree=" + encodeURIComponent(worktree),
        headers,
      });
    assert.equal((await cover(quote, kept.id, vera)).statusCode, 403);
    assert.equal((await cover(quote, "missing", ada)).statusCode, 404);
    assert.equal(
      sheetPreviews.some((source) => source.includes("Lamp")),
      false,
    );
    const image = await cover(quote, kept.id, ada);
    assert.equal(image.statusCode, 200);
    assert.equal(image.headers["cache-control"], "private, no-store");
    assert.ok(sheetPreviews.some((source) => source.includes("Lamp")));
    assert.equal((await cover(quote, kept.id, vera)).statusCode, 403);

    // The agent submits its worktree and tries to merge it: submitting is its own, merging never is (AGP-052).
    await script([
      { toolCalls: [{ name: "office_worktree_submit", arguments: { id: quote, worktree: kept.id } }] },
      { toolCalls: [{ name: "office_worktree_merge", arguments: { id: quote, worktree: kept.id } }] },
      { text: "Submitted; a person merges it." },
    ]);
    const submitted = await ran("Submit it and merge it.");
    assert.deepEqual(
      submitted.steps.map((step) => [step.capability, step.outcome]),
      [
        ["office.worktree.submit", "done"],
        ["office.worktree.merge", "failed"],
      ],
      JSON.stringify(submitted),
    );
    assert.match(submitted.steps[1].reason ?? "", /^forbidden: Only a person merges/);
    assert.doesNotMatch(await values(), /Lamp/);

    // Keep the authorization check independent of collaboration saving Ada's concurrent change.
    // The reviewer still has to merge a draft that is behind the main sheet.
    await ok("office.sheet.write", { id: quote, cell: "A4", rows: [["Chair", 70]] });

    // Ada looks at what merging would make of the quote, over MCP as a program would, and merges it over HTTP.
    const looked = await mcp(
      "tools/call",
      { name: "office_worktree_preview", arguments: { id: quote, worktree: kept.id, content: true } },
      ada,
    );
    const preview = JSON.parse(
      (looked.body.result as { content: { text: string }[] }).content[0].text,
    ) as WorktreePreview;
    assert.deepEqual([preview.status, preview.behind], ["fits", true]);
    assert.match(
      JSON.stringify(preview.content),
      /Lamp[\s\S]*Chair|Chair[\s\S]*Lamp/,
      "the result holds the agent's lamp beside Ada's chair",
    );
    const merged = (await ok("office.worktree.merge", {
      id: quote,
      worktree: kept.id,
      expectedRevision: preview.revision,
    })) as DocumentWorktree;
    assert.deepEqual(
      [merged.state, merged.merged?.by.id, merged.submitted?.by.agent !== undefined],
      ["merged", "ada", true],
    );
    assert.equal((await cover(quote, kept.id, ada)).statusCode, 404);
    const after = await values();
    assert.match(after, /Lamp/);
    assert.match(after, /Chair/);

    // The same conversation can edit a personal file directly and keep a second
    // file for review. Subsequent edits must continue in that exact branch.
    const stock = (await ok("office.document.create", { kind: "sheet", name: "Stock", rows: [["Item"]] })).id as string;
    const write = (id: string, cell: string, item: string) => ({
      toolCalls: [{ name: "office_sheet_write", arguments: { id, cell, rows: [[item]] } }],
    });
    await script([
      write(stock, "A2", "Shelf"),
      write(quote, "A5", "Bench"),
      write(quote, "A6", "Sofa"),
      { text: "Saved." },
    ]);
    const mixed = await ran("Update the two spreadsheets Stock and Quote.", false);
    const [pending] = ((await ok("office.worktree.list", { id: quote })) as DocumentWorktree[]).filter(
      (item) => item.state === "written",
    );
    assert.ok(pending, JSON.stringify(mixed));
    context.diagnostic(
      "Office writes in ms (direct, first draft, same draft): " +
        mixed.steps.map((step) => step.endedAt - step.at).join(", "),
    );
    assert.equal((await cover(stock, pending.id, ada)).statusCode, 404);
    assert.deepEqual(
      mixed.steps.map((step) => [step.outputFile, step.outputWorktree]),
      [
        [stock, undefined],
        [quote, pending.id],
        [quote, pending.id],
      ],
      JSON.stringify(mixed),
    );
    assert.match(JSON.stringify(await ok("office.sheet.read", { id: stock })), /Shelf/);
    assert.deepEqual(await ok("office.worktree.list", { id: stock }), []);
    assert.doesNotMatch(await values(), /Bench|Sofa/);
    for (const query of ["Bench", "Sofa"]) {
      const matches = await ok("office.worktree.search", { id: quote, worktree: pending.id, query, limit: 1 });
      assert.equal(matches.passages.length, 1);
    }

    // With the organization switch off, an ordinary edit still saves to main.
    // A strict document is blocked and never produces a success card.
    await ok("admin.setting.change", { key: WORKTREES_OFFERED, value: false, expectedVersion: 1 });
    await script([write(stock, "A3", "Mirror"), write(quote, "A7", "Blocked"), { text: "One saved." }]);
    assert.equal((await cover(quote, pending.id, ada)).statusCode, 404);
    const disabled = await ran("Update the two spreadsheets Stock and Quote.", false);
    assert.deepEqual(
      disabled.steps.map((step) => [step.outcome, step.outputFile, step.outputWorktree]),
      [
        ["done", stock, undefined],
        ["failed", undefined, undefined],
      ],
      JSON.stringify(disabled),
    );
    assert.match(disabled.steps[1].reason ?? "", /not_enabled|does not offer worktrees/);
    assert.match(JSON.stringify(await ok("office.sheet.read", { id: stock })), /Mirror/);
    assert.doesNotMatch(await values(), /Bench|Sofa|Blocked/);
  },
);
