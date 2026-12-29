import assert from "node:assert/strict";
import { request } from "node:http";
import type { AddressInfo } from "node:net";
import test from "node:test";
import fastify from "fastify";
import { keepToAddress } from "./door.ts";

/** What a server with these settings answers a request or an upgrade addressed to `host`. */
async function asked(config: Partial<Parameters<typeof keepToAddress>[1]>) {
  const app = fastify();
  app.get("/", () => "page");
  keepToAddress(app, {
    auth: "local",
    url: "http://127.0.0.1:3480",
    host: "127.0.0.1",
    port: 3480,
    address: { source: "deployment", aliases: ["http://desk.example"], aliasesManaged: true, proxiesManaged: false },
    ...config,
  });
  // As the Univer Server SDK and the live channel take their upgrades.
  app.server.on("upgrade", (_request, socket) =>
    socket.end("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n"),
  );
  await app.listen({ port: 0, host: "127.0.0.1" });
  const { port } = app.server.address() as AddressInfo;
  const status = (host: string, headers: Record<string, string> = {}) =>
    new Promise<number | undefined>((done, fail) => {
      const call = request({ port, host: "127.0.0.1", headers: { host, ...headers } });
      call.on("response", (answer) => done(answer.resume().statusCode));
      call.on("upgrade", (answer, socket) => (socket.destroy(), done(answer.statusCode)));
      call.on("error", fail).end();
    });
  return { app, status };
}
const socket = { connection: "Upgrade", upgrade: "websocket" };

test("a workspace without accounts on this computer answers under its own address only", async () => {
  const { app, status } = await asked({});
  try {
    for (const host of ["127.0.0.1:3480", "localhost:3480", "LOCALHOST:8080", "[::1]:3480", "desk.example"]) {
      assert.equal(await status(host), 200, host);
      assert.equal(await status(host, socket), 101, host);
    }
    for (const host of ["pages.example:3480", "pages.example", "127.0.0.1.pages.example:3480", "192.168.1.9:3480"]) {
      assert.equal(await status(host), 421, host);
      assert.equal(await status(host, socket), 421, host);
    }
  } finally {
    await app.close();
  }
});

test("a workspace that asks who is calling, or that others reach, leaves the address to its proxy", async () => {
  for (const config of [{ auth: "accounts" as const }, { host: "0.0.0.0" }, { url: undefined }]) {
    const { app, status } = await asked(config);
    try {
      assert.equal(await status("pages.example:3480"), 200);
    } finally {
      await app.close();
    }
  }
});
