import { readFile } from "node:fs/promises";
import { expect } from "@playwright/test";
import type { APIRequestContext, Locator, Page, Route } from "@playwright/test";

/*
 * What the end-to-end tests of the workspace share. Each part of the product has a file of its own next to
 * this folder, so that a change to one part adds to one file. playwright.config.ts starts what they run
 * against: the built page, and the workspace server that keeps the files.
 */

/** Exercise a configured control's layout or a stubbed action without changing any other capability in its batch. */
export async function offerCapabilities(page: Page, ...ids: string[]) {
  const pattern = "**/workspace-api/capabilities?availability=*";
  const handler = async (route: Route) => {
    const requested = new URL(route.request().url()).searchParams.get("availability")?.split(",") ?? [];
    if (!requested.some((id) => ids.includes(id))) return route.fallback();
    const response = await route.fetch();
    const entries = await response.json();
    for (const entry of entries) if (ids.includes(entry.id)) entry.availability = { state: "ready" };
    await route.fulfill({ response, json: entries });
  };
  await page.route(pattern, handler);
  return () => page.unroute(pattern, handler);
}

/** A connected inbox for layout tests that need Mail navigation and search. */
export async function offerMailbox(page: Page, labels: { id: string; name: string; unread: number }[] = []) {
  const mailbox = "reader@example.test";
  await page.route("**/capabilities/mail.status.get", (route) =>
    route.fulfill({ json: { mode: "connected", configured: true, ready: true, selfHosted: true } }),
  );
  await page.route("**/capabilities/mail.mailbox.list", (route) =>
    route.fulfill({
      json: {
        mailboxes: [
          {
            address: mailbox,
            name: "Reader",
            provider: "native",
            kind: "personal",
            rights: { read: true, sendAs: true, manage: false },
            abilities: [
              { ability: "labels", available: true },
              { ability: "counts", available: true },
            ],
          },
        ],
      },
    }),
  );
  await page.route("**/capabilities/mail.folder.list", (route) => route.fulfill({ json: { folders: [], labels } }));
  await page.route("**/capabilities/mail.message.search", (route) =>
    route.fulfill({ json: { mailbox, messages: [], total: 0, position: 0 } }),
  );
  await page.route("**/capabilities/mail.mailbox.watch", (route) =>
    route.fulfill({ json: { every: 90000, until: Date.now() + 90000 } }),
  );
}

export async function expectSingleFocusRing(field: Locator) {
  await field.focus();
  await expect(field).toBeFocused();
  const wrapper = field.locator("..");
  await expect(wrapper).toHaveCSS("outline-style", "solid");
  await expect(wrapper).toHaveCSS("outline-width", "2px");
  await expect(wrapper).toHaveCSS("outline-offset", /^-\d+px$/);
  await expect(field).toHaveCSS("border-top-width", "0px");
  await expect(field).toHaveCSS("outline-style", "none");
  await expect(field).toHaveCSS("box-shadow", "none");
  await field.press("Tab");
  await expect(wrapper).toHaveCSS("outline-style", "none");
}

export const navigation = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Main menu" }).getByRole("link", { name, exact: true });
/** Follow the same settings entry from a product header and its account drawer on phones. */
export async function openAccountSettings(page: Page, section?: string) {
  await page.getByRole("button", { name: /^Account:/ }).click();
  await page.locator(".account-panel").getByRole("link", { name: "Settings", exact: true }).click();
  await expect(page.locator(".ac-personal")).toBeVisible();
  if (!section) return;
  const drawer = page.getByRole("button", { name: "Open account navigation" });
  if (await drawer.isVisible()) await drawer.click();
  await page
    .getByRole("navigation", { name: "Account settings" })
    .getByRole("link", { name: section, exact: true })
    .click();
}

/** A link of the Drive side column. */
export const side = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Drive" }).getByRole("link", { name, exact: true });
/** A file or folder in Drive's grid layout. One click selects it and a double click opens it, as in Google Drive. */
export const cell = (page: Page, name: string) => page.getByRole("gridcell", { name, exact: true });
export const row = (page: Page, name: string) => page.getByRole("row", { name, exact: true });
/** Automatic context is available on demand, without a row in the composer. */
export async function expectPageContext(panel: Locator, label: string | RegExp, tools = "Tools") {
  const button = panel.getByRole("button", { name: tools, exact: true });
  await button.click();
  const source = panel.getByRole("menu", { name: tools, exact: true }).getByRole("status");
  await expect(source).toBeVisible();
  await expect(source).toContainText(label);
  await expect(panel.locator(".cp-dock .cp-context, .cp-source-bar")).toHaveCount(0);
  await button.click();
}

/** A native document opens in its own tab while Drive keeps its current view. */
export async function openDriveDocument(target: Locator) {
  const [editor] = await Promise.all([target.page().waitForEvent("popup"), target.dblclick()]);
  return editor;
}

/** The original stays open even if creating the editable copy takes several requests. */
export async function confirmEditCopy(page: Page) {
  const original = page.url();
  const [editor] = await Promise.all([page.waitForEvent("popup"), page.getByTestId("drive-edit-copy-confirm").click()]);
  await expect(editor).toHaveURL(/#\/file\//, { timeout: 30_000 });
  await expect(editor).not.toHaveURL(original);
  await expect(page).toHaveURL(original);
  await expect(page.getByTestId("drive-edit-copy-dialog")).toHaveCount(0);
  expect(await editor.evaluate(() => window.opener === null)).toBe(true);
  return editor;
}

/** Confirm the import in Drive's picker and open the result without leaving the original editor. */
export async function importAndOpen(page: Page, source: Parameters<Locator["setInputFiles"]>[0]) {
  const original = page.url();
  await menu(page, "File", "Import");
  const dialog = page.getByRole("dialog", { name: /^Import into / });
  await expect(dialog.getByRole("tab", { name: "Upload" })).toHaveAttribute("aria-selected", "true");
  const chooser = page.waitForEvent("filechooser");
  await dialog.getByRole("button", { name: "Browse" }).click();
  await (await chooser).setFiles(source);
  await dialog.getByRole("button", { name: /^Import as new / }).click();
  const open = page.getByRole("status").getByRole("button", { name: "Open in new tab" });
  await expect(open).toBeVisible({ timeout: 30_000 });
  const [imported] = await Promise.all([page.waitForEvent("popup"), open.click()]);
  await expect(page).toHaveURL(original);
  await expect(imported).toHaveURL(/#\/file\//);
  await expect(imported).not.toHaveURL(original);
  return imported;
}
export const actions = (page: Page, name: string) => page.getByLabel(`Actions for ${name}`, { exact: true });
export const menuItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
// The end-to-end tests run with the workspace server, which is where the files are then kept.
export const SERVER = `http://127.0.0.1:${process.env.PLAYWRIGHT_SERVER_PORT ?? 3010}`;
export const saved = (page: Page, timeout?: number) =>
  expect(page.locator(".save-status")).toContainText("Saved to Drive", { timeout });
/** Removes leftover notifications and floating attention cards so prior specs in a shard cannot cover page controls. */
export async function clearAttention(request: APIRequestContext, server = SERVER) {
  const ids = new Set<string>();
  const notif = await request.post(`${server}/workspace-api/capabilities/notifications.notification.list`, {
    data: { limit: 100 },
  });
  if (notif.ok())
    for (const entry of ((await notif.json()) as { notifications?: { id: string }[] }).notifications ?? [])
      ids.add(entry.id);
  const attn = await request.post(`${server}/workspace-api/capabilities/notifications.attention.list`, {
    data: { status: "todo", limit: 100 },
  });
  if (attn.ok())
    for (const entry of ((await attn.json()) as { items?: { id: string }[] }).items ?? []) ids.add(entry.id);
  if (ids.size)
    await request.post(`${server}/workspace-api/capabilities/notifications.notification.remove`, {
      data: { ids: [...ids] },
    });
}

/** Each case starts from a workspace without files; its browser then moves in the sample files it starts with. */
export const startEmpty = async ({ request }: { request: APIRequestContext }) => {
  expect((await request.post(`${SERVER}/workspace-api/testing/reset`)).status()).toBe(204);
  await clearAttention(request);
};

const PRODUCT_ROUTES: Record<string, string> = {
  Drive: "#/",
  Docs: "#/doc",
  "Smart Docs": "#/smartdoc",
  Sheets: "#/sheet",
  Slides: "#/slide",
  "Smart Tables": "#/base",
  Whiteboard: "#/board",
  PDF: "#/pdf",
  Forms: "#/forms",
  Chat: "#/chat",
  Mail: "#/mail",
  Calendar: "#/calendar",
  Tasks: "#/tasks",
  Meet: "#/meet",
  Contacts: "#/contacts",
  Groups: "#/groups",
  Studio: "#/flows",
  Projects: "#/projects",
  Sites: "#/sites",
  Admin: "#/admin",
};

/** Goes from Drive to a product's home page through the active interface pack's workspace navigation. */
export async function openProduct(page: Page, name: string) {
  await page.goto("/");
  const rail = page.getByTestId("slack-rail");
  // The shell mounts asynchronously. A pinned app is absent from the overflow launcher.
  await rail.or(page.getByLabel("Apps")).first().waitFor({ state: "visible" });
  if (await rail.count()) {
    if (name === "Admin") {
      const topAdmin = page.getByTestId("slack-topbar-admin");
      if (await topAdmin.count()) {
        await topAdmin.click();
        return;
      }
    }
    const onRail = rail.getByRole("link", { name, exact: true });
    if (await onRail.count()) {
      await onRail.click();
      return;
    }
    await rail.getByRole("button", { name: "Apps", exact: true }).click();
    const inMore = page.locator(".apps-card").getByRole("link", { name, exact: true });
    if (await inMore.count()) {
      await inMore.click();
      return;
    }
    if (PRODUCT_ROUTES[name]) {
      await page.keyboard.press("Escape");
      await page.goto(`/${PRODUCT_ROUTES[name]}`);
      return;
    }
  }
  await page.getByLabel("Apps").click();
  // Keep the fixture's page and its request hooks. The launcher popup itself is exercised in home.spec.ts.
  const tile = page.locator(".apps-card").getByRole("link", { name, exact: true });
  await expect(tile).toBeVisible();
  const href = await tile.evaluate((link) => (link as HTMLAnchorElement).href);
  await page.keyboard.press("Escape");
  await page.goto(href);
}

/** Runs a menu entry by its visible path, for example `menu(page, "Insert", "Chart", "Column chart")`. */
export async function menu(page: Page, ...path: string[]) {
  const [top, ...rest] = path;
  await page.getByRole("menubar").getByRole("menuitem", { name: top, exact: true }).click();
  // Entries are matched by their label alone: the accessible name of some also carries the shortcut.
  for (const name of rest)
    await page.getByRole("menu").locator(".ow-menu-label").getByText(name, { exact: true }).last().click();
}

/** Runs an entry from a compact/floating editor's single dropdown menu (More actions or product logo menu). */
export async function editorMenu(page: Page, ...path: string[]) {
  await page.locator(".editor-shell button.editor-more, .editor-shell button.editor-float-menu").first().click();
  for (const name of path)
    await page.getByRole("menu").locator(".ow-menu-label").getByText(name, { exact: true }).last().click();
}
export const resource = (snapshot: { data: { resources?: { name: string; data: string }[] } }, name: string) =>
  snapshot.data.resources?.find((entry) => entry.name === name)?.data ?? "";

export async function downloadSnapshot(page: Page) {
  const menubar = page.locator(".editor-shell").getByRole("menubar");
  const single = page.locator(".editor-shell button.editor-more, .editor-shell button.editor-float-menu").first();
  await menubar.or(single).waitFor({ state: "visible" });
  if (await menubar.isVisible()) {
    await menu(page, "File", "Download");
  } else {
    await editorMenu(page, "Download");
  }
  const snapshot = page
    .getByRole("menu")
    .locator(".ow-menu-label")
    .getByText("Univer snapshot (.univer.json)", { exact: true })
    .last();
  await expect(snapshot).toBeVisible();
  const [download] = await Promise.all([page.waitForEvent("download", { timeout: 20_000 }), snapshot.click()]);
  return JSON.parse(await readFile(await download.path(), "utf8"));
}

/** Calls a tool of the workspace's MCP endpoint, as a program does, and answers what it gave back. */
export async function tool(request: APIRequestContext, name: string, input: object, server = SERVER, endpoint = "") {
  return JSON.parse(
    (
      await (
        await request.post(`${server}/workspace-api/mcp${endpoint}`, {
          headers: { Accept: "application/json, text/event-stream" },
          data: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: input } },
        })
      ).json()
    ).result.content[0].text,
  );
}

/** A spreadsheet made by a program, for a case that is about what the page does with one. */
export async function madeSheet(request: APIRequestContext) {
  const tool = (name: string, input: object) => toolOf(request, name, input);
  const book = await tool("office_document_create", {
    kind: "sheet",
    name: "Budget",
    rows: [
      ["Item", "Cost", "Qty", "Total"],
      ["Pens", 1.5, 10, "=B2*C2"],
    ],
  });
  return {
    book,
    read: async (range: string) => (await tool("office_sheet_read", { id: book.id, range })).values[0][0],
    entry: async () => (await tool("drive_file_list", {})).find((file: { id: string }) => file.id === book.id),
  };
}

const toolOf = tool;

type Cells = Record<number, Record<number, { v?: unknown }>>;
/** The cells of a downloaded spreadsheet's first sheet. */
export const firstSheet = (snapshot: {
  data: { sheetOrder: string[]; sheets: Record<string, { cellData?: Cells }> };
}): Cells => snapshot.data.sheets[snapshot.data.sheetOrder[0]].cellData ?? {};
