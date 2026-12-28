import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { CHROME_OWN_ICONS, EDITOR_CHROME, EDITOR_HEARS, EDITOR_SAYS } from "../platform/core/src/editor-chrome";
import type {
  ChromeCommand,
  ChromeEntry,
  ChromeHead,
  ChromeIcons,
  ChromeItem,
  ChromeSaid,
  ChromeState,
  ChromeTool,
} from "../platform/core/src/editor-chrome";
import { resetPreferences, setLanguage } from "./support/localization";
import { madeSheet, startEmpty, tool } from "./support/workspace";

// An editor whose frame the program around the page draws itself, as the desktop client does (DT5): the page says what
// the menus and the toolbar hold, and does what it is told (platform/core/src/editor-chrome.ts).
test.beforeEach(startEmpty);
test.afterEach(resetPreferences);

interface Heard {
  head: ChromeHead | null;
  tools: { groups: ChromeTool[][]; colors: string[][]; side: ChromeTool[] };
  states: Record<string, ChromeState>;
  icons: ChromeIcons;
  lists: Record<number, ChromeEntry[]>;
  renames: number;
  keys: string[];
}

/** Stands around the page as the client does: says that it draws the frame, and gathers what it is told. */
async function around(page: Page, version = EDITOR_CHROME) {
  await page.addInitScript(
    ({ version, says }) => {
      if (window.top !== window) return;
      const say = () => {
        document.documentElement.dataset.editorChrome = String(version);
      };
      // Chrome runs this before the document has an element.
      if (document.documentElement) say();
      else
        new MutationObserver((_, seen) => {
          if (document.documentElement) {
            say();
            seen.disconnect();
          }
        }).observe(document, { childList: true });
      const heard: Heard = {
        head: null,
        tools: { groups: [], colors: [], side: [] },
        states: {},
        icons: {},
        lists: {},
        renames: 0,
        keys: [],
      };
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
        if (said.kind === "keys") heard.keys.push(said.of);
      });
    },
    { version, says: EDITOR_SAYS },
  );
  let asks = 0;
  const heard = () => page.evaluate(() => (window as unknown as { heard: Heard }).heard);
  const tell = (command: ChromeCommand) =>
    page.evaluate(([key, command]) => window.postMessage({ [key]: command }, location.origin), [
      EDITOR_HEARS,
      command,
    ] as const);
  const answer = async (command: (ask: number) => ChromeCommand) => {
    const ask = ++asks;
    await tell(command(ask));
    await expect.poll(async () => Boolean((await heard()).lists[ask])).toBe(true);
    return (await heard()).lists[ask];
  };
  return {
    heard,
    tell,
    ready: () => expect.poll(async () => (await heard()).head?.save?.state, { timeout: 40_000 }).toBe("saved"),
    state: async (id: string) => (await heard()).states[id] ?? {},
    menu: (id: string) => answer((ask) => ({ do: "list", ask, in: "menu", id })),
    list: (id: string) => answer((ask) => ({ do: "list", ask, in: "tool", id })),
    find: (text: string) => answer((ask) => ({ do: "find", ask, text })),
  };
}

const flat = (entries: ChromeEntry[]): ChromeItem[] =>
  entries.flatMap((entry) => (entry ? [entry, ...flat(entry.items ?? [])] : []));
const named = (entries: ChromeEntry[], id: string) => flat(entries).find((entry) => entry.id === id);

test("a spreadsheet leaves its name, menus and toolbar to the program around it", async ({ page, request }) => {
  test.slow();
  const { book, entry, read } = await madeSheet(request);
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  await expect(page.locator(".editor-header, .ow-menubar, .ow-toolbar-bar")).toHaveCount(0);
  // The history can be read once the page has heard from the server what it can do.
  await expect.poll(async () => (await client.heard()).head!.off).toEqual({});
  const { head, tools, icons } = await client.heard();
  expect(head!.file).toEqual({ id: book.id, name: "Budget", kind: "sheet", starred: false });
  expect(head!.menus.map((menu) => menu.label)).toEqual(
    expect.arrayContaining(["File", "Edit", "View", "Insert", "Format", "Data", "Tools", "Help"]),
  );
  const all = tools.groups.flat();
  const bold = all.find((one) => one.id === "tool.bold")!;
  expect(bold).toMatchObject({ type: "button", label: "Bold" });
  // Every icon that is named can be drawn.
  for (const one of all) if ("icon" in one && one.icon) expect(icons[one.icon], one.id).toMatch(/^[Mm][\d.]/);
  for (const name of CHROME_OWN_ICONS) expect(icons[name], name).toMatch(/^[Mm][\d.]/);
  // Some lists have the triangle beside their icon, as in the page's own toolbar, and some have words in its place.
  expect(all.find((one) => one.id === "tool.align")).toMatchObject({ type: "menu", arrow: true });
  expect(all.find((one) => one.id === "tool.borders")).not.toHaveProperty("arrow");
  expect(all.find((one) => one.id === "tool.number")).toMatchObject({ text: "123" });

  // A cell, a button of the toolbar, and what the button then says of itself.
  await page
    .locator(".univer-host canvas:visible")
    .last()
    .click({ position: { x: 90, y: 60 } });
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

  // Keys for what the frame holds are handed to it.
  await page.keyboard.press("Alt+Slash");
  await page.keyboard.press("Control+Shift+F");
  await expect.poll(async () => (await client.heard()).keys).toEqual(["search", "hide"]);

  // What is typed next is the sheet's: the frame has taken no key.
  await page.keyboard.type("Paper");
  await page.keyboard.press("Enter");
  await expect.poll(async () => Promise.all(["A1", "A2", "A3"].map(read)), { timeout: 20_000 }).toContain("Paper");

  // The search of the menus, with where each command stands.
  const found = await client.find("bold");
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
  const { tools, icons } = await client.heard();
  // The mode of editing has its icon beside its name, and one for each mode there is.
  expect(tools.side).toMatchObject([{ type: "menu", text: "Editing", arrow: true }]);
  const modes = (await client.list(tools.side[0].id)).filter((one) => one !== null);
  expect(modes).toHaveLength(3);
  for (const one of [tools.side[0] as { icon?: string }, ...modes])
    expect(icons[one.icon!] ?? (await client.heard()).icons[one.icon!]).toMatch(/^[Mm][\d.]/);
  // The styles of a paragraph are written in themselves.
  const styles = tools.groups
    .flat()
    .find((one) => one.type === "select" && one.options.some((option) => option.label === "Heading 1"))!;
  expect(styles.type === "select" && styles.options.find((option) => option.label === "Heading 1")).toMatchObject({
    size: 19,
  });
  const insert = await client.menu("insert");
  expect(named(insert, "insert.table")).toMatchObject({ panel: "table" });
  await page
    .locator(".univer-host canvas")
    .first()
    .click({ position: { x: 300, y: 200 } });
  // A color, which the control then shows as that of the selection.
  const color = tools.groups.flat().find((one) => one.type === "color")!;
  await page.keyboard.press("ControlOrMeta+a");
  await client.tell({ do: "choose", id: color.id, value: "#ff0000" });
  await expect.poll(async () => String((await client.state(color.id)).value).toLowerCase()).toBe("#ff0000");
  await page.keyboard.press("ArrowRight");
  // The commands of a table can be used once there is one.
  expect(named(await client.menu("format"), "format.table")!.off).toBeTruthy();
  await client.tell({ do: "table", in: "menu", id: "insert.table", rows: 2, columns: 3 });
  await expect
    .poll(async () => named(await client.menu("format"), "format.table")!.off, { timeout: 20_000 })
    .toBeUndefined();
  // The toolbar follows what is selected: in a table it has the fill, the lines and what changes the rows.
  const shown = async () => (await client.heard()).tools.groups.flat().map((one) => one.id);
  await expect
    .poll(shown)
    .toEqual(
      expect.arrayContaining(["tool.fill", "tool.stroke", "tool.line-width", "tool.line-dash", "format.table.design"]),
    );
  await client.tell({ do: "choose", id: "tool.fill", value: "#00ff00" });
  await expect.poll(async () => String((await client.state("tool.fill")).value).toLowerCase()).toBe("#00ff00");
  await client.tell({ do: "pick", id: "tool.line-width", item: "tool.line-width.3" });
  await expect.poll(async () => named(await client.list("tool.line-width"), "tool.line-width.3")!.checked).toBe(true);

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

  // So do the tools of what is selected: all of them, or the one that was searched for.
  const design = named(await client.menu("format"), "format.table.design")!;
  expect(design).toMatchObject({ panel: "page" });
  await client.tell({ do: "panel", in: "menu", id: design.id, x: 200 });
  await expect(panel.getByRole("menuitem").or(panel.getByRole("menuitemcheckbox")).nth(1)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  const found = (await client.find("table")).filter((entry): entry is ChromeItem =>
    Boolean(entry?.id.startsWith("format.table.design#")),
  );
  expect(found.length).toBeGreaterThan(0);
  expect(found[0]).toMatchObject({
    label: "Table background color",
    panel: "page",
    path: expect.stringContaining(design.label),
  });
  await client.tell({ do: "panel", in: "menu", id: found[0].id, x: 200 });
  // The colors alone, and not the list of tools they stand in.
  await expect(panel.getByRole("button", { name: "#FFFFFF" })).toBeVisible();
  await expect(panel.getByRole("menuitem")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
});

test("the names are in the person's language, and what cannot be done says why", async ({ page, request }) => {
  const { book } = await madeSheet(request);
  await setLanguage(request, "zh-CN");
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  const { head, tools } = await client.heard();
  expect(head!.menus[0].label).toBe("文件");
  expect(tools.groups.flat().find((one) => one.id === "tool.bold")!.label).toBe("粗体");
  const entries = (await Promise.all(head!.menus.map((menu) => client.menu(menu.id)))).flatMap(flat);
  const off = entries.filter((entry) => entry.off !== undefined);
  expect(off.length).toBeGreaterThan(0);
  for (const entry of off) expect(entry.off, entry.id).toMatch(/[\u4e00-\u9fff]/);
});

/** What the client's script does before the page starts (apps/desktop/web/src/page.js). */
const inTheClient = (page: Page, keeps: Record<string, string>) =>
  page.addInitScript((keeps) => {
    if (window.top !== window) return;
    for (const [key, value] of Object.entries(keeps)) localStorage.setItem(key, value);
    const mark = () => {
      document.documentElement.dataset.client = "desktop";
    };
    if (document.documentElement) mark();
    else new MutationObserver(() => document.documentElement && mark()).observe(document, { childList: true });
  }, keeps);

test("in the desktop client a language that nobody chose is the client's own", async ({ page, request }) => {
  const { book } = await madeSheet(request);
  const client = await around(page);
  await inTheClient(page, { "open-workspace:locale": "zh-CN" });
  const opened = async () => {
    await page.goto(`/#/file/${book.id}`);
    await client.ready();
    return (await client.heard()).head!.menus[0].label;
  };
  expect(await opened()).toBe("文件");
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
  // What the person chose goes before it.
  await setLanguage(request, "en-US");
  await page.reload();
  await client.ready();
  await expect.poll(async () => (await client.heard()).head!.menus[0].label).toBe("File");
});

test("in the desktop client light or dark is the client's, not the account's", async ({ page, request }) => {
  const { book } = await madeSheet(request);
  const client = await around(page);
  // The account follows the system, which is light here.
  await page.emulateMedia({ colorScheme: "light" });
  await inTheClient(page, { "ow.interface.theme": "dark" });
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  const html = page.locator("html");
  await expect(html).toHaveAttribute("data-theme", "dark");
  await expect(html).toHaveClass(/univer-dark/);
  await page.evaluate(() =>
    window.dispatchEvent(new StorageEvent("storage", { key: "ow.interface.theme", newValue: "light" })),
  );
  await expect(html).toHaveAttribute("data-theme", "light");
  await expect(html).not.toHaveClass(/univer-dark/);
});

test("only the page's own window is heard, and only a frame of this version is left out", async ({ page, request }) => {
  const { book } = await madeSheet(request);
  const client = await around(page);
  await page.goto(`/#/file/${book.id}`);
  await client.ready();
  // A frame in the page asks for a star, as a site or an embedded view could.
  await page.evaluate(
    (key) =>
      new Promise<void>((done) => {
        const frame = document.createElement("iframe");
        frame.srcdoc = `<script>parent.postMessage({ ${JSON.stringify(key)}: { do: "star" } }, "*"); parent.postMessage("asked", "*");</script>`;
        window.addEventListener("message", (event) => {
          if (event.data === "asked") done();
        });
        document.body.append(frame);
      }),
    EDITOR_HEARS,
  );
  await client.tell({ do: "rename", name: "After" });
  await expect.poll(async () => (await client.heard()).head!.file.name).toBe("After");
  expect((await client.heard()).head!.file.starred).toBe(false);

  const older = await page.context().newPage();
  const other = await around(older, EDITOR_CHROME + 1);
  await older.goto(`/#/file/${book.id}`);
  await expect(older.locator(".ow-menubar")).toBeVisible({ timeout: 40_000 });
  expect((await other.heard()).head).toBeNull();
});

// WebKit draws the page in the client on macOS and Linux. It answers "auto" to the first question for the size of an
// element that has only just come into the page.
test("a slide stands in its place where a canvas' room has no size at first", async ({ page, request }) => {
  test.slow();
  const deck = await tool(request, "office_document_create", { kind: "slide", name: "Opening" });
  await page.addInitScript(() => {
    const measured = new WeakSet<Element>(),
      box = Element.prototype.getBoundingClientRect,
      ask = window.getComputedStyle;
    Element.prototype.getBoundingClientRect = function () {
      measured.add(this);
      return box.call(this);
    };
    window.getComputedStyle = (element, part) => {
      const style = ask.call(window, element, part);
      if (measured.has(element) || !(element.lastElementChild instanceof HTMLCanvasElement)) return style;
      measured.add(element);
      return new Proxy(style, {
        get(of, key) {
          const value: unknown = key === "width" || key === "height" ? "auto" : Reflect.get(of, key, of);
          return typeof value === "function" ? value.bind(of) : value;
        },
      });
    };
  });
  const client = await around(page);
  await page.goto(`/#/file/${deck.id}`);
  await client.ready();
  // The ground around the slide reaches into the canvas' last corner, and does not when the slide stands half a page away.
  const corner = () =>
    page
      .locator("[data-slide-canvas-host] > canvas")
      .evaluate(
        (canvas: HTMLCanvasElement) =>
          canvas.getContext("2d")!.getImageData(canvas.width - 40, canvas.height - 40, 1, 1).data[3],
      );
  await expect.poll(corner).toBe(255);
});

test("the projects of a file are left to the program around it", async ({ page, request }) => {
  test.slow();
  const { book } = await madeSheet(request);
  const project = await tool(request, "projects_project_create", { title: "Harbor opening" });
  try {
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "drive.file", id: book.id },
      bindingRole: "primary_artifact",
    });
    const own = page.getByRole("button", { name: "Projects", exact: true });
    // The page's own frame has them.
    const plain = await page.context().newPage();
    await plain.goto(`/#/file/${book.id}`);
    await expect(
      plain.locator(".editor-header-actions").getByRole("button", { name: "Projects", exact: true }),
    ).toBeVisible({ timeout: 40_000 });
    await plain.close();

    const client = await around(page);
    await page.goto(`/#/file/${book.id}`);
    await client.ready();
    // As long as the page's own frame took to show them once its file stood.
    await page.waitForTimeout(3_000);
    await expect(own).toHaveCount(0);
  } finally {
    await tool(request, "projects_project_archive", { projectId: project.id });
  }
});

test("the page prepares the editors before a file is opened", async ({ page }) => {
  const loaded: string[] = [];
  page.on("request", (request) => loaded.push(new URL(request.url()).pathname));
  await page.goto("/#/prepare?kinds=sheet,doc");
  await expect(page.locator("html")).toHaveAttribute("data-prepared", "sheet doc", { timeout: 60_000 });
  expect(loaded.some((path) => /\/sheet-/.test(path))).toBe(true);
  expect(loaded.some((path) => /\/doc-/.test(path))).toBe(true);
});

test("a page inside the desktop client leaves ringing, urgent notices and listening to the client", async ({
  page,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => {
    const id = request.url().match(/capabilities\/([a-z.]+)$/i)?.[1];
    if (id) asked.push(id);
  });
  await page.goto("/#/drive");
  await expect.poll(() => asked.includes("rtc.call.ringing")).toBe(true);

  await page.addInitScript(() => {
    const say = () => {
      document.documentElement.dataset.client = "desktop";
    };
    if (document.documentElement) say();
    else
      new MutationObserver((_, seen) => {
        if (document.documentElement) {
          say();
          seen.disconnect();
        }
      }).observe(document, { childList: true });
  });
  asked.length = 0;
  await page.reload();
  await expect(page.locator("main")).toBeVisible();
  await page.waitForLoadState("networkidle");
  expect(asked.length).toBeGreaterThan(0);
  expect(
    asked.filter((id) => /^(rtc\.call\.ringing|notifications\.attention\.nextCard|models\.voice\.get)$/i.test(id)),
  ).toEqual([]);
});
