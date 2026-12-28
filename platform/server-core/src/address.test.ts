import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import type { TestContext } from "node:test";
import {
  addressAdministration,
  listenerOrigin,
  normalizeOrigin,
  workspaceAccess,
  workspaceLink,
  workspaceOrigin,
} from "./address.ts";
import { readConfig } from "./config.ts";

function deployment(t: TestContext) {
  const data = mkdtempSync(join(tmpdir(), "workspace-address-"));
  t.after(() => rmSync(data, { recursive: true, force: true }));
  return (env: NodeJS.ProcessEnv = {}) => readConfig({ WORKSPACE_DATA: data, WORKSPACE_AUTH: "accounts", ...env });
}

test("automatic listener addresses work on loopback, IPv6 and a wildcard LAN listener", (t) => {
  const load = deployment(t);
  assert.equal(workspaceOrigin(load()), "http://localhost:3010");
  assert.equal(
    listenerOrigin("0.0.0.0", 8080, () => "192.168.1.7"),
    "http://192.168.1.7:8080",
  );
  assert.equal(
    listenerOrigin("::", 80, () => undefined),
    "http://localhost",
  );
  assert.equal(listenerOrigin("2001:db8::1", 8000), "http://[2001:db8::1]:8000");
  assert.equal(workspaceOrigin(load({ HOST: "192.168.1.7", WORKSPACE_AUTH: "local" })), "http://192.168.1.7:3010");
  const access = workspaceAccess(load());
  assert.ok(access.accepts({ headers: { host: "127.0.0.1:3010", origin: "http://127.0.0.1:3010" } }));
  assert.ok(!access.accepts({ headers: { host: "other.test", origin: "http://other.test" } }));
});

test("only exact HTTP origins and workspace links are accepted", (t) => {
  assert.equal(normalizeOrigin("https://EXAMPLE.org:443/"), "https://example.org");
  for (const invalid of [
    "file:///tmp",
    "https://*.example.org",
    "http://name@example.org",
    "https://example.org/a",
    "https://example.org/#",
    "http://[::]",
    "http://0.0.0.0",
    "https://one,two",
    "http://example.org:0",
  ]) {
    assert.throws(() => normalizeOrigin(invalid), /HTTP/);
  }
  assert.throws(() => workspaceLink(deployment(t)(), "//other.test/path"), /relative/);
});

test("the deployment overrides saved addresses and proxy lists without overwriting them", async (t) => {
  const load = deployment(t);
  const config = load();
  const manager = addressAdministration(config);
  const input = {
    version: 0,
    mode: "auto" as const,
    origin: "https://team.test",
    aliases: ["https://lan.test", "https://LAN.test/"],
    trustedProxies: ["127.0.0.1"],
  };
  await assert.rejects(manager.save({ ...input, trustedProxies: ["unknown"] }), /CIDR/);
  await assert.rejects(manager.save({ ...input, mode: "manual", origin: "" }), /address/);
  const pending = await manager.save(input);
  assert.equal(pending.restartNeeded, true);
  assert.equal(pending.active, "http://localhost:3010");
  await assert.rejects(manager.save(input), /Reload/);
  const restarted = addressAdministration(load()).status();
  assert.equal(restarted.restartNeeded, false);
  assert.equal(restarted.source, "confirmed");
  assert.deepEqual(restarted.aliases, ["https://lan.test"]);
  const file = join(config.data, "settings.json");
  writeFileSync(
    file,
    JSON.stringify({ "workspace.url": "https://file.test", "workspace.trustedOrigins": ["https://alias.test"] }),
  );
  const fileConfig = { WORKSPACE_CONFIG_FILE: file };
  assert.equal(workspaceOrigin(load(fileConfig)), "https://file.test");
  const managed = addressAdministration(
    load({ ...fileConfig, WORKSPACE_URL: "https://env.test", WORKSPACE_TRUSTED_PROXIES: "10.0.0.1" }),
  );
  assert.equal(managed.status().active, "https://env.test");
  assert.deepEqual(managed.status().aliases, ["https://alias.test"]);
  assert.deepEqual(managed.status().trustedProxies, ["10.0.0.1"]);
  await managed.save({ ...input, mode: "manual", origin: "https://changed.test", version: 1 });
  assert.equal(workspaceOrigin(load()), "https://team.test");
  assert.deepEqual(load().trustedProxies, ["127.0.0.1"]);
});

test("trusted proxy requests can open setup, aliases stay same-origin, and published links have one fixed base", (t) => {
  const load = deployment(t);
  const proxy = { WORKSPACE_TRUSTED_PROXIES: "10.1.0.0/16" };
  const first = load(proxy);
  const headers = {
    host: "backend:3010",
    "x-forwarded-host": "ignored.test, office.test",
    "x-forwarded-proto": "http, https",
    origin: "https://office.test",
  };
  const request = { headers, socket: { remoteAddress: "10.1.2.3" } };
  assert.ok(workspaceAccess(first).accepts(request, true));
  assert.equal(workspaceOrigin(first), "http://localhost:3010");
  const config = load({
    ...proxy,
    WORKSPACE_URL: "https://team.test",
    WORKSPACE_TRUSTED_ORIGINS: "https://office.test",
  });
  const access = workspaceAccess(config);
  assert.ok(access.accepts(request, true));
  assert.ok(!access.accepts({ headers, socket: { remoteAddress: "10.2.2.3" } }));
  assert.ok(!access.accepts({ ...request, headers: { ...headers, origin: "https://team.test" } }));
  assert.ok(!access.accepts({ ...request, headers: { ...headers, origin: "https://other.test" } }));
  assert.ok(!access.accepts({ headers: {} }, true));
  assert.equal(workspaceLink(config, "/#/meet/call"), "https://team.test/#/meet/call");
});
