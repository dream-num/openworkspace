import assert from "node:assert/strict";
import test from "node:test";
import { routes } from "@open-workspace/core/api";
import { toolName } from "@open-workspace/core/capability";
import { workspaceLink } from "@open-workspace/server-core/address";
import { readConfig } from "@open-workspace/server-core/config";
import { accountsServer } from "./testing.ts";

const base = { WORKSPACE_MODULES: "organization,authorization,admin", WORKSPACE_AUTH: "accounts", PORT: "3010" };

test("only deployment administrators can confirm a workspace address, and it applies at restart", async (t) => {
  const app = await accountsServer(t, { ...base, WORKSPACE_URL: "" });
  await app.database.accounts.addAdministrator("olga@example.com", Date.now());
  const admin = await app.person("olga", "admin");
  await app.database.accounts.claimAdministrator("olga@example.com", "olga");
  const input = {
    version: 0,
    mode: "auto",
    origin: "https://workspace.example",
    aliases: ["https://lan.example"],
    trustedProxies: ["127.0.0.1"],
  };
  for (const who of [await app.person("owner", "owner"), await app.person("member", "member")]) {
    assert.equal((await app.capability("workspace.address.get", {}, who)).status, 403);
    assert.equal((await app.capability("workspace.address.configure", input, who)).status, 403);
  }
  const before = await app.capability("workspace.address.get", {}, admin);
  assert.equal(before.status, 200);
  assert.equal(before.body.source, "listener");
  assert.equal(before.body.active, "http://localhost:3010");
  assert.equal(app.server.workspaceOrigin, before.body.active);
  const open = await app.capability(
    "admin.setting.change",
    { key: "workspace.mcpAdministration", value: true, expectedVersion: 0 },
    admin,
  );
  assert.equal(open.status, 200);
  const status = await app.mcp("tools/call", { name: toolName("workspace.address.get"), arguments: {} }, admin);
  assert.equal(status.status, 200);
  assert.deepEqual(JSON.parse(status.body.result.content[0].text), before.body);
  const saved = await app.capability("workspace.address.configure", input, admin);
  assert.equal(saved.status, 200);
  assert.equal(saved.body.version, 1);
  assert.equal(saved.body.restartNeeded, true);
  assert.equal((await app.capability("workspace.address.configure", input, admin)).status, 409);
  assert.equal((await app.call("GET", routes.status)).body.workspaceOrigin, before.body.active);
  const announcements = await app.database.work.outbox.list({
    workspace: "default",
    type: "workspace.address.configured",
    limit: 10,
  });
  assert.deepEqual(
    announcements.map((event) => event.data),
    [{ version: 1, restartNeeded: true }],
  );
  const worker = readConfig({ ...base, WORKSPACE_DATA: app.data, WORKSPACE_WORKER: "only" });
  assert.equal(workspaceLink(worker, "/#/meet"), "https://workspace.example/#/meet");
  assert.deepEqual(worker.address?.aliases, input.aliases);
});

test("requests through an alias keep the public address and use that alias for the browser origin check", async (t) => {
  const app = await accountsServer(t, {
    ...base,
    WORKSPACE_URL: "http://localhost:3010",
    WORKSPACE_TRUSTED_ORIGINS: "http://127.0.0.1:3010",
  });
  const person = await app.person("alice", "member");
  const alias = { ...person, host: "127.0.0.1:3010", origin: "http://127.0.0.1:3010" };
  const report = await app.call("GET", routes.status, undefined, alias);
  assert.equal(report.status, 200);
  assert.equal(report.body.workspaceOrigin, person.origin);
  const request = (origin: string) =>
    app.call("POST", "/workspace-api/oauth/register", { client_name: "Example" }, { ...alias, origin });
  assert.equal((await request(person.origin)).status, 403);
  assert.equal((await request("http://unexpected.test")).status, 403);
  assert.notEqual((await request(alias.origin)).status, 403);
});
