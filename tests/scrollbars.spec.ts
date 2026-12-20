import { expect, test as base, type Locator, type Page } from "@playwright/test";
import { startEmpty } from "./support/workspace";

const test = base.extend<{ threadRoute: string }>({
  threadRoute: async ({ request }, use) => {
    await startEmpty({ request });
    const call = async (id: string, data: object) => {
      const response = await request.post(`/workspace-api/capabilities/${id}`, { data });
      expect(response.ok(), await response.text()).toBe(true);
      return (await response.json()).id as string;
    };
    const conversation = await call("chat.conversation.create", { kind: "space", name: "Conversation scrollbar review", people: [] });
    try {
      await call("chat.message.send", { conversation, text: "Review starts here" });
      const thread = await call("chat.message.send", { conversation, text: "Release notes" });
      const text = Array.from({ length: 80 }, (_, index) => `Review item ${index + 1}`).join("\n");
      await call("chat.message.send", { conversation, text: [text, "```", "long line ".repeat(40), "```"].join("\n") });
      await call("chat.message.send", { conversation, thread, text });
      await use(`#/chat/c/${conversation}/t/${thread}`);
    } finally {
      await request.post("/workspace-api/capabilities/chat.conversation.delete", { data: { conversation } });
    }
  },
});

async function openThread(page: Page, pack: string, route: string) {
  await page.goto(`/?pack=${pack}${route}`);
  const messages = page.getByRole("log", { name: "Messages" });
  const replies = page.getByRole("log", { name: "Replies" });
  for (const log of [messages, replies]) await expect(log).toContainText("Review item 80", { timeout: 15_000 });
  return { messages, replies };
}

async function edge(log: Locator) {
  const box = (await log.boundingBox())!;
  await log.page().mouse.move(box.x + box.width - 6, box.y + box.height / 2);
  return box;
}

async function expectThumbColor(thumb: Locator, source: Locator, token: string) {
  const color = await source.evaluate((element, name) => {
    const sample = document.createElement("span");
    sample.style.position = "fixed";
    sample.style.backgroundColor = getComputedStyle(element).getPropertyValue(`--ow-color-scrollbar-${name}`);
    document.body.append(sample);
    const value = getComputedStyle(sample).backgroundColor;
    sample.remove();
    return value;
  }, token);
  expect(color).toMatch(/[,/] 0\./);
  await expect(thumb).toHaveCSS("background-color", color);
}

for (const [app, label] of [
  ["drive", "New"], ["calendar", "Create"], ["tasks", "Create"], ["flows", "New flow"],
  ["contacts", "Create contact"], ["groups", "Create group"], ["approvals", "New request"],
  ["copilot", "New conversation"], ["meet", "New meeting"],
]) {
  test(`${app} keeps its primary action above the scrolling list in a short window`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 340 });
    await page.goto(`/?pack=google#/${app}`);
    const action = page.getByRole("button", { name: label, exact: true }).first();
    const list = app === "meet" ? page.getByRole("main") : page.locator(".ow-sidebar-list");
    await expect(action).toBeInViewport();
    await expect(list).toBeVisible();
    if (app === "meet") {
      // A single meeting is shorter than the empty state. Leave 16px of the loaded day below the fold in either case.
      const day = list.locator(".mh-empty, .mh-list");
      await expect(day).toBeVisible();
      const bottom = await day.evaluate(el => el.getBoundingClientRect().bottom);
      await page.setViewportSize({ width: 1440, height: Math.min(340, Math.floor(bottom) - 16) });
      expect(await list.evaluate(el => el.scrollHeight - el.clientHeight)).toBeGreaterThan(0);
    }
    const before = (await action.boundingBox())!;
    const navigation = app === "meet" ? page.locator(".mh-rail") : list;
    const bounds = await navigation.boundingBox();
    const first = navigation.locator("a:visible, button:visible").first();
    await first.hover();
    expect(await navigation.boundingBox()).toEqual(bounds);
    await first.focus();
    expect(await navigation.boundingBox()).toEqual(bounds);
    const box = await edge(list);
    expect(box.y).toBeGreaterThanOrEqual(before.y + before.height);
    await page.mouse.wheel(0, 160);
    await expect.poll(() => list.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
    expect(await action.boundingBox()).toEqual(before);
    expect(await list.evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0);
  });
}

test("collapsing task lists clears the thumb under a stationary pointer", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 480 });
  await page.goto("/?pack=google#/tasks");
  const list = page.locator(".cal-tasks-side .ow-sidebar-list");
  const toggle = list.locator(".cal-list-collapse");
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  const overflow = () => list.evaluate(el => el.scrollHeight - el.clientHeight);
  // Leave just enough overflow for collapsing Lists to remove it, regardless of font metrics.
  await page.setViewportSize({ width: 1440, height: 480 + await overflow() - 16 });
  await toggle.focus();
  await edge(list);
  const thumb = page.locator(".ow-scroll-thumb[data-axis=y][data-state=visible]");
  await expect(thumb).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect.poll(overflow).toBe(0);
  await expect(thumb).toHaveCount(0);
});

for (const pack of ["google", "slack"]) {
  test(`${pack} Mail keeps long labels clear of actions and the scrollbar`, async ({ page }) => {
    const mailbox = "reader@example.test";
    const name = "InternationalPartnershipsRoadmap";
    const labels = Array.from({ length: 20 }, (_, id) => ({ id: String(id), name: name + id, unread: 12 }));
    await page.route("**/capabilities/mail.status.get", route => route.fulfill({ json: { mode: "connected", configured: true, ready: true, selfHosted: true } }));
    await page.route("**/capabilities/mail.mailbox.list", route => route.fulfill({ json: { mailboxes: [{
      address: mailbox, name: "Reader", provider: "native", kind: "personal", rights: { read: true, sendAs: true, manage: false },
      abilities: [{ ability: "labels", available: true }, { ability: "counts", available: true }],
    }] } }));
    await page.route("**/capabilities/mail.folder.list", route => route.fulfill({ json: { folders: [], labels } }));
    await page.route("**/capabilities/mail.message.search", route => route.fulfill({ json: { mailbox, messages: [], total: 0, position: 0 } }));
    await page.route("**/capabilities/mail.mailbox.watch", route => route.fulfill({ json: { every: 90000, until: Date.now() + 90000 } }));
    await page.goto(`/?pack=${pack}#/mail`);
    const nav = page.locator(".ml-nav");
    const list = nav.locator(".ow-sidebar-list");
    const row = nav.locator(".ml-nav-label").first();
    const title = row.getByText(labels[0].name, { exact: true });
    await expect(title).toBeVisible();
    const before = await nav.boundingBox();
    const width = await title.evaluate(el => el.clientWidth);
    await title.hover();
    const rename = row.getByRole("button").first();
    await expect(rename).toBeVisible();
    await expect(title).toHaveCSS("text-overflow", "ellipsis");
    expect(await title.evaluate(el => el.clientWidth)).toBeLessThan(width);
    await rename.focus();
    await page.mouse.move(0, 0);
    await expect(rename).toBeFocused();
    const text = (await title.boundingBox())!;
    expect(text.x + text.width).toBeLessThanOrEqual((await rename.boundingBox())!.x);
    expect(await list.evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0);
    expect(await nav.boundingBox()).toEqual(before);
    const remove = (await row.getByRole("button").last().boundingBox())!;
    expect(remove.x + remove.width).toBeLessThanOrEqual(before!.x + before!.width - 12);
  });

  test(`${pack} contact and Copilot actions leave the drag target clear`, async ({ page }) => {
    const labels = Array.from({ length: 24 }, (_, id) => ({ id: String(id), name: `International Partnerships Review ${id}`, contactCount: 10 }));
    await page.route("**/capabilities/contacts.label.list", route => route.fulfill({ json: { labels } }));
    await page.route("**/capabilities/copilot.session.list", route => route.fulfill({
      json: labels.map(({ id, name }) => ({ id, title: name, updatedAt: 1767225600000 })),
    }));
    for (const [app, selector] of [["contacts", ".ct-label-nav-row"], ["copilot", ".cp-history li"]]) {
      await page.goto(`/?pack=${pack}#/${app}`);
      const list = page.locator(".ow-sidebar-list");
      const row = list.locator(selector).first();
      await expect(row).toBeVisible();
      const before = await list.boundingBox();
      await row.hover();
      const button = row.getByRole("button").last();
      await button.focus();
      const end = (await button.boundingBox())!;
      expect(end.x + end.width).toBeLessThanOrEqual(before!.x + before!.width - 12);
      expect(await list.boundingBox()).toEqual(before);
      expect(await list.evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0);
    }
  });

  test(`${pack} Chat drawer actions shorten the title without moving Home`, async ({ page, threadRoute }) => {
    await page.goto(`/?pack=${pack}#/chat`);
    const drawer = page.locator(".ch-drawer");
    const home = page.locator(".ch-content");
    const link = page.locator(`a[href="${threadRoute.split("/t/")[0]}"]`);
    const row = drawer.locator(".ch-nav-row").filter({ has: link });
    const title = row.locator(".ch-nav-name");
    await expect(title).toBeVisible();
    const before = await drawer.boundingBox();
    const content = await home.boundingBox();
    const width = await title.evaluate(el => el.clientWidth);
    await title.hover();
    await expect(row.locator(".ch-row-popup")).toHaveCSS("opacity", "1");
    expect(await drawer.boundingBox()).toEqual(before);
    expect(await home.boundingBox()).toEqual(content);
    await expect(title).toHaveCSS("text-overflow", "ellipsis");
    expect(await title.evaluate(el => el.clientWidth)).toBeLessThan(width);
    expect(await title.evaluate(el => el.scrollWidth > el.clientWidth)).toBe(true);
    const menu = row.locator(".ch-nav-more .popover-trigger");
    await menu.click();
    await expect(menu).toHaveAttribute("aria-expanded", "true");
    expect(await drawer.boundingBox()).toEqual(before);
    await page.keyboard.press("Escape");
    await expect(menu).toBeFocused();
    expect(await home.boundingBox()).toEqual(content);
  });

  test(`${pack} separates the open thread from adjacent messages by the same sender`, async ({ page, threadRoute }) => {
    const { messages } = await openThread(page, pack, threadRoute);
    const root = messages.getByRole("article").filter({ hasText: "Release notes" });
    await expect(root).toHaveClass(/highlighted/);
    for (const theme of ["light", "dark"]) {
      await page.evaluate(value => { document.documentElement.dataset.theme = value; }, theme);
      const paint = await root.evaluate(row => {
        const highlight = getComputedStyle(row, "::before");
        const bubble = row.querySelector(".ch-bubble")!;
        const next = row.nextElementSibling!.querySelector(".ch-bubble")!;
        return {
          fill: highlight.backgroundColor, bubble: getComputedStyle(bubble).backgroundColor,
          following: getComputedStyle(next).backgroundColor,
          gap: next.getBoundingClientRect().top - row.getBoundingClientRect().bottom + parseFloat(highlight.bottom),
        };
      });
      expect(paint.bubble).toBe(paint.following);
      expect(paint.fill).not.toBe(paint.bubble);
      expect(paint.gap).toBeGreaterThan(0);
    }
    await root.locator(".ch-bubble").hover();
    await expect(root.getByRole("toolbar")).toBeVisible();
  });

  test(`${pack} shows a translucent thumb only at the active Chat edge or while scrolling`, async ({ page, threadRoute }) => {
    const { messages, replies } = await openThread(page, pack, threadRoute);
    const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
    for (const theme of ["light", "dark"]) {
      await page.evaluate(value => { document.documentElement.dataset.theme = value; }, theme);
      await page.mouse.move(10, 10);
      await expect(thumb).toHaveCount(0);
      const before = await messages.evaluate(el => el.clientWidth);
      const box = await edge(messages);
      await expect(thumb).toHaveCSS("opacity", "0.8");
      await expect(thumb).toHaveCSS("clip-path", /inset\(0px 3px/);
      await expectThumbColor(thumb, messages, "thumb-hover");
      expect((await thumb.boundingBox())!.x).toBeCloseTo(box.x + box.width - 12, 0);
      expect(await messages.evaluate(el => el.clientWidth)).toBe(before);
      expect(before).toBeCloseTo(box.width, 0);

      const right = await edge(replies);
      await expect.poll(async () => (await thumb.boundingBox())?.x).toBeGreaterThan(right.x);
      await page.mouse.move(right.x + right.width / 2, right.y + right.height / 2);
      await expect(thumb).toHaveCount(0);
      const top = await replies.evaluate(el => el.scrollTop);
      await page.mouse.wheel(0, top > 100 ? -100 : 100);
      await expect(thumb).toHaveCSS("opacity", "0.8");
      await expect(thumb).toHaveCSS("clip-path", /inset\(0px 4px/);
      await expectThumbColor(thumb, replies, "thumb");
      expect(await replies.evaluate(el => el.scrollTop)).not.toBe(top);
      await expect(thumb).toHaveCount(0);
    }

    await page.setViewportSize({ width: 1440, height: 360 });
    const nav = page.getByRole("navigation", { name: "Chat", exact: true });
    const newChat = page.getByRole("button", { name: "New chat", exact: true });
    const home = nav.getByRole("link", { name: "Home", exact: true });
    const button = (await newChat.boundingBox())!;
    const firstRow = (await home.boundingBox())!;
    const drawer = (await nav.boundingBox())!;
    await page.mouse.move(drawer.x + drawer.width - 6, firstRow.y + 20);
    await expect(thumb).toHaveCSS("opacity", "0.8");
    await expectThumbColor(thumb, nav, "thumb-hover");
    expect((await thumb.boundingBox())!.x).toBeLessThan(drawer.x + drawer.width);
    expect((await thumb.boundingBox())!.y).toBeGreaterThanOrEqual(button.y + button.height);
    await page.evaluate(() => { document.documentElement.dataset.theme = "light"; });
    await expectThumbColor(thumb, nav, "thumb-hover");
    await page.mouse.wheel(0, 300);
    await expect.poll(async () => (await home.boundingBox())!.y).toBeLessThan(firstRow.y);
    expect(await newChat.boundingBox()).toEqual(button);
    await newChat.click();
    await expect(newChat).toHaveAttribute("aria-expanded", "true");
  });
}

test("a multiline contact field keeps its own scrollbar, selection and keyboard editing", async ({ page }) => {
  await page.goto("/?pack=google#/contacts");
  await page.getByRole("button", { name: "Create multiple contacts" }).click();
  const field = page.getByRole("dialog").getByRole("textbox", { name: /Enter one name/ });
  const text = Array.from({ length: 48 }, (_, i) => `Contact ${i}`).join("\n");
  await field.fill(text);
  await expect(field).not.toHaveCSS("scrollbar-width", "none");
  await field.press("ControlOrMeta+Home");
  await field.press("Shift+End");
  const box = await edge(field);
  const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
  await expect(thumb).toHaveCount(0);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 120);
  await expect.poll(() => field.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  await expect(thumb).toHaveCount(0);
  await expect(field).toBeFocused();
  await page.keyboard.insertText("First contact");
  await expect(field).toHaveValue(text.replace("Contact 0", "First contact"));
});

test("a rich-text draft keeps its own scrolling even when it hides the native scrollbar", async ({ page, threadRoute }) => {
  const { replies } = await openThread(page, "slack", threadRoute);
  const field = page.getByRole("textbox", { name: "Reply in thread", exact: true });
  await field.fill(Array.from({ length: 36 }, (_, i) => `Paragraph ${i + 1}`).join("\n"));
  await field.press("ControlOrMeta+a");
  await field.press("ControlOrMeta+b");
  await expect(field).toHaveAttribute("contenteditable", "true");
  await expect(field).toHaveCSS("--ow-overlay-scrollbar", "off");
  await field.press("ControlOrMeta+Home");
  await edge(field);
  const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
  await expect(thumb).toHaveCount(0);
  const before = await replies.evaluate(el => el.scrollTop);
  await page.mouse.wheel(0, 120);
  await expect.poll(() => field.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  await expect(thumb).toHaveCount(0);
  expect(await replies.evaluate(el => el.scrollTop)).toBe(before);
  await expect(field).toBeFocused();
});

test("the emoji picker paints its scrollbar in the open popover", async ({ page, threadRoute }) => {
  await openThread(page, "google", threadRoute);
  await page.getByRole("button", { name: "Add emoji", exact: true }).first().click();
  const picker = page.getByRole("dialog", { name: "Emoji", exact: true });
  await expect(picker.getByRole("searchbox")).not.toHaveCSS("scrollbar-width", "none");
  await expect(picker.getByRole("combobox")).not.toHaveCSS("scrollbar-width", "none");
  await picker.getByRole("button", { name: "People & body" }).click();
  const list = picker.locator(".ch-emoji-scroll");
  await edge(list);
  const thumb = picker.locator(".ow-scroll-thumb[data-axis=y][data-state=visible]");
  await expect(thumb).toHaveCSS("opacity", "0.8");
  await page.mouse.wheel(0, 60);
  await expect.poll(() => list.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  await page.keyboard.press("Escape");
  await expect(picker).toBeHidden();
  await expect(page.locator(".ow-scroll-thumb[data-state=visible]")).toHaveCount(0);
});

test("a nested horizontal scrollbar follows native scrolling and the reading direction", async ({ page, threadRoute }) => {
  const { messages } = await openThread(page, "google", threadRoute);
  const code = messages.locator("pre");
  await code.scrollIntoViewIfNeeded();
  const box = (await code.boundingBox())!;
  await page.mouse.move(box.x + 60, box.y + box.height - 5);
  const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
  await expect(thumb).toHaveCSS("clip-path", /inset\(3px 0px/);
  const start = (await thumb.boundingBox())!;
  await page.mouse.move(box.x + 60, box.y + box.height / 2);
  // Some browsers make overflow areas focusable automatically. Others require a horizontal gesture.
  await code.focus();
  if (await code.evaluate(el => document.activeElement === el)) await page.keyboard.press("ArrowRight");
  else await page.mouse.wheel(160, 0);
  await expect.poll(() => code.evaluate(el => el.scrollLeft)).toBeGreaterThan(0);
  await expect(thumb).toHaveCSS("clip-path", /inset\(4px 0px/);
  expect((await thumb.boundingBox())!.x).toBeGreaterThan(start.x);
  await code.evaluate(el => { el.dir = "rtl"; el.scrollLeft = 0; });
  await page.mouse.move(box.x + 60, box.y + box.height - 5);
  await expect(thumb).toHaveCSS("clip-path", /inset\(3px 0px/);
  const end = (await thumb.boundingBox())!;
  expect(end.x + end.width).toBeCloseTo(box.x + box.width - 3, 0);
});

test.describe("touch only", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });
  for (const pack of ["google", "slack"]) {
    test(`${pack} shows the same thin overlay on phones`, async ({ page, threadRoute }) => {
      await page.goto(`/?pack=${pack}${threadRoute}`);
      const replies = page.getByRole("log", { name: "Replies" });
      await expect(replies).toContainText("Review item 80", { timeout: 15_000 });
      await expect(replies).toHaveCSS("scrollbar-width", "none");
      await replies.evaluate(el => { el.scrollTop = el.scrollTop > 100 ? 0 : 120; });
      const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
      await expect(thumb).toHaveCSS("clip-path", /inset\(0px 4px/);
      await expect(thumb).toHaveCount(0);
    });
  }
});

test("dragging a Chat thumb keeps focus and forced colors restore native scrolling", async ({ page, threadRoute }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const { messages, replies } = await openThread(page, "google", threadRoute);
  const thumb = page.locator(".ow-scroll-thumb[data-state=visible]");
  const reply = page.getByRole("textbox", { name: "Reply in thread", exact: true });
  await reply.focus();
  const other = await replies.evaluate(el => el.scrollTop);
  const box = await edge(messages);
  await expect(thumb).toHaveCSS("transition-duration", "0s");
  const handle = (await thumb.boundingBox())!;
  await page.mouse.move(handle.x + handle.width - 1, handle.y + handle.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, box.y + box.height, { steps: 6 });
  await expect.poll(() => messages.evaluate(el => el.scrollTop + el.clientHeight - el.scrollHeight)).toBe(0);
  await page.mouse.move(box.x + 20, box.y, { steps: 6 });
  await page.mouse.up();
  await expect.poll(() => messages.evaluate(el => el.scrollTop)).toBe(0);
  expect(await replies.evaluate(el => el.scrollTop)).toBe(other);
  await expect(reply).toBeFocused();
  await page.emulateMedia({ forcedColors: "active" });
  await expect(messages).not.toHaveCSS("scrollbar-width", "none");
  await edge(messages);
  await expect(thumb).toHaveCount(0);
});
