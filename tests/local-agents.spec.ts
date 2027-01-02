import { expect, test } from "@playwright/test";
import type { APIRequestContext, Page } from "@playwright/test";
import { DEVICE_RULE } from "../modules/copilot/contracts/devices";
import { expandAdmin } from "./support/admin";
import { Computer } from "./support/computer";
import { expectContrast } from "./support/contrast";
import { turnOff, turnOnWithDefaults } from "./support/features";
import { resetPreferences, setLanguage } from "./support/localization";
import { STUB_KEY, startModelStub } from "./support/model-stub.mjs";
import { clearAttention, SERVER } from "./support/workspace";

/*
 * Agent programs on people's own computers (decision 0152), in Chrome with a stand-in for the desktop client: this file
 * connects a program over HTTP as that client does, says that its computer is there, takes the turns and answers them.
 * No program is started and nothing leaves this machine.
 * - Off by default, and nowhere to be seen. An administrator opens it among the assistant's settings, which an
 *   organization without a model reaches too.
 * - A person makes a program their assistant, and takes a permission back or removes it. What allows it more is only
 *   turned on at its own computer.
 * - The page says when it cannot answer from there, and changes to the organization's model only when told to.
 * - A turn calls a tool of the workspace, asks for a permission on the computer and answers, with the chosen model.
 * - The composer offers that program's model, effort and speed. Which program answers is set up in Settings.
 */

let stub: Awaited<ReturnType<typeof startModelStub>>;
let connection: string;

async function capability(request: APIRequestContext, id: string, input: object = {}) {
  const response = await request.post(`${SERVER}/workspace-api/capabilities/${id}`, { data: input });
  return { status: response.status(), body: await response.json() };
}
const ok =
  (request: APIRequestContext) =>
  async (id: string, input: object = {}) => {
    const answer = await capability(request, id, input);
    expect(answer.status, `${id}: ${JSON.stringify(answer.body)}`).toBe(200);
    return answer.body;
  };

type Setting = { key: string; effective: { value?: unknown }; own?: { version: number; value?: unknown } };
const rule = async (request: APIRequestContext) =>
  ((await ok(request)("admin.setting.list", { scope: "organization" })) as Setting[]).find(
    (setting) => setting.key === DEVICE_RULE,
  )!;
async function setRule(request: APIRequestContext, value: string[]) {
  await ok(request)("admin.setting.change", {
    key: DEVICE_RULE,
    value,
    expectedVersion: (await rule(request)).own?.version ?? 0,
  });
}
async function clean(request: APIRequestContext) {
  await setRule(request, []);
  for (const device of (await ok(request)("copilot.device.list")).devices as { id: string }[])
    await ok(request)("copilot.device.remove", { id: device.id });
  for (const session of (await ok(request)("copilot.session.list", { limit: 100 })) as { id: string }[])
    await capability(request, "copilot.session.remove", { id: session.id });
}

async function addModel(request: APIRequestContext) {
  const made = await ok(request)("models.connection.create", {
    preset: "openai-compatible",
    name: "Local agents stand-in",
    address: stub.url,
    key: STUB_KEY,
  });
  connection = made.id;
  await ok(request)("models.connection.test", { id: connection });
  await ok(request)("models.default.set", { kind: "chat", model: { connection, model: "gpt-4.1" } });
  await turnOnWithDefaults(ok(request), ["copilot.assistant"]);
}
async function removeModel(request: APIRequestContext) {
  await turnOff(ok(request), ["copilot.assistant"]);
  await capability(request, "models.connection.remove", { id: connection });
}

test.beforeAll(async ({ request }) => {
  stub = await startModelStub();
  await addModel(request);
});
test.afterAll(async ({ request }) => {
  await clean(request);
  await resetPreferences({ request });
  await removeModel(request);
  await stub.close();
});
test.beforeEach(async ({ request }) => {
  await clean(request);
  await clearAttention(request);
  await fetch(`http://127.0.0.1:${stub.port}/stub/reset`, { method: "POST" });
});

const settings = (page: Page) => page.getByRole("region", { name: "Agents on your computers" });
const rulePanel = (page: Page) => page.getByRole("region", { name: "Agents on people’s computers" });
const program = (page: Page) => settings(page).getByRole("listitem", { name: "Codex on Mac mini" });
const conversation = (page: Page) => page.locator(".cp-main");
// Its name says what it is for: a question, or something to add while an answer is on its way.
const composer = (page: Page) => conversation(page).locator(".cp-composer").getByRole("textbox").first();
const send = (page: Page) => conversation(page).getByRole("button", { name: "Send", exact: true });
const answerer = (page: Page) => conversation(page).getByRole("button", { name: /^Answered by: / });
/** What the first press opens: every program, as in its person's own terminal. */
const opened = ["read", "everyone", "agent:all", "changes", "outside"];

test("Admin finds settings beyond the open page and verifies a follow-up in the current scope (ADM-02, COP-04)", async ({
  page,
  request,
}) => {
  await setLanguage(request, "zh-CN");
  try {
    await setRule(request, opened);
    await page.goto("/#/admin/p/models.ai/features");
    await expect(page.getByRole("table", { name: "copilot 的 AI 功能" })).toBeVisible();
    await page.locator('button[data-panel="copilot"]').click();
    const panel = page.locator('aside.side-panel[data-panel="copilot"]');
    const field = panel.locator(".cp-composer textarea");
    const endpoint = `http://127.0.0.1:${stub.port}/stub`;
    const ask = async (prompt: string, name: string, input: object, firstTry?: object) => {
      await request.post(endpoint + "/reset");
      const callsFor = (args: object) => ({ toolCalls: [{ name, arguments: args }] });
      await request.post(endpoint + "/script", {
        data: {
          model: "gpt-4.1",
          responses: [...(firstTry ? [callsFor(firstTry)] : []), callsFor(input), { text: "Done" }],
        },
      });
      const turns = panel.locator(".cp-turn");
      const count = await turns.count();
      await field.fill(prompt);
      await field.press("Enter");
      await expect(turns).toHaveCount(count + 1);
      await expect(turns.last()).toHaveAttribute("data-state", "done");
      // Inspect what the real server supplied to the model, independently of the scripted answer.
      const calls = (await (await request.get(endpoint + "/requests")).json()) as {
        messages: { role: string; content: string }[];
        tools: string[];
      }[];
      const chat = calls.filter((call) =>
        call.messages.some((item) => item.role === "user" && item.content === prompt),
      );
      expect(chat[0].tools).toContain(name);
      return {
        system: chat[0].messages.find((item) => item.role === "system")!.content,
        result: chat.at(-1)!.messages.findLast((item) => item.role === "tool")!.content,
      };
    };
    const guide = await ask("如何开启客户端的本地智能体", "read_workspace_context", {
      source: "admin",
      query: "Codex",
    });
    expect(guide.system).toContain(DEVICE_RULE);
    expect(guide.result).toContain(DEVICE_RULE);
    expect(guide.result).toContain("#/admin/copilot");
    expect(guide.result).toContain("AI 与智能体 › AI 秘书");
    expect(guide.result).toContain("admin-copilot");
    expect(guide.result).not.toContain("agent:all");

    const again = await ask("找不到入口设置", "workspace_skills_get", { name: "admin-copilot" });
    expect(again.system).toContain(DEVICE_RULE);
    expect(again.result).toContain("Test and connect");
    const followUp = await ask("这个有没有打开呢", "admin_context_explainSetting", {
      key: DEVICE_RULE,
      scope: "organization",
    });
    expect(followUp.system).toContain(DEVICE_RULE);
    expect(followUp.system).toContain("fromPreviousQuestion");
    const state = await ask(
      "员工电脑上的智能体  这个有没有打开呢",
      "admin_context_explainSetting",
      { key: DEVICE_RULE, scope: "organization" },
      { key: "copilot.missing", scope: "organization" },
    );
    const turn = panel.locator(".cp-turn").last();
    const history = turn.locator(".cp-call-group > summary");
    await expect(history).toContainText("执行记录");
    await expect(history).toContainText("2 步");
    await expect(turn.locator(".cp-recovery")).toHaveCount(0);
    const miss = turn.locator(".cp-step-failed, .cp-step-refused");
    await expect(miss).toBeHidden();
    await history.click();
    await expect(miss).toBeVisible();
    await expect(turn.locator(".cp-step-done")).toBeVisible();
    expect(state.system).toContain(DEVICE_RULE);
    expect(state.result).toContain("effectiveValue");
    expect(state.result).toContain("supportedScopes");
    expect(state.result).toContain("#/admin/copilot");
    expect(state.result).toContain("agent:all");
    expect(JSON.parse(state.result).valueDetails).toMatchObject({
      enabled: true,
      everyone: true,
      workspace: { reach: "read", changes: false },
      computer: { changes: true, terminalAccess: true },
      remoteStart: false,
    });

    const upload = await ask("单个文件的上传上限在哪调？", "admin_setting_list", { query: "上传上限" });
    expect(upload.system).toContain("files.maxUploadMegabytes");
    expect(upload.result).toContain("files.maxUploadMegabytes");
    expect(upload.result).toContain("#/admin/files");
    expect(upload.result).not.toContain(DEVICE_RULE);
    // The directory also survives a contributed page publishing its own focused Admin selection.
    await page.goto("/#/admin/p/organization.users");
    await expect(page.locator(".og-users-table")).toBeVisible();
    const retention = await ask("对话保留天数可以改吗", "read_workspace_context", {
      source: "admin",
      query: "对话保留",
    });
    expect(retention.system).toContain("copilot.retentionDays");
    expect(retention.system).toContain("organization.users");
    expect(retention.result).toContain("copilot.retentionDays");
    expect(retention.result).toContain("#/admin/copilot");
    const narrow = await ask("查一下对话保留天数", "admin_setting_list", { query: "copilot", limit: 1 });
    expect(narrow.result).toContain("copilot.retentionDays");
    expect(narrow.result).toContain("effective");
    expect(narrow.result).toContain("next");
    expect(narrow.result).not.toContain(DEVICE_RULE);
    const custom = await ask("聊天已读回执在哪里设置？", "admin_context_explainSetting", {
      key: "chat.readReceipts",
      scope: "organization",
    });
    expect(JSON.parse(custom.result).destination.href).toBe("#/admin/p/chat.settings");
    await setRule(request, []);
    const off = await ask("员工能把 Codex 或 Claude Code 接到自己的助手上吗？", "admin_context_explainSetting", {
      key: DEVICE_RULE,
      scope: "organization",
    });
    expect(off.system).toContain(DEVICE_RULE);
    expect(off.result).toContain("effectiveValue");
    expect(off.result).not.toContain("agent:all");
    expect(JSON.parse(off.result).valueDetails).toEqual({ enabled: false });
  } finally {
    await resetPreferences({ request });
  }
});

test("an administrator opens agents on people's computers, and may narrow who, which and what", async ({
  page,
  request,
}) => {
  await page.goto("/#/agent/models");
  await expect(
    page.getByRole("heading", { name: "Organization’s model" }).or(page.locator(".cp-settings-pane").first()),
  ).toBeVisible();
  await expect(settings(page)).toHaveCount(0);
  expect(
    (
      await capability(request, "copilot.device.bind", {
        device: "computer-of-the-test",
        deviceName: "Mac mini",
        agent: "codex",
      })
    ).status,
  ).toBe(403);

  await page.goto("/#/admin/copilot");
  const panel = rulePanel(page);
  const allow = panel.getByRole("switch", { name: "Let people use an agent on their own computer" });
  await expect(allow).not.toBeChecked();
  // It is drawn once. The console's own field, a list of words, is on no tab of the page and in no search.
  const drawn = page.locator(`[data-setting-key="${DEVICE_RULE}"]`).filter({ visible: true });
  await page.getByRole("tab", { name: "All settings", exact: true }).click();
  await expect(drawn).toHaveCount(1);
  const search = page.getByRole("searchbox", { name: "Search pages and settings" });
  await search.fill("people's own computers");
  await expect(allow).toBeVisible();
  await expect(drawn).toHaveCount(1);
  await expect(
    page.getByText("Agents on people's own computers", { exact: true }).filter({ visible: true }),
  ).toHaveCount(0);
  await search.fill("");
  await expect(panel.getByRole("group")).toHaveCount(0);
  await allow.click();
  // One decision is enough: what is safe for most is chosen already.
  await expect(panel.getByRole("radio", { name: "Everyone" })).toBeChecked();
  await expect.poll(async () => (await rule(request)).effective.value).toEqual(opened);
  await expect(panel.getByRole("combobox", { name: "What they get from the workspace" })).toHaveValue("read");
  // A program works as in its person's own terminal, and whoever opens this reads what that means.
  const terminal = panel.getByRole("radio", { name: "As in the person’s own terminal" });
  await expect(terminal).toBeChecked();
  await expect(terminal).toHaveAccessibleDescription(/settings, sign-ins, MCP servers and skills/);
  const cannot = panel.getByText(
    /^Gemini CLI.* work only as in the person’s own terminal, so people cannot use them now\.$/,
  );
  await expect(cannot).toHaveCount(0);
  await expect(panel.getByRole("radio", { name: /^As configured by each person and their program/ })).toBeChecked();
  // Asked for everything, each program is held. What cannot be is named.
  await panel.getByRole("radio", { name: "Every time, for everybody" }).click();
  await expect.poll(async () => (await rule(request)).effective.value).toEqual([...opened, "always"]);
  await expect(cannot).toBeVisible();
  const outside = panel.getByRole("radio", { name: /^Also run commands that use the network/ });
  await expect(outside).toHaveAccessibleDescription(/git push or gh issue create.*asked before running such a command/);
  await panel.getByRole("radio", { name: /^As configured by each person and their program/ }).click();
  await panel.getByRole("radio", { name: "Only read" }).click();
  await expect.poll(async () => (await rule(request)).effective.value).toEqual(["read", "everyone", "agent:all"]);
  await expect(panel.getByRole("group", { name: "When people are asked" })).toHaveCount(0);
  await expect(cannot).toBeVisible();
  await terminal.click();
  await expect.poll(async () => (await rule(request)).effective.value).toEqual(opened);
  await expect(cannot).toHaveCount(0);
  await panel.getByRole("switch", { name: /^May be started from the web/ }).click();
  await expect.poll(async () => (await rule(request)).effective.value).toEqual([...opened, "remote"]);
  await panel.getByRole("radio", { name: "Chosen programs" }).click();
  await expect(panel.getByRole("status")).toHaveText("Choose at least one program. Nothing has changed yet.");
  expect((await rule(request)).effective.value).toContain("agent:all");
  await panel.getByRole("checkbox", { name: "Claude Code" }).click();
  await expect
    .poll(async () => (await rule(request)).effective.value)
    .toEqual(["read", "everyone", "agent:claude", "changes", "outside", "remote"]);
  // A choice that names nobody yet is not saved: it would be the same as off.
  await panel.getByRole("radio", { name: "Chosen groups and departments" }).click();
  await expect(panel.getByRole("status")).toHaveText(
    "Choose at least one group or department. Nothing has changed yet.",
  );
  expect((await rule(request)).effective.value).toContain("everyone");
  await panel.getByRole("radio", { name: "Everyone" }).click();
  await allow.click();
  await expect(panel.getByRole("group")).toHaveCount(0);
  await expect.poll(async () => (await rule(request)).effective.value).toEqual([]);
});

test("a new version of a program is allowed or stopped for everybody at once, and its person reads why", async ({
  page,
  request,
}) => {
  // A version nobody tried says nothing to whoever runs it as in their terminal. Held to a folder it does.
  const rights = [...opened, "remote", "always"];
  await setRule(request, [...opened, "remote"]);
  const computer = await Computer.connect(request, undefined, {
    changes: true,
    outside: true,
    asks: "outside",
    untested: true,
  });
  await computer.allow({ remote: true });
  await computer.seen();
  await page.goto("/#/agent/models");
  await expect(program(page)).toContainText("As in my own terminal");
  await expect(program(page).getByRole("note")).toHaveCount(0);
  await setRule(request, rights);
  await page.reload();
  await expect(program(page).getByRole("note")).toHaveText(
    "Codex 1.2.3 is new to this app. It only reads until your administrator allows this version.",
  );

  await page.goto("/#/admin/copilot");
  const version = rulePanel(page)
    .getByRole("group", { name: "Versions people use" })
    .getByRole("listitem", { name: "Codex 1.2.3" });
  await expect(version).toContainText("New: held to a folder, it only reads until you allow it · 1 computer");
  await version.getByRole("button", { name: "Allow" }).click();
  await expect(version).toContainText("Allowed · 1 computer");
  // The whole series is allowed, so the next repair of the program is no further decision.
  expect((await rule(request)).effective.value).toEqual([...rights, "allowed:codex:1.2"]);
  expect(await computer.seen()).toMatchObject({ versions: [{ agent: "codex", version: "1.2", allow: true }] });
  await version.getByRole("button", { name: "Stop" }).click();
  await expect(version).toContainText("Stopped");
  expect((await rule(request)).effective.value).toEqual([...rights, "allowed:codex:1.2", "stopped:codex:1.2.3"]);
  await page.goto("/#/agent/models");
  await expect(program(page)).toContainText(
    "Your administrator stopped Codex 1.2.3 on Mac mini. Other versions still work.",
  );
  await page.goto("/#/admin/copilot");
  await version.getByRole("button", { name: "Use again" }).click();
  await expect(version).toContainText("Allowed");
  await version.getByRole("button", { name: "Take back" }).click();
  await expect(version).toContainText("New: held to a folder, it only reads until you allow it");
  expect((await rule(request)).effective.value).toEqual(rights);

  // Of a program that is never held nobody says that it was tested. It can be stopped like any other.
  await setRule(request, [...opened, "remote"]);
  await Computer.connect(request, undefined, { agent: "gemini", version: "0.41.0", changes: true, outside: true });
  await page.reload();
  const free = rulePanel(page).getByRole("listitem", { name: "Gemini CLI 0.41.0" });
  await expect(free.locator("small")).toHaveText("1 computer");
  await expect(free.getByRole("button")).toHaveText(["Stop"]);
});

test("a person makes a program their assistant, takes a permission back and removes it", async ({ page, request }) => {
  await setRule(request, [...opened, "remote"]);
  await page.goto("/#/agent/models");
  await expect(settings(page).getByRole("button", { name: "Set up in the desktop app" })).toBeVisible();

  // Connected in the desktop client, it stands here at once.
  const computer = await Computer.connect(request);
  await expect(program(page).getByText("website", { exact: true })).toBeVisible();
  await expect(program(page)).toContainText("Online");
  const connected = async () => (await ok(request)("copilot.device.list")).devices[0];
  const remote = program(page).getByRole("checkbox", { name: "Me, from the web and my phone" });
  await expect(remote).toBeDisabled();
  const handover = program(page).getByRole("checkbox", { name: "My assistant" });
  await expect(handover).toBeDisabled();
  // More than it has is given at the computer alone. The page shows what there is and where.
  const level = program(page).getByRole("combobox", { name: "What it may do" });
  await expect(level).toHaveValue("read");
  await expect(level.locator('option[value="outside"]')).toBeDisabled();
  await expect(level).toHaveAccessibleDescription("To allow it to do more, open the desktop app on Mac mini.");
  await expect(program(page).getByRole("combobox", { name: "When it asks me" })).toHaveCount(0);
  await program(page).getByRole("switch", { name: "Use as my assistant" }).click();
  await expect(program(page)).toContainText("Codex answers only on Mac mini.");
  await expect.poll(async () => (await connected()).main).toBe(true);

  // The model it answers with is chosen here as well. The first choice is the program's own.
  const model = program(page).getByRole("combobox", { name: "Model" });
  await expect(model.locator("option:checked")).toHaveText("Default (Stub Large)");
  await program(page).getByRole("combobox", { name: "Effort" }).selectOption("High");
  await program(page).getByRole("combobox", { name: "Speed" }).selectOption("Fast");
  await expect.poll(async () => (await connected()).choice).toEqual({ effort: "high", speed: "fast" });
  await model.selectOption("Stub Small");
  await expect(program(page).getByRole("combobox", { name: "Speed" })).toHaveCount(0);
  await expect.poll(async () => (await connected()).choice).toEqual({ model: "stub-small" });

  await computer.allow({ remote: true, changes: true, outside: true, handover: true, asks: "outside" });
  await expect(remote).toBeChecked();
  await handover.click();
  await expect.poll(async () => (await connected()).handover).toBe(false);
  await expect(handover).toBeDisabled();
  expect((await capability(request, "copilot.device.update", { id: computer.id, handover: true })).status).toBe(403);
  // As in the terminal its own settings say when it asks. Held to its folder the person does.
  await expect(level.locator("option:checked")).toHaveText("As in my own terminal");
  await expect(program(page)).toContainText("Its own settings decide when it asks you.");
  const asks = program(page).getByRole("combobox", { name: "When it asks me" });
  await expect(asks).toHaveCount(0);
  await level.selectOption("Change files in its folder");
  await expect.poll(async () => (await connected()).outside).toBe(false);
  await expect(asks).toHaveValue("outside");
  await asks.selectOption("Every time");
  await expect.poll(async () => (await connected()).asks).toBe("always");
  expect((await capability(request, "copilot.device.update", { id: computer.id, asks: "outside" })).status).toBe(403);
  expect((await capability(request, "copilot.device.update", { id: computer.id, outside: true })).status).toBe(403);
  await level.selectOption("Only read");
  await expect.poll(async () => (await connected()).changes).toBe(false);
  expect((await capability(request, "copilot.device.update", { id: computer.id, changes: true })).status).toBe(403);

  await computer.seen({ problem: "signed_out" });
  await expect(program(page)).toContainText("Codex on Mac mini is signed out. Sign in to it there first.");
  await program(page).getByRole("button", { name: "More for Codex on Mac mini" }).click();
  await page.getByRole("menuitem", { name: "Rename this computer" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Name of the computer" }).fill("Studio");
  await page.getByRole("dialog").getByRole("button", { name: "Rename", exact: true }).click();
  const renamed = settings(page).getByRole("listitem", { name: "Codex on Studio" });
  await renamed.getByRole("button", { name: "More for Codex on Studio" }).click();
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await page
    .getByRole("dialog", { name: "Remove Codex on Studio?" })
    .getByRole("button", { name: "Remove", exact: true })
    .click();
  await expect(settings(page).getByRole("listitem")).toHaveCount(0);

  // The organization turns it off: what is still connected says so and can be removed.
  await Computer.connect(request);
  await expect(program(page)).toBeVisible();
  await setRule(request, []);
  await page.reload();
  await expect(program(page)).toContainText("Your organization does not allow Codex on Mac mini.");
  await expect(program(page).getByRole("switch")).toHaveCount(0);
});

test("a program on the person's computer answers with the chosen model, and asks them first", async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  // The organization has every step asked for, so the program is held.
  await setRule(request, [...opened, "remote", "always"]);
  const computer = await Computer.connect(request);
  await page.goto("/#/copilot");
  // Until it is the person's assistant, the organization's model answers and the composer has nothing to choose.
  await expect(composer(page)).toBeEnabled();
  await expect(answerer(page)).toHaveCount(0);
  await ok(request)("copilot.device.update", { id: computer.id, main: true });
  await expect(answerer(page)).toHaveAccessibleName("Answered by: Codex, Stub Large · Medium");
  await answerer(page).hover();
  await expectContrast(answerer(page).locator(".cp-answerer-words"));

  // It may not be started from elsewhere yet. Nothing answers in its place unless the person says so.
  const line = conversation(page).locator(".cp-answerer-line");
  await expect(line).toContainText("Codex answers only on Mac mini.");
  await composer(page).fill("How many files changed today?");
  await expect(send(page)).toBeDisabled();
  await composer(page).press("Enter");
  await expect(composer(page)).toHaveValue("How many files changed today?");
  await expect(conversation(page).locator(".cp-turn")).toHaveCount(0);
  await line.getByRole("button", { name: "Use the organization’s model for this message" }).click();
  await expect(line).toContainText("The organization’s model answers this message.");
  const instead = page.waitForRequest((sent) => sent.url().endsWith("/copilot.run.start"));
  await send(page).click();
  await instead;
  await expect(conversation(page).locator('.cp-turn[data-state="done"]')).toHaveCount(1);
  await expect(line).toContainText("Codex answers only on Mac mini.");

  await computer.allow({ remote: true, changes: true, outside: true });
  await expect(line).toHaveCount(0);
  await composer(page).fill("Which files do I have? Then run the tests.");
  await send(page).click();
  const first = await computer.take();
  expect(first.work).toMatchObject({
    purpose: "conversation",
    prompt: "Which files do I have? Then run the tests.",
    choice: {},
    changes: true,
    outside: true,
  });
  await expect(composer(page)).toHaveValue("");
  const turn = conversation(page).locator(".cp-turn").last();

  // The workspace's own tool runs on the server under the run's checks, and is one of its steps.
  const tool = first.work.tools.find((entry) => entry.readOnly && /drive_file_(list|search)/.test(entry.name))!;
  expect(tool, first.work.tools.map((entry) => entry.name).join(" ")).toBeDefined();
  await first.say({
    type: "call",
    id: "files",
    tool: tool.name,
    input: tool.name.endsWith("search") ? { query: "report" } : {},
  });
  expect((await first.told("result")).isError).toBe(false);
  await expect(turn.locator('.cp-step[data-capability^="drive.file"]')).toHaveClass(/cp-step-done/);

  // What the person adds meanwhile reaches it.
  await composer(page).fill("Only the unit tests.");
  await composer(page).press("Enter");
  expect((await first.told("steer")).text).toBe("Only the unit tests.");

  // What it wants to do on the computer is asked here, with the command as it is and the computer's name.
  await first.say({ type: "ask", id: "tests", kind: "command", title: "Run the tests", detail: "npm test" });
  const ask = turn.getByRole("alertdialog");
  await expect(ask).toContainText("Run the tests");
  await expect(ask).toContainText("Codex wants to run a command");
  await expect(ask.locator(".cp-ask-command")).toHaveText("npm test");
  await expect(ask).toContainText("This happens on Mac mini, not in the workspace.");
  const activity = turn.locator(".cp-thinking");
  await expect(activity).toHaveCount(0);
  await ask.getByRole("button", { name: "Allow", exact: true }).click();
  expect((await first.told("answer")).allow).toBe(true);
  await expect(activity).toHaveText("Running an action…");
  await first.say({ type: "step", id: "tests", kind: "command", title: "Run the tests", ended: "done" });
  await expect(activity).toHaveText("Thinking…");
  await expect(turn.locator('.cp-step[data-capability="copilot.device.act"]')).toContainText("Run the tests");
  // What a title says already is not said twice above the command: a long one ends there with an ellipsis.
  await expect(ask).toHaveCount(0);
  const long = `git push origin ${"topic-".repeat(60)}`.trim();
  await first.say({
    type: "ask",
    id: "push",
    kind: "command",
    title: long.slice(0, 299) + "\u2026",
    detail: long,
    outside: true,
  });
  await expect(ask.locator(".cp-ask-command")).toHaveText(long);
  await expect(ask).not.toContainText("\u2026");
  // A command that leaves the sandbox says so in a line of its own.
  await expect(ask.locator(".cp-ask-outside")).toHaveText("Runs on Mac mini with the network and your sign-ins there.");
  await expect(ask).not.toContainText("not in the workspace");
  await expectContrast(ask.locator(".cp-ask-outside"));
  // A parallel request must not replace the question the person is about to answer.
  await first.say({ type: "ask", id: "lint", kind: "command", title: "Check formatting", detail: "npm run lint" });
  await expect(turn.locator(".cp-step-waiting")).toHaveCount(2);
  await expect(ask.locator(".cp-ask-command")).toHaveText(long);
  // It asks every time here, so a yes is for this once.
  await expect(ask.getByRole("button")).toHaveText(["Don't allow", "Allow"]);
  await ask.getByRole("button", { name: "Don't allow" }).click();
  expect(await first.told("answer")).toMatchObject({ id: "push", allow: false });
  await expect(ask.locator(".cp-ask-command")).toHaveText("npm run lint");
  await expect(activity).toHaveCount(0);
  await ask.getByRole("button", { name: "Don't allow" }).click();
  expect(await first.told("answer")).toMatchObject({ id: "lint", allow: false });

  // Asked only where it leaves the sandbox, what stays in the folder goes on, and one yes may hold for the conversation.
  await setRule(request, [...opened, "remote"]);
  await computer.allow({ asks: "outside" });
  await first.say({ type: "ask", id: "again", kind: "command", title: "npm test" });
  expect((await first.told("answer")).allow).toBe(true);
  await expect(ask).toHaveCount(0);
  await first.say({ type: "ask", id: "issue", kind: "command", title: "gh issue list", outside: true });
  await expect(ask).toContainText(
    "this same command will run again without asking, even if the files it uses have changed",
  );
  await ask.getByRole("button", { name: "Allow in this conversation" }).click();
  expect((await first.told("answer")).allow).toBe(true);
  await expect(ask).toHaveCount(0);
  await first.say({ type: "ask", id: "issues", kind: "command", title: "gh issue list", outside: true });
  expect((await first.told("answer")).allow).toBe(true);
  await first.answer("All 12 tests pass.");
  await expect(turn).toHaveAttribute("data-state", "done");
  await expect(turn).toContainText("All 12 tests pass.");

  // Model, effort and speed are one press away, and the next turn has them. Who answers is only said.
  await answerer(page).click();
  await expect(page.getByRole("radio", { name: /Codex|Organization/ })).toHaveCount(0);
  await expect(page.locator(".cp-answerer-foot")).toContainText("Codex on Mac mini");
  await expect(page.locator(".cp-answerer-foot").getByRole("link", { name: "Settings" })).toHaveAttribute(
    "href",
    "#/agent/models",
  );
  await page.getByRole("radio", { name: "Fast", exact: true }).click();
  await page.getByRole("radio", { name: "High", exact: true }).click();
  await expect(answerer(page)).toHaveAccessibleName("Answered by: Codex, Stub Large · High · Fast");
  await page.getByRole("radio", { name: "Stub Small" }).click();
  await page.getByRole("radio", { name: "Medium", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(answerer(page)).toHaveAccessibleName("Answered by: Codex, Stub Small · Medium");
  await expect
    .poll(async () => (await ok(request)("copilot.device.list")).devices[0].choice)
    .toEqual({ model: "stub-small", effort: "medium" });
  await composer(page).fill("And yesterday?");
  await composer(page).press("Enter");
  const second = await computer.take();
  expect(second.work.choice).toEqual({ model: "stub-small", effort: "medium" });
  expect(second.work.previous).toBe(first.work.run);
  // From now on it runs as in the terminal: whatever its own settings have it ask, the person is asked here.
  expect(second.work.terminal).toBe(true);
  await second.say({ type: "ask", id: "note", kind: "edit", title: "notes.md", detail: "+ nothing" });
  await expect(ask).toContainText("Codex wants to change files");
  await ask.getByRole("button", { name: "Allow", exact: true }).click();
  expect((await second.told("answer")).allow).toBe(true);
  await second.answer("Nothing changed yesterday.");
  await expect(conversation(page).locator(".cp-turn").last()).toContainText("Nothing changed yesterday.");

  // The computer goes to sleep: the words stay, and the page says why nothing is sent.
  await computer.seen({ leaving: true });
  await expect(line).toContainText("Mac mini is offline. Launch Open Workspace there.");
  await composer(page).fill("One more thing");
  await expect(send(page)).toBeDisabled();
  await computer.seen();
  await expect(line).toHaveCount(0);
  await expect(send(page)).toBeEnabled();
  await expect(composer(page)).toHaveValue("One more thing");
});

test("an organization without a model opens it in Admin, and a person's program answers there, in Chinese and at a phone's width", async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  await removeModel(request);
  try {
    await page.goto("/#/admin");
    const nav = await expandAdmin(page, "AI & agents");
    await expect(nav.locator('a[href="#/admin/p/copilot.agents"]')).toHaveCount(0);
    await nav.locator('a[href="#/admin/copilot"]').click();
    await expect(page.getByText("Connect a model to enable Copilot for your organization.")).toBeVisible();
    const panel = rulePanel(page);
    await panel.getByRole("switch", { name: "Let people use an agent on their own computer" }).click();
    await panel.getByRole("switch", { name: /^May be started from the web/ }).click();
    await expect.poll(async () => (await rule(request)).effective.value).toEqual([...opened, "remote"]);

    const computer = await Computer.connect(request);
    await computer.allow({ remote: true });
    await setLanguage(request, "zh-CN");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/copilot");
    // A hash change keeps the Admin page's language. Read the saved preference on a fresh load.
    await page.reload();
    // A choice here is private to this conversation. It does not change the default in Settings.
    const pick = page.getByRole("button", { name: /改用.*Mac mini.*Codex/ });
    await expect(pick).toBeVisible();
    await expect(page.locator(".cp-send")).toBeDisabled();
    await pick.click();
    await expect(page.getByRole("button", { name: /^由 Codex 回答/ })).toBeVisible();
    const composer = page.locator(".cp-composer").getByRole("textbox").first();
    await composer.fill("今天有什么安排？");
    await composer.press("Enter");
    const direct = await computer.take();
    await direct.answer("今天没有安排。");
    await expect(page.locator(".cp-turn").last()).toContainText("今天没有安排。");
    await page.reload();
    await expect(pick).toBeVisible();
    await ok(request)("copilot.device.update", {
      id: computer.id,
      main: true,
      choice: { effort: "high", speed: "fast" },
    });
    await page.reload();
    const field = page.locator(".cp-composer").getByRole("textbox").first();
    await expect(field).toBeVisible();
    // Words that do not fit are left out whole: first the effort and speed, then the model. The name says them all.
    const choice = page.getByRole("button", { name: "由 Codex 回答，Stub Large · 高 · 快速" });
    await expect(choice).toHaveText("Stub Large · 高 · 快速");
    for (const [width, words] of [
      [300, "Stub Large"],
      [270, ""],
    ] as const) {
      await page.setViewportSize({ width, height: 844 });
      await expect(choice).toHaveText(words);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${width}`).toBe(true);
    }
    await page.setViewportSize({ width: 390, height: 844 });
    await field.fill("今天有什么安排？");
    await field.press("Enter");
    const turn = await computer.take();
    await turn.answer("今天没有安排。");
    await expect(page.locator(".cp-turn").last()).toContainText("今天没有安排。");
    // Nothing answers in its place: the page names the computer and what to do there.
    const line = page.locator(".cp-answerer-line");
    await field.fill("那明天呢？");
    await computer.seen({ problem: "signed_out" });
    await expect(line).toContainText("Mac mini 上的 Codex 已退出登录，请先在那台电脑上登录。");
    await expect(line).toContainText("组织没有可以回答的模型。");
    await expect(line.getByRole("button")).toHaveCount(0);
    await expect(page.locator(".cp-send")).toBeDisabled();
    await computer.seen({ problem: null });
    await expect(line).toHaveCount(0);
    await computer.seen({ leaving: true });
    await expect(line).toContainText("Mac mini 不在线。请在该电脑上打开 Open Workspace。");
    await expect(field).toHaveValue("那明天呢？");
    // A program the organization does not allow any more leaves the assistant without anybody who answers.
    await setRule(request, ["read", "everyone", "agent:claude", "remote"]);
    await page.reload();
    await expect(page.locator(".cp-composer")).toHaveCount(0);
  } finally {
    await resetPreferences({ request });
    await addModel(request);
  }
});
