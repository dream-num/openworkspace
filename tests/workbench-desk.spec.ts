import { expect, test } from "@playwright/test";
import type { APIRequestContext, Locator, Page } from "@playwright/test";
import type { Desk, DeskWidget } from "../platform/core/src/desk";
import { call, closeAccounts, prepareAccounts, visit } from "./support/accounts";
import { colors, expectContrast } from "./support/contrast";
import { resetPreferences, setLanguage } from "./support/localization";
import { SERVER, startEmpty, tool } from "./support/workspace";

const capability = (request: APIRequestContext, id: string, data: object = {}) =>
  request.post(`${SERVER}/workspace-api/capabilities/${id}`, { data });
const desk = async (request: APIRequestContext) =>
  (await (await capability(request, "workbench.desk.get")).json()) as Desk;
async function arrange(request: APIRequestContext, widgets: DeskWidget[]) {
  const { version: expectedVersion } = await desk(request);
  expect((await capability(request, "workbench.desk.update", { widgets, expectedVersion })).ok()).toBeTruthy();
}
const order = async (request: APIRequestContext) =>
  (await desk(request)).widgets.map(({ widget, size }) => `${widget}:${size}`);
/** Two widgets that fill one row: what most tests arrange. The desk everyone starts with has a test of its own. */
const pair: DeskWidget[] = [
  { widget: "calendar.agenda", size: "small" },
  { widget: "workbench.rhythm", size: "medium" },
];
const standard = pair.map(({ widget, size }) => `${widget}:${size}`);
async function clear(request: APIRequestContext) {
  const { version: expectedVersion, isDefault } = await desk(request);
  if (!isDefault) await capability(request, "workbench.desk.restore", { version: 0, expectedVersion });
}

test.beforeEach(async ({ request }) => {
  await startEmpty({ request });
  await clear(request);
  await arrange(request, pair);
});
test.afterEach(resetPreferences);

const tile = (page: Page, id: string) => page.locator(`[data-widget="${id}"]`);
/** A widget travels to its place, so its box is read once it has arrived. */
async function box(control: Locator) {
  await control.evaluate((element) => Promise.allSettled(element.getAnimations().map(({ finished }) => finished)));
  return (await control.boundingBox())!;
}
/** What earlier tests left in the calendar does not reach the page. */
const emptyCalendar = (page: Page) =>
  page.route("**/capabilities/calendar.event.list", (route) => route.fulfill({ json: { occurrences: [] } }));
async function open(page: Page, pack = "google") {
  await page.goto(`/?pack=${pack}#/workbench`);
  await expect(tile(page, "calendar.agenda").or(tile(page, "workbench.rhythm")).first()).toBeVisible();
}

test("editing keeps the same cards, locks their actions and moves only visible widgets", async ({ page, request }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await arrange(request, [
    pair[0],
    { widget: "projects.progress", size: "medium" },
    { widget: "todos.tasks", size: "medium" },
  ]);
  await emptyCalendar(page);
  await page.route("**/capabilities/projects.project.list", (route) => route.fulfill({ json: { goals: [] } }));
  await open(page);
  const agenda = tile(page, "calendar.agenda");
  const tasks = tile(page, "todos.tasks");
  const card = agenda.locator(".wd-body");
  const add = tasks.getByRole("button", { name: "Add a task under Today" });
  await expect(add).toBeVisible();
  await expect(tile(page, "projects.progress")).toHaveAttribute("hidden", "");
  await agenda.hover();
  await expect(page.locator(".wd-more")).toHaveCount(0);
  await expect(card).toHaveCSS("outline-style", "none");
  const before = [await box(agenda), await box(tasks)];
  const action = await box(add);
  const { version } = await desk(request);
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  await expect(page.locator(".wd-board > .wd-tile:visible")).toHaveCount(2);
  await expect(page.locator(".wd-board .wd-body[inert]:visible")).toHaveCount(2);
  await expect(card).toHaveCSS("outline-style", "solid");
  await expect(card).not.toHaveCSS("animation-name", "none");
  await expect(card).toHaveCSS("animation-iteration-count", "1");
  expect([await box(agenda), await box(tasks)]).toEqual(before);
  await page.mouse.click(action.x + action.width / 2, action.y + action.height / 2);
  await expect(tasks.locator(".tw-add")).toHaveCount(0);
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(card).toHaveCSS("outline-style", "none");
  expect((await desk(request)).version).toBe(version);
  await add.click();
  await expect(tasks.getByRole("textbox", { name: "Add a task" })).toBeVisible();

  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  await expect(card).toHaveCSS("outline-style", "solid");
  await expect(card).toHaveCSS("animation-name", "none");
  const resting = await card.evaluate((element) => getComputedStyle(element).outlineColor);
  await agenda.hover();
  await expect(card).not.toHaveCSS("outline-color", resting);
  await page.getByRole("button", { name: "Options for Calendar" }).click();
  await expect(page.getByRole("menuitem", { name: "Move earlier" })).toHaveAttribute("data-disabled", "");
  await page.getByRole("menuitem", { name: "Move later" }).click();
  await expect
    .poll(() => order(request))
    .toEqual(["todos.tasks:medium", "projects.progress:medium", "calendar.agenda:small"]);
  await expect(tile(page, "projects.progress")).toBeHidden();
});

test("menu moves skip invisible steps and undo restores the exact order and focus", async ({ page, request }) => {
  const row: DeskWidget[] = [pair[1], pair[0], { widget: "todos.tasks", size: "medium" }];
  await arrange(request, row);
  await open(page);
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  const agenda = tile(page, "calendar.agenda");
  await agenda.hover();
  await agenda.locator(".wd-more").click();
  await expect(page.getByRole("menuitem", { name: "Move later" })).toHaveAttribute("data-disabled", "");
  await page.keyboard.press("Escape");
  const tasks = tile(page, "todos.tasks");
  const before = await box(tasks);
  await tasks.hover();
  await tasks.locator(".wd-more").click();
  await page.getByRole("menuitem", { name: "Move earlier" }).click();
  await expect.poll(async () => (await desk(request)).widgets).toEqual([row[2], row[0], row[1]]);
  expect((await box(tasks)).y).toBeLessThan(before.y);
  await expect(page.locator(".wd-saved")).toHaveText("Saved");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(tasks).toBeFocused();
  await expect.poll(async () => (await desk(request)).widgets).toEqual(row);
  expect(await box(tasks)).toEqual(before);
});

test("a size preview can be dismissed, applied and undone", async ({ page, request }) => {
  await open(page);
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  const agenda = tile(page, "calendar.agenda");
  const preview = async () => {
    await agenda.hover();
    await agenda.locator(".wd-more").click();
    await expect(page.getByRole("menuitemcheckbox", { name: "Small" })).toContainText("2 × 2");
    await page.getByRole("menuitem", { name: "Preview sizes" }).click();
    const dialog = page.getByRole("dialog", { name: /Preview sizes.*Calendar/ });
    await expect(dialog.getByRole("radio", { name: "Small" })).toBeChecked();
    await dialog.getByRole("radio", { name: "Medium" }).check();
    await expect(dialog.getByRole("img", { name: /Calendar, Medium/ })).toBeVisible();
    return dialog;
  };
  await preview();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await order(request)).toEqual(standard);
  const dialog = await preview();
  await dialog.getByRole("button", { name: "Use this size" }).click();
  await expect.poll(() => order(request)).toEqual(["calendar.agenda:medium", standard[1]]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect.poll(() => order(request)).toEqual(standard);
});

test("an empty widget explains when it will appear and can be removed from the gallery", async ({ page, request }) => {
  await page.route("**/capabilities/projects.project.list", (route) => route.fulfill({ json: { goals: [] } }));
  await open(page);
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  const gallery = async () => {
    await page.getByRole("button", { name: "Add widget", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Add widget" });
    await dialog.getByRole("radio", { name: "Projects", exact: true }).check();
    return dialog;
  };
  await (await gallery()).getByRole("button", { name: "Add", exact: true }).click();
  const notice = "Projects added. It will appear when it has content.";
  await expect(page.locator(".wd-note")).toContainText(notice);
  await expect(tile(page, "projects.progress")).toHaveAttribute("hidden", "");
  const dialog = await gallery();
  await expect(dialog.getByRole("status")).toHaveText(notice);
  await dialog.getByRole("button", { name: "Remove from desk" }).click();
  await expect.poll(() => order(request)).toEqual(standard);
  await expect(tile(page, "projects.progress")).toHaveCount(0);
});

test("a person arranges the desk with the mouse, and it is the same after a reload and for programs", async ({
  page,
  request,
}) => {
  await emptyCalendar(page);
  await page.goto("/#/workbench");
  const agenda = tile(page, "calendar.agenda");
  const rhythm = tile(page, "workbench.rhythm");
  await expect(agenda).toContainText("Nothing planned for the next seven days");
  await expect(rhythm.getByRole("img")).toBeVisible();
  // One full row of six columns.
  const [first, second] = [await box(agenda), await box(rhythm)];
  expect(second.y).toBe(first.y);
  expect(Math.round((second.width / first.width) * 10) / 10).toBe(2);

  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  await page.mouse.move(second.x + 200, second.y + 60);
  await page.mouse.down();
  await page.mouse.move(first.x + 60, first.y + 60, { steps: 8 });
  await expect(rhythm).toHaveAttribute("data-held", "move");
  const landing = page.locator(".wd-landing");
  await expect(landing).toBeVisible();
  const target = await box(landing);
  // The others make room while it is held.
  await expect.poll(async () => (await box(agenda)).x).toBeGreaterThan(first.x + first.width);
  await page.mouse.up();
  await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium", "calendar.agenda:small"]);
  await expect(landing).toHaveCount(0);
  expect(await box(rhythm)).toEqual(target);
  expect((await box(rhythm)).x).toBe(first.x);

  // Held, moved and put back with Escape: nothing is saved.
  const { version } = await desk(request);
  const held = await box(agenda);
  await page.mouse.move(held.x + 60, held.y + 60);
  await page.mouse.down();
  await page.mouse.move(first.x + 20, first.y + 60, { steps: 8 });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(landing).toHaveCount(0);
  expect(await box(agenda)).toEqual(held);
  expect((await desk(request)).version).toBe(version);
  await expect(page.getByRole("button", { name: "Done", exact: true })).toBeVisible();

  // Dragging from the former resize corner also moves the whole widget.
  await page.mouse.move(held.x + held.width - 12, held.y + held.height - 12);
  await page.mouse.down();
  await page.mouse.move(held.x + 90, held.y + 60, { steps: 8 });
  await expect(agenda).toHaveAttribute("data-held", "move");
  await expect(agenda).toHaveAttribute("data-size", "small");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  const options = page.getByRole("button", { name: "Options for Calendar" });
  await agenda.hover();
  await options.click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Small" })).toBeChecked();
  await page.getByRole("menuitemcheckbox", { name: "Mini" }).click();
  await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium", "calendar.agenda:icon"]);
  expect((await box(agenda)).height).toBeLessThan(held.height / 1.8);

  await agenda.hover();
  await options.click();
  await page.getByRole("menuitem", { name: "Remove" }).click();
  await expect(agenda).toHaveCount(0);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(agenda).toBeVisible();
  await agenda.hover();
  await options.click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Mini" })).toBeChecked();
  await page.getByRole("menuitemcheckbox", { name: "Medium" }).click();
  const wanted = ["workbench.rhythm:medium", "calendar.agenda:medium"];
  await expect.poll(() => order(request)).toEqual(wanted);
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await agenda.hover();
  await expect(options).toHaveCount(0);

  await page.reload();
  await expect(agenda).toHaveAttribute("data-size", "medium");
  expect((await box(rhythm)).y).toBeLessThan((await box(agenda)).y);
  const seen = (await tool(request, "workbench_desk_get", {})) as Desk;
  expect(seen.widgets.map(({ widget, size }) => `${widget}:${size}`)).toEqual(wanted);
  expect(seen).toEqual(await desk(request));
});

test("a person takes a template and a background after seeing both, and takes them back", async ({ page, request }) => {
  await clear(request);
  const { templates, widgets, backdrop, isDefault } = await desk(request);
  expect([backdrop, isDefault, templates[0].widgets]).toEqual(["calm", true, widgets]);
  await open(page);
  await expect(page.locator(".wd-tile")).toHaveCount(widgets.length);
  const looks = async () => {
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await page.getByRole("button", { name: "Templates and background", exact: true }).click();
    return page.getByRole("dialog", { name: "Templates and background" });
  };
  const dialog = await looks();
  await expect(dialog.getByRole("radio", { name: /^Everyday/ })).toBeChecked();
  await expect(dialog.getByRole("button", { name: "In use" })).toBeDisabled();
  // Each is shown whole, with the widgets the person would get, and none of them fails on its sample.
  for (const template of templates) {
    await dialog.getByRole("radio", { name: new RegExp("^" + template.label) }).check();
    const scene = dialog.getByRole("img", { name: new RegExp(`^Preview of ${template.label} `) });
    await expect(scene.locator(".wd-tile")).toHaveCount(template.widgets.length);
    await expect(scene.locator(".wd-body > .wk, .wd-body > *").first()).toBeVisible();
    await expect(scene.locator(".ow-widget-problem")).toHaveCount(0);
  }
  const people = templates.find(({ id }) => id === "people")!;
  await dialog.getByRole("radio", { name: new RegExp("^" + people.label) }).check();
  await expect(dialog.locator(".wd-notice")).toContainText("You can undo it");
  await dialog.getByRole("radio", { name: "Still lake" }).check();
  expect((await desk(request)).isDefault, "nothing is saved while one looks").toBe(true);
  await dialog.getByRole("button", { name: "Use this" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".wd-picture > i")).toHaveCSS("background-image", /lake/);
  await expect
    .poll(async () => {
      const { widgets, backdrop } = await desk(request);
      return { widgets, backdrop };
    })
    .toEqual({ widgets: people.widgets, backdrop: "lake" });
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(page.locator(".wd-picture")).toHaveCount(0);
  await expect.poll(async () => (await desk(request)).widgets).toEqual(widgets);

  // Only the background: the widgets stay where the person put them. A program can do the same.
  await arrange(request, pair);
  await expect(page.locator(".wd-tile")).toHaveCount(2);
  const again = await looks();
  await expect(again.getByRole("radio", { name: /^As it is now/ })).toBeChecked();
  // Glass needs a picture to show, and one switch turns it on for every card.
  await expect(again.getByRole("switch", { name: "Frosted glass" })).toBeDisabled();
  await again.getByRole("radio", { name: "Dunes" }).check();
  await expect(
    again.getByRole("switch", { name: "Frosted glass" }),
    "a picture brings the glass with it",
  ).toBeChecked();
  await again.getByRole("button", { name: "Use this" }).click();
  await expect.poll(async () => (await desk(request)).backdrop).toBe("dunes");
  expect((await desk(request)).glass).toBe(true);
  await expect(page.locator(".wd-glass > img")).toHaveCount(2);
  // The picture in a card lies exactly where the background has it, whatever is scrolled or moved.
  const apart = () =>
    page.locator(".wd-glass > img").evaluateAll((images) => {
      const under = document.querySelector(".wd-picture > i")!.getBoundingClientRect();
      return Math.max(
        ...images.map((image) => {
          const { left, top } = image.getBoundingClientRect();
          return Math.max(Math.abs(left - under.left), Math.abs(top - under.top));
        }),
      );
    });
  await expect.poll(apart).toBeLessThan(1);
  await page.setViewportSize({ width: 1000, height: 420 });
  await page.locator(".wd").evaluate((node) => {
    for (let at: Element | null = node; at; at = at.parentElement) at.scrollTop = 120;
  });
  await expect.poll(apart).toBeLessThan(1);
  await page.setViewportSize({ width: 1280, height: 720 });
  expect(await order(request)).toEqual(standard);
  const { version: expectedVersion } = await desk(request);
  await tool(request, "workbench_desk_update", { widgets: pair, backdrop: "sea", glass: false, expectedVersion });
  await expect(page.locator(".wd-picture > i")).toHaveCSS("background-image", /sea/);
  await expect(page.locator(".wd-glass")).toHaveCount(0);
  // The words of the header stand on the picture.
  for (const text of await page.locator(".wd h1, .wd-head time:visible, .wb-entry").all()) await expectContrast(text);
  // The first template on the clean background is what everyone starts with.
  const last = await looks();
  await last.getByRole("radio", { name: /^Everyday/ }).check();
  // Glass turned off is a wish of the person's, so only without one is this the desk everyone has.
  await last.getByRole("switch", { name: "Frosted glass" }).click();
  await last.getByRole("radio", { name: "Clean" }).check();
  await last.getByRole("button", { name: "Use this" }).click();
  await expect.poll(async () => (await desk(request)).isDefault).toBe(true);
});

test("a person's own picture comes from Drive, stays on the device, and goes when its file does", async ({
  page,
  request,
}) => {
  await open(page);
  const looks = async () => {
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await page.getByRole("button", { name: "Templates and background", exact: true }).click();
    return page.getByRole("dialog", { name: "Templates and background" });
  };
  const upload = async (dialog: Locator, file: { name: string; mimeType: string; buffer: Buffer }) => {
    await dialog.getByRole("button", { name: "My picture" }).click();
    const picker = page.getByRole("dialog", { name: "Choose a background" });
    await picker.getByRole("tab", { name: "Upload" }).click();
    await picker.locator('input[type="file"]').setInputFiles(file);
    await expect(picker.getByText("Uploaded", { exact: true })).toBeVisible();
    await picker.getByRole("button", { name: "Select", exact: true }).click();
    await expect(picker).toHaveCount(0);
  };
  // A night picture: nearly black, with a bright moon.
  const night = Buffer.from(
    await page.evaluate(() => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 1600, height: 1000 });
      const paint = canvas.getContext("2d")!;
      paint.fillStyle = "#060a14";
      paint.fillRect(0, 0, 1600, 1000);
      paint.fillStyle = "#fffbe6";
      paint.fillRect(1100, 100, 200, 200);
      return canvas.toDataURL("image/jpeg").split(",")[1];
    }),
    "base64",
  );
  const dialog = await looks();
  await expect(dialog.getByRole("radio", { name: "My picture" })).toHaveCount(0);
  await upload(dialog, { name: "not-a-picture.png", mimeType: "image/png", buffer: Buffer.from("text") });
  await expect(dialog.getByRole("alert")).toHaveText(
    "This picture can’t be opened. Choose a JPEG, PNG or WebP picture.",
  );
  await expect(dialog.getByRole("button", { name: "Use this" })).toBeDisabled();
  await upload(dialog, { name: "night.jpg", mimeType: "image/jpeg", buffer: night });
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(dialog.getByRole("radio", { name: "My picture" })).toBeChecked();
  await expect(dialog.locator(".wd-scene .wd-picture > i")).toHaveCSS("background-image", /blob:/);
  await expect(dialog.getByRole("switch", { name: "Frosted glass" })).toBeChecked();
  expect((await desk(request)).backdrop, "nothing is saved while one looks").toBe("calm");
  await dialog.getByRole("button", { name: "Use this" }).click();
  await expect(page.locator(".wd-picture > i")).toHaveCSS("background-image", /blob:/);
  await expect(page.locator(".wd-glass > img")).toHaveCount(2);
  await expect.poll(async () => (await desk(request)).backdrop).toBe("own");

  // The picture is an ordinary file in the person's Drive, in a folder of the Workbench. The desk only names it.
  const { picture } = await desk(request);
  const files = (await (await capability(request, "drive.file.list")).json()) as {
    id: string;
    name: string;
    parentId: string | null;
  }[];
  const named = (id: string | null | undefined) => files.find((file) => file.id === id);
  const [file, folder] = [named(picture), named(named(picture)?.parentId)];
  expect([file?.name, folder?.name, named(folder?.parentId)?.name]).toEqual(["night.jpg", "Backgrounds", "Workbench"]);

  // Over black, the words of the header and of the cards stay readable in both themes.
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await expect(page.locator(":root")).toHaveAttribute("data-theme", colorScheme);
    for (const text of await page
      .locator(".wd h1, .wd-head time:visible, .wb-entry, .wd .wk-note:visible, .wd .wk-title:visible")
      .all())
      await expectContrast(text);
  }

  // The device has it now: a page opened again does not read the file a second time, which Drive records as a download.
  const readings: string[] = [];
  page.on("request", (asked) => {
    if (asked.url().includes(`/files/${picture}/content`)) readings.push(asked.url());
  });
  await expect.poll(() => page.evaluate(() => localStorage.getItem("open-workspace.workbench.picture"))).not.toBeNull();
  await page.reload();
  await expect(page.locator(".wd-picture > i")).toHaveCSS("background-image", /blob:/);
  expect(readings).toEqual([]);

  // Glass that was turned off stays off with the next picture.
  const plain = await looks();
  await plain.getByRole("switch", { name: "Frosted glass" }).click();
  await plain.getByRole("button", { name: "Use this" }).click();
  await expect(page.locator(".wd-glass")).toHaveCount(0);
  const other = await looks();
  await other.getByRole("radio", { name: "Morning sea" }).check();
  await expect(other.getByRole("switch", { name: "Frosted glass" })).not.toBeChecked();
  await other.getByRole("radio", { name: "My picture" }).check();
  await page.keyboard.press("Escape");
  await expect(other).toHaveCount(0);

  // Moved to Trash, it leaves the desk and the device, and is not offered any more.
  expect((await capability(request, "drive.file.trash", { id: picture })).ok()).toBe(true);
  await page.reload();
  await expect(tile(page, "workbench.rhythm")).toBeVisible();
  await expect(page.locator(".wd-picture")).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => localStorage.getItem("open-workspace.workbench.picture"))).toBeNull();
  const after = await looks();
  await expect(after.getByRole("radio", { name: "Clean" })).toBeChecked();
  await expect(after.getByRole("radio", { name: "My picture" })).toHaveCount(0);
});

test("the desk is arranged from the keyboard, with each step announced", async ({ page, request }) => {
  await open(page);
  await page.getByRole("button", { name: "Edit layout", exact: true }).press("Enter");
  const agenda = tile(page, "calendar.agenda");
  await expect(agenda).toHaveAccessibleDescription(/Arrow keys move/);
  await agenda.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".wd-note[role=status] .ow-ui-snackbar-text")).toHaveText(
    "Calendar moved to position 2 of 2",
  );
  await expect(agenda).toBeFocused();
  await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium", "calendar.agenda:small"]);
  await page.keyboard.press("+");
  await page.keyboard.press("Delete");
  await expect(agenda).toHaveAttribute("data-size", "small");
  await page.keyboard.press("Tab");
  const options = page.getByRole("button", { name: "Options for Calendar" });
  const firstSize = page.getByRole("menuitemcheckbox", { name: "Mini" });
  await expect(options).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(firstSize).toBeFocused();
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("menuitemcheckbox", { name: "Medium" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator(".wd-note[role=status] .ow-ui-snackbar-text")).toHaveText("Calendar: Medium");
  await expect(options).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("ArrowUp");
  await expect.poll(() => order(request)).toEqual(["calendar.agenda:medium", "workbench.rhythm:medium"]);
  await page.keyboard.press("Tab");
  await expect(options).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(firstSize).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.getByRole("menuitem", { name: "Remove" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(agenda).toHaveCount(0);
  await expect(tile(page, "workbench.rhythm")).toBeFocused();
  await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium"]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Edit layout", exact: true })).toBeFocused();
});

test("a removed widget is put back from the dialog, and an empty desk says how to begin", async ({ page, request }) => {
  await arrange(request, []);
  await page.goto("/#/workbench?view=desk");
  await expect(page.getByText("There are no widgets here yet.")).toBeVisible();
  await page.getByRole("button", { name: "Add widget", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Add widget" });
  // Everything the server offers is here, and nothing it does not.
  const { available } = await desk(request);
  await expect(dialog.locator('input[name="wd-widget"]')).toHaveCount(available.length);
  for (const { label } of available)
    await expect(dialog.getByRole("radio", { name: label, exact: true })).toBeAttached();
  for (const { label, sizes } of available) {
    await dialog.getByRole("radio", { name: label, exact: true }).check();
    for (const size of sizes) {
      const word = size === "icon" ? "Mini" : size === "xlarge" ? "Extra large" : size[0].toUpperCase() + size.slice(1);
      await dialog.getByRole("radio", { name: word, exact: true }).check();
      const model = dialog.getByRole("img", { name: `${label}, ${word}, with sample content` });
      await expect(model.locator(".wd-body")).toBeVisible();
      await expect(model.locator(".ow-widget-problem")).toHaveCount(0);
      const [stage, card] = [(await model.boundingBox())!, (await model.locator(".wd-body").boundingBox())!];
      expect(card.width).toBeLessThanOrEqual(stage.width);
      expect(card.height).toBeLessThanOrEqual(stage.height);
    }
  }
  await dialog.getByRole("radio", { name: "Calendar", exact: true }).check();
  await dialog.getByRole("radio", { name: "Mini", exact: true }).check();
  await dialog.getByRole("button", { name: "Add", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "icon");
  await expect.poll(() => order(request)).toEqual(["calendar.agenda:icon"]);
});

test("an open desk follows a program, and a change made on an old one is refused", async ({ page, request }) => {
  await open(page);
  const { version } = await desk(request);
  const rhythmFirst = [
    { widget: "workbench.rhythm", size: "small" },
    { widget: "calendar.agenda", size: "small" },
  ];
  const { version: next } = (await tool(request, "workbench_desk_update", {
    widgets: rhythmFirst,
    expectedVersion: version,
  })) as Desk;
  await expect(tile(page, "workbench.rhythm")).toHaveAttribute("data-size", "small");

  const stale = await capability(request, "workbench.desk.update", { widgets: [], expectedVersion: version });
  expect(stale.status()).toBe(409);
  expect(await stale.json()).toMatchObject({ code: "conflict", detail: { version: next } });

  // The page misses the news and saves on what it last read: it shows the other arrangement and says so.
  await page.route(
    "**/capabilities/workbench.desk.update",
    async (route) => {
      await arrange(request, [{ widget: "calendar.agenda", size: "medium" }]);
      await route.continue();
    },
    { times: 1 },
  );
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  await tile(page, "workbench.rhythm").hover();
  await page.getByRole("button", { name: "Options for Work rhythm" }).click();
  await page.getByRole("menuitemcheckbox", { name: "Medium" }).click();
  await expect(page.getByText(/changed in another window or by your agent/)).toBeVisible();
  await expect(page.locator(".wd-saved")).toHaveCount(0);
  await expect(tile(page, "workbench.rhythm")).toHaveCount(0);
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");
  expect(await order(request)).toEqual(["calendar.agenda:medium"]);

  // A save that does not arrive puts the desk back to what is saved.
  await page.route("**/capabilities/workbench.desk.update", (route) => route.abort());
  await tile(page, "calendar.agenda").hover();
  await page.getByRole("button", { name: "Options for Calendar" }).click();
  await page.getByRole("menuitemcheckbox", { name: "Small" }).click();
  await expect(page.getByText("The change to your layout could not be saved.")).toBeVisible();
  await expect(page.locator(".wd-saved")).toHaveCount(0);
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");
});

test("a widget of an app that is turned off leaves the desk and returns to its place", async ({ page, request }) => {
  const key = "workspace.servicesOff";
  const own = async () =>
    (
      (await (await capability(request, "admin.setting.list", { scope: "organization" })).json()) as {
        key: string;
        own?: { version: number };
      }[]
    ).find((setting) => setting.key === key)?.own?.version ?? 0;
  expect(
    (
      await capability(request, "admin.setting.change", { key, value: ["calendar"], expectedVersion: await own() })
    ).ok(),
  ).toBeTruthy();
  try {
    await open(page);
    await expect(tile(page, "calendar.agenda")).toHaveCount(0);
    const { available, templates } = await desk(request);
    expect(available.map(({ id }) => id)).toContain("workbench.rhythm");
    for (const id of [
      ...available.map(({ id }) => id),
      ...templates.flatMap(({ widgets }) => widgets.map(({ widget }) => widget)),
    ])
      expect(id).not.toMatch(/^calendar\./);
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await tile(page, "workbench.rhythm").hover();
    await page.getByRole("button", { name: "Options for Work rhythm" }).click();
    await page.getByRole("menuitemcheckbox", { name: "Small" }).click();
    await expect.poll(() => order(request)).toEqual(["calendar.agenda:small", "workbench.rhythm:small"]);
  } finally {
    expect(
      (await capability(request, "admin.setting.change", { key, lock: null, expectedVersion: await own() })).ok(),
    ).toBeTruthy();
  }
  await page.reload();
  await expect(tile(page, "calendar.agenda")).toBeVisible();
});

test("a new background keeps the place of a widget whose app is off", async ({ page, request }) => {
  const key = "workspace.servicesOff";
  const own = async () =>
    (
      (await (await capability(request, "admin.setting.list", { scope: "organization" })).json()) as {
        key: string;
        own?: { version: number };
      }[]
    ).find((setting) => setting.key === key)?.own?.version ?? 0;
  await clear(request);
  const before = await order(request);
  expect(
    (
      await capability(request, "admin.setting.change", { key, value: ["calendar"], expectedVersion: await own() })
    ).ok(),
  ).toBeTruthy();
  try {
    await page.goto("/#/workbench");
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await page.getByRole("button", { name: "Templates and background", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Templates and background" });
    await expect(dialog.getByRole("radio", { name: /^Everyday/ })).toBeChecked();
    await dialog.getByRole("radio", { name: "Dunes" }).check();
    await dialog.getByRole("button", { name: "Use this" }).click();
    await expect(page.getByText("The background was changed")).toBeVisible();
    await expect.poll(async () => (await desk(request)).backdrop).toBe("dunes");
    expect(await order(request)).toEqual(before);
  } finally {
    expect(
      (await capability(request, "admin.setting.change", { key, lock: null, expectedVersion: await own() })).ok(),
    ).toBeTruthy();
  }
});

test("a widget leaves with the suite its app belongs to, and returns to its place", async ({ page, request }) => {
  const suite = async (enabled: boolean) =>
    expect(
      (await capability(request, "admin.featureSuites.set", { suiteId: "projects.core", enabled })).ok(),
    ).toBeTruthy();
  await arrange(request, [...pair, { widget: "projects.progress", size: "small" }]);
  await suite(false);
  try {
    await open(page);
    await expect(tile(page, "projects.progress")).toHaveCount(0);
    expect(await order(request)).toContain("projects.progress:small");
  } finally {
    await suite(true);
  }
  const title = "Desk project " + Date.now();
  const project = await (await capability(request, "projects.project.create", { title })).json();
  try {
    await page.reload();
    const progress = tile(page, "projects.progress");
    await expect(progress).toContainText(title);
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await expect(progress).toBeVisible();
    await expect(progress).toHaveAttribute("data-size", "small");
  } finally {
    await capability(request, "projects.project.archive", { projectId: project.id });
  }
});

test("a slow answer does not put back an older desk, and an offer to undo goes when the desk changes elsewhere", async ({
  page,
  request,
}) => {
  await open(page);
  let answer = () => {};
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  let asked = false;
  await page.route(
    "**/capabilities/workbench.desk.get",
    async (route) => {
      const response = await route.fetch();
      asked = true;
      await held;
      await route.fulfill({ response });
    },
    { times: 1 },
  );
  await arrange(request, [{ widget: "calendar.agenda", size: "icon" }]);
  await expect.poll(() => asked).toBe(true);
  await arrange(request, [{ widget: "calendar.agenda", size: "medium" }]);
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");
  const late = page.waitForResponse("**/capabilities/workbench.desk.get");
  answer();
  await late;
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");

  await arrange(request, pair);
  await expect(page.locator(".wd-tile")).toHaveCount(2);
  await page.getByRole("button", { name: "Edit layout", exact: true }).click();
  await tile(page, "workbench.rhythm").hover();
  await page.getByRole("button", { name: "Options for Work rhythm" }).click();
  await page.getByRole("menuitem", { name: "Remove" }).click();
  const offer = page.getByRole("button", { name: "Undo", exact: true });
  await expect(offer).toBeVisible();
  await expect.poll(() => order(request)).toEqual(["calendar.agenda:small"]);
  await arrange(request, [{ widget: "calendar.agenda", size: "medium" }]);
  await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");
  await expect(offer).toHaveCount(0);
  await expect(page.getByText("Work rhythm removed")).toBeVisible();
});

test("a widget that cannot be read says so and tries again, and the rest of the desk stays", async ({ page }) => {
  await emptyCalendar(page);
  await page.route("**/capabilities/workbench.activity.list", (route) => route.abort());
  await open(page);
  const rhythm = tile(page, "workbench.rhythm");
  await expect(rhythm).toContainText("This widget could not be loaded.");
  await expect(tile(page, "calendar.agenda")).toContainText("Nothing planned");
  await page.unroute("**/capabilities/workbench.activity.list");
  await rhythm.getByRole("button", { name: "Try again" }).click();
  await expect(rhythm.getByRole("img")).toBeVisible();
});

test("the desk and the responsibilities lead to each other, on a phone by a symbol", async ({ page }) => {
  await emptyCalendar(page);
  // Somebody waits for this person's decision.
  await page.route("**/capabilities/workspace.request.list", (route) =>
    route.fulfill({ json: [{ id: "r1", kind: "access", mayDecide: true, state: "waiting" }] }),
  );
  const link = (name: string) => page.getByRole("main").getByRole("link", { name });
  const title = (name: string) => page.getByRole("heading", { level: 1, name, exact: true });
  for (const width of [1280, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto("about:blank");
    await open(page);
    await expect(title("My work")).toBeVisible();
    await expect(link("My responsibilities").getByRole("img", { name: "Needs my review" })).toBeVisible();
    const { width: wide, height } = await box(link("My responsibilities"));
    expect(height).toBeGreaterThanOrEqual(40);
    if (width === 390) expect(wide).toBe(40);
    await link("My responsibilities").click();
    await expect(title("My responsibilities")).toBeVisible();
    await link("My work").click();
    await expect(tile(page, "workbench.rhythm")).toBeVisible();
    // While the layout is edited nothing in the header leads away.
    await page.getByRole("button", { name: "Edit layout", exact: true }).click();
    await expect(link("My responsibilities")).toHaveCount(0);
    await page.getByRole("button", { name: "Done", exact: true }).click();
  }
});

test("work rhythm shows its totals once something was recorded, and a sentence until then", async ({ page }) => {
  await emptyCalendar(page);
  const facts: object[] = [];
  await page.route("**/capabilities/workbench.activity.list", (route) =>
    route.fulfill({ json: { facts, retentionDays: 90 } }),
  );
  await open(page);
  const rhythm = tile(page, "workbench.rhythm");
  await expect(rhythm).toHaveAttribute("data-size", "medium");
  await expect(rhythm).toContainText("Your recorded work will appear here");
  await expect(rhythm).not.toContainText("Tasks done");
  facts.push({ source: "tasks", id: "t1", at: Date.now() - 1000, action: "completed" });
  await page.reload();
  await expect(rhythm).toContainText("Tasks done");
  await expect(rhythm).not.toContainText("Your recorded work will appear here");
  // Without a secretary the numbers are only numbers.
  await expect(rhythm.getByRole("button", { name: "This week" })).toHaveCount(0);
});

test("the calendar widget shows the next event and joins a meeting that is about to begin", async ({
  page,
  request,
}) => {
  const start = Date.now() + 10 * 60000;
  const at = (time: number) => new Date(time).toISOString();
  const { meeting } = (await tool(request, "meet_meeting_create", {
    title: "Release review",
    calendarEvent: false,
  })) as { meeting: { id: string; code: string } };
  const event = (await tool(request, "calendar_event_create", {
    title: "Release review",
    time: { kind: "instant", start: at(start), end: at(start + 30 * 60000) },
    attachments: [{ type: "meet.meeting", id: meeting.id }],
  })) as { id: string; version: number };
  // An event another test left running now would come first.
  await page.route("**/capabilities/calendar.event.list", async (route) => {
    const response = await route.fetch();
    const listed = (await response.json()) as { occurrences: { event: string }[] };
    await route.fulfill({
      response,
      json: { ...listed, occurrences: listed.occurrences.filter((entry) => entry.event === event.id) },
    });
  });
  try {
    await open(page);
    const agenda = tile(page, "calendar.agenda");
    await expect(agenda).toContainText(/in (9|10) min/);
    await expect(agenda.getByRole("link", { name: "Join meeting" })).toHaveAttribute("href", "#/meet/" + meeting.code);
    await tool(request, "calendar_event_update", {
      event: event.id,
      expectedVersion: event.version,
      title: "Launch review",
    });
    await expect(agenda.getByRole("link", { name: "Launch review" })).toBeVisible();
    await agenda.getByRole("link", { name: "Launch review" }).click();
    await expect(page).toHaveURL(/#\/calendar/);
    await expect(page.getByText("Launch review").first()).toBeVisible();
  } finally {
    await capability(request, "calendar.event.delete", { event: event.id });
  }
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 700 }, hasTouch: true, isMobile: true });

  test("longer translated layout controls keep the first row in place", async ({ page, request }) => {
    await setLanguage(request, "de-DE");
    await open(page);
    const agenda = tile(page, "calendar.agenda");
    const before = await box(agenda);
    await page.getByRole("button", { name: "Anordnung bearbeiten" }).tap();
    await expect(agenda.locator(".wd-more")).toBeVisible();
    expect(await box(agenda)).toEqual(before);
    await page.getByRole("button", { name: "Fertig", exact: true }).tap();
    expect(await box(agenda)).toEqual(before);
  });

  test("size and template choices scroll above the actions on a short phone", async ({ page }) => {
    await open(page);
    await page.getByRole("button", { name: "Edit layout", exact: true }).tap();
    await expect(page.getByText("Hold and drag to move")).toBeVisible();
    const dialog = page.getByRole("dialog");
    const aboveActions = async (choice: Locator) => {
      await choice.scrollIntoViewIfNeeded();
      const item = await box(choice);
      const footer = await box(dialog.locator(".ow-ui-dialog-actions"));
      expect(item.y + item.height).toBeLessThanOrEqual(footer.y);
      expect(footer.y + footer.height).toBeLessThanOrEqual(700);
    };
    await page.getByRole("button", { name: "Add widget", exact: true }).tap();
    await dialog.getByRole("radio", { name: "Calendar", exact: true }).tap();
    const medium = dialog.getByRole("radio", { name: "Medium", exact: true });
    await medium.tap();
    await aboveActions(medium);
    await dialog.getByRole("button", { name: "Use this size" }).tap();
    await expect(tile(page, "calendar.agenda")).toHaveAttribute("data-size", "medium");
    await expect(page.locator(".wd-saved")).toHaveText("Saved");
    await page.getByRole("button", { name: "Templates and background", exact: true }).tap();
    await dialog.getByRole("radio", { name: /^Everyday/ }).tap();
    await expect(dialog.locator(".wd-notice")).toBeVisible();
    await aboveActions(dialog.locator(".wd-frost"));
  });

  test("the right card of a pair can move straight up across a full row and back", async ({ page, request }) => {
    const widgets: DeskWidget[] = [pair[1], pair[0], { widget: "calendar.focus", size: "small" }];
    await arrange(request, widgets);
    await emptyCalendar(page);
    await open(page);
    await page.getByRole("button", { name: "Edit layout", exact: true }).tap();
    const focus = tile(page, "calendar.focus");
    const before = await box(focus);
    const top = await box(tile(page, "workbench.rhythm"));
    const touch = await page.context().newCDPSession(page);
    const point = (y: number) => ({ x: before.x + before.width / 2, y: y + before.height / 2 });
    await touch.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [point(before.y)] });
    await expect(focus).toHaveAttribute("data-held", "move");
    await touch.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [point(top.y)] });
    await expect.poll(() => box(page.locator(".wd-landing"))).toEqual({ ...before, y: top.y });
    await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect.poll(() => order(request)).toEqual([...standard, "calendar.focus:small"]);
    expect(await box(focus)).toEqual({ ...before, y: top.y });
    await page.getByRole("button", { name: "Undo", exact: true }).tap();
    await expect.poll(async () => (await desk(request)).widgets).toEqual(widgets);
    expect(await box(focus)).toEqual(before);
  });

  test("a held widget moves, a swipe scrolls, and the order is the one of the wide desk", async ({ page, request }) => {
    await open(page);
    const agenda = tile(page, "calendar.agenda");
    const rhythm = tile(page, "workbench.rhythm");
    expect((await box(rhythm)).y).toBeGreaterThan((await box(agenda)).y);
    await page.getByRole("button", { name: "Edit layout", exact: true }).tap();
    const touch = await page.context().newCDPSession(page);
    const send = (type: string, points: object[]) =>
      touch.send("Input.dispatchTouchEvent", {
        type: type as "touchStart",
        touchPoints: points as { x: number; y: number }[],
      });
    const from = await box(rhythm);
    const [x, y] = [from.x + 100, from.y + 90];

    // A finger that moves on at once scrolls.
    await send("touchStart", [{ x, y }]);
    for (let step = 1; step <= 6; step++) await send("touchMove", [{ x, y: y - step * 15 }]);
    await expect(rhythm).not.toHaveAttribute("data-held", "move");
    await send("touchEnd", []);
    expect(await order(request)).toEqual(standard);

    // A browser gives a touch to the page only once the swipe before it has run out.
    await page.waitForTimeout(700);
    const now = await box(rhythm);
    await send("touchStart", [{ x: now.x + 100, y: now.y + 90 }]);
    await expect(rhythm).toHaveAttribute("data-held", "move");
    for (let step = 1; step <= 8; step++) await send("touchMove", [{ x: now.x + 100, y: now.y + 90 - step * 24 }]);
    await send("touchEnd", []);
    await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium", "calendar.agenda:small"]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    // Each control is large enough for a finger, and no widget's buttons lie over another's.
    await expect(page.locator(".wd-more")).toHaveCount(2);
    for (const control of await page.locator(".wd-more").all()) {
      const { width, height } = (await control.boundingBox())!;
      // A place between two pixels makes it a hair less.
      expect(Math.round(Math.min(width, height))).toBeGreaterThanOrEqual(40);
    }
    await page.getByRole("button", { name: "Options for Calendar" }).tap();
    await page.getByRole("menuitemcheckbox", { name: "Medium" }).tap();
    await expect(agenda).toHaveAttribute("data-size", "medium");
    await page.getByRole("button", { name: "Add widget", exact: true }).tap();
    await expect(page.getByRole("dialog", { name: "Add widget" })).toBeVisible();
  });
});

for (const pack of ["google", "slack"]) {
  test(`the desk is readable in both themes and languages in ${pack}`, async ({ page, request }) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    for (const [language, theme, title, edit, add] of [
      ["en-US", "light", "My work", "Edit layout", "Add widget"],
      ["zh-CN", "dark", "\u6211\u7684\u5de5\u4f5c", "\u7f16\u8f91\u5e03\u5c40", "\u6dfb\u52a0\u6302\u4ef6"],
    ] as const) {
      await setLanguage(request, language);
      await page.emulateMedia({ colorScheme: theme });
      await page.goto("about:blank");
      for (const width of [1440, 720, 390]) {
        await page.setViewportSize({ width, height: 900 });
        await open(page, pack);
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
        // Widgets travel to their new places when the width changes.
        await expect
          .poll(() => page.locator(".wd").evaluate((node) => node.scrollWidth - node.clientWidth), `${pack} ${width}`)
          .toBeLessThanOrEqual(1);
        for (const text of await page
          .locator(".wd h1, .wd-head time:visible, .wb-entry, .wd-tile :is(a, dt, dd, small bdi, .aw-when)")
          .all())
          await expectContrast(text);
      }
      // Its ground, and a picture on it, reach as far down as the widgets do in a window that shows a part of them.
      await page.setViewportSize({ width: 1440, height: 320 });
      const heights = () =>
        page
          .locator(".wd")
          .evaluate((node) => [node.scrollHeight - node.clientHeight, node.clientHeight > innerHeight]);
      await expect.poll(heights, pack).toEqual([0, true]);
      await page.setViewportSize({ width: 1440, height: 900 });
      await page.getByRole("button", { name: edit, exact: true }).click();
      await tile(page, "calendar.agenda").hover();
      await page.locator(".wd-more").first().hover();
      await expectContrast(page.locator(".wd-more > i").first(), 3);
      const { ink, fill } = await colors(page.locator(".wd-more > i").first());
      expect([ink.alpha, fill.alpha]).toEqual([1, 1]);
      await page.locator(".wd-more").first().click();
      const dimensions = page.locator(".wd-menu [aria-checked=true] .wd-size bdi");
      await dimensions.hover();
      await expectContrast(dimensions);
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: add, exact: true }).click();
      const dialog = page.getByRole("dialog", { name: add });
      for (const text of await dialog.locator("legend, .wd-choice, .wd-about").all()) await expectContrast(text);
      expect(await dialog.innerText()).not.toMatch(/workbench\.|calendar\./);
      if (language === "zh-CN") expect(await dialog.locator(".wd-about").innerText()).toMatch(/[\u4e00-\u9fff]/);
      await page.keyboard.press("Escape");
    }
    expect(errors).toEqual([]);
  });
}

test("from right to left the desk begins at the right, and the pointer and the arrows keep their direction", async ({
  page,
  request,
}) => {
  await setLanguage(request, "ar-SA");
  await open(page);
  const calendar = tile(page, "calendar.agenda"),
    rhythm = tile(page, "workbench.rhythm");
  expect((await box(calendar)).x).toBeGreaterThan((await box(rhythm)).x);
  // The title begins at the right, and what can be done follows it to the left.
  expect((await box(page.locator(".wd-head h1"))).x).toBeGreaterThan((await box(page.locator(".wb-entry"))).x);
  await page.locator(".wd-actions button").last().click();
  const from = await box(calendar),
    to = await box(rhythm);
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + 60, to.y + to.height / 2, { steps: 12 });
  await page.mouse.up();
  await expect.poll(() => order(request)).toEqual(["workbench.rhythm:medium", "calendar.agenda:small"]);
  // Right is towards the beginning here.
  await calendar.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => order(request)).toEqual(standard);
});

test("each person has a desk of their own, and an open page follows a change made elsewhere", async ({ browser }) => {
  test.setTimeout(90_000);
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [hedy, grace] = pages;
  try {
    for (const page of pages) {
      const { version } = await call<Desk>(page, "workbench.desk.get");
      await call(page, "workbench.desk.update", { widgets: pair, backdrop: "calm", expectedVersion: version });
    }
    await visit(grace, "#/workbench?view=desk");
    await expect(tile(grace, "workbench.rhythm")).toBeVisible();
    const before = await call<Desk>(grace, "workbench.desk.get");
    const { version } = await call<Desk>(hedy, "workbench.desk.get");
    await call(hedy, "workbench.desk.update", {
      widgets: [{ widget: "calendar.agenda", size: "medium" }],
      expectedVersion: version,
    });
    expect(await call<Desk>(grace, "workbench.desk.get")).toEqual(before);
    // Grace's own program changes her desk, and the page she has open shows it.
    await call(grace, "workbench.desk.update", {
      widgets: [{ widget: "workbench.rhythm", size: "small" }],
      expectedVersion: before.version,
    });
    await expect(tile(grace, "calendar.agenda")).toHaveCount(0);
    await expect(tile(grace, "workbench.rhythm")).toHaveAttribute("data-size", "small");
  } finally {
    await closeAccounts(pages);
  }
});
