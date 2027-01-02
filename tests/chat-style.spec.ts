import type { ChatMessage, ConversationView } from "@open-workspace/chat-contracts";
import type { Department } from "@open-workspace/core/departments";
import { expect, test } from "@playwright/test";
import type { Browser, Locator, Page } from "@playwright/test";
import { messageStylePresets } from "../modules/chat/contracts/message-style.ts";
import type {
  MessageStyle,
  MessageStylePolicyView,
  MessageStyleView,
} from "../modules/chat/contracts/message-style.ts";
import {
  call,
  closeAccounts,
  prepareAccounts,
  sessionUserId,
  setAccountLanguage,
  visit,
  workTogetherInNewOrganization,
} from "./support/accounts";
import { expectContrast } from "./support/contrast";

/*
 * How messages look (CHAT-175; docs/ui/chat.md, "Message style"): the presets as they are drawn, the panel in Chat's
 * settings, personal settings and Admin, and who may set what. The rules of the server are in apps/api/src/chat-style.test.ts.
 */

const message = (page: Page, text: string) => page.getByRole("log").getByRole("article").filter({ hasText: text });
const bubble = (page: Page, text: string) => message(page, text).locator("[data-message-content]");
const menuOf = (page: Page, text: string) => message(page, text).getByRole("toolbar");
const box = async (locator: Locator) => (await locator.boundingBox())!;
/** Where the words of an element stand, whatever box they are in. */
const words = (locator: Locator) =>
  locator.evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    const { x, y, width, height } = range.getBoundingClientRect();
    return { x, y, width, height };
  });
const nowhere = (page: Page) => page.mouse.move(2, 2);
const panel = (page: Page) => page.getByTestId("chat-style");
const choice = (scope: Locator, group: string, value: string | RegExp) =>
  scope.getByRole("radiogroup", { name: group, exact: true }).getByRole("radio", { name: value });

/** What the page shows messages in now, as the stylesheet reads it. */
const expectStyle = async (page: Page, style: Partial<MessageStyle>) => {
  for (const [field, value] of Object.entries(style))
    await expect(page.locator(".ch-content").first()).toHaveAttribute(`data-${field}`, value);
};

/** A token as the browser computes it. */
const token = (page: Page, name: string) =>
  page
    .locator(".ch-content")
    .first()
    .evaluate((host, name) => {
      const probe = host.appendChild(document.createElement("i"));
      probe.style.background = `var(${name})`;
      const color = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return color;
    }, name);

/** The place of every message and what it holds, to see that pointing at one moves nothing. */
const places = (page: Page) =>
  page
    .getByRole("log")
    .first()
    .evaluate((log) =>
      [...log.querySelectorAll("article, article [data-message-content], .ch-name, .ch-gutter > *, .ch-receipt")].map(
        (element) => {
          const { x, y, width, height } = element.getBoundingClientRect();
          return [x, y, width, height].map(Math.round).join();
        },
      ),
    );

const inSettings = async (page: Page) => {
  await page.getByRole("button", { name: "Chat settings" }).click();
  const dialog = page.getByRole("dialog", { name: "Chat settings" });
  await dialog.getByRole("tab", { name: "Message style" }).click();
  await expect(panel(page)).toBeVisible();
  return dialog;
};

test.describe("CHAT-175: the message style", () => {
  let accounts: Page[];
  let hedy: Page, ada: Page, grace: Page;
  let group: ConversationView, direct: ConversationView;
  let graceId: string;

  test.beforeAll(async ({ browser }) => {
    accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
    [hedy, ada, grace] = accounts;
    await workTogetherInNewOrganization(hedy, [ada, grace], `Message style ${Date.now()}`);
    graceId = await sessionUserId(grace);
    group = await call(ada, "chat.conversation.create", {
      kind: "group",
      people: [graceId, await sessionUserId(hedy)],
    });
    direct = await call(ada, "chat.conversation.create", { kind: "direct", people: [graceId] });
    for (const { id } of [group, direct]) {
      const say = (page: Page, text: string) =>
        call<ChatMessage>(page, "chat.message.send", { conversation: id, text });
      await say(grace, "The plan is ready.");
      await say(grace, "Could you check page three?");
      await say(ada, "I will read it now.");
      await say(ada, "Page three is right.");
    }
  });

  test.afterEach(async () => {
    await call(hedy, "chat.style.policy.update", { reset: true });
    await call(hedy, "chat.style.policy.update", { personal: null });
    for (const page of [ada, grace]) await call(page, "chat.style.update", { reset: true });
  });
  test.afterAll(async () => {
    await closeAccounts(accounts ?? []);
  });

  const open = async (page: Page, conversation = group.id) => {
    await visit(page, `#/chat/c/${conversation}`);
    await expect(message(page, "Page three is right.")).toBeVisible();
    await nowhere(page);
  };

  test("each preset draws bubbles, sides, the menu and the times, and pointing moves nothing", async () => {
    await open(ada);
    const [surface, accent, clear] = [
      await token(ada, "--ow-color-surface-tonal"),
      await token(ada, "--ow-color-primary-container"),
      "rgba(0, 0, 0, 0)",
    ];
    const theirs = "Could you check page three?",
      mine = "Page three is right.";

    // Nobody chose: Google's, one's own at the end without a picture.
    await expectStyle(ada, messageStylePresets.google);
    await expect(bubble(ada, theirs)).toHaveCSS("background-color", surface);
    await expect(bubble(ada, mine)).toHaveCSS("background-color", accent);
    let before = await places(ada);
    await bubble(ada, mine).hover();
    await expect(menuOf(ada, mine)).toBeVisible();
    let [content, menu, row] = [
      await box(bubble(ada, mine)),
      await box(menuOf(ada, mine)),
      await box(message(ada, mine)),
    ];
    expect(Math.round(row.x + row.width - content.x - content.width)).toBe(24);
    expect(menu.y).toBeLessThan(content.y);
    expect(menu.y + menu.height).toBeGreaterThan(content.y);
    await bubble(ada, theirs).hover();
    const time = message(ada, theirs).locator(".ch-hover-time");
    await expect(time).toBeVisible();
    // On one line, in front of the bubble and level with its text.
    const [written, beside] = [await words(time), await box(bubble(ada, theirs))];
    expect(written.height).toBeLessThan(21);
    expect(Math.abs(written.y + written.height / 2 - beside.y - 18)).toBeLessThan(2);
    expect(written.x).toBeGreaterThan((await box(message(ada, theirs))).x);
    expect(written.x + written.width).toBeLessThan(beside.x);
    await nowhere(ada);
    expect(await places(ada)).toEqual(before);

    // Slack's: no fills, everyone at the start, one menu place for all rows. The open page follows without a reload.
    await call(ada, "chat.style.update", { preset: "slack" });
    await expectStyle(ada, messageStylePresets.slack);
    for (const text of [theirs, mine]) await expect(bubble(ada, text)).toHaveCSS("background-color", clear);
    expect((await box(bubble(ada, mine))).x).toBe((await box(bubble(ada, theirs))).x);
    await expect(message(ada, "I will read it now.").locator(".ch-gutter .avatar, .ch-gutter img").first()).toHaveCSS(
      "width",
      "36px",
    );
    before = await places(ada);
    row = await box(message(ada, mine));
    // Anywhere on the row, far from its words.
    await ada.mouse.move(row.x + row.width - 60, row.y + row.height / 2);
    await expect(menuOf(ada, mine)).toBeVisible();
    menu = await box(menuOf(ada, mine));
    expect(Math.round(row.x + row.width - menu.x - menu.width)).toBe(12);
    await expect(message(ada, mine).locator(".ch-hover-time")).toBeVisible();
    expect(await places(ada)).toEqual(before);
    row = await box(message(ada, theirs));
    await ada.mouse.move(row.x + row.width - 60, row.y + row.height / 2);
    await expect(menuOf(ada, theirs)).toBeVisible();
    await expect(menuOf(ada, mine)).toBeHidden();
    const other = await box(menuOf(ada, theirs));
    expect(Math.round(other.x + other.width)).toBe(Math.round(menu.x + menu.width));

    // Lark's: bubbles at the start, the menu behind them, one time in the line of the name.
    await nowhere(ada);
    await call(ada, "chat.style.update", { preset: "lark" });
    await expectStyle(ada, messageStylePresets.lark);
    await expect(bubble(ada, theirs)).toHaveCSS("background-color", surface);
    await expect(bubble(ada, mine)).toHaveCSS("background-color", accent);
    expect((await box(bubble(ada, mine))).x).toBe((await box(bubble(ada, theirs))).x);
    const first = message(ada, "The plan is ready.");
    const shown = first.locator(".ch-row-time");
    await expect(first.locator(".ch-name")).toHaveText("Grace Hopper");
    await expect(shown).toHaveText("");
    before = await places(ada);
    await bubble(ada, theirs).hover();
    await expect(menuOf(ada, theirs)).toBeVisible();
    // The time of the second message stands after the name over the first.
    await expect(shown).toHaveText(/\d/);
    expect(await places(ada)).toEqual(before);
    [content, menu] = [await box(bubble(ada, theirs)), await box(menuOf(ada, theirs))];
    expect(Math.round(menu.x - content.x - content.width)).toBe(8);
    expect(Math.round(menu.y + menu.height)).toBe(Math.round(content.y + content.height));
    // The way from the bubble to the menu does not close it.
    await ada.mouse.move(menu.x - 4, menu.y + menu.height / 2);
    await ada.mouse.move(menu.x + 12, menu.y + menu.height / 2, { steps: 4 });
    await expect(menuOf(ada, theirs)).toBeVisible();
    // The picture stands level with the first bubble.
    const picture = await box(first.locator(".ch-gutter .avatar, .ch-gutter img").first());
    expect(Math.abs(picture.y - (await box(bubble(ada, "The plan is ready."))).y)).toBeLessThanOrEqual(3);

    // Between two people there is no name. The time has its place.
    await open(ada, direct.id);
    await expect(message(ada, "The plan is ready.").locator(".ch-name")).toHaveCount(0);
    before = await places(ada);
    await bubble(ada, "The plan is ready.").hover();
    await expect(message(ada, "The plan is ready.").locator(".ch-row-time")).toHaveText(/\d/);
    expect(await places(ada)).toEqual(before);
    await expect(message(ada, "The plan is ready.")).toHaveAccessibleName(/^Message from Grace Hopper.*\d/);
  });

  test("a gray bubble is told from the ground in Slack's dark theme, and the text on it is read", async ({
    browser,
  }) => {
    const context = await browser.newContext({ storageState: await ada.context().storageState(), colorScheme: "dark" });
    try {
      const dark = await context.newPage();
      await visit(dark, `?pack=slack#/chat/c/${group.id}`);
      const gray = bubble(dark, "Could you check page three?");
      await expect(gray).toBeVisible();
      await expect(dark.locator("html")).toHaveAttribute("data-theme", "dark");
      await expect(gray).toHaveCSS("background-color", await token(dark, "--ow-color-surface-container-highest"));
      await expectContrast(gray);
    } finally {
      await context.close();
    }
  });

  test("a narrow column, a finger and a language from right to left keep every style usable", async ({ browser }) => {
    await call(ada, "chat.style.update", { preset: "lark" });
    await open(ada);
    // In the thread's column there is no room beside a bubble: its menu stands above.
    await bubble(ada, "Could you check page three?").hover();
    await menuOf(ada, "Could you check page three?").getByRole("button", { name: "Reply in thread" }).click();
    const thread = ada.getByRole("complementary", { name: "Thread" }).or(ada.locator(".ch-thread")).first();
    const inThread = thread.getByRole("article").filter({ hasText: "Could you check page three?" });
    await inThread.locator("[data-message-content]").hover();
    await expect(inThread.getByRole("toolbar")).toBeVisible();
    expect((await box(inThread.getByRole("toolbar"))).y).toBeLessThan(
      (await box(inThread.locator("[data-message-content]"))).y,
    );

    // A finger holds a message: the sheet opens with its time, and no menu for a pointer.
    const context = await browser.newContext({
      storageState: await ada.context().storageState(),
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
    });
    try {
      const phone = await context.newPage();
      await visit(phone, `#/chat/c/${group.id}`);
      const held = message(phone, "Could you check page three?");
      await expect(held).toBeVisible();
      const place = await box(held.locator("[data-message-content]"));
      const touch = {
        pointerId: 1,
        pointerType: "touch",
        isPrimary: true,
        bubbles: true,
        clientX: place.x + 20,
        clientY: place.y + 10,
      };
      await held.locator("[data-message-content]").dispatchEvent("pointerdown", touch);
      await expect(phone.getByTestId("chat-message-sheet")).toBeVisible();
      await expect(message(phone, "The plan is ready.").locator(".ch-row-time")).toHaveText(/\d/);
      await expect(held.locator(".ch-actions")).toBeHidden();
    } finally {
      await context.close();
    }

    // Read from right to left, everyone's messages start at the right.
    await setAccountLanguage(ada, "ar-SA");
    try {
      await visit(ada, `#/chat/c/${group.id}`);
      await expect(ada.locator("html")).toHaveAttribute("dir", "rtl");
      await expect(message(ada, "Page three is right.")).toBeVisible();
      await expectStyle(ada, messageStylePresets.lark);
      await ada.waitForLoadState("networkidle");
      const [content, row] = [
        await box(bubble(ada, "Page three is right.")),
        await box(message(ada, "Page three is right.")),
      ];
      expect(row.x + row.width - content.x - content.width).toBeLessThan(120);
      await bubble(ada, "Page three is right.").hover();
      await expect(menuOf(ada, "Page three is right.")).toBeVisible();
      const menu = await box(menuOf(ada, "Page three is right."));
      expect(menu.x + menu.width).toBeLessThan(content.x);
    } finally {
      await setAccountLanguage(ada, "en-US");
    }
  });

  /**
   * Another window of the same person, who is signed in in both. A message that was not read in time puts a notice over
   * the page, and is put away as a person would before going on.
   */
  const another = async (browser: Browser, page: Page) => {
    const state = { storageState: await page.context().storageState(), viewport: page.viewportSize() };
    const opened = await (await browser.newContext(state)).newPage();
    const close = opened.getByTestId("attention-card").locator(".nt-at-card-close").first();
    await opened.addLocatorHandler(close, () => close.click());
    return opened;
  };

  test("a choice holds at once, in Chat's settings, personal settings and every open page", async ({ browser }) => {
    test.setTimeout(60_000);
    await open(ada);
    const second = await another(browser, ada);
    try {
      await visit(second, "#/message-style");
      await expect(second.getByRole("heading", { name: "Message style" })).toBeVisible();
      await expect(
        second
          .getByRole("navigation", { name: "Settings" })
          .or(second.locator(".ac-nav"))
          .first()
          .getByRole("link", { name: "Message style" }),
      ).toHaveAttribute("aria-current", "page");
      await inSettings(ada);
      const [here, there] = [panel(ada), panel(second)];
      for (const at of [here, there]) {
        await expect(choice(at, "Style", /^Google/)).toBeChecked();
        await expect(choice(at, "Style", /^Custom/)).toBeEnabled();
        await expect(at.getByRole("radiogroup")).toHaveCount(1);
        await expect(at).toContainText("Follows the workspace’s interface.");
        await expect(at.getByRole("button", { name: "Use the default style" })).toHaveCount(0);
      }

      // Inspecting the default and returning to it leaves it inherited, even in the other window.
      await choice(here, "Style", /^Custom/).check();
      await expect(here.getByRole("radiogroup")).toHaveCount(6);
      await expect(choice(here, "Your messages", "Right")).toBeChecked();
      await expect(choice(there, "Style", /^Google/)).toBeChecked();
      await choice(here, "Style", /^Google/).check();
      await expect(here.getByRole("radiogroup")).toHaveCount(1);
      expect((await call<MessageStyleView>(ada, "chat.style.get")).chosen).toBe(false);

      await choice(here, "Style", /^Lark/).check();
      await expect(here.getByRole("img", { name: "Preview of a group conversation" })).toHaveAttribute(
        "data-menu",
        "beside",
      );
      await expectStyle(ada, messageStylePresets.lark);
      await expect(choice(there, "Style", /^Lark/)).toBeChecked();
      await expect(there.getByRole("radiogroup")).toHaveCount(1);
      await choice(there, "Style", /^Custom/).check();
      await expect(choice(there, "Message menu", "Next to the bubble")).toBeChecked();
      await expect(there).toContainText("Your own style.");

      // One's own messages move to the right: the menu beside the bubble gives way, and the mix has a name.
      await choice(there, "Your messages", "Right").check();
      await expect(choice(there, "Message menu", "Above the bubble")).toBeChecked();
      await expect(choice(there, "Message menu", "Next to the bubble")).toBeDisabled();
      await expect(there).toContainText("Next to the bubble needs your messages on the left.");
      await expect(choice(there, "Style", /^Custom/)).toBeChecked();
      await expect(choice(here, "Style", /^Custom/)).toBeChecked();
      await expectStyle(ada, { side: "end", menu: "above", names: "compact" });

      // Refused: it goes back and says why.
      await ada.route(
        "**/capabilities/chat.style.update",
        (route) => route.fulfill({ status: 403, json: { code: "forbidden", message: "Not now." } }),
        { times: 1 },
      );
      await choice(here, "Other people’s bubbles", "None").click();
      await expect(here.getByRole("alert")).toBeVisible();
      await expect(choice(here, "Other people’s bubbles", "Gray")).toBeChecked();

      await there.getByRole("button", { name: "Use the default style" }).click();
      for (const at of [here, there]) {
        await expect(choice(at, "Style", /^Google/)).toBeChecked();
        await expect(at.getByRole("radiogroup")).toHaveCount(1);
      }
      await expectStyle(ada, messageStylePresets.google);

      // The next page opens in the style last seen here, before the server answers.
      await call(ada, "chat.style.update", { preset: "slack" });
      await expect(choice(here, "Style", /^Slack/)).toBeChecked();
      await ada.route("**/capabilities/chat.style.get", () => {
        /* never answered */
      });
      await ada.reload();
      await expectStyle(ada, messageStylePresets.slack);
      await ada.unroute("**/capabilities/chat.style.get");
    } finally {
      await second.context().close();
    }
  });

  test("the keyboard reaches every choice, and Chinese names them", async () => {
    await open(ada);
    await ada.getByRole("button", { name: "Chat settings" }).click();
    const dialog = ada.getByRole("dialog", { name: "Chat settings" });
    const media = dialog.getByRole("tab", { name: "Message & Media" });
    await media.focus();
    await ada.keyboard.press("ArrowDown");
    await expect(dialog.getByRole("tab", { name: "Message style" })).toBeFocused();
    await expect(dialog.getByRole("tab", { name: "Message style" })).toHaveAttribute("aria-selected", "true");
    await expect(dialog.getByRole("tabpanel")).toHaveCount(1);
    const at = panel(ada);
    await choice(at, "Style", /^Google/).focus();
    await ada.keyboard.press("ArrowRight");
    await expect(choice(at, "Style", /^Slack/)).toBeChecked();
    await expect(choice(at, "Style", /^Slack/)).toBeFocused();
    await expectStyle(ada, messageStylePresets.slack);
    await expect(at.getByRole("radiogroup")).toHaveCount(1);
    await choice(at, "Style", /^Custom/).press("Space");
    await expect(choice(at, "Style", /^Custom/)).toBeChecked();
    await ada.keyboard.press("Tab");
    await expect(choice(at, "Other people’s bubbles", "None")).toBeFocused();
    await choice(at, "Names and times", "Standard").focus();
    await ada.keyboard.press("ArrowRight");
    await expect(choice(at, "Names and times", "Compact")).toBeChecked();
    expect((await call<MessageStyleView>(ada, "chat.style.get")).style).toEqual({
      ...messageStylePresets.slack,
      names: "compact",
    });
    // The picture is one thing to a screen reader, and no key stops in it.
    await expect(at.getByRole("img", { name: "Preview of a group conversation" }).locator("> *")).toHaveAttribute(
      "inert",
      "",
    );

    await setAccountLanguage(ada, "zh-CN");
    try {
      await visit(ada, "#/message-style");
      await expect(ada.getByRole("heading", { name: "消息样式" })).toBeVisible();
      await expect(choice(panel(ada), "样式", /^自定义/)).toBeChecked();
      await expect(choice(panel(ada), "姓名和时间", "简约")).toBeChecked();
      await expect(panel(ada)).toContainText("你自己的样式。");
      await expect(panel(ada)).not.toContainText(/chat\.style|\b(Gray|None|Left|Above)\b/);
      await choice(panel(ada), "样式", /^飞书/).check();
      await expect(panel(ada).getByRole("radiogroup")).toHaveCount(1);
    } finally {
      await setAccountLanguage(ada, "en-US");
    }
  });

  test("the organization sets a style and whether people choose, a department sets its own", async () => {
    test.setTimeout(120_000);
    const design = await call<Department>(hedy, "organization.department.create", { name: "Design" });
    await call(hedy, "organization.member.departments.set", { userId: graceId, primaryDepartmentId: design.id });
    await call(ada, "chat.style.update", { preset: "slack" });
    await open(ada);
    await visit(hedy, "#/admin/p/chat.settings/style");
    const policy = hedy.getByTestId("chat-style-policy");
    await expect(policy).toContainText("Follows the workspace’s interface.");
    await choice(policy, "Style", /^Lark/).check();
    await expect(policy).toContainText("Set here.");
    await expect
      .poll(async () => (await call<MessageStylePolicyView>(hedy, "chat.style.policy.get")).preset)
      .toBe("lark");
    // Ada chose for herself, so nothing changes for her until people may not.
    await expectStyle(ada, messageStylePresets.slack);
    const people = policy.getByRole("switch", { name: "Let people choose their own style" });
    await expect(people).toBeChecked();
    await people.click();
    await expectStyle(ada, messageStylePresets.lark);
    await inSettings(ada);
    const at = panel(ada);
    await expect(at).toContainText("Your organization sets the message style.");
    await expect(at).toContainText("Your own style is kept and returns when you can choose again.");
    await expect(choice(at, "Style", /^Lark/)).toBeChecked();
    await expect(at.getByRole("radiogroup")).toHaveCount(1);
    for (const radio of await at.getByRole("radio").all()) await expect(radio).toBeDisabled();
    await expect(at.getByRole("button", { name: "Use the default style" })).toHaveCount(0);

    // The department has its own over the organization's, and hands it back.
    await hedy.getByLabel("Applies to").selectOption({ label: "Department" });
    await expect(policy).toHaveCount(0);
    await hedy.getByRole("combobox", { name: "Department" }).selectOption(design.id);
    await expect(policy).toContainText("Inherited from the organization.");
    await expect(choice(policy, "Style", /^Lark/)).toBeChecked();
    await choice(policy, "Style", /^Custom/).check();
    await expect(policy.getByRole("button", { name: "Inherit the message style" })).toHaveCount(0);
    await choice(policy, "Your bubbles", "Gray").check();
    await expect(choice(policy, "Style", /^Custom/)).toBeChecked();
    await expect.poll(async () => (await call<MessageStyleView>(grace, "chat.style.get")).style.own).toBe("neutral");
    expect((await call<MessageStyleView>(ada, "chat.style.get")).style.own).toBe("accent");
    await policy.getByRole("button", { name: "Inherit the message style" }).click();
    await expect(choice(policy, "Style", /^Lark/)).toBeChecked();
    await expect(policy.getByRole("radiogroup")).toHaveCount(1);
    await expect.poll(async () => (await call<MessageStyleView>(grace, "chat.style.get")).level).toBe("organization");

    // Allowed again, everyone's own returns.
    await hedy.getByLabel("Applies to").selectOption({ label: "Organization" });
    await policy.getByRole("button", { name: "Inherit whether people choose their own style" }).click();
    await expect(people).toBeChecked();
    await expectStyle(ada, messageStylePresets.slack);
    await expect(choice(at, "Style", /^Slack/)).toBeEnabled();
  });

  test("who administers Chat for a department has this panel alone, and only the department", async () => {
    test.setTimeout(120_000);
    const sales = await call<Department>(hedy, "organization.department.create", { name: "Sales" });
    const east = await call<Department>(hedy, "organization.department.create", {
      name: "Sales East",
      parentId: sales.id,
    });
    const legal = await call<Department>(hedy, "organization.department.create", { name: "Legal" });
    const role = await call<{ id: string }>(hedy, "admin.role.create", {
      name: `Chat for a department ${Date.now()}`,
      privileges: ["chat.policy.manage"],
    });
    const refused: string[] = [],
      failed: string[] = [];
    grace.on("response", (response) => {
      if (response.status() >= 400) refused.push(`${response.status()} ${response.url()}`);
    });
    grace.on("console", (entry) => {
      if (entry.type() === "error") failed.push(entry.text());
    });
    const tabs = grace.getByRole("tablist", { name: "Chat" }).getByRole("tab");
    const assign = (scope: object) =>
      call<{ id: string }>(hedy, "admin.role.assignment.assign", {
        roleId: role.id,
        principalKind: "user",
        principalId: graceId,
        ...scope,
      });

    const scoped = await assign({
      scopeKind: "department",
      scopes: [{ departmentId: sales.id, includeDescendants: true }],
    });
    // Another tab's address leads to the one there is.
    await visit(grace, "#/admin/p/chat.settings/service");
    await expect(tabs).toHaveText(["Message style"]);
    const policy = grace.getByTestId("chat-style-policy");
    await expect(policy).toBeVisible();
    await expect(grace.getByLabel("Applies to")).toHaveCount(0);
    const departments = grace.getByRole("combobox", { name: "Department" });
    await expect(departments).toHaveValue(sales.id);
    await expect(departments.getByRole("option")).toHaveCount(2);
    await expect(departments.locator(`option[value="${legal.id}"]`)).toHaveCount(0);
    await choice(policy, "Style", /^Slack/).check();
    await expect(policy).toContainText("Set here.");
    await departments.selectOption(east.id);
    await expect(policy).toContainText("Inherited from a department above.");
    await expect(choice(policy, "Style", /^Slack/)).toBeChecked();
    await expect(grace.locator(".ad-main")).not.toContainText("Chat policies");
    await grace.waitForLoadState("networkidle");
    expect(refused).toEqual([]);
    expect(failed).toEqual([]);
    await call(hedy, "admin.role.assignment.revoke", { id: scoped.id });

    // The same role over the organization has every tab as before.
    const whole = await assign({ scopeKind: "organization" });
    await visit(grace, "#/admin/p/chat.settings");
    await expect(tabs).toHaveText([
      "Messages & sharing",
      "Message style",
      "Conversations",
      "External connections",
      "Emoji",
      "Chat service",
    ]);
    await expect(tabs.first()).toHaveAttribute("aria-selected", "true");
    await tabs.nth(1).click();
    await expect(grace.getByLabel("Applies to")).toHaveValue("organization");
    await call(hedy, "admin.role.assignment.revoke", { id: whole.id });
  });
});
