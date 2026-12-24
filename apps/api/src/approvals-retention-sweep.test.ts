import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test, type TestContext } from "node:test";
import { accountRoutes, type PasskeyCreation } from "@open-workspace/core/accounts";
import type { StoredApprovalRequest } from "@open-workspace/approvals-server/repository";
import { softwareAuthenticator } from "@open-workspace/identity-server/authenticator";
import { nameFirstAdministrator } from "./first-administrator.ts";
import { installed } from "./modules.ts";
import { accountsServerOn, PAGE, type Headers } from "./testing.ts";

/*
 * Issue #1764: approvals.retention.sweep read only the newest 500 requests, so finished requests older than
 * those were never inspected. The sweep must page through the whole workspace.
 */

const DAY = 86_400_000;
const page: Headers = { origin: PAGE };

async function setup(context: TestContext) {
  const modules = [...installed];
  const server = await accountsServerOn(context, "sqlite", {
    WORKSPACE_AUTH: "accounts",
    WORKSPACE_OIDC_ISSUER: "",
    WORKSPACE_OIDC_CLIENT_ID: "",
    WORKSPACE_WORKER: "embedded",
  }, modules);
  const { call, capability, database } = server;

  const sessionOf = (response: { headers: Record<string, unknown> }): Headers => {
    const cookies = [response.headers["set-cookie"]].flat().filter((v): v is string => typeof v === "string");
    const session = cookies.map((v) => v.split(";")[0]).find((v) => v.startsWith("ow_session=") && v.length > "ow_session=".length);
    assert.ok(session, "session cookie present");
    return { cookie: session, origin: PAGE };
  };
  const tokenIn = (text: string) => /#\/join\/([\w-]+)/.exec(text)![1];

  const printed = await nameFirstAdministrator(server.config, "ada@example.com");
  const device = softwareAuthenticator("ES256", true);
  const options = await call("POST", accountRoutes.passkeyCreation, { token: tokenIn(printed), name: "Ada Lovelace" }, page);
  const made = await call("POST", accountRoutes.create, {
    token: tokenIn(printed), name: "Ada Lovelace", credential: device.create(options.body as PasskeyCreation, PAGE), passkeyName: "Ada Key",
  }, page);
  assert.equal(made.status, 200, JSON.stringify(made.body));
  const ada = sessionOf(made);
  const info = (await call("GET", "/workspace-api/session", undefined, ada)).body as {
    principal: { user: { id: string }; workspace: { id: string } };
  };
  return { database, capability, ada, adaId: info.principal.user.id, orgId: info.principal.workspace.id };
}

/** A finished request as the repository stores it; no template is needed to exercise the sweep. */
function finishedRequest(workspaceId: string, requesterId: string, id: string, at: number): StoredApprovalRequest {
  return {
    id,
    workspaceId,
    templateId: null,
    templateVersion: null,
    subjectKind: "template",
    subjectRefId: null,
    title: `Seeded ${id}`,
    requesterId,
    requesterDepartmentId: null,
    status: "approved",
    formValues: {},
    attachments: [],
    copyToUserIds: [],
    currentStepIndex: 0,
    resolvedChain: {},
    resubmissionCount: 0,
    createdAt: at,
    updatedAt: at,
    completedAt: at,
  };
}

test("approvals retention sweep reaches the oldest requests beyond the newest 500", async (t) => {
  const { database, capability, ada, adaId, orgId } = await setup(t);
  const now = Date.now();

  // 600 recent finished requests fill the newest page, so the old ones sort past the first 500.
  for (let i = 0; i < 600; i++) {
    await database.approvals.putRequest(finishedRequest(orgId, adaId, `seed-recent-${String(i).padStart(4, "0")}`, now - i));
  }
  const oldIds = ["seed-old-a", "seed-old-b"];
  for (const id of oldIds) {
    await database.approvals.putRequest(finishedRequest(orgId, adaId, id, now - 400 * DAY));
  }

  const dry = await capability("approvals.retention.sweep", { olderThanDays: 365, dryRun: true }, ada);
  assert.equal(dry.status, 200, JSON.stringify(dry.body));
  assert.equal(dry.body.dryRun, true);
  assert.equal(dry.body.inspected, 2, "the sweep MUST inspect finished requests older than the newest 500");
  assert.equal(dry.body.purged, 2, "a dry run reports what would go");
  assert.deepEqual([...dry.body.preservedIds].sort(), []);
  for (const id of oldIds) {
    assert.ok(await database.approvals.getRequest(orgId, id), "a dry run deletes nothing");
  }

  const live = await capability("approvals.retention.sweep", { olderThanDays: 365, dryRun: false }, ada);
  assert.equal(live.status, 200, JSON.stringify(live.body));
  assert.equal(live.body.inspected, 2);
  assert.equal(live.body.purged, 2);
  for (const id of oldIds) {
    assert.equal(await database.approvals.getRequest(orgId, id), undefined, `${id} MUST be removed by the sweep`);
  }
  assert.ok(await database.approvals.getRequest(orgId, "seed-recent-0000"), "requests within the window are kept");
});
