import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "@open-workspace/database/testing/directory";
import { startTestPostgres } from "@open-workspace/database/testing/postgres";
import { createBusNetwork } from "@open-workspace/server-core/bus";
import { nodeRecord } from "@open-workspace/server-core/cluster/testing";
import { readConfig } from "@open-workspace/server-core/config";
import { createLogger } from "./logs.ts";
import { accountsServer } from "./testing.ts";

const modules = "organization,authorization,admin,files,drive,exchange,office";

for (const engine of ["sqlite", "postgres"] as const)
  test(
    engine + ": Office license verifies the actual SDK, protects the pair and distinguishes each machine",
    async (t) => {
      const pg = engine === "postgres" ? await startTestPostgres() : undefined;
      const network = createBusNetwork(),
        logs: string[] = [];
      const ws = await accountsServer(
        t,
        {
          WORKSPACE_MODULES: modules,
          ...(pg && { WORKSPACE_DATABASE: "postgres", WORKSPACE_DATABASE_URL: await pg.database() }),
        },
        undefined,
        {
          bus: network.connect(),
          log: createLogger({ level: "debug", format: "json", write: (line) => logs.push(line) }),
        },
      );
      if (pg) t.after(() => pg.stop());
      const owner = await ws.person("owner", "owner"),
        admin = await ws.person("zoe", "admin");
      await ws.database.accounts.addAdministrator("zoe@example.com", Date.now());
      await ws.database.accounts.claimAdministrator("zoe@example.com", "zoe");
      const status = "exchange.license.status",
        configure = "exchange.license.configure";
      const candidate = {
        license: "test-invalid-office-license",
        licenseKey: "test-invalid-office-key",
        expectedVersion: 0,
      };
      assert.equal((await ws.capability(status, {}, owner)).status, 403);
      assert.equal((await ws.capability(configure, candidate, owner)).status, 403);
      const viaOrg = await ws.capability(
        "admin.setting.change",
        { key: "exchange.clusterLicense", value: "invalid", expectedVersion: 0 },
        owner,
      );
      assert.equal(viaOrg.status, 403);
      const program = await ws.app("Office support", admin, "read write administer");
      const delegated = await ws.capability(configure, candidate, program.headers);
      assert.equal(delegated.status, 403);
      assert.equal(delegated.body.detail?.request, undefined);
      const invalid = await ws.capability(configure, candidate, admin);
      assert.equal(invalid.body.code, "invalid_input");
      const host = ws.config.serverLicense;
      const single = await ws.capability(
        configure,
        { license: host.license, licenseKey: host.licenseKey, expectedVersion: 0 },
        admin,
      );
      assert.equal(single.body.code, "precondition_failed");
      const registry = await ws.capability("workspace.cluster.get", {}, admin);
      assert.equal(registry.status, 200);
      const now = Date.now();
      const remoteMeasures = {
        "exchange.license.role.collab": 1,
        "exchange.license.mode.refused": 1,
        "exchange.license.source.host": 1,
        "exchange.license.standing.normal": 1,
        "exchange.license.status.valid": 1,
        "exchange.license.nodesLimit": 1,
        "exchange.license.revision": 0,
      };
      for (const [id, heartbeatAt, load] of [
        ["remote", now, remoteMeasures],
        ["old", now - 90_000, remoteMeasures],
        ["legacy", now, {}],
      ] as const) {
        await ws.database.cluster.addNode(
          nodeRecord(id, { heartbeatAt, expiresAt: now + 60_000, roles: ["collab", "worker"], load }),
        );
      }
      await ws.database.cluster.addNode(nodeRecord("media", { roles: ["media"], heartbeatAt: now }));
      const view = await ws.capability(status, {}, admin);
      assert.equal(view.status, 200, JSON.stringify(view.body));
      assert.equal(view.body.revision, 0);
      const byId = Object.fromEntries(view.body.machines.map((row: { id: string }) => [row.id, row]));
      assert.equal(byId.local.running.mode, "refused");
      assert.equal(byId.local.running.nodesLimit, 1);
      assert.equal(byId.local.running.source, "development");
      assert.ok(Number.isFinite(Date.parse(view.body.expiresAt)));
      assert.equal((await ws.capability("exchange.license.refresh", {}, owner)).status, 403);
      assert.equal((await ws.capability("exchange.license.refresh", {}, admin)).body.code, "precondition_failed");
      assert.equal(byId.remote.running.source, "host");
      assert.deepEqual(byId.remote.partialRoles, ["collab"]);
      assert.equal(byId.old.reachable, false);
      assert.equal(byId.old.running, undefined);
      assert.equal(byId.legacy.reachable, true);
      assert.equal(byId.legacy.running, undefined);
      assert.equal(byId.media, undefined);
      const audit = await ws.database.work.audit.list({ workspace: "default", capability: configure, limit: 20 });
      assert.equal(audit.length, 4);
      for (const result of [logs, audit, invalid.body, single.body, view.body])
        for (const secret of [candidate.license, candidate.licenseKey, host.license, host.licenseKey]) {
          assert.equal(JSON.stringify(result).includes(secret), false);
        }
      // Signed-in editors can fetch the active browser license token without exposing licenseKey; unauthenticated callers are refused.
      const unauthBrowser = await ws.call("GET", "/workspace-api/office/license");
      assert.equal(unauthBrowser.status, 401);
      const browser = await ws.call("GET", "/workspace-api/office/license", undefined, owner);
      assert.equal(browser.status, 200);
      assert.deepEqual(browser.body, { license: ws.config.browserLicense, source: "development" });
      assert.equal(JSON.stringify(browser.body).includes(host.licenseKey), false);
    },
  );

test(
  "an issued multi-node license saved through Admin hot-reloads live without downtime across running Office processes",
  {
    skip:
      !process.env.UNIVER_LICENSE && !process.env.UNIVER_LICENSE_KEY
        ? "supply a deployment multi-node license pair to qualify live SDK acceptance"
        : false,
  },
  async (t) => {
    const pg = await startTestPostgres();
    t.after(() => pg.stop());
    const data = mkdtempSync(join(tmpdir(), "ows-issued-office-"));
    t.after(() => removeTestDirectory(data));
    const variables = {
      WORKSPACE_DATA: data,
      WORKSPACE_MODULES: modules,
      WORKSPACE_DATABASE: "postgres",
      WORKSPACE_DATABASE_URL: await pg.database(),
    };
    const bus = createBusNetwork();
    const before = await accountsServer(t, variables, undefined, { bus: bus.connect() });
    const admin = await before.person("zoe", "admin");
    await before.database.accounts.addAdministrator("zoe@example.com", Date.now());
    await before.database.accounts.claimAdministrator("zoe@example.com", "zoe");
    const read = async (server: typeof before) => {
      const result = await server.capability("exchange.license.status", {}, admin);
      assert.equal(result.status, 200);
      return result.body.machines[0].running;
    };
    // First-time upgrade from single-node refused mode applies live immediately (and flags restartRequired=true to attach pub/sub).
    const staged = await before.capability(
      "exchange.license.configure",
      { license: process.env.UNIVER_LICENSE, licenseKey: process.env.UNIVER_LICENSE_KEY, expectedVersion: 0 },
      admin,
    );
    assert.equal(staged.status, 200, "the actual Univer SDK accepts the operator's multi-node pair");
    assert.equal(staged.body.applied, true);
    assert.equal(staged.body.restartRequired, true);
    assert.deepEqual(await read(before), {
      mode: "refused",
      source: "admin",
      revision: 1,
      nodesStatus: "normal",
      nodesLimit: staged.body.nodesLimit,
      licenseStatus: "valid",
    });
    // Browser license route serves the updated token immediately without restarting.
    const browserLive = await before.call("GET", "/workspace-api/office/license", undefined, admin);
    assert.equal(browserLive.status, 200);
    assert.deepEqual(browserLive.body, { license: process.env.UNIVER_LICENSE?.trim(), source: "admin" });
    assert.equal(JSON.stringify(browserLive.body).includes(process.env.UNIVER_LICENSE_KEY!.trim()), false);

    // Two processes booted with the multi-node license share the bus (`several`) and hot-reload subsequent updates with zero downtime.
    const first = await accountsServer(t, variables, undefined, { bus: bus.connect() });
    const second = await accountsServer(t, variables, undefined, { bus: bus.connect() });
    assert.deepEqual(await read(first), {
      mode: "several",
      source: "admin",
      revision: 1,
      nodesStatus: "normal",
      nodesLimit: staged.body.nodesLimit,
      licenseStatus: "valid",
    });
    assert.deepEqual(await read(second), {
      mode: "several",
      source: "admin",
      revision: 1,
      nodesStatus: "normal",
      nodesLimit: staged.body.nodesLimit,
      licenseStatus: "valid",
    });

    const rotated = await first.capability(
      "exchange.license.configure",
      { license: process.env.UNIVER_LICENSE, licenseKey: process.env.UNIVER_LICENSE_KEY, expectedVersion: 1 },
      admin,
    );
    assert.equal(rotated.status, 200);
    assert.equal(rotated.body.applied, true);
    assert.equal(rotated.body.restartRequired, false);
    assert.equal((await read(first)).revision, 2);
    // Wait briefly for the bus notification to hot-reload the second running process without restarting it.
    const deadline = Date.now() + 5_000;
    while ((await read(second)).revision < 2 && Date.now() < deadline) {
      await new Promise((resolve) => setTimeout(resolve, 25));
    }
    assert.deepEqual(await read(second), {
      mode: "several",
      source: "admin",
      revision: 2,
      nodesStatus: "normal",
      nodesLimit: staged.body.nodesLimit,
      licenseStatus: "valid",
    });
  },
);

test("automatic Office enrollment updates the SDK and the browser without disclosing installation credentials", async (t) => {
  const logs: string[] = [];
  const { license, licenseKey } = readConfig({}).serverLicense;
  let requests = 0;
  const ws = await accountsServer(
    t,
    {
      WORKSPACE_MODULES: modules,
      WORKSPACE_EXCHANGE_AUTOMATIC_LICENSE: "true",
      WORKSPACE_TESTING: "1",
    },
    undefined,
    {
      log: createLogger({ level: "debug", format: "json", write: (line) => logs.push(line) }),
      async outsideTransport(request) {
        requests++;
        assert.equal(
          request.url,
          "https://univer.ai/universer-api/license/derivatives/" + (requests === 1 ? "enroll" : "refresh"),
        );
        const now = Math.floor(Date.now() / 1000);
        return {
          status: 200,
          body: JSON.stringify({
            installId: "sample-installation",
            installToken: "sample-installation-token",
            license,
            licenseKey,
            refreshAfter: now + 3600,
            notAfter: now + 7200,
          }),
        };
      },
    },
  );
  const admin = await ws.person("zoe", "admin");
  await ws.database.accounts.addAdministrator("zoe@example.com", Date.now());
  await ws.database.accounts.claimAdministrator("zoe@example.com", "zoe");
  assert.equal(requests, 0);
  await ws.server.app.listen({ host: "127.0.0.1", port: 0 });
  await t.waitFor(async () => {
    const browser = await ws.call("GET", "/workspace-api/office/license", undefined, admin);
    assert.equal(browser.body.source, "automatic");
    assert.ok(browser.body.license === ws.config.serverLicense.license);
    assert.deepEqual(Object.keys(browser.body).sort(), ["license", "source"]);
    assert.match(String(browser.headers["cache-control"]), /no-store/);
  });
  const status = await ws.capability("exchange.license.status", {}, admin);
  assert.equal(status.status, 200);
  assert.equal(status.body.revision, 0);
  assert.equal(status.body.editorSource, "automatic");
  assert.equal(status.body.machines[0].running.source, "automatic");
  assert.equal(status.body.machines[0].running.licenseStatus, "valid");
  assert.equal(status.body.automatic.state, "ready");
  assert.ok(status.body.automatic.nextCheckAt < status.body.automatic.expiresAt);
  for (const value of [
    "sample-installation",
    "privateKey",
    ws.config.serverLicense.licenseKey,
    ws.config.serverLicense.license,
  ]) {
    assert.ok(!JSON.stringify([status.body, logs]).includes(value));
  }
  assert.equal(requests, 1);
  const refreshed = await ws.capability("exchange.license.refresh", {}, admin);
  assert.equal(refreshed.status, 200);
  assert.equal(refreshed.body.state, "ready");
  assert.ok(refreshed.body.lastCheckAt >= status.body.automatic.lastCheckAt);
  assert.equal(requests, 2);
  const events = await ws.capability("admin.event.list", { type: "exchange.license.check.requested" }, admin);
  assert.equal(events.body.length, 1);

  const owner = await ws.person("owner", "owner");
  const program = await ws.app("Office support", admin, "read write administer");
  const call = async () =>
    (await ws.mcp("tools/call", { name: "exchange_license_refresh", arguments: {} }, program.headers)).body.result;
  assert.notEqual((await call())?.isError, false);
  assert.equal(
    (
      await ws.capability(
        "admin.setting.change",
        { key: "workspace.mcpAdministration", value: true, expectedVersion: 0 },
        owner,
      )
    ).status,
    200,
  );
  const result = await call();
  assert.ok(!result.isError);
  assert.equal(JSON.parse(result.content[0].text).state, "ready");
  assert.equal(requests, 3);
});

test("the host's Office license suppresses automatic enrollment", async (t) => {
  let requests = 0;
  const { license, licenseKey } = readConfig({}).serverLicense;
  const ws = await accountsServer(
    t,
    {
      WORKSPACE_MODULES: modules,
      WORKSPACE_EXCHANGE_AUTOMATIC_LICENSE: "true",
      UNIVER_LICENSE: license,
      UNIVER_LICENSE_KEY: licenseKey,
    },
    undefined,
    {
      async outsideTransport() {
        requests++;
        throw new Error("Unexpected enrollment");
      },
    },
  );
  const owner = await ws.person("owner", "owner");
  await ws.server.app.listen({ host: "127.0.0.1", port: 0 });
  const browser = await ws.call("GET", "/workspace-api/office/license", undefined, owner);
  assert.equal(browser.body.source, "host");
  assert.equal(requests, 0);
});
