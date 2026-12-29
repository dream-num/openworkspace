import assert from "node:assert/strict";
import { createDecipheriv, createHmac } from "node:crypto";
import { test } from "node:test";
import { WorkspaceError } from "@open-workspace/core/errors";
import { NEARBY, NEARBY_TICKET_MS } from "@open-workspace/drive-contracts/transfer";
import example from "@open-workspace/drive-contracts/transfer.example.json" with { type: "json" };
import { createMemoryBus } from "@open-workspace/server-core/bus";
import type { Caller } from "@open-workspace/server-core/documents";
import { principalTransport } from "@open-workspace/server-core/transport";
import { NEARBY_PRESENT, nearbyOf, privateAddress, ticketFor } from "./nearby.ts";

/* Computers nearby (DT6) on Drive's own rules; through HTTP and MCP, on both databases, in apps/api/src/file-transfer.test.ts. */

const sha256 = "ab".repeat(32);
const bytes = (text: string) => Buffer.from(text, "base64url");

/** What the computer that has the secret reads in a ticket, and the key it makes for the exchange. */
function opened(secret: string, ticket: string) {
  const all = bytes(ticket);
  const [nonce, sealed, tag] = [all.subarray(0, 12), all.subarray(12, -16), all.subarray(-16)];
  const mac = (...parts: (string | Buffer)[]) => {
    const made = createHmac("sha256", bytes(secret));
    for (const part of parts) made.update(part);
    return made.digest();
  };
  const cipher = createDecipheriv("aes-256-gcm", mac(`${NEARBY} ticket`), nonce);
  cipher.setAAD(Buffer.from(NEARBY));
  cipher.setAuthTag(tag);
  const body = Buffer.concat([cipher.update(sealed), cipher.final()]);
  assert.equal(body.readUInt8(0), 1);
  const [expiresAt, revision, size] = [1, 9, 17].map((at) => Number(body.readBigUInt64BE(at)));
  return {
    expiresAt,
    revision,
    size,
    sha256: body.subarray(25, 57).toString("hex"),
    file: body.subarray(57).toString("utf8"),
    key: mac(`${NEARBY} exchange`, nonce).toString("base64url"),
  };
}

function setup() {
  let now = 1_800_000_000_000;
  const state = {
    allowed: true,
    protected: false,
    revision: 5,
    size: 20_000_000,
    readers: new Set(["ada", "grace", "hedy"]),
    members: new Set(["ada", "grace", "hedy", "mallory"]),
    taken: [] as string[],
  };
  const nearby = nearbyOf({
    presence: createMemoryBus({ now: () => now }).presence,
    access: {
      async check(caller, id) {
        if (!state.readers.has(caller.user)) throw new WorkspaceError("not_found", `${id} is not there.`);
      },
      isProtected: async () => state.protected,
    },
    memberships: {
      roles: async (_workspace, users) =>
        new Map(users.filter((user) => state.members.has(user)).map((user) => [user, "member" as const])),
    },
    allowed: async () => state.allowed,
    refusal: async () => "Turned off.",
    async version(caller, id) {
      if (!state.readers.has(caller.user)) throw new WorkspaceError("not_found", "There is no such file.");
      return { file: { id, savedAt: state.revision, createdAt: 1 } as never, key: "k", size: state.size, sha256 };
    },
    taken: async (caller, id) => {
      state.taken.push(`${caller.user} ${id}`);
    },
    now: () => now,
  });
  const caller = (user: string, more: object = {}, workspace = "default"): Caller => ({
    workspace,
    user,
    context: {
      workspace,
      role: "member",
      actor: { id: user, name: user, kind: "person" },
      scopes: ["read", "write"],
      channel: "http",
      requestId: "r",
      ...more,
    },
  });
  const ask = (user: string, more: object = {}, who = caller(user)) =>
    nearby.ask(who, { id: "f", revision: 5, computer: `${user}-laptop`, address: "192.168.1.9", ...more });
  const offer = (user: string, address: string, computer = `${user}-laptop`, who = caller(user)) =>
    nearby.offer(who, { computer, address });
  return {
    nearby,
    state,
    caller,
    ask,
    offer,
    pass: (ms: number) => {
      now += ms;
    },
    now: () => now,
  };
}
const refused = (code: string) => (error: unknown) => error instanceof WorkspaceError && error.code === code;

test("DT6: a ticket is what the client opens, byte for byte", () => {
  const { ticket, key } = ticketFor(bytes(example.secret), example, bytes(example.nonce));
  assert.deepEqual([ticket.toString("base64url"), key.toString("base64url")], [example.ticket, example.key]);
  const { file, revision, size, expiresAt } = example;
  assert.deepEqual(opened(example.secret, example.ticket), {
    file,
    revision,
    size,
    sha256: example.sha256,
    expiresAt,
    key: example.key,
  });
});

test("DT6: only an address of a network of one's own is one", () => {
  for (const address of ["10.0.0.1", "172.16.0.1", "172.31.255.254", "192.168.1.20"])
    assert.ok(privateAddress(address), address);
  for (const address of [
    "172.32.0.1",
    "172.15.0.1",
    "192.169.1.1",
    "8.8.8.8",
    "127.0.0.1",
    "169.254.1.1",
    "0.0.0.0",
    "10.0.0.256",
    "010.0.0.1",
    "10.0.0",
    "::1",
    "example.com",
    "",
  ])
    assert.equal(privateAddress(address), undefined, address);
});

test("DT6: a ticket is for one computer and one version, and the others cannot open it", async () => {
  const { ask, offer, state, now } = setup();
  const [grace, hedy] = [await offer("grace", "192.168.1.20:50001"), await offer("hedy", "192.168.7.21:50002")];
  assert.notEqual(grace.secret, hedy.secret);
  const answer = await ask("ada");
  assert.deepEqual(
    [answer.revision, answer.size, answer.sha256, answer.expiresAt],
    [5, 20_000_000, sha256, now() + NEARBY_TICKET_MS],
  );
  // The nearest first.
  assert.deepEqual(
    answer.computers.map((one) => one.address),
    ["192.168.1.20:50001", "192.168.7.21:50002"],
  );
  const [one, two] = answer.computers;
  assert.deepEqual(opened(grace.secret, one.ticket), {
    file: "f",
    revision: 5,
    size: 20_000_000,
    sha256,
    expiresAt: answer.expiresAt,
    key: one.key,
  });
  assert.deepEqual(opened(hedy.secret, two.ticket).key, two.key);
  assert.throws(() => opened(hedy.secret, one.ticket));
  assert.notEqual((await ask("ada")).computers[0].key, one.key);
  // Nothing in the answer says whose computers they are.
  assert.ok(!/grace|hedy/.test(JSON.stringify(answer)));
  assert.deepEqual(state.taken, ["ada f", "ada f"]);
});

test("DT6: who may not have a file gets no ticket for it, and who may not read it is not asked for it", async () => {
  const { ask, offer, state, caller, nearby } = setup();
  await offer("grace", "192.168.1.20:50001");
  await offer("mallory", "192.168.1.66:50001");
  assert.deepEqual(
    (await ask("ada")).computers.map((one) => one.address),
    ["192.168.1.20:50001"],
  );
  await assert.rejects(ask("mallory"), refused("not_found"));
  await assert.rejects(ask("ada", { revision: 4 }), refused("precondition_failed"));
  // Taken away a moment ago: no ticket any more, and none that leads to the one who lost it.
  state.readers.delete("grace");
  assert.deepEqual((await ask("ada")).computers, []);
  state.readers.add("grace");
  state.members.delete("grace");
  assert.deepEqual((await ask("ada")).computers, []);
  state.members.add("grace");
  assert.equal((await ask("ada")).computers.length, 1);
  state.protected = true;
  assert.deepEqual((await ask("ada")).computers, []);
  state.protected = false;
  state.size = 1000;
  assert.deepEqual((await ask("ada")).computers, []);
  state.size = 20_000_000;
  // Another organization sees none of it, in the same network.
  assert.deepEqual((await ask("ada", {}, caller("ada", {}, "other"))).computers, []);
  // An app, an agent and a service with the person's permission are not the person's client.
  const recorded = state.taken.length;
  for (const more of [
    { delegation: { client: "c", id: "g" } },
    { actor: { id: "ada", name: "ada", kind: "service" } },
    { actor: { id: "ada", name: "ada", kind: "person", agent: { id: "a", name: "a" } } },
    { channel: "mcp" },
  ]) {
    await assert.rejects(ask("ada", {}, caller("ada", more)), refused("forbidden"));
    await assert.rejects(
      nearby.offer(caller("ada", more), { computer: "ada-laptop", address: "192.168.1.9:50001" }),
      refused("forbidden"),
    );
  }
  state.allowed = false;
  await assert.rejects(ask("ada"), refused("not_enabled"));
  await assert.rejects(offer("grace", "192.168.1.20:50001"), refused("not_enabled"));
  assert.equal(state.taken.length, recorded);
});

test("DT6: two computers are told of each other only where the server sees them in one network", async () => {
  const { ask, offer, caller } = setup();
  const at = (user: string, from?: string) =>
    caller(user, { [principalTransport]: { encrypted: true, via: "tls", ...(from ? { from } : {}) } });
  const meet = async (giver: string | undefined, asker: string | undefined) => {
    await offer("grace", "192.168.1.20:50001", "grace-laptop", at("grace", giver));
    return (await ask("ada", {}, at("ada", asker))).computers.length === 1;
  };
  for (const [giver, asker] of [
    // One office behind one public address, or in one IPv6 network.
    ["203.0.113.7", "203.0.113.7"],
    ["203.0.113.7", "::ffff:203.0.113.7"],
    ["2001:db8:0:7::1", "2001:db8:0:7:aa:bb:cc:dd"],
    ["2001:db8::1", "2001:db8:0:0:9::"],
    // In the server's own network, by whatever way.
    ["10.0.0.4", "192.168.1.20"],
    ["127.0.0.1", "::1"],
    ["fd00::1", "10.0.0.4"],
    ["100.64.0.3", "fe80::1"],
    // Without accounts, nothing is known of where anybody is.
    [undefined, undefined],
  ])
    assert.ok(await meet(giver, asker), `${giver} and ${asker}`);
  for (const [giver, asker] of [
    ["203.0.113.7", "203.0.113.8"],
    ["198.51.100.1", "10.0.0.4"],
    ["10.0.0.4", "203.0.113.7"],
    ["2001:db8:0:7::1", "2001:db8:0:8::1"],
    ["203.0.113.7", "2001:db8:0:7::1"],
    [undefined, "203.0.113.7"],
  ])
    assert.ok(!(await meet(giver, asker)), `${giver} and ${asker}`);
});

test("DT6: a computer is there until it leaves or is silent, and nobody fills the place", async () => {
  const { ask, offer, nearby, caller, pass } = setup();
  await offer("grace", "192.168.1.20:50001");
  // Itself, and another network, are not nearby.
  await offer("ada", "192.168.1.9:50001");
  await offer("hedy", "10.0.0.5:50001");
  const near = async () => (await ask("ada")).computers.map((one) => one.address);
  assert.deepEqual(await near(), ["192.168.1.20:50001"]);
  pass(NEARBY_PRESENT - 1);
  assert.deepEqual(await near(), ["192.168.1.20:50001"]);
  pass(2);
  assert.deepEqual(await near(), []);
  await offer("grace", "192.168.1.20:50001");
  await nearby.leave(caller("grace"), { computer: "grace-laptop", address: "192.168.1.20:50001" });
  assert.deepEqual(await near(), []);
  // One's own other computers come first, and one of each colleague's.
  for (let number = 0; number < 8; number++)
    await offer("grace", `192.168.1.${30 + number}:50001`, `grace-pc-${number}`);
  await assert.rejects(offer("grace", "192.168.1.40:50001", "grace-pc-8"), refused("rate_limited"));
  await offer("grace", "192.168.1.41:50001", "grace-pc-7");
  await offer("ada", "192.168.200.2:50001", "ada-desk");
  const found = await near();
  assert.equal(found[0], "192.168.200.2:50001");
  assert.equal(found.length, 2);
  for (const address of [
    "8.8.8.8:50001",
    "127.0.0.1:50001",
    "192.168.1.20:80",
    "192.168.1.20",
    "192.168.1.20:70000",
    "192.168.1.20:50001:1",
  ]) {
    await assert.rejects(offer("grace", address), refused("invalid_input"), address);
  }
});
