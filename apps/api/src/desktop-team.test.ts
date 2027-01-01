import assert from "node:assert/strict";
import test from "node:test";
import { routes } from "@open-workspace/core/api";
import { toolName } from "@open-workspace/core/capability";
import { readConfig } from "@open-workspace/server-core/config";
import { desktopTeam, privateNetworks } from "./desktop-team.ts";
import { accountsServer } from "./testing.ts";

const settings = {
  WORKSPACE_MODULES: "organization,authorization,admin",
  WORKSPACE_AUTH: "accounts",
  HOST: "127.0.0.1",
  PORT: "3010",
  WORKSPACE_URL: "http://127.0.0.1:3010",
};
const network = { name: "Wi-Fi", ip: "192.168.20.18", subnet: "192.168.20.0/24", mac: "00:01:02:03:04:05" };
const enable = { enabled: true, ip: network.ip, port: 3443 };
const origin = "https://192.168.20.18:3443";

test("the desktop never suggests public, loopback, duplicate or point-to-point addresses", () => {
  const entry = {
    address: network.ip,
    netmask: "255.255.255.0",
    family: "IPv4" as const,
    mac: network.mac,
    internal: false,
    cidr: network.ip + "/24",
  };
  assert.deepEqual(
    privateNetworks({
      "Wi-Fi": [
        entry,
        { ...entry, internal: true },
        { ...entry, address: "203.0.113.10" },
        { ...entry, address: "10.0.0.1", cidr: "10.0.0.1/32" },
      ],
    }),
    [network],
  );
  assert.deepEqual(privateNetworks({ first: [entry], second: [entry] }), []);
  assert.throws(() => desktopTeam(readConfig({ ...settings, WORKSPACE_AUTH: "local" }), () => {}));
});

test("desktop sharing stays opt-in, administrator-only and reversible, with a usable invitation origin", async (t) => {
  let closes = 0;
  const enrollments: boolean[] = [];
  let adapters = [network];
  const host = {
    networks: () => adapters,
    async open() {
      return {
        origin,
        async finishEnrollment(keep: boolean) {
          enrollments.push(keep);
        },
        async close() {
          closes++;
        },
      };
    },
  };
  let listener: ReturnType<typeof desktopTeam> | undefined;
  const app = await accountsServer(t, settings, undefined, {
    desktopTeam(config, cancel) {
      const access = desktopTeam(config, cancel, host);
      listener = access;
      t.after(() => access.close());
      return access;
    },
  });
  assert.ok(listener);
  await app.database.accounts.addAdministrator("olga@example.com", Date.now());
  const admin = await app.person("olga", "admin");
  await app.database.accounts.claimAdministrator("olga@example.com", "olga");
  const owner = await app.person("owner", "owner");
  const configure = (input: object, who = admin) => app.capability("workspace.address.configure", input, who);
  const read = async () => (await app.capability("workspace.address.get", {}, admin)).body;
  const report = async () => (await app.call("GET", routes.status)).body;
  assert.equal((await report()).desktopTeam, true);
  assert.equal((await report()).workspaceOrigin, settings.WORKSPACE_URL);
  const before = await read();
  assert.equal(before.team.origin, undefined);
  assert.deepEqual(before.team.networks, [{ ip: network.ip, name: network.name }]);
  const change = { version: before.version, team: enable };
  assert.equal((await configure(change, owner)).status, 403);
  assert.equal((await configure({ ...change, version: 999 })).status, 409);
  assert.equal((await configure({ ...change, mode: "manual" })).status, 409);
  assert.equal((await configure({ ...change, team: { ...enable, ip: "10.0.0.2" } })).status, 400);
  assert.equal((await configure(change)).status, 200);
  assert.deepEqual(enrollments, [true]);
  assert.equal((await read()).team.origin, origin);
  assert.equal((await report()).workspaceOrigin, origin);
  const optedIn = await app.capability(
    "admin.setting.change",
    { key: "workspace.mcpAdministration", value: true, expectedVersion: 0 },
    admin,
  );
  assert.equal(optedIn.status, 200);
  const mcp = await app.mcp("tools/call", { name: toolName("workspace.address.get"), arguments: {} }, admin);
  assert.equal(JSON.parse(mcp.body.result.content[0].text).team.origin, origin);
  assert.equal((await configure(change)).status, 409);
  const remote = { ...admin, host: "192.168.20.18:3443", origin };
  const probe = () => app.call("POST", "/workspace-api/oauth/register", { client_name: "Example" }, remote);
  assert.notEqual((await probe()).status, 403);
  const invitation = await app.capability(
    "organization.invitation.create",
    { email: "guest@example.com", role: "guest", link: true },
    admin,
  );
  assert.equal(invitation.status, 200);
  assert.ok(invitation.body.link.startsWith(origin + "/#/join/"));
  await listener.close();
  assert.equal(closes, 1);
  assert.equal((await report()).workspaceOrigin, settings.WORKSPACE_URL);
  assert.equal((await probe()).status, 403);

  const config = readConfig({ ...settings, WORKSPACE_DATA: app.data });
  const resume = desktopTeam(config, () => {}, host);
  adapters = [{ ...network, mac: "00:01:02:03:04:06" }];
  await resume.restore();
  assert.equal(resume.status().paused, true);
  assert.equal(resume.status().origin, undefined);
  adapters = [network];
  await resume.restore();
  assert.equal(resume.status().origin, origin);
  await resume.configure({ enabled: false });
  assert.equal(closes, 2);
  await resume.close();
  const reopened = desktopTeam(config, () => {}, host);
  await reopened.restore();
  assert.equal(reopened.status().paused, false);
  assert.equal(reopened.status().origin, undefined);
  await reopened.close();

  const disconnected = desktopTeam(config, () => {}, {
    networks: host.networks,
    async open() {
      adapters = [];
      return host.open();
    },
  });
  await assert.rejects(disconnected.configure(enable), /private listener/);
  assert.equal(disconnected.status().origin, undefined);
  assert.equal(enrollments.at(-1), false);
  await disconnected.close();
});
