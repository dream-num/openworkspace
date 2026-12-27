import assert from "node:assert/strict";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { test } from "node:test";
import { memoryCluster } from "./cluster/repository.ts";
import { allowedSocketAddress, guardOutsideSocket, openPublicSocket } from "./kept-connections.ts";
import { keptConnectionsContract } from "./kept-connections.testing.ts";

keptConnectionsContract("memory", async () => memoryCluster(Date.now));

test("an outside socket reaches the hosts its connector names alone", () => {
  assert.ok(allowedSocketAddress("wss://gateway.discord.gg/?v=10", ["discord.gg"]));
  assert.ok(allowedSocketAddress("wss://discord.gg", ["discord.gg"]));
  for (const url of ["ws://gateway.discord.gg", "wss://discord.gg.example.test", "wss://evildiscord.gg", "wss://user:pass@gateway.discord.gg", "not a url"]) {
    assert.equal(allowedSocketAddress(url, ["discord.gg"]), false, url);
  }
  let opened = 0;
  const open = guardOutsideSocket(() => { opened++; return { send() {}, close() {} }; });
  const on = { open() {}, message() {}, close() {} };
  assert.throws(() => open("wss://example.test", on, ["discord.gg"]), /hosts its connector names/);
  open("wss://gateway.discord.gg", on, ["discord.gg"]);
  assert.equal(opened, 1);
});

test("public sockets refuse private addresses and names that resolve to them", async (context) => {
  const on = { open() {}, message() {}, close() {} };
  for (const [url, host] of [
    ["wss://127.0.0.1", "127.0.0.1"],
    ["wss://10.0.0.1", "10.0.0.1"],
    ["wss://169.254.169.254", "169.254.169.254"],
    ["wss://224.0.0.1", "224.0.0.1"],
    ["wss://[::1]", "[::1]"],
  ]) {
    assert.throws(() => openPublicSocket(url, on, [host]), /deliveries do not go to/, url);
  }

  const server = createServer();
  let connections = 0;
  server.on("connection", () => { connections += 1; });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  context.after(() => new Promise<void>((resolve) => server.close(() => resolve())));
  const port = (server.address() as AddressInfo).port;
  const closed = new Promise<number>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("The refused socket did not close.")), 2_000);
    openPublicSocket(`wss://localhost:${port}`, {
      open() { clearTimeout(timer); reject(new Error("A private address opened a socket.")); },
      message() {},
      close(code) { clearTimeout(timer); resolve(code); },
    }, ["localhost"]);
  });
  assert.equal(await closed, 1006);
  assert.equal(connections, 0, "DNS resolution must be refused before a connection is made");
});
