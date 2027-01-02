import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { createInterface } from "node:readline";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { api, call, closeAccounts, prepareAccounts, visit, workIn } from "./support/accounts";
import { expectContrast } from "./support/contrast";
import { fullscreenIcon } from "./support/fullscreen";

/*
 * Web Mail's folders, labels and drafts (E2's second part; MAIL-023), against the native mail stand-in of tests/support,
 * started here as a process of its own and connected as the local test by the organization's settings, then set off
 * again: new mail appears in an open inbox without reloading, with the inbox's unread count; a label is made from a
 * conversation's Labels menu and found in the navigation; a conversation is archived, deleted to the Trash and moved
 * back to the inbox; a draft is saved while it is written, found in Drafts, opened again and sent. Each capability is
 * also tested through HTTP and MCP in apps/api/src/mail-folders.test.ts.
 */

const SECRET = "mail-folders-spec-secret";
const ALICE = "alice@openworkspace.test",
  BOB = "bob@openworkspace.test";
let standIn: ChildProcess | undefined;
test.afterEach(() => {
  standIn?.kill();
  standIn = undefined;
});

async function startStandIn() {
  const child = spawn(process.execPath, ["tests/support/native-mail-server.mjs"], {
    env: { ...process.env, PORT: "0", NATIVE_MAIL_SEED: "1", NATIVE_MAIL_SECRET: SECRET },
    stdio: ["ignore", "pipe", "inherit"],
  });
  const line = await new Promise<string>((resolve) => createInterface({ input: child.stdout! }).once("line", resolve));
  standIn = child;
  return /(http:\/\/\S+)/.exec(line)![1];
}
async function setting(page: Page, key: string, value?: unknown) {
  const settings = await call<{ key: string; own?: { version: number } }[]>(page, "admin.setting.list", {
    scope: "organization",
  });
  await call(page, "admin.setting.change", {
    key,
    value,
    expectedVersion: settings.find((entry) => entry.key === key)?.own?.version ?? 0,
  });
}

async function clearSettings(page: Page) {
  for (const key of ["mail.native.mode", "mail.native.url", "mail.native.secret"]) {
    await setting(page, key).catch(() => undefined);
  }
}

test("Inbox and Sent reuse their first pages while another folder is loading (MAIL-023, MAIL-090)", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser);
  const [page] = accounts;
  const release = Promise.withResolvers<void>();
  const recheck = Promise.withResolvers<void>();
  const restart = Promise.withResolvers<void>();
  const access = Promise.withResolvers<void>();
  let inFixtureOrganization = false;
  try {
    const organization = await call<{ id: string }>(page, "organization.organization.create", {
      name: "Mail folder navigation",
    });
    await workIn(page, organization.id);
    inFixtureOrganization = true;
    await setting(page, "mail.native.mode", "test");
    await setting(page, "mail.native.url", await startStandIn());
    await setting(page, "mail.native.secret", SECRET);
    await call(page, "mail.message.send", { mailbox: BOB, to: [ALICE], subject: "Incoming", text: "First" });
    await call(page, "mail.message.send", { mailbox: ALICE, to: [BOB], subject: "Outgoing", text: "Second" });

    const searches: string[] = [];
    const search = api("capabilities/mail.message.search");
    const start = Date.now();
    let holdInbox = false;
    await page.clock.setFixedTime(start);
    await page.route(search, async (route) => {
      const { folder } = route.request().postDataJSON();
      searches.push(folder);
      if (folder === "inbox" && holdInbox) await recheck.promise;
      if (folder === "sent") await release.promise;
      await route.continue();
    });
    await visit(page, `?pack=slack#/mail/${encodeURIComponent(ALICE)}/inbox`);
    const folders = page.getByRole("navigation", { name: "Mail folders" });
    const inbox = folders.getByRole("link", { name: /Inbox/ });
    const sent = folders.getByRole("link", { name: "Sent" });
    const messages = page.getByRole("list", { name: "Messages" });
    await expect(messages).toContainText("Incoming");
    expect(searches).toEqual(["inbox"]);
    const startup = await page.evaluate(() =>
      performance.getEntriesByType("resource").map((entry) => new URL(entry.name).pathname),
    );
    expect(startup.some((file) => /\/(Composer|AttachmentPreview|AddMailbox)-[\w-]+\.js$/.test(file))).toBe(false);
    await sent.click();
    await expect(page.getByRole("main").getByRole("progressbar")).toBeVisible();
    await expect(messages).toHaveCount(0);
    await inbox.click();
    await expect(messages).toContainText("Incoming");
    await sent.click();
    await expect(sent).toHaveAttribute("aria-current", "page");
    release.resolve();
    await expect(messages).toContainText("Outgoing");
    await inbox.click();
    await expect(messages).toContainText("Incoming");
    await sent.click();
    await expect(messages).toContainText("Outgoing");
    await sent.click();
    expect(searches).toEqual(["inbox", "sent"]);

    // An expired page stays visible throughout its recheck.
    holdInbox = true;
    await page.clock.setFixedTime(start + 15_000);
    const checking = page.waitForRequest(search);
    await inbox.click();
    expect((await checking).postDataJSON().folder).toBe("inbox");
    await expect(messages).toContainText("Incoming");
    const checked = page.waitForResponse(search);
    recheck.resolve();
    await checked;

    const refreshed = page.waitForResponse(search);
    await page.getByRole("button", { name: "Refresh", exact: true }).click();
    await refreshed;
    expect(searches).toEqual(["inbox", "sent", "inbox", "inbox"]);

    // The workspace catalog and setup hints can take longer than restoring the local inbox.
    const files = api("files");
    const status = api("capabilities/mail.status.get");
    const boxes = api("capabilities/mail.mailbox.list");
    let checks = 0;
    await page.route(boxes, async (route) => {
      checks++;
      await access.promise;
      await route.continue();
    });
    for (const url of [files, status]) {
      await page.route(url, async (route) => {
        await restart.promise;
        await route.continue();
      });
    }
    // Only a persisted page can show up in a new document before its first search response.
    await page.route(search, async (route) => {
      await restart.promise;
      await route.continue();
    });
    const restoring = page.waitForRequest(search);
    const checkingAccess = page.waitForRequest(boxes);
    await page.reload({ waitUntil: "domcontentloaded" });
    await checkingAccess;
    await expect(messages).toHaveCount(0);
    access.resolve();
    expect((await restoring).postDataJSON().knownVersions).toHaveLength(1);
    await expect(messages).toContainText("Incoming");
    await expect(messages).not.toContainText("Outgoing");
    expect(checks).toBe(1);
    const restored = page.waitForResponse(search);
    restart.resolve();
    expect(await (await restored).json()).toMatchObject({ total: 1, messages: [] });
    await expect(messages).toContainText("Incoming");
  } finally {
    access.resolve();
    release.resolve();
    recheck.resolve();
    restart.resolve();
    if (inFixtureOrganization) await clearSettings(page);
    await closeAccounts(accounts);
  }
});

async function checkSelectedMail(page: Page) {
  for (const pack of ["google", "slack"]) {
    await page.setViewportSize({ width: 1440, height: 900 });
    await visit(page, `?pack=${pack}#/mail`);
    await page.getByRole("checkbox", { name: "Select Quarterly numbers" }).check();
    const row = page.getByRole("listitem").filter({ hasText: "Quarterly numbers" });
    for (const theme of ["light", "dark"]) {
      await page.evaluate((value) => {
        document.documentElement.dataset.theme = value;
      }, theme);
      await row.getByRole("link").hover();
      await expectContrast(row.locator(".ml-row-preview"));
      const sender = row.locator(".ml-row-who .pc-trigger");
      await sender.hover();
      await expectContrast(sender);
      for (const button of [row.getByRole("button", { name: "summary.txt" }), row.locator(".ml-file-more")]) {
        await button.hover();
        await expectContrast(button);
      }
      await page.getByRole("button", { name: `Mailbox: ${ALICE}` }).click();
      const current = page.getByRole("menuitemradio", { checked: true });
      await current.hover();
      await expectContrast(current.getByText(ALICE, { exact: true }));
      await page.keyboard.press("Escape");
    }
    await page.getByRole("link", { name: /Drafts/ }).click();
    await page.getByRole("checkbox", { name: "Select Budget plan" }).check();
    await page.setViewportSize({ width: 390, height: 844 });
    const draft = page.getByRole("link", { name: /Budget plan/ });
    await draft.hover();
    await expectContrast(draft.locator(".ml-draft-mark"));
    await expectContrast(draft.locator("time"));
  }
}

test("new mail appears as it arrives, labels, Archive, Delete and Move to Inbox, and a draft kept in Drafts (MAIL-023)", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [hedy, ada, grace] = accounts;
  let inFixtureOrganization = false;
  const createdBindings: { user: string; address: string }[] = [];
  try {
    const organization = await call<{ id: string }>(hedy, "organization.organization.create", {
      name: "Mail folder acceptance",
    });
    await workIn(hedy, organization.id);
    inFixtureOrganization = true;
    for (const [page, email] of [
      [ada, "ada@example.com"],
      [grace, "grace@example.com"],
    ] as const) {
      const invitation = await call<{ id: string }>(hedy, "organization.invitation.create", { email, role: "member" });
      expect((await page.request.post(api("invitations/" + invitation.id))).ok()).toBe(true);
      await workIn(page, organization.id);
    }
    const address = await startStandIn();
    await setting(hedy, "mail.native.mode", "test");
    await setting(hedy, "mail.native.url", address);
    await setting(hedy, "mail.native.secret", SECRET);
    const members = await call<{ userId: string; name: string }[]>(hedy, "organization.member.list");
    const idOf = (name: string) => members.find((member) => member.name === name)!.userId;
    for (const binding of [
      { user: idOf("Ada Lovelace"), address: ALICE },
      { user: idOf("Grace Hopper"), address: BOB },
    ]) {
      await call(hedy, "mail.admin.binding.set", { ...binding, bound: true });
      createdBindings.push(binding);
    }

    // A newly bound personal mailbox receives its first-day welcome. Archive only that message before testing an empty Inbox.
    const inbox = () =>
      call<{ messages: { id: string; subject: string; from: string }[] }>(ada, "mail.message.search", {
        mailbox: ALICE,
        folder: "inbox",
      });
    await expect.poll(async () => (await inbox()).messages.length, { timeout: 60_000 }).toBeGreaterThan(0);
    const { messages } = await inbox();
    expect(messages).toEqual([
      expect.objectContaining({ from: "postmaster@openworkspace.test", subject: "Welcome to your Open Workspace" }),
    ]);
    await call(ada, "mail.message.move", { mailbox: ALICE, messages: [messages[0].id], to: "archive" });

    // Ada's inbox is open and empty; Grace writes to her, and the message appears without a reload.
    // Keep the initial Inbox live, then withhold its optional notification for the user's own Delete.
    let holdMail = false;
    let sawTrash = false;
    const labelRemoved = Promise.withResolvers<void>();
    await ada.routeWebSocket(/\/workspace-api\/live$/, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((frame) => {
        const { event } = JSON.parse(String(frame));
        if (holdMail && event?.type.startsWith("mail.")) {
          if (event.type === "mail.message.moved" && event.data.to === "trash") sawTrash = true;
          return;
        }
        socket.send(frame);
        if (event?.type === "mail.label.changed" && event.data.state === "deleted") labelRemoved.resolve();
      });
    });
    await visit(ada, "#/mail");
    await expect(ada.getByRole("button", { name: `Mailbox: ${ALICE}` })).toBeVisible();
    const folders = ada.getByRole("navigation", { name: "Mail folders" });
    await expect(ada.getByText("Your inbox is empty.")).toBeVisible();
    await call(grace, "mail.message.send", {
      mailbox: BOB,
      to: [ALICE],
      subject: "Quarterly numbers",
      text: "The numbers are in.",
      attachments: ["summary.txt", "sales.txt", "expenses.txt"].map((name) => ({
        name,
        type: "text/plain",
        content: Buffer.from("123").toString("base64"),
      })),
    });
    const list = ada.getByRole("list", { name: "Messages" });
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible({ timeout: 45_000 });
    const row = list.getByRole("listitem").filter({ hasText: "Quarterly numbers" });
    const expectWeight = async (weight: string) => {
      for (const part of [".ml-row-who .pc-trigger", ".ml-row-subject", ".ml-row-when"]) {
        await expect(row.locator(part)).toHaveCSS("font-weight", weight);
      }
      await expect(row.locator(".ml-row-preview")).toHaveCSS("font-weight", "400");
    };
    await expectWeight("700");
    await expect(folders.getByRole("link", { name: /Inbox/ })).toContainText("1");
    await expect(folders.getByLabel("1 unread")).toBeVisible();

    await list.getByRole("button", { name: "Star message" }).click();
    await expect(list.getByRole("button", { name: "Remove star" })).toHaveAttribute("aria-pressed", "true");
    await expect(folders.getByLabel("1 unread")).toBeVisible();

    // A label made from the conversation's Labels menu is put on it and listed in the navigation.
    const conversation = await list.getByRole("link", { name: /Quarterly numbers/ }).getAttribute("href");
    expect(conversation).toBeTruthy();
    // A denied mailbox must not leave its error on an authorized, directly opened conversation.
    await ada.evaluate((mailbox) => {
      location.hash = "#/mail/" + encodeURIComponent(mailbox) + "/inbox";
    }, BOB);
    await expect(ada.getByRole("alert")).toBeVisible();
    await ada.evaluate((route) => {
      location.hash = route;
    }, conversation!);
    await expect(ada.getByRole("heading", { name: "Quarterly numbers", level: 2 })).toBeVisible();
    await ada.getByRole("button", { name: "Remove star" }).click();
    await expect(ada.getByRole("button", { name: "Star message" })).toHaveAttribute("aria-pressed", "false");
    await ada.reload();
    await expect(ada.getByRole("button", { name: "Star message" })).toHaveAttribute("aria-pressed", "false");
    await ada.getByRole("button", { name: "Show search options" }).click();
    const options = ada.getByRole("dialog", { name: "Show search options" });
    await expect(options).toBeInViewport({ ratio: 1 });
    expect((await options.getByLabel("Date after").boundingBox())!.width).toBeGreaterThanOrEqual(150);
    const mailboxButton = ada.getByRole("button", { name: `Mailbox: ${ALICE}` });
    await mailboxButton.click();
    await expect(options).toBeHidden();
    await mailboxButton.click();
    await ada.getByRole("button", { name: "Labels" }).click();
    await ada.getByRole("menu", { name: "Label as:" }).getByRole("menuitem", { name: "Create new label" }).click();
    const naming = ada.getByRole("dialog", { name: "New label" });
    await expect(naming.getByRole("textbox")).toBeFocused();
    await ada.keyboard.press("Escape");
    await expect(naming).toBeHidden();
    const labelsButton = ada.getByRole("button", { name: "Labels" });
    await expect(labelsButton).toBeFocused();
    await labelsButton.click();
    await ada.getByRole("menuitem", { name: "Create new label" }).click();
    await naming.getByLabel("Please enter a new label name:").fill("Finance");
    await naming.getByRole("button", { name: "Create" }).click();
    await expect(naming).toHaveCount(0);
    const labels = folders.getByRole("region", { name: "Labels" });
    await expect(labels.getByRole("link", { name: /Finance/ })).toBeVisible();
    await ada.getByRole("button", { name: "Labels" }).click();
    await expect(ada.getByRole("menuitemcheckbox", { name: "Finance" })).toHaveAttribute("aria-checked", "true");
    await ada.keyboard.press("Escape");
    await labels.getByRole("link", { name: /Finance/ }).click();
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible();
    await expectWeight("400");

    // Archive takes it out of the inbox and keeps it in All Mail.
    await list.getByRole("link", { name: /Quarterly numbers/ }).click();
    await ada.getByRole("button", { name: "Archive" }).click();
    await expect(ada.getByRole("status").filter({ hasText: "Conversation archived." })).toBeVisible();
    await folders.getByRole("link", { name: /Inbox/ }).click();
    await expect(ada.getByText("Your inbox is empty.")).toBeVisible();
    await folders.getByRole("link", { name: "All Mail" }).click();
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible();

    // Delete puts it in the Trash, from which Move to Inbox brings it back.
    await list.getByRole("link", { name: /Quarterly numbers/ }).click();
    holdMail = true;
    await ada.getByRole("button", { name: "Delete" }).click();
    await expect(ada.getByRole("status").filter({ hasText: "Conversation moved to Trash." })).toBeVisible();
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toHaveCount(0, { timeout: 20_000 });
    await expect.poll(() => sawTrash).toBe(true);
    holdMail = false;
    await folders.getByRole("link", { name: "Trash" }).click();
    await list.getByRole("link", { name: /Quarterly numbers/ }).click();

    // Open the Inbox while Restore is pending. Its response should refresh the folder the reader chose.
    const pending = Promise.withResolvers<void>(),
      resume = Promise.withResolvers<void>();
    await ada.route(
      "**/workspace-api/capabilities/mail.message.move",
      async (route) => {
        pending.resolve();
        await resume.promise;
        await route.continue();
      },
      { times: 1 },
    );
    holdMail = true;
    try {
      await ada.getByRole("button", { name: "Move to Inbox" }).click();
      await pending.promise;
      await folders.getByRole("link", { name: /Inbox/ }).click();
      await expect(ada.getByText("Your inbox is empty.")).toBeVisible();
    } finally {
      resume.resolve();
    }
    await expect(ada.getByRole("status").filter({ hasText: "Conversation moved to Inbox." })).toBeVisible();
    await expect(folders.getByRole("link", { name: /Inbox/ })).toHaveAttribute("aria-current", "page");
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible();
    holdMail = false;

    // A draft is saved while it is written, supports rich formatting, separate Cc/Bcc, floating/full-screen layout,
    // is in Drafts after Save & close, opens again and leaves Drafts immediately on Send.
    await ada.getByRole("button", { name: "Compose" }).click();
    const composer = ada.getByRole("dialog", { name: "New Message" });
    const defaultBox = (await composer.boundingBox())!;
    expect(defaultBox.height).toBeGreaterThanOrEqual(520);
    expect(defaultBox.y + defaultBox.height).toBeLessThan(900);
    const fullscreen = composer.getByRole("button", { name: "Full screen" });
    const enterIcon = await fullscreenIcon(fullscreen);
    await fullscreen.click();
    const expandedBox = (await composer.boundingBox())!;
    expect(expandedBox.width).toBeGreaterThan(defaultBox.width + 200);
    const restore = composer.getByRole("button", { name: "Exit full screen" });
    expect(await fullscreenIcon(restore)).not.toBe(enterIcon);
    await restore.click();
    await expect.poll(async () => (await composer.boundingBox())!.width).toBeLessThanOrEqual(610);

    // Cc and Bcc open independently.
    await composer.getByRole("button", { name: "Cc", exact: true }).click();
    await expect(composer.getByRole("textbox", { name: "Cc", exact: true })).toBeVisible();
    await expect(composer.getByRole("textbox", { name: "Bcc", exact: true })).toHaveCount(0);
    await composer.getByRole("button", { name: "Bcc", exact: true }).click();
    await expect(composer.getByRole("textbox", { name: "Bcc", exact: true })).toBeVisible();

    // External recipients on the local test domain surface a non-blocking explanation before sending.
    await composer.getByRole("textbox", { name: "To", exact: true }).fill("outside@example.com");
    await expect(composer.getByRole("note")).toContainText("openworkspace.test");
    await composer.getByRole("textbox", { name: "To", exact: true }).fill(BOB);
    await expect(composer.getByRole("note")).toHaveCount(0);

    await composer.getByPlaceholder("Subject").fill("Budget plan");
    const written = ada.getByRole("dialog", { name: "Budget plan" });

    // Aa starts unselected. Collapsing the toolbar keeps the formatted message editable.
    const formatToggle = written.getByRole("button", { name: "Formatting options" });
    const formatBar = written.getByRole("toolbar", { name: "Formatting options" });
    await expect(formatToggle).toHaveAttribute("aria-pressed", "false");
    await expect(formatBar).toHaveCount(0);
    await formatToggle.click();
    await expect(formatToggle).toHaveAttribute("aria-pressed", "true");
    await expect(formatBar).toBeVisible();

    const bodyInput = written.getByRole("textbox", { name: "Message", exact: true });
    await bodyInput.fill("A first outline.");
    await bodyInput.press("ControlOrMeta+a");
    await formatBar.getByRole("button", { name: "Bold" }).click();
    await formatToggle.click();
    await expect(formatToggle).toHaveAttribute("aria-pressed", "false");
    await expect(formatBar).toHaveCount(0);
    await written.getByRole("button", { name: "Insert link" }).click();
    const linkDialog = written.getByRole("dialog", { name: "Insert link" });
    await expect(linkDialog.getByLabel("Web or email address")).toBeFocused();
    await linkDialog.getByLabel("Text to display").fill("Spec");
    await linkDialog.getByLabel("Web or email address").fill("https://example.com");
    await expect(linkDialog.getByLabel("Text to display")).toHaveValue("Spec");
    await ada.mouse.click(8, 8);
    await expect(linkDialog.getByLabel("Text to display")).toHaveValue("Spec");
    await expect(linkDialog.getByLabel("Web or email address")).toHaveValue("https://example.com");
    await linkDialog.getByRole("button", { name: "Apply" }).click();
    await expect(written.getByRole("status").filter({ hasText: "Draft saved" })).toBeVisible({ timeout: 15_000 });
    await written.getByRole("button", { name: "Save & close" }).click();
    await expect(folders.getByRole("link", { name: /Drafts/ })).toContainText("1");
    const preview = await browser.newPage({ storageState: await ada.context().storageState() });
    try {
      await checkSelectedMail(preview);
    } finally {
      await preview.close();
    }
    await folders.getByRole("link", { name: /Drafts/ }).click();
    await list.getByRole("link", { name: /Budget plan/ }).click();
    const reopened = ada.getByRole("dialog", { name: "Budget plan" });
    await expect(reopened.getByRole("button", { name: "Formatting options" })).toHaveAttribute("aria-pressed", "false");
    await expect(
      reopened.getByRole("textbox", { name: "Message", exact: true }).getByRole("link", { name: "Spec" }),
    ).toHaveAttribute("href", "https://example.com/");
    await expect(reopened.getByRole("textbox", { name: "To", exact: true })).toHaveValue(BOB);
    await reopened.getByRole("button", { name: "Send", exact: true }).click();
    await expect(ada.getByRole("status").filter({ hasText: "Message sent." })).toBeVisible();
    // Draft disappears immediately from Drafts and its sidebar badge during the Undo Send window.
    await expect(ada.getByText("You don't have any saved drafts.")).toBeVisible({ timeout: 5_000 });
    await expect(folders.getByRole("link", { name: /Drafts/ })).not.toContainText("1");
    await expect
      .poll(
        async () => {
          const arrived = await call<{ messages: { id: string; subject: string }[] }>(grace, "mail.message.search", {
            mailbox: BOB,
          });
          return arrived.messages.find((message) => message.subject === "Budget plan")?.id;
        },
        { timeout: 35_000 },
      )
      .toBeTruthy();
    const arrived = await call<{ messages: { id: string; subject: string }[] }>(grace, "mail.message.search", {
      mailbox: BOB,
    });
    const receivedId = arrived.messages.find((message) => message.subject === "Budget plan")!.id;
    const receivedThread = await call<{ messages: { id: string; html?: string }[] }>(grace, "mail.thread.get", {
      mailbox: BOB,
      message: receivedId,
    });
    expect(receivedThread.messages[0].html ?? "").toContain("https://example.com");

    // A new draft receives a sheet before the formatting toolbar has ever opened.
    await ada.bringToFront();
    await ada.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin: new URL(ada.url()).origin });
    await ada.getByRole("button", { name: "Compose" }).click();
    await ada.evaluate(async () => {
      const html =
        '<table><tbody><tr><td>Plan</td><td><br></td><td><b>Ready</b><span hidden>x</span><span style="display:none">secret</span></td></tr></tbody></table>';
      await navigator.clipboard.write([
        new ClipboardItem({
          "text/plain": new Blob(["Plan\t\tReady"], { type: "text/plain" }),
          "text/html": new Blob([html], { type: "text/html" }),
        }),
      ]);
    });
    const body = composer.getByRole("textbox", { name: "Message", exact: true });
    await body.press("ControlOrMeta+v");
    await expect(body.locator("td")).toHaveText(["Plan", "", "Ready"]);
    await expect(body.locator("b, strong")).toHaveText("Ready");
    await body.press("ControlOrMeta+a");
    await body.press("Backspace");
    await body.fill("Old heading");
    await body.press("ControlOrMeta+a");
    await ada.evaluate(() => document.execCommand("formatBlock", false, "h1"));
    await expect(body.locator("h1")).toHaveText("Old heading");
    await body.press("ControlOrMeta+a");
    await body.press("ControlOrMeta+v");
    await expect(body.locator("td")).toHaveText(["Plan", "", "Ready"]);
    await expect(body.locator("h1")).toHaveCount(0);
    await body.press("ControlOrMeta+a");
    await body.fill("");
    await body.press("ControlOrMeta+b");
    await body.pressSequentially("Today");
    await body.press("ControlOrMeta+b");
    await body.press("Enter");
    await body.pressSequentially("Next");
    await body.press("ControlOrMeta+a");
    await body.press("ControlOrMeta+c");
    const copied = await ada.evaluate(async () => {
      const [item] = await navigator.clipboard.read();
      return {
        text: await (await item.getType("text/plain")).text(),
        html: await (await item.getType("text/html")).text(),
      };
    });
    expect(copied.text.replaceAll("\r\n", "\n")).toBe("Today\nNext");
    expect(copied.html).toContain("</div><div>Next");
    await composer.getByRole("button", { name: "Save & close" }).click();
    await expect(composer).toHaveCount(0);

    // A label removed from the navigation leaves its conversation in the mailbox.
    await ada.clock.install();
    await ada.clock.pauseAt(new Date(Date.now() + 60_000));
    ada.once("dialog", (dialog) => void dialog.accept());
    await labels.getByRole("link", { name: /Finance/ }).hover();
    await labels.getByRole("button", { name: "Remove label Finance" }).click();
    await expect(labels.getByRole("link", { name: /Finance/ })).toHaveCount(0);
    await labelRemoved.promise;
    await folders.getByRole("link", { name: /Inbox/ }).click();
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible();
    // The refresh queued from Drafts must issue its eventual read against the currently visible Inbox.
    const refreshed = ada.waitForRequest((request) => request.url().endsWith("/capabilities/mail.message.search"));
    await ada.clock.runFor(1_000);
    expect((await refreshed).postDataJSON()).toMatchObject({ folder: "inbox" });
    await expect(list.getByRole("link", { name: /Quarterly numbers/ })).toBeVisible();

    // On a phone's width the navigation with its labels stays inside the page.
    await ada.setViewportSize({ width: 390, height: 844 });
    expect(await ada.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await ada.setViewportSize({ width: 1440, height: 900 });
  } finally {
    for (const binding of createdBindings) {
      await call(hedy, "mail.admin.binding.set", { ...binding, bound: false }).catch(() => undefined);
    }
    if (inFixtureOrganization) await clearSettings(hedy);
    await closeAccounts(accounts);
  }
});
