import { expect, test, type Page } from "@playwright/test";
import {
  EDITOR_CHROME, EDITOR_HEARS, EDITOR_SAYS,
  type ChromeCommand, type ChromeEntry, type ChromeHead, type ChromeIcons, type ChromeItem, type ChromeSaid, type ChromeState, type ChromeTool,
} from "../platform/core/src/editor-chrome";
import { madeSheet, startEmpty, tool } from "./support/workspace";

// An editor whose frame the program around the page draws itself, as the desktop client does (DT5): the page says what
// the menus and the toolbar hold, and does what it is told (platform/core/src/editor-chrome.ts).
test.beforeEach(startEmpty);

interface Heard {
  head: ChromeHead | null;
  tools: { groups: ChromeTool[][]; colors: string[][]; side: ChromeTool[] };
  states: Record<string, ChromeState>;
  icons: ChromeIcons;
  lists: Record<number, ChromeEntry[]>;
  renames: number;
}

/** Stands around the page as the client does: says that it draws the frame, and gathers what it is told. */
async function around(page: Page, version = EDITOR_CHROME) {
  await page.addInitScript(({ version, says }) => {
    if (window.top !== window) return;
    document.documentElement.dataset.editorChrome = String(version);
    const heard: Heard = { head: null, tools: { groups: [], colors: [], side: [] }, states: {}, icons: {}, lists: {}, renames: 0 };
    Object.assign(window, { heard });
    window.addEventListener("message", (event) => {
      const said = (event.data as Record<string, ChromeSaid> | null)?.[says];
      if (!said || event.source !== window) return;
      if (said.kind === "head") heard.head = said.head;
      if (said.kind === "tools") heard.tools = said;
      if (said.kind === "states") heard.states = said.states;
      if (said.kind === "icons") Object.assign(heard.icons, said.icons);
      if (said.kind === "list") heard.lists[said.ask] = said.entries;
      if (said.kind === "rename") heard.renames += 1;
    });
  }, { version, says: EDITOR_SAYS });
  let asks = 0;
  const heard = () => page.evaluate(() => (window as unknown as { heard: Heard }).heard);
  const tell = (command: ChromeCommand) => page.evaluate(([key, command]) => window.postMessage({ [key]: command }, location.origin), [EDITOR_HEARS, command] as const);
  const answer = async (command: (ask: number) => ChromeCommand) => {
    const ask = ++asks;
    await tell(command(ask));
    await expect.poll(async () => Boolean((await heard()).lists[ask])).toBe(true);
    return (await heard()).lists[ask];
  };
  return {
    heard, tell,
    ready: () => expect.poll(async () => (await heard()).head?.save?.state, { timeout: 40_000 }).toBe("saved"),
    state: async (id: string) => (await heard()).states[id] ?? {},
    menu: (id: string) => answer((ask) => ({ do: "list", ask, in: "menu", id })),
    list: (id: string) => answer((ask) => ({ do: "list", ask, in: "tool", id })),
    find: (text: string) => answer((ask) => ({ do: "find", ask, text })),
  };
}

const flat = (entries: ChromeEntry[]): ChromeItem[] => entries.flatMap((entry) => entry ? [entry, ...flat(entry.items ?? [])] : []);
const named = (entries: ChromeEntry[], id: string) => flat(entries).find((entry) => entry.id === id);

test("a spreadsheet leaves its name, menus and toolbar to the program around it", async ({ page, request }) => {
  const { book, entry, read } = await madeSheet(request);
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  await expect(page.locator(".editor-header, .ow-menubar, .ow-toolbar-bar")).toHaveCount(0);
  const { head, tools, icons } = await client.heard();
  expect(head!.file).toEqual({ id: book.id, name: "Budget", kind: "sheet", starred: false });
  expect(head!.off).toEqual({});
  expect(head!.menus.map((menu) => menu.label)).toEqual(expect.arrayContaining(["File", "Edit", "View", "Insert", "Format", "Data", "Tools", "Help"]));
  const all = tools.groups.flat();
  const bold = all.find((one) => one.id === "tool.bold")!;
  expect(bold).toMatchObject({ type: "button", label: "Bold" });
  // Every icon that is named can be drawn.
  for (const one of all) if ("icon" in one && one.icon) expect(icons[one.icon], one.id).toMatch(/^M/);

  // A cell, a button of the toolbar, and what the button then says of itself.
  const canvas = (await page.locator(".univer-host canvas").first().boundingBox())!;
  await page.mouse.click(canvas.x + 90, canvas.y + 60);
  await client.tell({ do: "press", id: "tool.bold" });
  await expect.poll(() => client.state("tool.bold")).toMatchObject({ on: true });
  const size = all.find((one) => one.type === "stepper")!;
  await client.tell({ do: "step", id: size.id, value: 18 });
  await expect.poll(() => client.state(size.id)).toMatchObject({ value: 18 });

  // The same through a menu, and back again through another.
  const format = await client.menu("format");
  expect(flat(format).length).toBeGreaterThan(20);
  await client.tell({ do: "run", id: "edit.undo" });
  await expect.poll(async () => (await client.state(size.id)).value).not.toBe(18);
  const colors = all.find((one) => one.type === "color")!;
  await client.tell({ do: "choose", id: colors.id, value: "#ff0000" });
  await expect.poll(async () => String((await client.state(colors.id)).value).toLowerCase()).toBe("#ff0000");

  // What is typed next is the sheet's: the frame has taken no key.
  await page.keyboard.type("Paper");
  await page.keyboard.press("Enter");
  await expect.poll(async () => [await read("A1"), await read("A2"), await read("A3"), await read("B2")]).toContain("Paper");

  // The search of the menus, with where each command stands.
  const found = await client.find("freeze");
  expect(found.length).toBeGreaterThan(0);
  expect(found.length).toBeLessThanOrEqual(8);
  expect(found[0]!.path).toBeTruthy();

  // Its name and its star, and the entry that asks the frame for the name.
  await client.tell({ do: "rename", name: "  Plan  " });
  await expect.poll(async () => (await client.heard()).head!.file.name).toBe("Plan");
  expect((await entry()).name).toBe("Plan");
  await client.tell({ do: "star" });
  await expect.poll(async () => (await client.heard()).head!.file.starred).toBe(true);
  await client.tell({ do: "run", id: "file.rename" });
  await expect.poll(async () => (await client.heard()).renames).toBe(1);
  await client.tell({ do: "share" });
  await expect(page.getByRole("dialog")).toBeVisible();
});

test("a document takes a table's size and shows the shapes itself", async ({ page, request }) => {
  const made = await tool(request, "office_document_create", { kind: "doc", name: "Notes", text: "One\nTwo" });
  const client = await around(page);
  await page.goto(`/#/file/${made.id}`);
  await client.ready();
  const { tools } = await client.heard();
  // The styles of a paragraph are written in themselves.
  const styles = tools.groups.flat().find((one) => one.type === "select" && one.options.some((option) => option.label === "Heading 1"))!;
  expect(styles.type === "select" && styles.options.find((option) => option.label === "Heading 1")).toMatchObject({ size: 19 });
  const insert = await client.menu("insert");
  expect(named(insert, "insert.table")).toMatchObject({ panel: "table" });
  await page.locator(".univer-host canvas").first().click({ position: { x: 300, y: 200 } });
  await client.tell({ do: "table", in: "menu", id: "insert.table", rows: 2, columns: 3 });
  await expect.poll(async () => JSON.stringify(await tool(request, "office_document_read", { id: made.id })), { timeout: 20_000 }).toMatch(/table/i);

  // What only the page can show stands under the frame's button, inside the page, and goes with Escape.
  const shapes = named(insert, "insert.drawing") ?? flat(insert).find((entry) => entry.panel === "page");
  expect(shapes?.panel).toBe("page");
  await client.tell({ do: "panel", in: "menu", id: shapes!.id, x: 4000 });
  const panel = page.locator(".editor-outside-panel");
  await expect(panel).toBeVisible();
  const box = (await panel.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(8);
  expect(box.x + box.width).toBeLessThanOrEqual(page.viewportSize()!.width);
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
});

test("the names are in the person's language, and what cannot be done says why", async ({ page, request, context }) => {
  const { book } = await madeSheet(request);
  await context.addInitScript(() => localStorage.setItem("open-workspace:locale", "zh-CN"));
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  const { head, tools } = await client.heard();
  expect(head!.menus[0].label).toBe("文件");
  expect(tools.groups.flat().find((one) => one.id === "tool.bold")!.label).toBe("加粗");
  const entries = (await Promise.all(head!.menus.map((menu) => client.menu(menu.id)))).flatMap(flat);
  const off = entries.filter((entry) => entry.off !== undefined);
  expect(off.length).toBeGreaterThan(0);
  for (const entry of off) expect(entry.off, entry.id).toMatch(/[\u4e00-\u9fff]/);
});

test("only the page's own window is heard, and only a frame of this version is left out", async ({ page, request }) => {
  const { book } = await madeSheet(request);
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  // A frame in the page asks for a star, as a site or an embedded view could.
  await page.evaluate((key) => new Promise<void>((done) => {
    const frame = document.createElement("iframe");
    frame.srcdoc = `<script>parent.postMessage({ ${JSON.stringify(key)}: { do: "star" } }, "*"); parent.postMessage("asked", "*");</script>`;
    window.addEventListener("message", (event) => { if (event.data === "asked") done(); });
    document.body.append(frame);
  }), EDITOR_HEARS);
  await client.tell({ do: "rename", name: "After" });
  await expect.poll(async () => (await client.heard()).head!.file.name).toBe("After");
  expect((await client.heard()).head!.file.starred).toBe(false);

  const older = await page.context().newPage();
  const other = await around(older, EDITOR_CHROME + 1);
  await older.goto(`/#/file/${book.id}`);
  await expect(older.locator(".ow-menubar")).toBeVisible({ timeout: 40_000 });
  expect((await other.heard()).head).toBeNull();
});

test("the page prepares the editors before a file is opened", async ({ page }) => {
  await page.goto("/#/prepare?kinds=sheet,doc");
  await expect(page.locator("html")).toHaveAttribute("data-prepared", "sheet doc", { timeout: 60_000 });
  const loaded = await page.evaluate(() => performance.getEntriesByType("resource").map((entry) => new URL(entry.name).pathname));
  expect(loaded.some((path) => /\/sheet-/.test(path))).toBe(true);
  expect(loaded.some((path) => /\/doc-/.test(path))).toBe(true);
});
