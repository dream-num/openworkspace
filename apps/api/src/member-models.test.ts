import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import { accountsServer, turnOnWithDefaults } from "./testing.ts";
import type { Headers } from "./testing.ts";

const setting = "models.policy.memberKeys";
const model = "grok-4.3";
const marker = "synthetic-personal-turn";

interface State {
  mode: string;
  saved: boolean;
  active?: { ticket: string; preset: string; model: string };
}

test("personal model keys stay with one member, one policy revision and one explicit chat (AI-04, AI-06)", async (t) => {
  const app = await accountsServer(t, {
    WORKSPACE_MODULES:
      "files,drive,office,admin,organization,authorization,localization,notifications,models,automation,copilot",
    WORKSPACE_DATABASE: "sqlite",
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER: "embedded",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  await app.database.accounts.addAdministrator("ada@example.com", Date.now());
  const owner = await app.person("ada", "owner");
  await app.database.accounts.claimAdministrator("ada@example.com", "ada");
  const member = await app.person("grace", "member");
  const other = await app.person("other", "member");
  const guest = await app.person("guest", "guest");
  const key = randomUUID();
  const credential = { key, preset: "grok", model };
  const requests: { messages: { role: string; content: string }[]; tools?: { function: { name: string } }[] }[] = [];
  let calls = 0;
  let held: (() => Promise<void>) | undefined;
  let broken = false;
  t.mock.method(globalThis, "fetch", async (target: string, init: RequestInit) => {
    if (String(target) === "https://enterprise.example/v1/models") return Response.json({ data: [{ id: "gpt-4.1" }] });
    calls++;
    assert.equal(init.redirect, "error");
    assert.equal(
      init.headers && Object.entries(init.headers).find(([name]) => name.toLowerCase() === "authorization")?.[1],
      "Bearer " + key,
    );
    if (String(target) === "https://api.grok.com/v1/models") return Response.json({ data: [{ id: model }] });
    assert.equal(String(target), "https://api.grok.com/v1/chat/completions");
    const request = JSON.parse(String(init.body));
    assert.equal(request.model, model);
    requests.push(request);
    await held?.();
    if (broken) return Response.json({ error: { message: key } }, { status: 401 });
    return Response.json({
      id: "chatcmpl-test",
      created: 1,
      model,
      object: "chat.completion",
      choices: [{ index: 0, message: { role: "assistant", content: "OK" }, finish_reason: "stop" }],
      usage: { prompt_tokens: 4, completion_tokens: 1, total_tokens: 5 },
    });
  });
  const ok = async <T = State>(id: string, input: object, headers: Headers = owner): Promise<T> => {
    const result = await app.capability(id, input, headers);
    assert.ok(!JSON.stringify(result.body).includes(key));
    assert.equal(result.status, 200, id + " " + JSON.stringify(result.body));
    return result.body as T;
  };
  async function denied(id: string, input: object, headers: Headers = member) {
    const before = calls;
    const result = await app.capability(id, input, headers);
    assert.ok([400, 403, 404, 409, 422, 501].includes(result.status), id + " " + result.status);
    assert.ok(!JSON.stringify(result.body).includes(key));
    assert.equal(calls, before);
  }
  let version = 0;
  async function allow(value: string[]) {
    await ok("admin.setting.change", { key: setting, value, expectedVersion: version++ });
  }
  const { id } = await ok<{ id: string }>("models.connection.create", {
    preset: "openai-compatible",
    address: "https://enterprise.example/v1",
    key: "enterprise",
  });
  await ok("models.connection.test", { id });
  await ok("models.default.set", { kind: "chat", model: { connection: id, model: "gpt-4.1" } });
  const enable = () => turnOnWithDefaults((cap, input) => app.capability(cap, input, owner), ["copilot.assistant"]);
  const list = { key, preset: "grok" };
  const policy = ["text", "everyone", "provider:grok"];
  await denied("admin.setting.change", { key: setting, value: policy, expectedVersion: 0 });
  assert.equal((await ok("models.key.get", {}, member)).mode, "off");
  await denied("models.key.list", list);
  await allow(policy);
  await denied("models.key.set", { credential });
  await enable();
  await denied("models.key.list", list, guest);
  await denied("models.key.list", list, { ...member, "x-workspace-client": "cli" });
  await denied("models.key.list", { ...list, address: "https://untrusted.example" });
  await denied("models.key.list", { ...list, preset: "openrouter" });
  await denied("models.key.set", { credential: { ...credential, preset: "self-hosted" } });
  assert.deepEqual(await ok("models.key.list", list, member), { models: [model] });
  const saved = await ok("models.key.set", { credential }, member);
  assert.deepEqual(requests[0].messages, [{ role: "user", content: "Reply with OK." }]);
  assert.equal((await ok("models.key.get", {}, owner)).saved, false);
  const ticket = saved.active!.ticket;
  const input = { ticket, prompt: marker, history: [] };
  await denied("models.key.ask", input, other);
  await denied("models.key.ask", { ...input, attachments: ["office"] });
  await denied("copilot.personal.start", { memberTicket: ticket, prompt: marker });
  const count = calls;
  const mcp = await app.mcp("tools/call", { name: "models_key_ask", arguments: input }, member);
  assert.match(JSON.stringify(mcp.body), /error/i);
  assert.equal(calls, count);
  assert.deepEqual(await ok("models.key.ask", input, member), { text: "OK" });
  assert.equal(requests.at(-1)?.tools, undefined);
  assert.deepEqual(
    requests.at(-1)?.messages.map((m) => m.role),
    ["system", "user"],
  );
  assert.equal(requests.at(-1)?.messages[1].content, marker);
  assert.doesNotMatch(JSON.stringify(requests), /grace|enterprise|default|workspace_skills/);
  broken = true;
  const result = await app.capability("models.key.set", { credential }, member);
  assert.equal(result.status, 503);
  assert.ok(!JSON.stringify(result.body).includes(key));
  assert.equal((await ok("models.key.get", {}, member)).active?.ticket, ticket);
  broken = false;
  await ok("models.key.set", { credential }, member);
  await denied("models.key.ask", input);
  const group = await ok<{ id: string }>("organization.group.create", { name: "Test members" });
  await allow(["custom", "group:" + group.id, "source:drive", "provider:grok"]);
  assert.equal((await ok("models.key.get", {}, member)).mode, "off");
  await ok("organization.group.member.add", { id: group.id, kind: "user", member: "grace", role: "member" });
  const custom = (await ok("models.key.get", {}, member)).active!.ticket;
  const prompt = "Say OK.";
  await denied("copilot.personal.start", { memberTicket: custom, prompt, session: "enterprise-session" });
  await denied("copilot.personal.start", { memberTicket: custom, prompt, attachments: ["office"] });
  const run = await ok<{ id: string; session: string }>(
    "copilot.personal.start",
    { memberTicket: custom, prompt },
    member,
  );
  await t.waitFor(
    async () => (await ok<{ run: { state: string } }>("copilot.run.read", { id: run.id }, member)).run.state === "done",
    { timeout: 10_000 },
  );
  await denied("copilot.run.start", { session: run.session, prompt });
  const tools = requests.at(-1)?.tools?.map((tool) => tool.function.name) ?? [];
  assert.ok(tools.includes("drive_file_search"));
  assert.ok(tools.every((name) => /^drive_file_(list|search|read)$/.test(name)));
  await ok("organization.group.member.remove", { id: group.id, kind: "user", member: "grace" });
  await denied("copilot.personal.start", { memberTicket: custom, prompt });
  await allow(["full", "everyone", "provider:grok"]);
  await denied("copilot.personal.start", { memberTicket: custom, prompt });
  await ok("admin.setting.change", { key: "models.policy.privateData", value: ["documents"], expectedVersion: 0 });
  assert.equal((await ok("models.key.get", {}, member)).mode, "off");
  await allow(policy);
  // Two verifications of the same revision must not resurrect a concurrently removed key.
  held = async () => {
    held = undefined;
    await ok("models.key.set", { credential: null }, member);
  };
  const stale = await app.capability("models.key.set", { credential }, member);
  assert.notEqual(stale.status, 200);
  assert.equal((await ok("models.key.get", {}, member)).saved, false);
  await ok("models.key.set", { credential }, member);
  const next = (await ok("models.key.get", {}, member)).active!.ticket;
  held = async () => allow([]);
  const late = await app.capability("models.key.ask", { ...input, ticket: next }, member);
  assert.notEqual(late.status, 200);
  assert.doesNotMatch(JSON.stringify(late.body), /OK/);
  await denied("models.key.ask", { ...input, ticket: next });
  assert.equal((await ok("models.key.set", { credential: null }, member)).saved, false);
  const usage = JSON.stringify(await ok("models.usage.list", {}));
  assert.ok(usage.includes("member-grok"));
  assert.ok(!usage.includes(marker) && !usage.includes(key));
});
