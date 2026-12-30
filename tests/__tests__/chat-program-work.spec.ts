import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { DEVICE_RULE } from "../../modules/copilot/contracts/devices";
import { PROGRAM_WORK_LIST } from "../../platform/core/src/program-work";
import type { ProgramWork } from "../../platform/core/src/program-work";
import { call, closeAccounts, PAGE, prepareAccounts, sessionUserId } from "../support/accounts";
import { Computer } from "../support/computer";
import { expectContrast } from "../support/contrast";
import { turnOff, turnOnWithDefaults } from "../support/features";
import { STUB_KEY, startModelStub } from "../support/model-stub.mjs";

/*
 * Work that a mention of the own assistant gives to a program on the person's own computer (decision 0152, AGP-031),
 * with a stand-in for that computer. Its window stands under the message that asked, for its writer alone: what the
 * program does, what it asks permission for, its stop and why it failed. What it answers is the private draft of
 * tests/chat-secretary.spec.ts.
 */

/** The server the pages' preview stands before (playwright.config.ts). The computer talks to it as the desktop client does. */
const SERVER = `http://127.0.0.1:${process.env.PLAYWRIGHT_ACCOUNTS_PORT ?? 3012}`;
const allowed = ["full", "everyone", "agent:codex", "changes", "outside", "remote"];

let pages: Page[], stub: Awaited<ReturnType<typeof startModelStub>>, connection: string;
async function setRule(value: string[]) {
  const [admin] = pages;
  const settings = await call<{ key: string; own?: { version: number } }[]>(admin, "admin.setting.list", {
    scope: "organization",
  });
  await call(admin, "admin.setting.change", {
    key: DEVICE_RULE,
    value,
    expectedVersion: settings.find((setting) => setting.key === DEVICE_RULE)?.own?.version ?? 0,
  });
}

async function disconnect(page: Page) {
  for (const { id } of (await call<{ devices: { id: string }[] }>(page, "copilot.device.list")).devices)
    await call(page, "copilot.device.remove", { id });
}

test.beforeAll(async ({ browser }) => {
  test.setTimeout(240_000);
  pages = await prepareAccounts(browser, "Grace Hopper", "Ada Lovelace");
  const [admin] = pages;
  stub = await startModelStub();
  ({ id: connection } = await call<{ id: string }>(admin, "models.connection.create", {
    preset: "openai-compatible",
    name: "Program work stand-in",
    address: stub.url,
    key: STUB_KEY,
  }));
  await call(admin, "models.connection.test", { id: connection });
  await call(admin, "models.default.set", { kind: "chat", model: { connection, model: "gpt-4.1" } });
  await turnOnWithDefaults((id, input) => call(admin, id, input), ["copilot.assistant"]);
  await setRule(allowed);
  await disconnect(pages[1]);
});
test.afterAll(async () => {
  const [admin, grace] = pages;
  await disconnect(grace);
  await setRule([]);
  await turnOff((id, input) => call(admin, id, input), ["copilot.assistant"]);
  await call(admin, "models.connection.remove", { id: connection });
  await stub.close();
  await closeAccounts(pages);
});

/** A group of three in which people may address their own assistant, open on Grace's page, and her computer. */
async function group(name: string) {
  const [admin, grace, ada] = pages;
  const mac = await Computer.connect(grace.request, SERVER, { changes: true, outside: true, handover: true });
  await mac.seen();
  const { id: room } = await call<{ id: string }>(grace, "chat.conversation.create", {
    kind: "space",
    name,
    people: [await sessionUserId(ada), await sessionUserId(admin)],
  });
  await call(grace, "chat.conversation.update", { conversation: room, settings: { personalSecretaries: true } });
  for (const page of [grace, ada]) {
    await page.goto(`${PAGE}/#/chat/c/${room}`);
    await expect(page.locator(".ch-conversation-head h1")).toHaveText(name);
  }
  const { secretary } = await call<{ secretary: { id: string; name: string } }>(grace, "chat.conversation.get", {
    conversation: room,
  });
  const field = grace.getByRole("textbox", { name: "Message", exact: true });
  /** As she writes it: her assistant from the list, then the words. */
  const ask = async (words: string) => {
    await field.fill("@" + secretary.name);
    await grace.getByRole("option").filter({ hasText: "My secretary" }).click();
    await field.pressSequentially(words);
    await field.press("Enter");
  };
  const work = async (page: Page) =>
    (await call<{ work: ProgramWork[] }>(page, PROGRAM_WORK_LIST, { app: "chat", place: room })).work;
  return { mac, room, ask, work };
}
const windows = (page: Page) => page.getByRole("region", { name: "Codex on Mac mini" });
const state = (page: Page) => windows(page).last().getByRole("status");

test("AGP-031: a mention hands work to Codex, whose window asks its person alone, and the answer is sent after a look", async () => {
  test.setTimeout(150_000);
  const [, grace, ada] = pages;
  const { mac, room, ask, work } = await group("Launch with Codex");
  const { id: theirs } = await call<{ id: string }>(ada, "chat.message.send", {
    conversation: room,
    text: "The export button does nothing in Safari.",
  });
  await ask("let Codex file this as an issue");

  const window = windows(grace);
  await expect(window).toBeVisible();
  await expect(state(grace)).toContainText("Codex · Mac mini");
  await expect(state(grace)).toContainText("Working");
  await expect(window).toContainText("Only you can see this");
  const turn = await mac.take();
  const searched = 'gh issue list --search "export Safari" --state all --limit 20 --json number,title,state,labels';
  await turn.say(
    { type: "step", id: "s1", kind: "command", title: "rg exportCsv src", ended: "done" },
    { type: "step", id: "s2", kind: "read", title: "src/export.ts", ended: "done" },
    { type: "step", id: "s3", kind: "command", title: searched },
  );
  // The newest two, one line each. The rest is a click away, and whole.
  await expect(window.getByRole("listitem")).toHaveText(["src/export.ts", searched]);
  await window.getByRole("button", { name: "3 steps" }).click();
  await expect(window.getByRole("listitem")).toHaveCount(3);
  await window.getByRole("button", { name: "3 steps" }).click();

  // Which messages it was given beside her words, each as it stands now.
  const given = window.getByRole("button", { name: "Based on 1 message" });
  await given.click();
  const material = window.getByRole("link", { name: /The export button does nothing in Safari\./ });
  await expect(material).toBeVisible();
  await expect(material).toHaveAttribute("href", new RegExp(`${theirs}`));
  await given.click();
  await expect(material).toBeHidden();

  const command = 'gh issue create --title "Export does nothing in Safari" --label bug';
  await turn.say(
    { type: "step", id: "s3", kind: "command", title: searched, ended: "done" },
    { type: "ask", id: "a1", kind: "command", title: command, outside: true },
  );
  const question = window.getByRole("group", { name: "Codex wants to run a command" });
  await expect(question.locator("pre")).toHaveText(command);
  await expect(question).toContainText("Runs on Mac mini with the network and your sign-ins there.");
  await expect(state(grace)).toContainText("Waiting for you");
  for (const text of [
    state(grace).locator("strong"),
    window.locator(".cp-work-state"),
    question.locator("pre code"),
    question.locator(".cp-ask-outside"),
    window.locator(".cp-work-foot span").first(),
  ])
    await expectContrast(text);
  // Her colleague sees that she asked and nothing of what it does. The server gives it to nobody else.
  await expect(ada.getByText("let Codex file this as an issue")).toBeVisible();
  await expect(ada.getByRole("img", { name: / is working on it$/ })).toBeVisible();
  await expect(windows(ada)).toHaveCount(0);
  await expect(ada.getByText(command)).toHaveCount(0);
  expect(await work(ada)).toEqual([]);

  // Answered from the keyboard, which stays in the window.
  await question.getByRole("button", { name: "Don't allow" }).focus();
  await grace.keyboard.press("Tab");
  await expect(question.getByRole("button", { name: "Allow in this conversation" })).toBeFocused();
  await grace.keyboard.press("Tab");
  await expect(question.getByRole("button", { name: "Allow", exact: true })).toBeFocused();
  await grace.keyboard.press("Enter");
  expect(await turn.told("answer")).toMatchObject({ id: "a1", allow: true });
  await expect(question).toHaveCount(0);
  await expect(window).toBeFocused();

  // What it would change in the workspace is asked in the assistant's words, with what it would write. Nothing is said of the computer.
  // The same yes may be for the conversation. The very same command is then not asked again.
  const listing = "gh issue list --label bug";
  await turn.say({ type: "ask", id: "a2", kind: "command", title: listing, outside: true });
  await question.getByRole("button", { name: "Allow in this conversation" }).click();
  expect(await turn.told("answer")).toMatchObject({ id: "a2", allow: true });
  await turn.say({ type: "ask", id: "a3", kind: "command", title: listing, outside: true });
  expect(await turn.told("answer")).toMatchObject({ id: "a3", allow: true });
  await expect(question).toHaveCount(0);

  // Its window folds into the dots beside the assistant's picture, and opens by itself for the next question.
  const dots = grace.getByRole("button", { name: / is working on it$/ });
  // Wait for Chat to return to the running work before folding it. The question can disappear first.
  await expect(dots).toHaveAttribute("data-state", "running");
  await expect(dots).toHaveAttribute("aria-expanded", "true");
  await dots.click();
  await expect(window).toHaveCount(0);

  const early = "I am filing this as an issue.";
  await turn.say(
    { type: "step", id: "a1", kind: "command", title: command, ended: "done" },
    { type: "call", id: "c1", tool: "chat_message_send", input: { conversation: room, text: early } },
  );
  const sending = window.getByRole("group", { name: "Codex asks for your permission" });
  await expect(sending).toContainText("Send a chat message");
  await expect(sending.locator(".cp-ask-written")).toHaveText(early);
  await expect(sending.getByRole("link", { name: "Open the request" })).toHaveAttribute("href", /#\/.+/);
  await expect(sending).not.toContainText("Mac mini");
  for (const text of [sending.locator(".cp-ask-written"), sending.locator(".cp-ask-effect"), sending.getByRole("link")])
    await expectContrast(text);
  await sending.getByRole("button", { name: "Don't allow" }).click();
  expect((await turn.told("result")).isError).toBe(true);
  // Answering returns to the folded work. Open it again to read its status.
  await expect(dots).toHaveAttribute("aria-expanded", "false");
  await dots.click();
  await expect(state(grace)).toContainText("Working");
  await expect(ada.getByText(early)).toHaveCount(0);

  const answer = "Filed as issue 128, with the steps to reproduce.";
  const written = "Filed as **issue 128**, with the `steps` to reproduce.";
  await turn.say({ type: "said", message: "m", text: written }, { type: "done", state: "done" });
  await expect(state(grace)).toContainText("Done");
  await expect(dots).toHaveCount(0);
  // One quiet line, which keeps what was done.
  await expect(window.getByRole("listitem")).toHaveCount(0);
  await expect(window.getByRole("button", { name: "Stop" })).toHaveCount(0);
  await window.getByRole("button", { name: "7 steps" }).click();
  await expect(window.getByRole("listitem").nth(3)).toHaveText(command);
  await expect(window.getByRole("listitem").last()).toContainText("Send a chat message");
  const draft = grace.locator(".ch-secretary-review");
  // A program writes Markdown. The draft shows it as the message it will be.
  // The completion event clears the public indicator and prepares the private draft after the program ends.
  await expect(draft).toContainText(answer);
  await expect(ada.getByRole("img", { name: / is working on it$/ })).toHaveCount(0);
  await expect(draft.locator(".ch-secretary-content strong")).toHaveText("issue 128");
  await expect(draft.locator(".ch-secretary-content code")).toHaveText("steps");
  await expect(ada.getByRole("article").filter({ hasText: answer })).toHaveCount(0);
  await draft.getByRole("button", { name: "Send reply" }).click();
  const reply = ada.getByRole("article").filter({ hasText: answer });
  await expect(reply.locator("strong", { hasText: "issue 128" })).toBeVisible();
  await expect(reply.locator("code")).toHaveText("steps");

  // All of it is in the assistant, beside the conversation it was asked in.
  await window.getByRole("button", { name: "Open in assistant" }).click();
  await expect(grace.locator(".cp-turn")).toContainText(answer);
  await expect(window).toBeVisible();
  await grace.keyboard.press("Escape");
});

test("AGP-031: its person stops it, reads why it failed or could not begin, and keeps their place while it works", async () => {
  test.setTimeout(150_000);
  const [, grace, ada] = pages;
  const { mac, room, ask } = await group("Fix with Codex");
  const notes = async (from: number, to: number) => {
    for (let index = from; index <= to; index++)
      await call(ada, "chat.message.send", {
        conversation: room,
        text: `Note ${index} about the export.` + "\nIt goes on.".repeat(5),
      });
    await expect(grace.getByText(`Note ${to} about the export.`)).toBeVisible();
  };
  await notes(1, 4);
  await ask("let Codex fix it and push a PR");
  await expect(state(grace)).toContainText("Working");
  const turn = await mac.take();
  // While she reads further down, the window above grows, and what she reads stays where it is.
  await notes(5, 16);
  const note = grace.getByText("Note 13 about the export.");
  await note.evaluate((element) => element.scrollIntoView({ block: "center" }));
  await expect(windows(grace)).not.toBeInViewport();
  const place = () => note.evaluate((element) => Math.round(element.getBoundingClientRect().top));
  await grace.waitForTimeout(300);
  const before = await place();
  await turn.say(
    { type: "step", id: "s1", kind: "command", title: "git switch -c fix/export", ended: "done" },
    { type: "ask", id: "a1", kind: "edit", title: "src/export.ts", detail: "-window.open(url)\n+link.click()" },
  );
  await expect(windows(grace).getByRole("group", { name: "Codex wants to change files" })).toBeAttached();
  await expect(windows(grace).locator("pre")).toHaveText("-window.open(url)\n+link.click()");
  await expect.poll(async () => Math.abs((await place()) - before)).toBeLessThanOrEqual(1);
  await windows(grace).getByRole("button", { name: "Stop" }).click();
  await expect(state(grace)).toContainText("Stopped");
  await expect(windows(grace).getByRole("group")).toHaveCount(0);
  await expect(grace.locator(".ch-secretary-review")).toHaveCount(0);

  await ask("let Codex look at it again");
  const second = await mac.take();
  await second.say({ type: "done", state: "failed", error: "Your plan's limit is reached." });
  await expect(state(grace)).toContainText("Failed");
  await expect(state(grace)).toContainText("Your plan's limit is reached.");

  // A program that is not there says so where it was asked.
  await mac.seen({ leaving: true });
  await ask("let Codex try once more");
  await expect(state(grace)).toContainText("Could not start");
  await expect(state(grace)).toContainText("Mac mini is offline. Open Open Workspace there and try again.");
  await expect(windows(grace).last().getByRole("button")).toHaveCount(0);
  await expect(windows(grace)).toHaveCount(3);
  // It is there again after the conversation is opened anew, on a phone as well.
  await grace.setViewportSize({ width: 390, height: 844 });
  await grace.reload();
  await expect(windows(grace)).toHaveCount(3);
  for (const each of await windows(grace).all())
    expect(await each.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  await expect(windows(ada)).toHaveCount(0);
  await grace.setViewportSize({ width: 1440, height: 900 });
});
