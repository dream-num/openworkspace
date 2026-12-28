import assert from "node:assert/strict";
import { after, test } from "node:test";
import { routes } from "@open-workspace/core/api";
import type { Session } from "@open-workspace/core/api";
import type { ProcessStandardsExportResult } from "@open-workspace/core/process-standards";
import { PRODUCT_FEEDBACK_CAPABILITIES } from "@open-workspace/core/product-feedback";
import type { ProductFeedbackIssue } from "@open-workspace/core/product-feedback";
import { startTestPostgres } from "@open-workspace/database/testing/postgres";
import type { TestPostgres } from "@open-workspace/database/testing/postgres";
import { installed } from "./modules.ts";
import { accountsServer } from "./testing.ts";
import type { Headers } from "./testing.ts";

const VALID_PNG_DATA_URL = `data:image/png;base64,${Buffer.from([
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
]).toString("base64")}`;

let pg: TestPostgres | undefined;
after(async () => {
  await pg?.stop();
});

for (const engine of ["sqlite", "postgres"] as const) {
  test(`BP82 RD.3 / P.3 Model-Free Organization Verification on ${engine.toUpperCase()} (zero AI models configured)`, async (t) => {
    let dbEnv: Record<string, string> = {};
    if (engine === "postgres") {
      pg ??= await startTestPostgres();
      dbEnv = { WORKSPACE_DATABASE: "postgres", WORKSPACE_DATABASE_URL: await pg.database() };
    }

    const ws = await accountsServer(
      t,
      {
        WORKSPACE_TESTING: "1",
        WORKSPACE_WORKER: "off",
        ...dbEnv,
      },
      installed,
    );

    const okHttp = async <T>(id: string, input: object = {}, headers: Headers = {}): Promise<T> => {
      const res = await ws.capability(id, input, headers);
      assert.equal(res.status, 200, `${id} failed (${res.status}): ${JSON.stringify(res.body)}`);
      return res.body as T;
    };

    const owner = await ws.person("ada", "owner", "default");
    const member = await ws.person("grace", "member", "default");
    const ownerSession = (await ws.call("GET", routes.session, undefined, owner)).body as Session;
    const ownerId = ownerSession.principal!.user.id;

    // 1. Confirm ZERO AI model configured & default suites active
    assert.equal(ownerSession.modelsConfigured, false);
    assert.deepEqual(ownerSession.enabledSuites, ["workspace.core", "automation.flows", "projects.core"]);

    // 2. Member submits anonymous product feedback with edited PNG screenshot cleanly without any model
    const fb = await okHttp<ProductFeedbackIssue>(
      PRODUCT_FEEDBACK_CAPABILITIES.submit,
      {
        category: "suggestion",
        summary: "Model-free feedback works cleanly",
        description: "Verified zero AI model required for Send feedback.",
        pagePath: "#/projects?secret=dropme",
        screenshotDataUrl: VALID_PNG_DATA_URL,
        screenshotEdited: true,
      },
      member,
    );
    assert.deepEqual(fb.labels, ["feedback", "suggestion"]);
    assert.equal(fb.pagePath, "#/projects");
    assert.equal(fb.reporterUserId, null);

    const project = await okHttp<{ id: string }>(
      "projects.project.create",
      {
        title: "Cedar renewal",
        participants: [{ userId: ownerId, role: "observer" }],
      },
      member,
    );
    const template = await okHttp<{ id: string }>(
      "approvals.template.create",
      {
        slug: "renewal",
        name: "Check terms",
        description: "Review the proposed terms",
        formSchema: { fields: [{ id: "note", label: "Terms", type: "short_text", required: true }] },
        chainSpec: {
          nodes: [
            {
              id: "review",
              kind: "step",
              label: "Review",
              mode: "any_one",
              target: { kind: "users", userIds: [ownerId] },
            },
          ],
        },
      },
      owner,
    );
    await okHttp("approvals.template.publish", { id: template.id }, owner);
    const { approval } = await okHttp<{ approval: { id: string } }>(
      "projects.project.approval.start",
      {
        projectId: project.id,
        title: "Renewal terms",
        templateId: template.id,
        formValues: { note: "Annual prepayment" },
      },
      member,
    );
    await okHttp("approvals.request.decide", { id: approval.id, decision: "approved" }, owner);
    const saved = await okHttp<{ bindings: { resource: { type: string; id: string } }[] }>(
      "projects.project.get",
      { projectId: project.id },
      member,
    );
    assert.deepEqual(
      saved.bindings.map(({ resource }) => [resource.type, resource.id]),
      [["approvals.request", approval.id]],
    );
    assert.equal("primaryDecisionId" in saved || "decisionIds" in saved, false);

    const nowMs = Date.now();
    const ocelJson = await okHttp<ProcessStandardsExportResult>(
      "models.process.standards.export",
      {
        format: "ocel2_json",
        sinceMs: nowMs - 7 * 86_400_000,
        untilMs: nowMs + 86_400_000,
      },
      owner,
    );
    assert.ok(JSON.parse(ocelJson.content).events.length > 0, "OCEL 2.0 JSON export must work completely model-free");

    const ocelSqlite = await okHttp<ProcessStandardsExportResult>(
      "models.process.standards.export",
      {
        format: "ocel2_sqlite",
        sinceMs: nowMs - 7 * 86_400_000,
        untilMs: nowMs + 86_400_000,
      },
      owner,
    );
    assert.equal(ocelSqlite.encoding, "base64");
    assert.equal(
      Buffer.from(ocelSqlite.content, "base64").subarray(0, 16).toString("ascii"),
      "SQLite format 3\0",
      "OCEL 2.0 SQLite export must work completely model-free",
    );
  });
}
