import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { offerMailbox, SERVER, startEmpty } from "./support/workspace";

test.beforeEach(startEmpty);

test("workspace shortcuts leave selected text with Chat and a draft alone on Up", async ({ page, request }) => {
  const room = await request.post(`${SERVER}/workspace-api/capabilities/chat.conversation.create`, {
    data: { kind: "space", name: "Shortcut tests", people: [] },
  });
  expect(room.ok()).toBeTruthy();
  const { id } = await room.json();
  await page.goto(`/#/chat/c/${id}`);
  const box = page.getByRole("textbox", { name: "Message", exact: true });
  await expect(box).toBeVisible({ timeout: 40_000 });
  await box.press("ControlOrMeta+/");
  const list = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(list).toContainText("Search in this conversation");
  await page.keyboard.press("Escape");
  await expect(list).toBeHidden();

  await box.fill("Draft");
  await box.press("ArrowUp");
  await expect(box).toHaveValue("Draft");
  await box.press("ControlOrMeta+a");
  await box.press("ControlOrMeta+k");
  const link = page.getByRole("dialog", { name: "Insert link" });
  await expect(link).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(link).toBeHidden();
  await box.press("ArrowRight");
  await box.press("ControlOrMeta+k");
  const search = page.getByLabel("Search in chat", { exact: true });
  await expect(search).toBeFocused();
  await box.press("ControlOrMeta+f");
  await expect(search).toBeFocused();
  await expect(search).toHaveAttribute("placeholder", /Shortcut tests/);

  await box.press("ControlOrMeta+Enter");
  await expect(box).toHaveValue("");
  await expect(page.getByRole("log").locator("[data-message]").getByText("Draft", { exact: true })).toBeVisible();
  await box.press("ArrowUp");
  await expect(page.getByRole("button", { name: "Save", exact: true })).toBeVisible();
  await expect(box).toHaveText("Draft");
});

test("Mail shortcuts never run while typing", async ({ page }) => {
  await offerMailbox(page);
  await page.goto("/#/mail");
  const search = page.getByRole("searchbox", { name: "Search mail" });
  await expect(search).toBeEnabled();
  await page.keyboard.press("/");
  await expect(search).toBeFocused();
  await page.keyboard.type("crafe/");
  await expect(search).toHaveValue("crafe/");
  const compose = page.getByRole("dialog", { name: "New Message" });
  await expect(compose).toBeHidden();
  await search.press("Tab");
  await page.keyboard.press("c");
  await expect(compose).toBeVisible();
  const subject = page.getByRole("textbox", { name: "Subject" });
  await subject.focus();
  await page.keyboard.type("crafe/");
  await subject.press("ControlOrMeta+k");
  await expect(search).toBeFocused();
  await expect(subject).toHaveValue("crafe/");
});

test("Drive leaves the workspace shortcut list its modified slash", async ({ page }) => {
  await page.goto("/#/drive");
  await expect(page.getByRole("searchbox").first()).toBeVisible();
  await page.keyboard.press("ControlOrMeta+/");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
});

test("Forms links selected text and saves a dirty form before workspace search", async ({ page }) => {
  await page.goto("/#/forms");
  await page.getByRole("button", { name: /Blank form/ }).click();
  const title = page.getByRole("textbox", { name: "Form title", exact: true });
  await title.fill("Team registration");
  await title.press("ControlOrMeta+a");
  await title.press("ControlOrMeta+k");
  const link = page.getByRole("dialog", { name: "Insert link" });
  await expect(link).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(link).toBeHidden();
  const form = page.url();
  await title.fill("Guest registration");
  await title.press("ArrowRight");
  await title.press("ControlOrMeta+k");
  await expect(page).toHaveURL(/#\/search$/);
  await expect(page.getByRole("searchbox").first()).toBeVisible();
  await page.goto(form);
  await expect(title).toHaveText("Guest registration");
});

test("the embedded page hands workspace keys to the client and keeps editing keys", async ({ page, baseURL }) => {
  const script = await readFile("apps/desktop/web/src/page.js", "utf8");
  const shortcuts = ["ctrl-t", "ctrl-j", "ctrl-n", "ctrl-2", "ctrl-w", "alt-left", "alt-right", "f10", "f11", "ctrl-q"];
  const given = {
    origin: baseURL,
    word: "test:",
    language: "en-US",
    places: [],
    hides: [],
    accent: "",
    shortcuts,
    windows: true,
  };
  await page.route("**/shortcut-editor", (route) =>
    route.fulfill({ contentType: "text/html", body: "<input autofocus>" }),
  );
  await page.addInitScript(() => {
    const keys: string[] = [];
    const postMessage = (message: string) => {
      const command = JSON.parse(message.slice("test:".length));
      if (command.kind === "shortcut") keys.push(command.value);
    };
    Object.assign(window, { webkit: { messageHandlers: { client: { postMessage } } }, keys });
  });
  await page.goto("/shortcut-editor");
  await page.addScriptTag({ content: script.replace("GIVEN", JSON.stringify(given)) });
  await page.evaluate(() => {
    // Keep unused browser keys from acting on the test tab.
    window.addEventListener("keydown", (event) => event.preventDefault());
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "t", ctrlKey: true }));
  });
  for (const keys of [
    "Control+k",
    "Control+,",
    "Control+/",
    "Control+[",
    "Control+]",
    "Control+f",
    "Control+Shift+t",
  ]) {
    await page.keyboard.press(keys);
  }
  for (const keys of [
    "Control+t",
    "Control+j",
    "Control+n",
    "Control+2",
    "Control+w",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
    "F10",
    "F11",
    "Control+q",
    "Alt",
  ]) {
    await page.keyboard.press(keys);
  }
  expect(await page.evaluate(() => Reflect.get(window, "keys"))).toEqual([...shortcuts, "alt"]);
});
