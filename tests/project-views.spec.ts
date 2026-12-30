import { expect } from "@playwright/test";
import type { APIRequestContext, Locator } from "@playwright/test";
import { addDays, calendarDays } from "../platform/intl/src/time";
import { expectContrast } from "./support/contrast";
import { resetPreferences, setLanguage } from "./support/localization";
import { test } from "./support/project-work";
import type { TestProjects } from "./support/project-work";
import { SERVER, startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);
test.afterEach(resetPreferences);

async function expectCenteredActions(actions: Locator) {
  const offsets = await actions.evaluateAll((buttons) =>
    buttons.map((button) => {
      const rect = button.getBoundingClientRect();
      const middle = rect.y + rect.height / 2;
      return [...button.children].flatMap((element) => {
        const box = element.getBoundingClientRect();
        return box.height ? [Math.abs(box.y + box.height / 2 - middle)] : [];
      });
    }),
  );
  expect(offsets).toHaveLength(2);
  for (const values of offsets) {
    expect(values.length).toBeGreaterThan(0);
    expect(Math.max(...values)).toBeLessThanOrEqual(0.5);
  }
}

test("project navigation keeps its position and full project name across sections", async ({
  projects,
  page,
  request,
}, info) => {
  const title = "Launch planning · Global rollout of the mobile app and regional partner training";
  const project = await projects.create(title);
  const summary = "Coordinate launch readiness with the teams in each region.";
  await tool(request, "projects_project_update", { projectId: project.id, expectedVersion: project.version, summary });
  await page.goto("/#/projects/p/" + project.id);
  const tabs = page.getByRole("navigation", { name: title });
  const actions = page.getByRole("button", { name: "Project actions", exact: true });
  await expect(page.locator(".dg-hero-summary")).toHaveText(summary);
  for (const width of [1440, 980, 390, 320]) {
    await page.setViewportSize({ width, height: 844 });
    const y = (await tabs.boundingBox())!.y;
    for (const name of ["Progress", "Communication", "Overview"]) {
      const tab = tabs.getByRole("button", { name, exact: true });
      await tab.click();
      await expect(tab).toHaveAttribute("aria-current", "page");
      expect((await tabs.boundingBox())!.y).toBe(y);
      await expect(actions).toBeInViewport({ ratio: 0.99 });
      if (name === "Progress") {
        await expect(page.locator(".pt-add button")).toBeInViewport({ ratio: 0.99 });
        await expect(page.locator(".pw-view")).toBeInViewport({ ratio: 0.99 });
        const empty = page.locator(".pw-empty");
        await expect(empty.getByRole("button", { name: "Add task" })).toBeInViewport({ ratio: 0.99 });
        await expect(empty.getByRole("button", { name: "Link task" })).toBeInViewport({ ratio: 0.99 });
        await expect(page.locator(".pw-freeze")).toHaveCount(0);
        for (const control of await page.locator(".pw-commands > *").all())
          await expect(control).toBeInViewport({ ratio: 0.99 });
        await page.mouse.move(0, 0);
        await page.evaluate(() => document.fonts.ready);
        const host = page.locator(".prj-progress-host");
        await expectCenteredActions(host.locator("button"));
        await host.screenshot({ path: info.outputPath("actions-" + width + ".png") });
        await page.screenshot({ path: info.outputPath("empty-" + width + ".png") });
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    }
    await actions.click();
    await expect(page.locator(".prj-action-heading strong")).toHaveText(title);
    await expect(page.getByTestId("goal-dashboard-my-role")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(actions).toBeFocused();
    if (width === 390) await page.screenshot({ path: info.outputPath("overview-phone.png") });
  }
});

async function launchView(projects: TestProjects, request: APIRequestContext) {
  const project = await projects.create("Mobile launch");
  const projectId = project.id;
  const ids: string[] = [];
  for (const title of [
    "Launch checklist",
    "Verify translations",
    "Review screenshots",
    "Publish release notes",
    "Beta sign-off",
    "Review feedback",
  ]) {
    const task = await tool(request, "todos_item_create", { list: project.scheduleId, title });
    ids.push(task.id);
  }
  const today = calendarDays("UTC").today;
  const stages = ["Planned", "In progress", "In review", "Ready"].map((name, i) => ({
    id: ["planned", "active", "review", "ready"][i],
    color: ["slate", "blue", "purple", "teal"][i],
    name,
  }));
  const fields = [
    { id: "effort", name: "Points", kind: "number", options: [] },
    { id: "sprint", name: "Sprint", kind: "cycle", cycleStart: addDays(today, -2), cycleDays: 14, options: [] },
    {
      id: "roll",
      name: "Child points",
      kind: "rollup",
      operand: "children",
      sourceField: "effort",
      operation: "sum",
      options: [],
    },
    { id: "estimate", name: "Estimate", kind: "lookup", operand: "parentTask", sourceField: "effort", options: [] },
    {
      id: "double",
      name: "Double",
      kind: "formula",
      operand: "effort",
      sourceField: "effort",
      operation: "add",
      options: [],
    },
  ];
  const rows = ids.map((taskId, i) => ({
    taskId,
    stage: stages[i % 3].id,
    priority: i < 3 ? "high" : "medium",
    ...(i > 0 && i < 4 && { parentTask: ids[0] }),
    values: [
      { fieldId: "effort", values: [String([10, 3, 4, 2, 5, 8][i])] },
      { fieldId: "sprint", values: [addDays(today, i === 5 ? 12 : -2)] },
    ],
  }));
  const view = {
    id: "now",
    name: "This sprint",
    colorBy: "priority",
    layout: "list",
    scope: "open",
    query: "",
    any: false,
    sorts: [],
    hidden: [],
    group: "",
    filters: [{ field: "sprint", op: "is", value: "@current" }],
    columns: ["stage", "effort", "roll", "sprint", "priority", "estimate", "double"].map((field) => ({ field })),
  };
  const views = [
    view,
    { ...view, id: "tree", name: "By parent", group: "parentTask", filters: [], aggregate: "completion" },
    {
      ...view,
      id: "lanes",
      name: "Team board",
      layout: "board",
      group: "stage",
      swimlane: "priority",
      columnLimit: 1,
      columns: [{ field: "effort" }, { field: "sprint" }],
      filters: [],
      measure: "effort",
      aggregate: "sum",
    },
  ];
  const current = await tool(request, "projects_project_get", { projectId });
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: current.version,
    work: { fields, stages, views, rows },
  });
  const path = "/#/projects/p/" + projectId + "?section=progress&view=";
  return { path, projectId, ids, today };
}

test("subtask progress keeps the parent open until it is completed separately", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await page.goto(path + "now");
  await page.locator(".pw-commands").getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("combobox", { name: "Filter schedule" }).selectOption("");
  await page.locator(".pw-criteria").getByRole("button", { name: "Apply" }).click();
  const row = page.locator(".pt-entry").filter({ hasText: "Launch checklist" });
  const ring = row.locator(".pw-ring");
  const count = row.locator(".pw-count");
  const capture = async (name: string) => {
    await page.mouse.move(8, 8);
    await page.screenshot({ path: info.outputPath("ring-" + name + ".png") });
  };
  await expect(count).toHaveText("0/3");
  await expect(ring.locator("svg")).toHaveCount(0);
  await capture("zero");
  const children = ["Verify translations", "Review screenshots", "Publish release notes"];
  for (const [index, title] of children.entries()) {
    await page.getByRole("button", { name: "Mark complete · " + title }).click();
    await expect(count).toHaveText(index + 1 + "/3");
    await expect(ring).toHaveAccessibleDescription("Subtask progress · " + (index + 1) + "/3");
    await expect(ring.locator("circle")).toHaveAttribute("stroke-dasharray", index + 1 + " 3");
    if (!index) {
      await ring.hover();
      await expectContrast(ring.locator(".pw-subtask-arc"), 3);
      await capture("some");
    }
  }
  await expect(ring).toHaveAccessibleName("Mark complete · Launch checklist");
  await capture("all");
  await ring.click();
  await expect(ring).toHaveAccessibleName("Reopen · Launch checklist");
  await expect(ring.locator(".pw-subtask-arc")).toHaveCount(0);
  await capture("done");
  await ring.click();
  await page.getByRole("button", { name: "Reopen · Verify translations" }).click();
  await expect(count).toHaveText("2/3");
  await page.goto(path + "lanes");
  await expect(page.locator(".pw-card .pw-ring .pw-subtask-arc circle")).toHaveAttribute("stroke-dasharray", "2 3");
  await capture("board");
  await page.locator(".pw-tabs").getByText("This sprint").click();
  await expect(page.locator(".pt-entry")).toHaveCount(5);
  await page.locator(".pw-view").click();
  await page.getByRole("button", { name: "Discard view changes" }).click();
  await expect(page.locator(".pt-entry")).toHaveCount(3);
  await expect(count).toHaveText("2/3");
  await page.reload();
  await expect(count).toHaveText("2/3");
});

test("resizing a fitting list moves the divider and lets the fields scroll both ways", async ({
  projects,
  request,
  page,
}) => {
  const { path } = await launchView(projects, request);
  await page.goto(path + "now");
  const scroll = page.locator(".pw-scroll");
  const title = scroll.locator(".pw-subject").first();
  const header = scroll.locator(".pw-column-head").first();
  const cell = scroll.locator('[data-position="0-0"]');
  const divider = header.locator(".pw-resize");
  await expect(cell).toBeVisible();
  const before = (await header.boundingBox())!;
  const fixed = (await title.boundingBox())!;
  const offset = () => scroll.evaluate((el) => el.scrollLeft);
  expect(await scroll.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
  const x = before.x + before.width;
  const y = before.y + before.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 96, y, { steps: 6 });
  await page.mouse.up();
  await expect(divider).toHaveAttribute("aria-valuenow", String(before.width + 96));
  expect(await header.boundingBox()).toMatchObject({ x: before.x, width: before.width + 96 });
  expect(await cell.boundingBox()).toMatchObject({ x: before.x, width: before.width + 96 });
  await cell.hover();
  await page.mouse.wheel(120, 0);
  await expect.poll(offset).toBe(96);
  expect((await header.boundingBox())!.x).toBe(before.x - 96);
  expect((await cell.boundingBox())!.x).toBe(before.x - 96);
  expect(await title.boundingBox()).toEqual(fixed);
  await expect(scroll.locator(".pw-plus")).toBeInViewport({ ratio: 0.99 });
  await page.mouse.wheel(-120, 0);
  await expect.poll(offset).toBe(0);
  await divider.press("ArrowLeft");
  expect(await header.boundingBox()).toMatchObject({ x: before.x, width: before.width + 88 });
});

test("a column drag previews the insertion through the rows, cancels and saves the final order", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await page.goto(path + "now");
  const headers = page.locator(".pw-column-head");
  const points = headers.filter({ hasText: /^Points$/ });
  const heading = points.getByRole("button", { name: "Points", exact: true });
  const line = page.locator(".pw-column-line");
  const label = page.locator(".pw-column-float");
  const selected = page.locator(".pw-data[data-selected=true]");
  await expect(headers).toHaveCount(7);
  const original = await headers.allTextContents();
  const source = (await points.boundingBox())!;
  const target = (await headers.nth(3).boundingBox())!;
  const x = source.x + 34;
  const y = source.y + source.height / 2;
  async function drag() {
    await page.mouse.move(x, y);
    await expect(heading).toHaveCSS("cursor", "grab");
    await expectContrast(heading.locator(".pw-column-grip svg").last(), 3);
    await page.mouse.down();
    await page.mouse.move(x + 2, y);
    await expect(label).toHaveCount(0);
    await page.mouse.move(target.x + target.width - 20, y + 52, { steps: 6 });
    await expect(label.locator("bdi")).toHaveText("Points");
    await expect(label.locator("span")).toHaveText("4 / 7");
    await expect(headers).toHaveText(original);
    await expect(line).toBeVisible();
  }
  await drag();
  const marker = (await line.boundingBox())!;
  expect(Math.abs(marker.x - (target.x + target.width))).toBeLessThanOrEqual(2);
  expect(marker.height).toBeGreaterThan(200);
  expect(await page.locator(".pw-column-source").boundingBox()).toMatchObject({ x: source.x, width: source.width });
  await page.screenshot({ path: info.outputPath("column-drag.png") });
  await page.keyboard.press("Escape");
  await expect(label).toHaveCount(0);
  await page.mouse.up();
  await expect(headers).toHaveText(original);
  await expect(selected).toHaveCount(0);
  await drag();
  await page.mouse.move(x, source.y - 64);
  await page.mouse.up();
  await expect(headers).toHaveText(original);
  await drag();
  await page.mouse.up();
  await expect(label).toHaveCount(0);
  await expect(headers.nth(3)).toHaveText("Points");
  await expect(page.locator('[data-position="0-3"]')).toHaveText("10");
  await expect(selected).toHaveCount(0);
  await expect(heading).toBeFocused();
  await heading.press("Alt+ArrowLeft");
  await expect(headers.nth(2)).toHaveText("Points");
  await heading.press("Alt+ArrowRight");
  await expect(headers.nth(3)).toHaveText("Points");
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save", exact: true }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save for team" }).click();
  await expect(page.locator(".pw-dialog")).toHaveCount(0);
  await page.reload();
  await expect(headers.nth(3)).toHaveText("Points");
  await expect(page.locator('[data-position="0-3"]')).toHaveText("10");
});

test("dragging a field across the frozen boundary scrolls both ways and keeps its width", async ({
  projects,
  request,
  page,
}) => {
  const { path } = await launchView(projects, request);
  await page.setViewportSize({ width: 990, height: 740 });
  await page.goto(path + "now");
  const headers = page.locator(".pw-column-head");
  const frozen = page.locator(".pw-column-head[data-fixed=true]");
  const scroll = page.locator(".pw-scroll");
  const offset = () => scroll.evaluate((el) => el.scrollLeft);
  await headers.first().locator(".pw-resize").press("ArrowRight");
  await headers.first().locator(".pw-column-menu").click();
  await page.locator(".pw-menu").getByRole("menuitem", { name: "Freeze through this column" }).click();
  await expect(frozen).toHaveCount(1);
  const first = (await frozen.boundingBox())!;
  const box = (await scroll.boundingBox())!;
  const y = first.y + first.height / 2;
  const end = await scroll.evaluate((el) => el.scrollWidth - el.clientWidth);
  expect(end).toBeGreaterThan(200);
  await page.mouse.move(first.x + 26, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 6, y, { steps: 5 });
  await expect.poll(offset).toBe(end);
  await expect(page.locator(".pw-column-float span")).toHaveText("7 / 7");
  await expect(frozen).toHaveText("Stage");
  await page.mouse.up();
  await expect(headers.last()).toHaveText("Stage");
  await expect(frozen).toHaveText("Points");
  const last = (await headers.last().boundingBox())!;
  expect(last.width).toBe(first.width);
  const boundary = (await frozen.boundingBox())!;
  await page.mouse.move(last.x + 32, y);
  await page.mouse.down();
  await page.mouse.move(boundary.x + boundary.width + 4, y, { steps: 6 });
  await expect.poll(offset).toBe(0);
  await page.mouse.move(boundary.x + 24, y);
  await expect(page.locator(".pw-column-float span")).toHaveText("1 / 7");
  await page.mouse.up();
  await expect(frozen).toHaveText("Stage");
  await expect(headers.nth(1)).toHaveText("Points");
  await expect(page.locator(".pw-freeze")).toHaveAttribute("aria-valuenow", "1");
});

test.describe("touch column order", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });

  test("a swipe scrolls the header while dragging its icon moves only the field in either direction", async ({
    projects,
    request,
    page,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "The touch sequence uses the Chrome DevTools protocol.");
    const { path } = await launchView(projects, request);
    const touch = await page.context().newCDPSession(page);
    const scroll = page.locator(".pw-scroll");
    const headers = scroll.locator(".pw-column-head");
    for (const locale of ["en-US", "ar-SA"]) {
      await setLanguage(request, locale);
      await page.goto(path + "now");
      if (locale === "ar-SA") await page.reload();
      const rtl = locale === "ar-SA";
      await expect(scroll).toHaveCSS("direction", rtl ? "rtl" : "ltr");
      await expect(headers).toHaveCount(7);
      const original = await headers.allTextContents();
      await scroll.evaluate(
        (el, sign) => {
          el.scrollLeft = sign * 210;
        },
        rtl ? -1 : 1,
      );
      const pos = () => scroll.evaluate((el) => Math.abs(el.scrollLeft));
      const start = await pos();
      const icon = headers.first().locator(".pw-column-grip");
      const box = (await icon.boundingBox())!;
      const x = box.x + box.width / 2;
      const y = box.y + box.height / 2;
      const sign = rtl ? -1 : 1;
      const send = (type: "touchStart" | "touchMove" | "touchEnd", dx = 0) =>
        touch.send("Input.dispatchTouchEvent", {
          type,
          touchPoints: type === "touchEnd" ? [] : [{ x: x + sign * dx, y }],
        });
      await send("touchStart", 48);
      await send("touchMove", -12);
      await expect.poll(pos).toBeGreaterThan(start);
      await send("touchEnd");
      await expect(headers).toHaveText(original);
      await expect(page.locator(".pw-column-drag")).toHaveCount(0);
      await scroll.evaluate((el, value) => {
        el.scrollLeft = value;
      }, sign * start);
      await send("touchStart");
      await send("touchMove", 208);
      await expect(page.locator(".pw-column-line")).toBeVisible();
      await send("touchEnd");
      await expect(headers.nth(1)).toHaveText(original[0]);
      await expect(headers.first()).toHaveText(original[1]);
    }
  });
});

test("a frozen prefix survives saving, horizontal scroll, resizing and a narrow viewport", async ({
  projects,
  request,
  page,
}, info) => {
  const { path, projectId } = await launchView(projects, request);
  await page.setViewportSize({ width: 990, height: 740 });
  await page.goto(path + "now");
  const headers = page.locator(".pw-column-head");
  const scroll = page.locator(".pw-scroll");
  const grip = page.locator(".pw-freeze");
  const frozen = page.locator(".pw-column-head[data-fixed=true]");
  const rows = page.locator(".pt-entry");
  const first = rows.first().locator(".pw-data");
  const menu = page.locator(".pw-menu");
  const positions = () => first.evaluateAll((cells) => cells.map((cell) => cell.getBoundingClientRect().x));
  await expect(headers).toHaveCount(7);
  const original = await headers.allTextContents();
  await headers.nth(1).click({ button: "right" });
  const freeze = menu.getByRole("menuitem", { name: "Freeze through this column" });
  await freeze.hover();
  await expectContrast(freeze);
  await page.screenshot({ path: info.outputPath("freeze-menu.png") });
  await freeze.click();
  await expect(frozen).toHaveCount(2);
  await expect(headers).toHaveText(original);
  await expect(grip).toHaveAttribute("aria-valuenow", "2");
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save", exact: true }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save for team" }).click();
  await expect(page.locator(".pw-dialog")).toHaveCount(0);
  await page.reload();
  await expect(frozen).toHaveCount(2);
  const saved = await tool(request, "projects_project_get", { projectId });
  const view = saved.plan.work.views.find((v: { id: string }) => v.id === "now");
  expect(view.columns.filter((c: { pinned?: boolean }) => c.pinned).map((c: { field: string }) => c.field)).toEqual([
    "stage",
    "effort",
  ]);
  const before = await positions();
  await scroll.evaluate((element) => {
    element.scrollLeft = 284;
  });
  await expect.poll(async () => (await positions())[2]).toBeLessThan(before[2] - 200);
  expect((await positions()).slice(0, 2)).toEqual(before.slice(0, 2));
  await page.screenshot({ path: info.outputPath("freeze-after.png") });
  // An arrow key must reveal the entire destination, even when it was under the frozen columns.
  await first.nth(1).press("ArrowRight");
  await expect(first.nth(2)).toBeFocused();
  await expect.poll(async () => (await positions())[2]).toBeGreaterThanOrEqual(before[2] - 1);
  await page.keyboard.press("End");
  await expect(first.last()).toBeFocused();
  await expect(first.last()).toBeInViewport({ ratio: 0.99 });
  await page.keyboard.press("Home");
  await expect(first.first()).toBeFocused();
  await page.setViewportSize({ width: 790, height: 740 });
  await expect(frozen).toHaveCount(1);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(frozen).toHaveCount(0);
  await expect(grip).toHaveCount(0);
  await scroll.evaluate((element) => {
    element.scrollLeft = 560;
  });
  await expect(first.first()).not.toBeInViewport();
  await page.screenshot({ path: info.outputPath("freeze-phone.png") });
  await page.setViewportSize({ width: 990, height: 740 });
  await expect(frozen).toHaveCount(2);
  await scroll.evaluate((element) => {
    element.scrollLeft = 0;
  });
  await headers.nth(1).locator(".pw-column-menu").click();
  await menu.getByRole("menuitem", { name: "Unfreeze columns" }).click();
  await expect(frozen).toHaveCount(0);
  await expect(headers).toHaveText(original);
});

test("the freeze grip previews and cancels, and header selection never sorts the rows", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await page.setViewportSize({ width: 1120, height: 800 });
  await page.goto(path + "now");
  const grip = page.locator(".pw-freeze");
  const headers = page.locator(".pw-column-head");
  const preview = page.locator(".pw-freeze-caption");
  const rows = page.locator(".pt-entry");
  const cells = page.locator(".pw-data[data-selected=true]");
  await expect(grip).toBeVisible();
  const start = (await grip.boundingBox())!;
  async function drag() {
    await page.mouse.move(start.x + start.width / 2, start.y + 12);
    await page.mouse.down();
    await page.mouse.move(start.x + 260, start.y + 12, { steps: 8 });
    await expect(preview).toContainText("Points");
    await expect(grip).toHaveAttribute("aria-valuenow", "0");
  }
  await drag();
  const line = (await page.locator(".pw-freeze-preview").boundingBox())!;
  const handle = (await grip.boundingBox())!;
  expect(line.y).toBeGreaterThanOrEqual(handle.y + handle.height);
  expect(Math.abs(line.x + line.width / 2 - (handle.x + handle.width / 2))).toBeLessThanOrEqual(1);
  await page.screenshot({ path: info.outputPath("freeze-preview.png") });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(preview).toHaveCount(0);
  await expect(grip).toHaveAttribute("aria-valuenow", "0");
  await drag();
  await page.mouse.up();
  await expect(grip).toHaveAttribute("aria-valuenow", "2");
  await grip.press("ArrowLeft");
  await expect(grip).toHaveAttribute("aria-valuenow", "1");
  await grip.press("ArrowRight");
  await expect(grip).toHaveAttribute("aria-valuenow", "2");
  const order = await rows.locator(".pw-subject a").allTextContents();
  await headers.nth(1).locator("button").first().click();
  await expect(cells).toHaveCount(5);
  await expect(rows.locator(".pw-subject a")).toHaveText(order);
  await headers
    .nth(2)
    .locator("button")
    .first()
    .click({ modifiers: ["Shift"] });
  await expect(cells).toHaveCount(10);
  await page.mouse.move(20, 25);
  await page.screenshot({ path: info.outputPath("column-selection.png") });
  await page.keyboard.press("Control+Space");
  await expect(cells).toHaveCount(5);
  await page.keyboard.press("Escape");
  await expect(cells).toHaveCount(0);
  const resize = headers.nth(1).locator(".pw-resize");
  const edge = (await resize.boundingBox())!;
  await page.mouse.move(edge.x + edge.width / 2, edge.y + edge.height / 2);
  await page.mouse.down();
  await page.mouse.move(edge.x + edge.width / 2 + 24, edge.y + edge.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(resize).toHaveAttribute("aria-valuenow", "136");
  await resize.press("ArrowRight");
  await expect(resize).toHaveAttribute("aria-valuenow", "144");
  await resize.dblclick();
  await expect(resize).not.toHaveAttribute("aria-valuenow", "144");
  await headers.nth(1).locator(".pw-column-menu").click();
  await page.locator(".pw-menu").getByRole("menuitem", { name: "Ascending" }).click();
  await expect(rows.first().locator(".pw-subject")).toContainText("Beta sign-off");
  await expect(headers.nth(1).locator(".pw-sort")).toBeVisible();
  await page.screenshot({ path: info.outputPath("column-sort.png") });
  await page.locator(".pw-tools").getByRole("button", { name: "Fields", exact: true }).click();
  const fields = page.locator(".pw-column");
  await expect(fields.locator("button[aria-pressed=true]")).toHaveCount(2);
  const widths = await fields
    .locator("input[type=number]")
    .evaluateAll((inputs) => inputs.map((input) => input.getBoundingClientRect().x));
  expect(widths).toHaveLength(7);
  expect(new Set(widths).size).toBe(1);
  await page.screenshot({ path: info.outputPath("frozen-fields.png") });
  await fields
    .nth(1)
    .getByRole("button", { name: /Unfreeze columns/ })
    .click();
  await expect(fields.locator("button[aria-pressed=true]")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(grip).toHaveAttribute("aria-valuenow", "0");
});

test("frozen fields and selection stay readable across both packs, themes and screen sizes", async ({
  projects,
  request,
  page,
}, info) => {
  const { path, ids } = await launchView(projects, request);
  await tool(request, "todos_item_complete", { item: ids[1] });
  await setLanguage(request, "zh-CN");
  const headers = page.locator(".pw-column-head");
  const grip = page.locator(".pw-freeze");
  for (const pack of ["google", "slack"]) {
    await page.setViewportSize({ width: 1100, height: 800 });
    await page.goto("/?pack=" + pack + path + "now");
    await headers.nth(1).locator(".pw-column-menu").click();
    await page.locator(".pw-menu").getByRole("menuitem", { name: "\u51bb\u7ed3\u81f3\u6b64\u5217" }).click();
    await expect(grip).toHaveAttribute("aria-valuenow", "2");
    for (const width of [1100, 390]) {
      await page.setViewportSize({ width, height: 844 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
          document.documentElement.style.colorScheme = theme;
        }, theme);
        if (width > 720) {
          await grip.hover();
          await expectContrast(grip.locator("svg"), 3);
        } else {
          await expect(grip).toHaveCount(0);
          await headers.nth(1).locator(".pw-column-menu").click();
          await expect(page.locator(".pw-menu-note")).toContainText("\u7a97\u53e3\u8f83\u7a84");
          await page.keyboard.press("Escape");
        }
        const column = headers.nth(1).locator("button").first();
        await column.click();
        await expect(column).toHaveAttribute("aria-pressed", "true");
        await page.mouse.move(10, 20);
        const arc = page.locator(".pw-subtask-arc");
        await expect(page.locator(".pw-ring:has(.pw-subtask-arc)")).toHaveAccessibleDescription(
          "\u5b50\u4efb\u52a1\u8fdb\u5ea6 · 1/3",
        );
        await expectContrast(column.locator("bdi"));
        await expectContrast(page.locator(".pw-data[data-selected=true] bdi").first());
        await page.screenshot({
          path: info.outputPath(["grid", pack, theme, width].join("-") + ".png"),
          animations: "disabled",
        });
        const start = (await column.locator(".pw-column-grip").boundingBox())!;
        await page.mouse.move(start.x + 8, start.y + 8);
        await expectContrast(column.locator("bdi"));
        await expect(column).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
        await page.mouse.down();
        await page.mouse.move(start.x + 195, start.y + 16, { steps: 4 });
        const floating = page.locator(".pw-column-float");
        await expect(floating).toBeInViewport({ ratio: 1 });
        await expect(page.locator(".pw-column-line")).toBeVisible();
        await expectContrast(floating.locator("bdi"));
        await expectContrast(floating.locator("span"));
        await page.screenshot({ path: info.outputPath(["drag", pack, theme, width].join("-") + ".png") });
        await page.keyboard.press("Escape");
        await page.mouse.up();
        await expect(column).toHaveAttribute("aria-pressed", "true");
        await arc.scrollIntoViewIfNeeded();
        await expect(arc).toBeInViewport({ ratio: 0.99 });
        await expectContrast(arc, 3);
        if (width === 390) {
          await page.screenshot({
            path: info.outputPath(["ring", pack, theme, width].join("-") + ".png"),
            animations: "disabled",
          });
        }
      }
    }
  }
});

test("table context commands, pending filters and task edits preserve the current view", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await page.goto(path + "now");
  const entries = page.locator(".pt-entry");
  const priority = entries.first().locator(".pw-data").nth(4);
  const menu = page.locator(".pw-menu");
  await expect(entries).toHaveCount(5);
  await priority.click({ button: "right" });
  await expect(menu).toBeVisible();
  const shortcut = menu.getByRole("menuitem", { name: /Add filter.*High/ });
  await shortcut.hover();
  await expectContrast(shortcut);
  await page.screenshot({ path: info.outputPath("cell-menu.png") });
  await shortcut.click();
  await expect(entries).toHaveCount(3);
  const rules = page.locator(".pw-rule");
  const panel = page.locator(".pw-criteria");
  await rules.last().getByText(/High/).click();
  await expect(panel.getByRole("status")).toContainText("3");
  await panel.getByLabel("Value", { exact: true }).last().selectOption("medium");
  await page.mouse.click(8, 8);
  await expect(panel.getByLabel("Value", { exact: true }).last()).toHaveValue("medium");
  await expect(panel.getByRole("status")).toContainText("2");
  await expect(entries).toHaveCount(3);
  await page.screenshot({ path: info.outputPath("filters.png") });
  await page.keyboard.press("Escape");
  await page.locator(".pw-commands").getByRole("button", { name: "Sort", exact: true }).click();
  await panel.getByRole("button", { name: "Add sort" }).click();
  await page.mouse.click(8, 8);
  await expect(panel.getByLabel("Sort direction").last()).toBeVisible();
  await page.screenshot({ path: info.outputPath("sort.png") });
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  await expect(entries).toHaveCount(3);
  await rules
    .last()
    .getByRole("button", { name: /Remove rule/ })
    .click();
  await expect(entries).toHaveCount(5);
  const header = page.locator(".pw-column-head").first();
  await header.click({ button: "right" });
  await expect(menu).toContainText("Ascending");
  await expect(menu).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  const task = entries.first().getByRole("link");
  await task.press("Shift+F10");
  await expect(menu).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(menu.getByRole("menuitem").first()).toHaveAttribute("data-highlighted", "");
  await page.keyboard.press("Enter");
  const drawer = page.locator(".pw-drawer");
  await expect(drawer.locator(".pt-task-name")).toHaveText("Launch checklist");
  await page.screenshot({ path: info.outputPath("drawer.png") });
  await drawer.getByRole("button", { name: "Priority · Launch checklist" }).click();
  const picker = page.locator(".pw-value-surface");
  await expect(picker).toBeVisible();
  await page.screenshot({ path: info.outputPath("drawer-picker.png") });
  await picker.getByRole("button", { name: "Medium" }).click();
  await expect(picker).toHaveCount(0);
  await expect(drawer.getByRole("button", { name: "Priority · Launch checklist" })).toContainText("Medium");
  await drawer.getByRole("button", { name: "Edit", exact: true }).click();
  const title = drawer.getByLabel("Task name");
  await title.fill("Launch readiness checklist");
  await page.mouse.click(8, 8);
  await expect(title).toHaveValue("Launch readiness checklist");
  await page.screenshot({ path: info.outputPath("drawer-edit.png") });
  await title.press("Enter");
  await expect(drawer.locator(".pt-task-name")).toHaveText("Launch readiness checklist");
  await drawer.locator(".pw-task-fields summary").click();
  await drawer.locator(".pt-task-menu summary").click();
  await expect(drawer.locator(".pt-submit")).toHaveCount(0);
  await drawer.getByLabel("Start date", { exact: true }).fill(addDays(calendarDays("UTC").today, 2));
  await drawer.locator(".pt-history").scrollIntoViewIfNeeded();
  await expect(drawer.locator(".pw-nav")).toBeInViewport();
  await expect(drawer.locator(".pt-submit")).toBeInViewport({ ratio: 0.99 });
  await page.screenshot({ path: info.outputPath("drawer-plan.png") });
  await page.keyboard.press("Escape");
  await expect(task).toHaveText("Launch readiness checklist");
  await expect(priority).toHaveText("Medium");
});

test("field suggestions stay optional and selected values become removable filters", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await page.goto(path + "now");
  await page.locator(".pw-commands").getByRole("button", { name: "Find a task or event", exact: true }).click();
  const search = page.getByRole("combobox", { name: "Find a task or event" });
  const rows = page.locator(".pt-entry");
  await search.fill("Verify translations");
  await expect(rows).toHaveCount(1);
  await search.fill("Priority:");
  const options = page.locator(".pw-suggestions").getByRole("option");
  await expect(options).toHaveCount(3);
  await expect(rows).toHaveCount(5);
  await search.press("ArrowDown");
  await page.screenshot({ path: info.outputPath("suggestions.png") });
  await search.press("Enter");
  await expect(search).toHaveValue("");
  await expect(rows).toHaveCount(3);
  await page
    .locator(".pw-rule")
    .last()
    .getByRole("button", { name: /Remove rule/ })
    .click();
  await search.fill("Stage: In rev");
  await options.getByText("In review").click();
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText("Review screenshots");
  await page.locator(".pw-tools").getByRole("button", { name: "Fields", exact: true }).click();
  await expect(page.locator(".pw-column").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("fields-list.png") });
});

test("filter and task panels stay usable across interface packs and screen sizes", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await launchView(projects, request);
  await setLanguage(request, "zh-CN");
  const rows = page.locator(".pt-entry");
  const drawer = page.locator(".pw-drawer");
  const filters = page.locator(".pw-criteria");
  for (const pack of ["google", "slack"]) {
    await page.goto("/?pack=" + pack + path + "now");
    await expect(rows).toHaveCount(5);
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
          document.documentElement.style.colorScheme = theme;
        }, theme);
        const shot = (surface: string) =>
          page.screenshot({
            path: info.outputPath([surface, pack, theme, width].join("-") + ".png"),
            animations: "disabled",
          });
        await expectCenteredActions(page.locator(".prj-progress-host button"));
        await page.getByRole("button", { name: "\u7b5b\u9009" }).click();
        await expect(filters.getByRole("status")).toContainText("5");
        const apply = filters.locator(".psect-primary");
        await expect(apply).toBeInViewport({ ratio: 0.99 });
        await apply.hover();
        await expectContrast(apply);
        expect(await filters.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
        await shot("filter");
        await page.keyboard.press("Escape");
        await rows.first().locator(".pw-row-menu").click();
        const first = page.locator(".pw-menu").getByRole("menuitem").first();
        await first.hover();
        await expectContrast(first);
        await first.click();
        await expect(drawer.locator(".pt-task-name")).toHaveText("Launch checklist");
        const property = drawer.locator(".pw-prop .pw-cell").first();
        await property.hover();
        await expectContrast(property.locator(".pw-tag").first());
        await expect(drawer.locator(".pw-nav button").last()).toBeInViewport({ ratio: 0.99 });
        expect(
          await drawer.locator(".pw-task-body").evaluate((el) => el.scrollWidth - el.clientWidth),
        ).toBeLessThanOrEqual(1);
        await shot("task");
        await page.keyboard.press("Escape");
        await expect(drawer).toHaveCount(0);
      }
    }
  }
});

async function expectOutline(entries: Locator, levels: number[], step: number) {
  await expect(entries).toHaveCount(levels.length);
  const positions = await entries.evaluateAll((rows) =>
    rows.map((row) =>
      [".pw-index", ".pw-ring", ".pw-subject a"].map(
        (selector) => row.querySelector(selector)!.getBoundingClientRect().x,
      ),
    ),
  );
  const [index, ring, title] = positions[0];
  expect(positions).toEqual(levels.map((level) => [index, ring + step * level, title + step * level]));
}

test("tasks with and without children keep the same controls aligned at every level", async ({
  projects,
  request,
  page,
}, info) => {
  const { path, projectId, ids } = await launchView(projects, request);
  const { items } = await tool(request, "projects_work_query", {
    projectIds: [projectId],
    query: "Review screenshots",
    fields: ["parentTask", "priority"],
    filters: [
      { field: "priority", value: "high" },
      { field: "parentTask", value: ids[0] },
    ],
  });
  expect(items).toHaveLength(1);
  expect(items[0].fieldValues).toEqual([
    { fieldId: "parentTask", values: [ids[0]] },
    { fieldId: "priority", values: ["high"] },
  ]);
  await tool(request, "projects_work_change", {
    projectId,
    expectedVersion: items[0].projectVersion,
    changes: [
      { taskId: ids[2], field: "parentTask", previous: items[0].fieldValues[0].values, values: [ids[1]] },
      { taskId: ids[4], field: "priority", previous: ["medium"], values: [] },
    ],
  });
  await page.goto(path + "now");
  const entries = page.locator(".pt-entry");
  await expectOutline(entries, [0, 1, 2, 1, 0], 18);
  await entries.nth(1).locator(".pw-subject a").hover();
  await expect(entries.nth(1).locator(".pw-row-menu")).toHaveCSS("opacity", "1");
  await expectOutline(entries, [0, 1, 2, 1, 0], 18);
  await page.screenshot({ path: info.outputPath("nested.png") });
  await entries.nth(1).locator(".pw-tree").click();
  await expectOutline(entries, [0, 1, 1, 0], 18);
  await page.screenshot({ path: info.outputPath("folded.png") });
  await entries.nth(1).locator(".pw-tree").click();
  await page.setViewportSize({ width: 390, height: 844 });
  await expectOutline(entries, [0, 1, 2, 1, 0], 10);
  await page.screenshot({ path: info.outputPath("nested-phone.png") });
});

test("team views keep hierarchy, calculations and the current cycle across table and board edits", async ({
  projects,
  request,
  page,
}, info) => {
  const { path, projectId, ids, today } = await launchView(projects, request);
  await page.goto(path + "now");
  const entries = page.locator(".pt-entry");
  const tabs = page.locator(".pw-tabs");
  await expect(entries).toHaveCount(5);
  await expect(entries.first().locator(".pw-data").nth(2)).toHaveText("9");
  await expect(entries.first().locator(".pw-subject")).toHaveAttribute("data-tone", "red");
  await expect(entries.nth(1).locator(".pw-data").nth(5)).toHaveText("10");
  await expectOutline(entries, [0, 1, 1, 1, 0], 18);
  await page.screenshot({ path: info.outputPath("outline.png") });
  const columns = page.locator(".pt-columns");
  expect((await columns.boundingBox())!.y).toBeLessThan(235);
  await expect(columns.locator(".pw-plus")).toBeInViewport({ ratio: 0.99 });
  await page.getByRole("button", { name: "Project actions" }).click();
  await expect(page.getByTestId("goal-open-report-modal-btn")).toBeInViewport();
  await page.screenshot({ path: info.outputPath("project-actions.png") });
  await page.keyboard.press("Escape");
  await entries.first().locator(".pw-tree").click();
  await expectOutline(entries, [0, 0], 18);
  await entries.first().locator(".pw-tree").click();
  const points = entries.nth(1).locator(".pw-data").nth(1);
  await points.focus();
  await points.press("Shift+ArrowDown");
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(2);
  await page.keyboard.press("Control+d");
  await expect(entries.first().locator(".pw-data").nth(2)).toHaveText("8");
  await page.locator(".pw-tools").getByRole("button", { name: "Undo" }).click();
  await expect(entries.first().locator(".pw-data").nth(2)).toHaveText("9");
  await page.locator(".pw-tools").getByRole("button", { name: "Redo" }).click();
  await expect(entries.first().locator(".pw-data").nth(2)).toHaveText("8");
  await page.locator(".pw-column-menu").nth(1).click();
  await page.screenshot({ path: info.outputPath("column-menu.png") });
  await page.keyboard.press("Escape");
  await tabs.getByText("By parent").click();
  await expect(page.locator(".pw-heading").filter({ hasText: "Launch checklist" })).toContainText("0/3");
  await page.screenshot({ path: info.outputPath("by-parent.png") });
  await tabs.getByText("Team board").click();
  await expect(page.locator(".pw-swimlanes .pw-heading")).toHaveCount(2);
  await expect(page.locator(".pw-card")).toHaveCount(6);
  await page.screenshot({ path: info.outputPath("swimlanes.png") });
  const card = page.locator(".pw-card").filter({ hasText: "Verify translations" });
  const destination = page.locator(".pw-swimlanes .pw-board").last().locator(".pw-lane").nth(2);
  await card.dragTo(destination);
  await expect(destination).toContainText("Verify translations");
  await expect(destination.locator("[data-over=true]")).toHaveCount(1);
  await page.locator(".pw-tools").getByRole("button", { name: "View options" }).click();
  await page.screenshot({ path: info.outputPath("options.png") });
  await page.locator(".pw-options").getByLabel("Quick filter").selectOption("priority");
  await page.keyboard.press("Escape");
  await page.locator(".pw-slices").getByText(/High/).click();
  await expect(page.locator(".pw-card")).toHaveCount(2);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator(".pw-tools").getByRole("button", { name: "Undo" })).toBeInViewport({ ratio: 0.99 });
  await page.screenshot({ path: info.outputPath("board-phone.png") });
  await page.locator(".pw-all-views").click();
  await page.locator(".pw-view-menu").getByText("This sprint").click();
  await page.reload();
  await expectOutline(entries, [0, 1, 1, 1, 0], 10);
  await page.screenshot({ path: info.outputPath("table-phone.png") });
  await expect(page.locator(".pt-add button")).toBeInViewport({ ratio: 0.99 });
  expect((await columns.boundingBox())!.y).toBeLessThan(380);
  const result = await tool(request, "projects_work_query", {
    projectIds: [projectId],
    fields: ["double"],
    filters: [{ field: "sprint", value: "@current" }],
  });
  expect(result.total).toBe(5);
  const child = result.items.find((row: { taskId: string }) => row.taskId === ids[1]);
  expect(child).toMatchObject({ parentTask: ids[0], stage: "review" });
  expect(child.fieldValues).toContainEqual({ fieldId: "double", values: ["6"] });
  const before = await tool(request, "projects_project_get", { projectId });
  const endpoint = SERVER + "/workspace-api/capabilities/projects.work.change";
  const invalid = await request.post(endpoint, {
    data: {
      projectId,
      expectedVersion: before.version,
      changes: [
        { taskId: ids[0], field: "parentTask", values: [ids[1]] },
        { taskId: ids[1], field: "effort", values: ["99"] },
      ],
    },
  });
  expect(invalid.status()).toBe(400);
  const after = await tool(request, "projects_project_get", { projectId });
  expect(after.version).toEqual(before.version);
  const moved = await request.post(endpoint, {
    data: {
      projectId,
      expectedVersion: after.version,
      changes: [{ taskId: ids[1], field: "sprint", previous: [addDays(today, -2)], values: ["@next"] }],
    },
  });
  expect(moved.ok()).toBeTruthy();
  const next = await tool(request, "projects_work_query", {
    projectIds: [projectId],
    filters: [{ field: "sprint", value: "@next" }],
  });
  expect(next.total).toBe(2);
});

test("list groups save multiple levels and distinguish equal values under different parents", async ({
  projects,
  page,
  request,
}, info) => {
  const { path, projectId, ids } = await launchView(projects, request);
  await page.goto(path + "now");
  const trigger = page.locator(".pw-commands").getByRole("button", { name: "Group", exact: true });
  const menu = page.locator(".pw-grouping");
  const levels = menu.locator(".pw-level bdi");
  const action = (name: string) => menu.getByRole("button", { name, exact: true });
  await trigger.click();
  await action("Priority").click();
  await expect(menu.locator(".pw-group-choice")).toHaveCount(0);
  await action("Add subgroup").click();
  await action("Stage").click();
  await action("Change grouping field for Priority").click();
  await expect(action("Stage")).toHaveCount(0);
  await action("Assignee").click();
  await expect(levels).toHaveText(["Assignee", "Stage"]);
  await action("Change grouping field for Assignee").click();
  await action("Priority").click();
  await expect(levels).toHaveText(["Priority", "Stage"]);
  await expect(trigger.locator("b")).toHaveText("2");
  await expect(page.locator(".pw-tools")).not.toContainText("Add subgroup");
  await page.screenshot({ path: info.outputPath("grouping-menu.png") });
  await action("Collapse all").click();
  await expect(page.locator(".pt-entry")).toHaveCount(0);
  await action("Expand all").click();
  await page.keyboard.press("Escape");
  await expect(trigger).toBeFocused();
  const top = page.locator('.pw-heading[data-level="1"]');
  const stage = page.locator('.pw-heading[data-level="2"]');
  const planned = stage.filter({ hasText: "Planned" });
  const rows = page.locator(".pt-entry");
  await expect(top.locator(".pw-count")).toHaveText(["3", "2"]);
  await expect(top.first().locator(".pw-summary")).toContainText("0/3");
  await expect(planned).toHaveCount(2);
  await expect(rows).toHaveCount(5);
  await page.screenshot({ path: info.outputPath("nested-groups.png") });
  await planned.first().click();
  await expect(rows).toHaveCount(4);
  await expect(planned.last()).toHaveAttribute("aria-expanded", "true");
  await top.first().click();
  await expect(rows).toHaveCount(2);
  await top.first().click();
  await expect(rows).toHaveCount(4);
  await planned.first().click();
  await trigger.press("Enter");
  await action("Add subgroup").press("Enter");
  await action("Status").press("Enter");
  await expect(levels).toHaveText(["Priority", "Stage", "Status"]);
  await page.keyboard.press("Escape");
  await expect(page.locator('.pw-heading[data-level="3"]')).toHaveCount(5);
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save", exact: true }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save for team" }).click();
  await expect(page.locator(".pw-dialog")).toHaveCount(0);
  await page.reload();
  await expect(trigger.locator("b")).toHaveText("3");
  await trigger.click();
  await expect(levels).toHaveText(["Priority", "Stage", "Status"]);
  await action("Remove rule · Status").click();
  await expect(action("Move up · Priority")).toBeDisabled();
  await action("Move down · Priority").click();
  await expect(levels).toHaveText(["Stage", "Priority"]);
  await levels.last().dragTo(levels.first());
  await expect(levels).toHaveText(["Priority", "Stage"]);
  await page.mouse.click(8, 8);
  await expect(menu).toHaveCount(0);
  await page.locator(".pw-group-add").first().getByRole("button", { name: "Add task" }).click();
  const input = page.locator(".pw-new input");
  await input.fill("Confirm launch date");
  await input.press("Enter");
  await expect(planned.first().locator(".pw-count")).toHaveText("2");
  await input.press("Escape");
  const target = planned.last();
  await rows.filter({ hasText: "Review screenshots" }).locator(".pw-handle").dragTo(target);
  await expect(target.locator(".pw-count")).toHaveText("2");
  const saved = await tool(request, "projects_project_get", { projectId });
  expect(saved.plan.work.rows.find((r: { taskId: string }) => r.taskId === ids[2])).toMatchObject({
    stage: "planned",
    priority: "medium",
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(top.first()).toBeInViewport();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: info.outputPath("nested-phone.png") });
});

test("the grouping menu searches long field lists without losing the selected levels", async ({
  projects,
  page,
  request,
}) => {
  const { path, projectId } = await launchView(projects, request);
  const project = await tool(request, "projects_project_get", { projectId });
  const work = project.plan.work;
  const fields = Array.from({ length: 12 }, (_, i) => ({
    id: "review" + i,
    name: "Release readiness check " + (i + 1),
    kind: "checkbox",
    options: [],
  }));
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: project.version,
    work: { ...work, fields: [...work.fields, ...fields] },
  });
  await page.setViewportSize({ width: 390, height: 700 });
  await page.goto(path + "now");
  await page.locator(".pw-group-button").click();
  const menu = page.locator(".pw-grouping");
  const search = menu.getByRole("searchbox");
  await search.fill("CHECK 12");
  await expect(menu.locator(".pw-group-choice")).toHaveText([fields[11].name]);
  await menu.locator(".pw-group-choice").press("Enter");
  await menu.getByRole("button", { name: "Add subgroup" }).click();
  await expect(search).toHaveValue("");
  await search.fill("check 12");
  await expect(menu.locator(".pw-group-choice")).toHaveCount(0);
  await expect(menu.locator(".pw-level bdi")).toHaveText(fields[11].name);
  const clear = menu.getByRole("button", { name: "Clear grouping" });
  await expect(clear).toBeInViewport();
  await clear.click();
  await expect(search).toHaveValue("");
  await expect(menu.getByRole("button", { name: fields[11].name })).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".pw-group-button")).toBeFocused();
});

test("a group entry inherits its parent and cycle, then moves to the next cycle only on request", async ({
  projects,
  page,
  request,
}, info) => {
  const project = await projects.create("Delivery plan");
  const projectId = project.id;
  const parent = await tool(request, "todos_item_create", { list: project.scheduleId, title: "Build the release" });
  const path = "#/projects/p/" + projectId + "?section=progress";
  await page.goto("/" + path);
  await page.locator(".pw-plus").click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByLabel("Field name").fill("Sprint");
  await dialog.getByRole("button", { name: "Field type" }).click();
  await dialog.locator('[data-kind="cycle"]').click();
  await dialog.getByLabel("Repeat every").selectOption("14");
  await page.screenshot({ path: info.outputPath("cycle.png") });
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  const row = page.locator(".pt-entry").first();
  await row.getByRole("button", { name: "Sprint · Build the release" }).click();
  await page
    .locator(".pw-values")
    .getByRole("button", { name: /Current cycle/ })
    .click();
  await expect(row).toContainText("Current cycle");
  const read = () => tool(request, "projects_project_get", { projectId });
  const cycle = (await read()).plan.work.fields[0].id;
  await page.locator(".pw-tools").getByRole("button", { name: "Filter", exact: true }).click();
  await dialog.getByRole("button", { name: "Add filter" }).click();
  await dialog.getByLabel("Field", { exact: true }).selectOption(cycle);
  await dialog.getByLabel("Value", { exact: true }).selectOption("@current");
  await page.screenshot({ path: info.outputPath("current-filter.png") });
  await dialog.getByRole("button", { name: "Apply" }).click();
  await row.locator(".pw-row-menu").click();
  await page.screenshot({ path: info.outputPath("row-options.png") });
  await page.getByRole("menuitem", { name: "Add subtask" }).click();
  const input = page.locator(".pw-new input");
  await input.fill("Test on phone");
  await input.press("Enter");
  await expect(page.locator(".pt-entry")).toHaveCount(2);
  await input.press("Escape");
  await expect(row.locator(".pw-count")).toHaveText("0/1");
  await page.locator(".pw-group-button").click();
  await page.locator(".pw-grouping").getByRole("button", { name: "Parent task", exact: true }).click();
  await page.keyboard.press("Escape");
  await page.locator(".pw-group-add").last().getByRole("button", { name: "Add task" }).click();
  await input.fill("Sign the build");
  await input.press("Enter");
  await expect(page.locator(".pt-entry")).toHaveCount(3);
  await input.press("Escape");
  const children = (await read()).plan.work.rows.filter((r: { parentTask?: string }) => r.parentTask === parent.id);
  expect(children).toHaveLength(2);
  await page.locator(".pw-tools").getByRole("button", { name: "View options" }).click();
  await page.locator(".pw-options").getByRole("combobox", { name: "Cycle", exact: true }).selectOption(cycle);
  await page.screenshot({ path: info.outputPath("carry.png") });
  await page
    .locator(".pw-options")
    .getByRole("button", { name: /Move unfinished tasks/ })
    .click();
  await expect(page.locator(".pt-entry")).toHaveCount(0);
  await expect
    .poll(
      async () =>
        (
          await tool(request, "projects_work_query", {
            projectIds: [projectId],
            filters: [{ field: cycle, value: "@next" }],
          })
        ).total,
    )
    .toBe(3);
  await page.locator(".pw-tools").getByRole("button", { name: "Undo" }).click();
  await expect(page.locator(".pt-entry")).toHaveCount(3);
  await setLanguage(request, "zh-CN");
  for (const pack of ["google", "slack"]) {
    await page.goto("/?pack=" + pack + path);
    await expect(page.locator(".pt-entry")).toHaveCount(3);
    await expect(page.locator(".pw-tools")).toContainText("\u6392\u5e8f");
    const trigger = page.locator(".pw-group-button");
    const grouping = page.locator(".pw-grouping");
    await trigger.click();
    await grouping.getByRole("button", { name: "\u7236\u4efb\u52a1", exact: true }).click();
    await page.keyboard.press("Escape");
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
          document.documentElement.style.colorScheme = theme;
        }, theme);
        await trigger.hover();
        await expectContrast(trigger);
        await expectContrast(trigger.locator("b"));
        await trigger.click();
        await expect(grouping).toBeInViewport({ ratio: 0.99 });
        await grouping.locator(".pw-add-group").click();
        const choice = grouping.getByRole("button", { name: "\u9636\u6bb5", exact: true });
        await choice.hover();
        await expectContrast(choice);
        await expectContrast(choice.locator("svg").last(), 3);
        await expectContrast(grouping.locator(".pw-level bdi"));
        await expectContrast(grouping.locator(".pw-criteria-foot button").last());
        await grouping.screenshot({ path: info.outputPath(["group-menu", pack, theme, width].join("-") + ".png") });
        await page.keyboard.press("Escape");
        const header = page.locator(".pw-heading").last();
        await header.hover();
        await expectContrast(header);
        await expectContrast(header.locator(".pw-count"));
        await expectContrast(header.locator(".pw-summary"));
        await page.mouse.move(0, 0);
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
        await page.screenshot({
          path: info.outputPath([pack, theme, width].join("-") + ".png"),
          animations: "disabled",
        });
      }
    }
  }
});

test("table ranges copy visible cells, a drag fills values and a row move changes its group", async ({
  projects,
  page,
  request,
}, info) => {
  const goal = await projects.create("Press kit");
  for (const title of ["Write copy", "Proofread", "Export PDF"]) {
    await tool(request, "todos_item_create", { title, list: goal.scheduleId });
  }
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  const rows = page.locator(".pt-entry");
  await expect(rows).toHaveCount(3);
  const priority = rows.first().getByRole("button", { name: /Priority ·/ });
  await priority.click();
  await page.locator(".pw-values").getByRole("button", { name: "High" }).click();
  await expect(priority).toContainText("High");
  const start = rows.first().locator(".pw-data").nth(3);
  await start.focus();
  await start.press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowDown");
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(4);
  const value = await start.evaluate((cell) => {
    const clipboardData = new DataTransfer();
    cell.dispatchEvent(new ClipboardEvent("copy", { bubbles: true, clipboardData }));
    return clipboardData.getData("text/plain");
  });
  expect(value).toBe("High\tTo do\n\tTo do");
  await page.screenshot({ path: info.outputPath("selection.png") });
  await start.click({ position: { x: 3, y: 8 } });
  await start.locator(".pw-fill").dragTo(rows.last().locator(".pw-data").nth(3));
  await expect(rows.last().getByRole("button", { name: /Priority ·/ })).toHaveText("High");
  const headers = page.locator(".pw-column-head");
  await headers.nth(3).dragTo(headers.first());
  await expect(headers.first()).toContainText("Priority");
  await headers.first().locator(".pw-column-menu").click();
  const menu = page.locator(".pw-menu");
  await page.screenshot({ path: info.outputPath("priority-menu.png") });
  await menu.getByRole("menuitem", { name: "Select column" }).click();
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(3);
  await expect(rows.first().locator(".pw-data").first()).toBeFocused();
  await headers.first().locator(".pw-column-menu").click();
  await menu.getByRole("menuitem", { name: "Move to end" }).click();
  await expect(headers.last()).toContainText("Priority");
  await headers.last().locator(".pw-column-menu").click();
  await menu.getByRole("menuitem", { name: "Filter", exact: true }).click();
  await expect(page.locator(".pw-filter").getByLabel("Field", { exact: true })).toHaveValue("priority");
  await page.keyboard.press("Escape");
  await headers.last().locator(".pw-column-menu").click();
  await menu.getByRole("menuitem", { name: "Quick filter" }).click();
  await expect(page.locator(".pw-slices")).toContainText("High");
  await headers.filter({ hasText: "Stage" }).locator(".pw-column-menu").click();
  await menu.getByRole("menuitem", { name: "Group by" }).click();
  await expect(page.locator(".pw-group-button b")).toHaveText("1");
  await rows
    .last()
    .getByRole("button", { name: /Stage ·/ })
    .click();
  await page.locator(".pw-values").getByRole("button", { name: "In progress" }).click();
  const heading = page.locator(".pw-heading").filter({ hasText: "In progress" });
  await expect(heading.locator(".pw-count")).toHaveText("1");
  await rows.first().locator(".pw-handle").dragTo(heading);
  await expect(heading.locator(".pw-count")).toHaveText("2");
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("row-move.png") });
  await page.locator(".pw-group-button").click();
  const grouping = page.locator(".pw-grouping");
  await expect(grouping.locator(".pw-level bdi")).toHaveText("Stage");
  await grouping.getByRole("button", { name: "Clear grouping" }).click();
  await expect(grouping.locator(".pw-level")).toHaveCount(0);
  await expect(grouping.locator(".pw-group-choice").first()).toBeFocused();
  await expect(page.locator(".pw-group-button b")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.locator(".pw-group-add").getByRole("button", { name: "Add task" }).click();
  const input = page.locator(".pw-new input");
  await input.fill("Ship the kit");
  await input.press("Enter");
  await expect(rows).toHaveCount(4);
  await expect(input).toBeFocused();
  await input.press("Escape");
});

test("calculated fields resolve inside the project and cannot be overwritten from the table", async ({
  projects,
  request,
  page,
}, info) => {
  const project = await projects.create("Studio hours");
  const projectId = project.id;
  const tasks = [];
  for (const title of ["Design", "Review"])
    tasks.push(await tool(request, "todos_item_create", { list: project.scheduleId, title }));
  const read = () => tool(request, "projects_project_get", { projectId });
  const current = await read();
  const fields = [
    { id: "hours", name: "Hours", kind: "number", options: [] },
    { id: "rate", name: "Rate", kind: "currency", options: [] },
  ];
  const rows = tasks.map((task, i) => ({
    taskId: task.id,
    values: [
      { fieldId: "hours", values: [String(i + 1)] },
      { fieldId: "rate", values: ["50"] },
    ],
  }));
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: current.version,
    work: { fields, rows, stages: [{ id: "planned", name: "Planned", color: "blue" }], views: [] },
  });
  await page.goto("/#/projects/p/" + projectId + "?section=progress");
  const form = page.locator(".pw-dialog");
  async function start(name: string, kind: string) {
    await page.locator(".pw-plus").click();
    await form.getByLabel("Field name").fill(name);
    await form.getByRole("button", { name: "Field type" }).click();
    await form.locator('[data-kind="' + kind + '"]').click();
  }
  async function save() {
    await form.getByRole("button", { name: "Save", exact: true }).click();
    await expect(form).toHaveCount(0);
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await start("Budget", "formula");
  await form.getByRole("combobox", { name: "Operation" }).selectOption("multiply");
  await form.getByRole("combobox", { name: "Source field" }).selectOption("hours");
  await form.getByRole("combobox", { name: "Second field" }).selectOption("rate");
  await page.screenshot({ path: info.outputPath("formula.png") });
  await save();
  const entry = page.locator(".pt-entry").last();
  const last = entry.locator(".pw-data").last();
  await expect(last).toHaveText("100");
  await expect(last.locator("button")).toHaveCount(0);
  await last.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("budget-example.png") });
  await entry.getByRole("button", { name: "Hours · Review" }).click();
  const hours = page.locator(".pw-value-surface");
  await hours.locator("input").fill("3");
  await hours.getByRole("button", { name: "Save" }).click();
  await expect(last).toHaveText("150");
  await page.screenshot({ path: info.outputPath("budget-recalculated.png") });
  await start("References", "relation");
  await save();
  // Undo now fits on the toolbar. Keep the window short enough to exercise
  // the actual overlap between the picker and the horizontal thumb.
  await page.setViewportSize({ width: 1440, height: 462 });
  await entry.getByRole("button", { name: "References · Review" }).click();
  await page.locator(".pw-popup").getByRole("checkbox", { name: "Design" }).check();
  // Keep the horizontal thumb visible where the picker overlaps the table edge.
  const table = (await page.locator(".pw-scroll").boundingBox())!;
  await page.mouse.move(table.x + 40, table.y + table.height - 4);
  const thumb = page.locator(".ow-scroll-thumb[data-axis=x][data-state=visible]");
  const popup = page.locator(".ow-ui-popover-positioner:has(.pw-value-surface)");
  await expect(thumb).toHaveCount(1);
  const bar = (await thumb.boundingBox())!;
  const panel = (await page.locator(".pw-value-surface").boundingBox())!;
  expect(bar.x + bar.width).toBeGreaterThan(panel.x);
  expect(bar.y + bar.height / 2).toBeGreaterThan(panel.y);
  expect(bar.y + bar.height / 2).toBeLessThan(panel.y + panel.height);
  const zIndex = (node: Locator) => node.evaluate((el) => Number(getComputedStyle(el).zIndex));
  expect(await zIndex(thumb)).toBeLessThan(await zIndex(popup));
  await page.screenshot({ path: info.outputPath("relation.png") });
  await page.locator(".pw-popup").getByRole("button", { name: "Save" }).click();
  await expect(last).toHaveText("Design");
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const kind of ["lookup", "rollup"]) {
    await start(kind === "lookup" ? "Original hours" : "Related hours", kind);
    await form.getByRole("combobox", { name: "Source field" }).selectOption("hours");
    await form.getByRole("combobox", { name: "Related tasks" }).selectOption({ label: "References" });
    // Reaching the last field scrolls the table behind the dialog.
    await expect(page.locator(".ow-scroll-thumb[data-axis=x][data-state=visible]")).toHaveCount(0);
    await page.screenshot({ path: info.outputPath(kind + ".png"), animations: "disabled" });
    await save();
    await expect(last).toHaveText("1");
  }
  await page.reload();
  await expect(last).toHaveText("1");
  await last.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("calculated.png") });
});

test("team links use the saved view and duplicating a draft starts private", async ({
  projects,
  request,
  page,
  context,
}, info) => {
  const { path, projectId } = await launchView(projects, request);
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto(path + "now");
  const active = page.locator(".pw-view");
  await page.getByRole("button", { name: "Find a task or event" }).click();
  const search = page.getByRole("combobox", { name: "Find a task or event" });
  await search.fill("Launch");
  await expect(page.locator(".pt-entry")).toHaveCount(1);
  await active.click();
  await page.getByRole("button", { name: "Copy saved view link" }).click();
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toContain(path + "now");
  await active.click();
  await page.getByRole("button", { name: "Duplicate view" }).click();
  const form = page.locator(".pw-dialog");
  await expect(form.getByRole("combobox")).toHaveValue("personal");
  await form.getByLabel("View name").fill("Launch tasks");
  await page.mouse.click(8, 8);
  await expect(form.getByLabel("View name")).toHaveValue("Launch tasks");
  await page.screenshot({ path: info.outputPath("duplicate-personal.png") });
  await form.getByRole("button", { name: "Save", exact: true }).click();
  await expect(active).toContainText("Launch tasks");
  await expect(page).not.toHaveURL(/view=/);
  await expect(search).toHaveValue("Launch");
  await active.click();
  await expect(page.locator(".pw-view-menu")).toBeVisible();
  await expect(page.getByRole("button", { name: /Copy .*link/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  const project = await tool(request, "projects_project_get", { projectId });
  expect(project.plan.work.views).toHaveLength(3);
  expect(project.plan.work.views[0].query).toBe("");
  await page.goto(path + "now");
  await page.reload();
  await expect(page.locator(".pt-entry")).toHaveCount(5);
});

test("filtered creation inherits a cycle, locates a hidden task and clears only the filters", async ({
  projects,
  request,
  page,
}, info) => {
  const { path, projectId, today } = await launchView(projects, request);
  await page.goto(path + "now");
  await page.getByRole("button", { name: "Find a task or event" }).click();
  await page.getByRole("combobox", { name: "Find a task or event" }).fill("Missing");
  const empty = page.locator(".pw-empty");
  await empty.getByRole("button", { name: "Add task" }).click();
  const title = "Prepare notes";
  const input = empty.getByRole("textbox", { name: "Task name" });
  await input.fill(title);
  await input.press("Enter");
  await expect(page.locator(".pw-response output")).toContainText("Outside this view.");
  await page.screenshot({ path: info.outputPath("filtered-new-task.png") });
  await page.getByRole("button", { name: "View task", exact: true }).click();
  await expect(page.locator(".pw-drawer .pt-task-name")).toHaveText(title);
  await page.screenshot({ path: info.outputPath("created-drawer.png") });
  await page.keyboard.press("Escape");
  await empty.getByRole("button", { name: "Clear filters" }).click();
  await expect(page.locator(".pt-entry")).toHaveCount(7);
  await expect(page.locator(".pt-entry").filter({ hasText: title })).toContainText("Current cycle");
  const project = await tool(request, "projects_project_get", { projectId });
  const row = project.plan.work.rows.at(-1);
  expect(row.values).toContainEqual({ fieldId: "sprint", values: [addDays(today, -2)] });
  expect(project.plan.work.views[0].filters).toHaveLength(1);
});

test("moving a cycle leaves unfinished tasks in hidden board columns alone", async ({ projects, request, page }) => {
  const { path, projectId, ids, today } = await launchView(projects, request);
  const project = await tool(request, "projects_project_get", { projectId });
  const work = project.plan.work;
  work.views.find((view: { id: string }) => view.id === "lanes").hidden = ["review"];
  await tool(request, "projects_project_update", { projectId, expectedVersion: project.version, work });
  await page.goto(path + "lanes");
  await expect(page.locator(".pw-card")).toHaveCount(4);
  await page.locator(".pw-tools").getByRole("button", { name: "View options" }).click();
  const options = page.locator(".pw-options");
  await options.getByRole("combobox", { name: "Cycle", exact: true }).selectOption("sprint");
  const move = options.getByRole("button", { name: /Move unfinished tasks/ });
  await expect(move).toContainText("4");
  await move.click();
  await expect
    .poll(
      async () =>
        (
          await tool(request, "projects_work_query", {
            projectIds: [projectId],
            filters: [{ field: "sprint", value: "@current" }],
            fields: ["sprint"],
          })
        ).items,
    )
    .toEqual([
      expect.objectContaining({
        taskId: ids[2],
        fieldValues: expect.arrayContaining([{ fieldId: "sprint", values: [addDays(today, -2)] }]),
      }),
    ]);
});
