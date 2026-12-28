import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createDecipheriv, createHash, createHmac, randomBytes } from "node:crypto";
import { createInterface } from "node:readline";
import { after, before, test } from "node:test";
import type { TestContext } from "node:test";
import { fileURLToPath } from "node:url";
import { CONTENT_MAY_KEEP, routes } from "@open-workspace/core/api";
import type { FileView } from "@open-workspace/core/files";
import { accountsServerOn, clusterBus } from "./testing.ts";
import type { Headers } from "./testing.ts";

/*
 * What a synced folder downloads with (DT6) through the composed server, on SQLite and PostgreSQL, with the data
 * directory and an S3-compatible store: the blocks of a version, with which only what changed comes down, and the
 * tickets for computers nearby. The rules themselves are in modules/drive/server/blocks.test.ts and nearby.test.ts, and
 * what the computers do with it in apps/desktop/sync.
 */

/** As modules/drive/contracts/transfer.ts has them, said again: a computer that has an older client keeps to these. */
const FILE_BLOCK = 4 * 1024 * 1024;
const NEARBY = "ows-nearby-1";
interface FileBlocks {
  id: string;
  revision: number;
  size: number;
  sha256: string;
  block: number;
  hashes: string[];
}
interface NearbyAnswer {
  revision: number;
  size: number;
  sha256: string;
  computers: { address: string; ticket: string; key: string }[];
}

const sha256 = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");

let standIn: { url: string; stop(): void };
before(async () => {
  const child = spawn(
    process.execPath,
    [fileURLToPath(new URL("../../../tests/support/s3-server.mjs", import.meta.url))],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const lines = createInterface({ input: child.stdout! });
  const line = await new Promise<string>((resolve, reject) => {
    lines.once("line", resolve);
    child.once("error", reject);
    child.once("exit", (code) => reject(new Error(`The test object store exited with code ${code}.`)));
  });
  lines.close();
  standIn = { url: `http://127.0.0.1:${(JSON.parse(line) as { port: number }).port}`, stop: () => child.kill() };
});
after(() => standIn?.stop());

async function on(
  context: TestContext,
  engine: "sqlite" | "postgres",
  store: "local" | "s3",
  settings: Record<string, string> = {},
) {
  const server = await accountsServerOn(context, engine, {
    ...(store === "s3"
      ? {
          WORKSPACE_STORAGE: "s3",
          WORKSPACE_S3_FORCE_PATH_STYLE: "true",
          WORKSPACE_S3_ENDPOINT: standIn.url,
          WORKSPACE_S3_BUCKET: "workspace",
          WORKSPACE_S3_PREFIX: `dt6-${Date.now()}-${randomBytes(3).toString("hex")}`,
          WORKSPACE_S3_ACCESS_KEY_ID: "stand-in-key",
          WORKSPACE_S3_SECRET_ACCESS_KEY: "stand-in-secret",
        }
      : {}),
    ...settings,
  });
  /** A file with these bytes, new or in the place of the ones it has. */
  const save = async (who: Headers, bytes: Buffer, id?: string) => {
    id ??= (await server.call("POST", routes.files, { kind: "upload", name: "Site plan.bin", parentId: null }, who))
      .body.id as string;
    const response = await server.server.app.inject({
      method: "PUT",
      url: routes.fileBytes(id),
      payload: bytes,
      headers: { host: "127.0.0.1:4999", ...who, "content-type": "application/octet-stream" },
    });
    assert.equal(response.statusCode, 200, response.body);
    return { id, revision: (response.json() as FileView).savedAt! };
  };
  const bytes = async (who: Headers, id: string, range?: string) => {
    const response = await server.server.app.inject({
      method: "GET",
      url: routes.fileContent(id),
      headers: { host: "127.0.0.1:4999", ...who, ...(range ? { range } : {}) },
    });
    const digest = /^sha-256=:(.+):$/.exec(String(response.headers["repr-digest"]))?.[1];
    return {
      status: response.statusCode,
      revision: Number(response.headers["x-content-revision"]),
      mayKeep: response.headers[CONTENT_MAY_KEEP.toLowerCase()] === "1",
      sha256: digest && Buffer.from(digest, "base64").toString("hex"),
      raw: response.rawPayload,
    };
  };
  /** How often a copy of the file was recorded for whoever took it. */
  const copies = async (admin: Headers) => {
    const records = (await server.capability("admin.audit.list", { capability: "drive.file.download" }, admin))
      .body as { actor: { id: string } }[];
    return records.reduce<Record<string, number>>(
      (all, { actor }) => ({ ...all, [actor.id]: (all[actor.id] ?? 0) + 1 }),
      {},
    );
  };
  return { ...server, save, bytes, copies };
}

for (const engine of ["sqlite", "postgres"] as const)
  for (const store of ["local", "s3"] as const) {
    test(`DT6 on ${engine} and ${store}: of a changed file only the blocks that are new come down`, async (context) => {
      const { person, save, bytes, copies, capability, mcp, app } = await on(context, engine, store);
      const [hedy, ada, grace] = [
        await person("hedy", "owner"),
        await person("ada", "member"),
        await person("grace", "member"),
      ];
      const old = randomBytes(3 * FILE_BLOCK + 1000);
      const first = await save(ada, old);
      const now = Buffer.from(old);
      randomBytes(5).copy(now, FILE_BLOCK + 77);
      const { revision, id } = await save(ada, now, first.id);

      const asked = await capability("drive.file.blocks", { id, revision }, ada);
      assert.equal(asked.status, 200, JSON.stringify(asked.body));
      const blocks = asked.body as FileBlocks;
      assert.deepEqual(
        [blocks.id, blocks.revision, blocks.size, blocks.sha256, blocks.block, blocks.hashes.length],
        [id, revision, now.length, sha256(now), FILE_BLOCK, 4],
      );
      const here = blocks.hashes.map((_, at) =>
        sha256(old.subarray(at * FILE_BLOCK, (at + 1) * FILE_BLOCK)).slice(0, 32),
      );
      const lacks = blocks.hashes.flatMap((hash, at) => (hash === here[at] ? [] : [at]));
      assert.deepEqual(lacks, [1]);
      const part = await bytes(ada, id, `bytes=${FILE_BLOCK}-${2 * FILE_BLOCK - 1}`);
      assert.deepEqual([part.status, part.revision, part.mayKeep, part.raw.length], [206, revision, true, FILE_BLOCK]);
      assert.equal(
        sha256(Buffer.concat([old.subarray(0, FILE_BLOCK), part.raw, old.subarray(2 * FILE_BLOCK)])),
        blocks.sha256,
      );
      // Asked again it is the same, and one copy was taken.
      assert.deepEqual((await capability("drive.file.blocks", { id }, ada)).body, blocks);
      assert.deepEqual(await copies(hedy), { ada: 1 });

      const late = await capability("drive.file.blocks", { id, revision: first.revision }, ada);
      assert.deepEqual(
        [late.status, late.body.code, late.body.detail],
        [412, "precondition_failed", { reason: "revision", revision }],
      );

      // Whoever cannot see the file hears that there is none, and whoever may not download it that they may not.
      assert.equal((await capability("drive.file.blocks", { id }, grace)).status, 404);
      assert.equal(
        (await capability("drive.access.grant", { id, subject: { kind: "user", id: "grace" }, role: "viewer" }, ada))
          .status,
        200,
      );
      assert.deepEqual((await capability("drive.file.blocks", { id }, grace)).body, blocks);
      assert.equal(
        (
          await capability(
            "drive.access.settings.update",
            { id, key: "take_out", value: "manager", expectedVersion: 0 },
            ada,
          )
        ).status,
        200,
      );
      assert.equal((await capability("drive.file.blocks", { id }, grace)).status, 403);

      // A program hears the same through MCP, and a small file has no blocks.
      const program = await app("Backup", ada);
      const tool = async (name: string, input: object) =>
        (await mcp("tools/call", { name, arguments: input }, program.headers)).body.result as {
          isError?: boolean;
          content: { text: string }[];
        };
      const told = await tool("drive_file_blocks", { id, revision });
      assert.ok(!told.isError, JSON.stringify(told));
      assert.deepEqual(JSON.parse(told.content[0].text), blocks);
      assert.equal((await tool("drive_file_blocks", { id, revision: first.revision })).isError, true);
      const small = await save(ada, Buffer.from("small"));
      // The hash of the whole comes with the bytes, of a file nobody changed since and with a part of it too.
      for (const range of [undefined, "bytes=1-2"])
        assert.equal((await bytes(ada, small.id, range)).sha256, sha256(Buffer.from("small")));
      assert.deepEqual((await capability("drive.file.blocks", { id: small.id }, ada)).body, {
        id: small.id,
        revision: small.revision,
        size: 5,
        sha256: sha256(Buffer.from("small")),
        block: FILE_BLOCK,
        hashes: [],
      });
      const doc = await capability("office.document.create", { kind: "sheet", name: "Report" }, ada);
      assert.equal((await capability("drive.file.blocks", { id: doc.body.id }, ada)).status, 400);

      // Of a protected file no computer keeps anything, the blocks of its content neither.
      assert.equal(
        (await capability("authorization.protection.set", { resource: { type: "drive.file", id } }, hedy)).status,
        200,
      );
      assert.equal((await capability("drive.file.blocks", { id }, ada)).status, 403);
      assert.equal((await tool("drive_file_blocks", { id })).isError, true);
      assert.equal((await bytes(ada, id)).mayKeep, false);
    });
  }

/** The id of the file that a ticket is for, as the computer reads it that has the secret. */
function fileIn(secret: string, ticket: string) {
  const all = Buffer.from(ticket, "base64url");
  const key = createHmac("sha256", Buffer.from(secret, "base64url")).update(`${NEARBY} ticket`).digest();
  const cipher = createDecipheriv("aes-256-gcm", key, all.subarray(0, 12))
    .setAAD(Buffer.from(NEARBY))
    .setAuthTag(all.subarray(-16));
  return Buffer.concat([cipher.update(all.subarray(12, -16)), cipher.final()])
    .subarray(57)
    .toString("utf8");
}

for (const engine of ["sqlite", "postgres"] as const) {
  // The second one keeps who is there where several machines share it.
  test(`DT6 on ${engine}: a ticket for a computer nearby is given to whoever may download the file, for as long as they may`, async (context) => {
    const { person, save, copies, capability, mcp, app } = await on(
      context,
      engine,
      "local",
      engine === "postgres" ? { WORKSPACE_BUS: await clusterBus(context) } : {},
    );
    const [hedy, ada, grace, bob] = [
      await person("hedy", "owner"),
      await person("ada", "member"),
      await person("grace", "member"),
      await person("bob", "member"),
    ];
    const bytes = randomBytes(1024 * 1024 + 5);
    const { id, revision } = await save(ada, bytes);
    const near = (who: Headers, address: string) =>
      capability("drive.nearby.offer", { computer: "computer-1", address }, who);
    const ask = (who: Headers, more: object = {}) =>
      capability("drive.nearby.ask", { id, revision, computer: "computer-1", address: "192.168.1.9", ...more }, who);
    const allowed = async (who: Headers) => (await capability("drive.nearby.get", {}, who)).body;
    assert.deepEqual(await allowed(ada), { allowed: true });
    const offered = await near(ada, "192.168.1.20:50001");
    assert.equal(offered.status, 200, JSON.stringify(offered.body));
    assert.equal((await near(bob, "192.168.1.30:50001")).status, 200);

    assert.equal((await ask(grace)).status, 404);
    assert.equal(
      (await capability("drive.access.grant", { id, subject: { kind: "user", id: "grace" }, role: "viewer" }, ada))
        .status,
      200,
    );
    const answered = await ask(grace);
    assert.equal(answered.status, 200, JSON.stringify(answered.body));
    const answer = answered.body as NearbyAnswer;
    // Bob may not read it, so nobody hears of his computer, nor his computer of the file.
    assert.deepEqual(
      [answer.revision, answer.size, answer.sha256, answer.computers.map((one) => one.address)],
      [revision, bytes.length, sha256(bytes), ["192.168.1.20:50001"]],
    );
    assert.equal(fileIn(offered.body.secret, answer.computers[0].ticket), id);
    assert.deepEqual(await copies(hedy), { grace: 1 });
    assert.equal((await ask(grace, { revision: revision - 1 })).status, 412);

    // The right is taken away: there is no ticket from then on.
    assert.equal(
      (
        await capability(
          "drive.access.settings.update",
          { id, key: "take_out", value: "manager", expectedVersion: 0 },
          ada,
        )
      ).status,
      200,
    );
    assert.equal((await ask(grace)).status, 403);
    assert.equal(
      (
        await capability(
          "drive.access.settings.update",
          { id, key: "take_out", value: "viewer", expectedVersion: 1 },
          ada,
        )
      ).status,
      200,
    );
    assert.equal((await ask(grace)).body.computers.length, 1);
    assert.equal(
      (await capability("drive.access.revoke", { id, subject: { kind: "user", id: "grace" } }, ada)).status,
      200,
    );
    assert.equal((await ask(grace)).status, 404);

    // A program is not the person's own client, whatever it may read, and is offered no such tool.
    const program = await app("Backup", ada);
    assert.equal((await ask(program.headers)).status, 403);
    assert.equal((await near(program.headers, "192.168.1.40:50001")).status, 403);
    assert.deepEqual(await allowed(program.headers), { allowed: false });
    const called = (
      await mcp(
        "tools/call",
        { name: "drive_nearby_ask", arguments: { id, revision, computer: "computer-1", address: "192.168.1.9" } },
        program.headers,
      )
    ).body;
    assert.ok(called.error || called.result.isError, JSON.stringify(called));
    assert.doesNotMatch(JSON.stringify(called), /ticket/);

    // Whoever leaves is not told of, and an administrator ends it for everybody.
    assert.equal((await near(grace, "192.168.1.21:50001")).status, 200);
    assert.equal(
      (await capability("drive.access.grant", { id, subject: { kind: "user", id: "grace" }, role: "viewer" }, ada))
        .status,
      200,
    );
    assert.equal((await ask(ada, { computer: "computer-2" })).body.computers.length, 2);
    assert.equal(
      (await capability("drive.nearby.leave", { computer: "computer-1", address: "192.168.1.21:50001" }, grace)).status,
      200,
    );
    assert.equal((await ask(ada, { computer: "computer-2" })).body.computers.length, 1);
    // A protected file goes from no computer to another, from the moment it is protected, and as before once it is not.
    const place = { resource: { type: "drive.file", id } };
    assert.equal((await capability("authorization.protection.set", place, hedy)).status, 200);
    const secret = await ask(grace, { computer: "computer-3" });
    assert.equal(secret.status, 403, JSON.stringify(secret.body));
    assert.doesNotMatch(JSON.stringify(secret.body), /ticket/);
    assert.equal((await capability("authorization.protection.remove", place, hedy)).status, 200);
    assert.equal((await ask(grace, { computer: "computer-3" })).body.computers.length, 1);
    assert.equal(
      (
        await capability(
          "admin.setting.change",
          { key: "files.nearbyComputers", value: false, expectedVersion: 0 },
          hedy,
        )
      ).status,
      200,
    );
    assert.deepEqual(await allowed(ada), { allowed: false });
    const off = async () => {
      const { code, message } = (await ask(ada)).body;
      return [code, message];
    };
    assert.deepEqual(await off(), [
      "not_enabled",
      "Your organization does not allow taking files from computers nearby.",
    ]);
    assert.equal(
      (
        await capability(
          "localization.preferences.update",
          { changes: { uiLocale: { value: "zh-CN", expectedVersion: 0 } } },
          ada,
        )
      ).status,
      200,
    );
    assert.deepEqual(await off(), [
      "not_enabled",
      "\u4f60\u7684\u7ec4\u7ec7\u4e0d\u5141\u8bb8\u4ece\u9644\u8fd1\u7684\u7535\u8111\u83b7\u53d6\u6587\u4ef6\u3002",
    ]);
    assert.equal((await near(ada, "192.168.1.20:50001")).body.code, "not_enabled");
  });
}

test("DT6: computers are told of each other only where the server sees them in one network", async (context) => {
  // The test speaks for the proxy, which the server believes because it was told to.
  const { person, save, capability } = await on(context, "sqlite", "local", { WORKSPACE_TRUSTED_PROXIES: "127.0.0.1" });
  const ada = await person("ada", "owner");
  const { id, revision } = await save(ada, randomBytes(1024 * 1024 + 5));
  const from = (address: string): Headers => ({ ...ada, "x-forwarded-for": address });
  const offered = await capability(
    "drive.nearby.offer",
    { computer: "computer-1", address: "192.168.1.20:50001" },
    from("203.0.113.7"),
  );
  assert.equal(offered.status, 200, JSON.stringify(offered.body));
  const seen = async (address: string) => {
    const answer = await capability(
      "drive.nearby.ask",
      { id, revision, computer: "computer-2", address: "192.168.1.9" },
      from(address),
    );
    assert.equal(answer.status, 200, JSON.stringify(answer.body));
    return (answer.body as NearbyAnswer).computers.map((one) => one.address);
  };
  assert.deepEqual(await seen("203.0.113.7"), ["192.168.1.20:50001"]);
  assert.deepEqual(await seen("198.51.100.9"), []);
  assert.deepEqual(await seen("192.168.1.9"), []);
});
