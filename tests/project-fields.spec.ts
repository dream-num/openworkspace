import { expect } from "@playwright/test";
import type { APIRequestContext, Locator, Page, TestInfo } from "@playwright/test";
import { fieldKinds } from "../platform/core/src/projects";
import type { WorkField, ProjectWork } from "../platform/core/src/projects";
import { calendarDays } from "../platform/intl/src/time";
import { expectContrast } from "./support/contrast";
import { resetPreferences, setLanguage } from "./support/localization";
import { chooseLayout, test } from "./support/project-work";
import type { TestProjects } from "./support/project-work";
import { madeSheet, startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);
test.afterEach(resetPreferences);

const names = {
  single: "Channel",
  multiple: "Markets",
  text: "Brief",
  longText: "Review notes",
  number: "Hours",
  percent: "Completion",
  currency: "Cost",
  person: "Reviewer",
  people: "Observers",
  date: "Launch date",
  range: "Test window",
  checkbox: "Approved",
  url: "Preview",
  file: "Attachments",
  cycle: "Sprint",
  relation: "Blockers",
  lookup: "Prior effort",
  rollup: "Total effort",
  formula: "Double hours",
};

async function capture(page: Page, info: TestInfo, name: string) {
  await expect(page.locator(".ow-scroll-thumb[data-axis=x][data-state=visible]")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath(name + ".png"), animations: "disabled" });
}

async function center(locator: Locator) {
  await locator.evaluate((element) => element.scrollIntoView({ block: "nearest", inline: "center" }));
}

async function setup(projects: TestProjects, request: APIRequestContext, kinds: readonly WorkField["kind"][]) {
  const goal = await projects.create("Product release");
  const projectId = goal.id;
  const ids: string[] = [];
  for (const title of ["Launch", "Design", "Copy", "Accessibility", "Translations", "Press"]) {
    ids.push((await tool(request, "todos_item_create", { title, list: goal.scheduleId })).id);
  }
  const today = calendarDays("UTC").today;
  const options = [
    { id: "web", name: "Web", color: "blue" },
    { id: "mobile", name: "Mobile", color: "purple" },
  ];
  const fields = kinds.map((kind) => ({
    id: "f-" + kind,
    kind,
    name: names[kind],
    options: ["single", "multiple"].includes(kind) ? options : [],
    ...(kind === "cycle" && { cycleStart: today, cycleDays: 7 }),
    ...(kind === "lookup" && { operand: "f-relation", sourceField: "f-number" }),
    ...(kind === "rollup" && { operand: "f-relation", sourceField: "f-number", operation: "sum" }),
    ...(kind === "formula" && { operand: "f-number", sourceField: "f-number", operation: "add" }),
  }));
  const rows = ids.map((taskId, i) => ({
    taskId,
    values: i === 1 && kinds.includes("number") ? [{ fieldId: "f-number", values: ["6"] }] : [],
  }));
  const stages = [
    { id: "planned", name: "Planned", color: "slate" },
    { id: "active", name: "Active", color: "teal" },
  ];
  const view = {
    id: "list",
    name: "Planning",
    layout: "list",
    scope: "open",
    query: "",
    any: false,
    sorts: [],
    hidden: [],
    group: "",
    filters: [],
    columns: fields.map((f) => ({ field: f.id })),
  };
  const read = () => tool(request, "projects_project_get", { projectId });
  const current = await read();
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: current.version,
    work: { fields, stages, rows, views: [view] },
  });
  return {
    read: async (): Promise<ProjectWork> => (await read()).plan.work,
    ids,
    projectId,
    workspaceId: goal.workspaceId,
    path: "/#/projects/p/" + projectId + "?section=progress&view=list",
  };
}

test("field type and option color changes survive an outside press without typing", async ({
  page,
  projects,
  request,
}) => {
  const { path } = await setup(projects, request, ["single"]);
  await page.goto(path);
  const fields = page.locator(".pw-tools").getByRole("button", { name: "Fields", exact: true });
  const dialog = page.locator(".pw-dialog");
  await fields.click();
  await dialog.getByRole("button", { name: "Add field", exact: true }).click();
  const type = dialog.getByRole("button", { name: "Field type" });
  await type.click();
  await dialog.locator('[data-kind="number"]').click();
  await page.mouse.click(8, 8);
  await expect(type).toHaveText("Number");
  await dialog.getByRole("button", { name: "Cancel" }).click();

  await fields.click();
  await dialog.getByRole("button", { name: "Edit · Channel", exact: true }).click();
  const color = dialog.getByRole("button", { name: "Change color", exact: true }).first();
  await color.click();
  await dialog.locator('.pw-palette [data-tone="teal"]').click();
  await page.mouse.click(8, 8);
  await expect(color.locator(".pw-dot")).toHaveAttribute("data-tone", "teal");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

test("field catalog creates all registered types and persists their configuration", async ({
  page,
  request,
  projects,
}, info) => {
  test.setTimeout(180_000);
  const goal = await projects.create("Field library");
  await tool(request, "todos_item_create", { title: "Launch", list: goal.scheduleId });
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  const dialog = page.locator(".pw-dialog");
  const open = dialog.getByRole("button", { name: "Field type" });
  const save = dialog.getByRole("button", { name: "Save", exact: true });
  for (const kind of fieldKinds) {
    await test.step(kind, async () => {
      await page.locator(".pw-plus").click();
      await dialog.getByLabel("Field name").fill(names[kind]);
      await open.click();
      if (kind === "single") {
        await expect(dialog.locator("[data-kind]")).toHaveCount(fieldKinds.length);
        await capture(page, info, "field-picker");
        await dialog.getByRole("searchbox").fill("Date");
        await expect(dialog.locator("[data-kind]")).toHaveCount(2);
        await dialog.getByRole("searchbox").press("Escape");
        await expect(open).toBeFocused();
        await open.click();
      }
      await dialog.locator('[data-kind="' + kind + '"]').click();
      if (kind === "single" || kind === "multiple") {
        await dialog.getByLabel("Option name").first().fill("Web");
        await dialog.getByRole("button", { name: "Add option" }).click();
        await dialog.getByLabel("Option name").last().fill("Mobile");
        await dialog.locator(".pw-swatch > button").last().click();
        await capture(page, info, "field-colors");
        await dialog.locator(".pw-palette button").last().click();
      }
      if (kind === "text") {
        await dialog.getByRole("checkbox").check();
        await expect(save).toBeDisabled();
        await dialog.getByLabel("Default value").fill("Draft");
      }
      if (kind === "currency") await dialog.getByLabel("Currency", { exact: true }).selectOption("EUR");
      if (kind === "cycle") await dialog.getByLabel("Repeat every").selectOption("14");
      if (kind === "formula" || kind === "lookup" || kind === "rollup") {
        await dialog.getByLabel("Source field").selectOption({ label: "Hours" });
        if (kind === "formula") await dialog.getByLabel("Second field").selectOption({ label: "Hours" });
      }
      await expect(save).toBeEnabled();
      await capture(page, info, "settings-" + kind);
      await save.click();
      await expect(dialog).toHaveCount(0);
      await expect(page.locator(".pw-column-head").last()).toContainText(names[kind]);
    });
  }
  await page.reload();
  await expect(page.locator(".pw-column-head")).toHaveCount(5 + fieldKinds.length);
  const work: ProjectWork = (await tool(request, "projects_project_get", { projectId: goal.id })).plan.work;
  expect(work.fields.map((field) => field.kind)).toEqual([...fieldKinds]);
  expect(work.fields.find((f) => f.kind === "text")).toMatchObject({ required: true, defaults: ["Draft"] });
  expect(work.fields.find((f) => f.kind === "currency")?.currency).toBe("EUR");
  expect(work.fields.find((f) => f.kind === "cycle")?.cycleDays).toBe(14);
  const head = page.locator(".pw-column-head").filter({ hasText: "Channel" });
  await center(head);
  await head.locator(".pw-column-menu").click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(open).toBeDisabled();
  await dialog.getByLabel("Option name").last().fill("App");
  await save.click();
  await expect(dialog).toHaveCount(0);
  await page.reload();
  await page.getByRole("button", { name: "Channel · Launch" }).click();
  await expect(page.locator(".pw-values")).toContainText("App");
});

test("every writable field saves and clears and calculated fields follow their sources", async ({
  page,
  request,
  projects,
}, info) => {
  test.setTimeout(180_000);
  const { book } = await madeSheet(request);
  const { ids, read, path, projectId, workspaceId } = await setup(projects, request, fieldKinds);
  await tool(request, "projects_project_bind", {
    projectId,
    resource: { workspace: workspaceId, type: "drive.file", id: book.id },
    bindingRole: "supporting",
  });
  await page.goto(path);
  const first = page.locator(".pt-entry").first();
  const popup = page.locator(".pw-value-surface .pw-popup");
  const inputs = {
    text: "Release notes",
    longText: "First line\nSecond line",
    number: "8",
    percent: "62.5",
    currency: "125.50",
    date: "2027-04-03",
    url: "https://example.org/review",
  };
  const raw: Record<string, string[]> = {};
  const writable = fieldKinds.filter((kind) => !["lookup", "rollup", "formula"].includes(kind));
  for (const kind of writable) {
    await test.step(kind, async () => {
      const button = first.getByRole("button", { name: names[kind] + " · Launch", exact: true });
      await center(button);
      await button.click();
      const save = popup.getByRole("button", { name: "Save", exact: true });
      if (kind in inputs) {
        const input = popup.locator("input, textarea").first();
        if (kind === "percent" || kind === "url" || kind === "number") {
          await input.fill(kind === "percent" ? "101" : "bad");
          await expect(save).toBeDisabled();
          await expect(popup.getByRole("alert")).toBeVisible();
        }
        const value = inputs[kind as keyof typeof inputs];
        await input.fill(value);
        raw[kind] = [value];
      } else if (kind === "range") {
        const dates = popup.locator("input[type=date]");
        await dates.first().fill("2027-04-03");
        await dates.last().fill("2027-04-01");
        await expect(save).toBeDisabled();
        await dates.last().fill("2027-04-10");
        raw[kind] = ["2027-04-03", "2027-04-10"];
      } else if (kind === "multiple" || kind === "relation" || kind === "file" || kind === "people") {
        await popup.getByRole("checkbox").first().check();
        if (kind === "relation") {
          await page.mouse.click(8, 8);
          await expect(popup.getByRole("checkbox").first()).toBeChecked();
        }
        if (kind === "multiple") await popup.getByRole("checkbox").last().check();
      }
      await capture(page, info, "value-" + kind);
      if (kind === "single") await popup.getByRole("button", { name: "Mobile" }).click();
      else if (kind === "cycle") await popup.getByRole("button", { name: /Current cycle/ }).click();
      else if (kind === "checkbox") await popup.getByRole("button", { name: "Yes" }).click();
      else if (kind === "person") await popup.locator(".pw-values button").last().click();
      else await save.click();
      await expect(popup).toHaveCount(0);
      await expect(button).not.toHaveText("—");
    });
  }
  const expected = {
    ...raw,
    single: ["mobile"],
    multiple: ["web", "mobile"],
    relation: [ids[1]],
    checkbox: ["1"],
    file: [book.id],
  };
  await page.reload();
  await expect(first).toContainText("Launch");
  const row = (await read()).rows.find((row) => row.taskId === ids[0])!;
  expect(row.values).toHaveLength(writable.length);
  expect(Object.fromEntries(row.values.map((cell) => [cell.fieldId.slice(2), cell.values]))).toMatchObject(expected);
  const derived = first.locator(".pw-data").nth(16);
  await center(derived);
  for (const [index, value] of ["6", "6", "16"].entries()) {
    const cell = first.locator(".pw-data").nth(index + 16);
    await expect(cell).toHaveText(value);
    await expect(cell.locator("button")).toHaveCount(0);
  }
  await capture(page, info, "field-computed");
  await first.locator(".pw-subject a").click();
  await expect(page.locator(".pw-task-fields .pw-prop")).toHaveCount(fieldKinds.length);
  await capture(page, info, "field-drawer");
  await page.keyboard.press("Escape");
  for (const kind of writable) {
    const button = first.getByRole("button", { name: names[kind] + " · Launch", exact: true });
    await center(button);
    await button.click();
    await popup.getByRole("button", { name: /^(Clear|None)$/ }).click();
    await expect(popup).toHaveCount(0);
    await expect(button).toHaveText("—");
  }
  await page.reload();
  await expect(first).toContainText("Launch");
  // An explicit empty list overrides the field default. Removing the cell would restore it.
  const cleared = (await read()).rows.find((row) => row.taskId === ids[0])!;
  // Access-filtered references are left out once there are no visible targets.
  const stored = writable.filter((kind) => kind !== "relation" && kind !== "file");
  expect(cleared.values.map((cell) => cell.fieldId).sort()).toEqual(stored.map((kind) => "f-" + kind).sort());
  for (const kind of writable)
    await expect(first.getByRole("button", { name: names[kind] + " · Launch", exact: true })).toHaveText("—");
  expect(cleared.values.flatMap((cell) => cell.values)).toEqual([]);
});

test("reordering columns never applies a pending number to a different field", async ({ projects, request, page }) => {
  const { path } = await setup(projects, request, ["number"]);
  await page.goto(path);
  const fields = page.locator(".pw-tools").getByRole("button", { name: "Fields", exact: true });
  const dialog = page.locator(".pw-dialog");
  await fields.click();
  await dialog.getByRole("checkbox", { name: "Stage", exact: true }).check();
  await page.keyboard.press("Escape");
  const hours = page.getByRole("button", { name: "Hours · Design", exact: true });
  await expect(hours).toHaveText("6");
  await hours.press("F2");
  await page.locator(".pw-cell-input").fill("12");
  await page.mouse.click(8, 8);
  await fields.click();
  await dialog.locator(".pw-column").filter({ hasText: "Hours" }).getByRole("button", { name: "Move down" }).click();
  await page.keyboard.press("Escape");
  await expect(page.locator('[data-position="1-1"]')).toHaveText("6");
  await page.reload();
  await expect(hours).toHaveText("6");
});

test("continuous editing, repeated paste, rectangular fill and validation use the same cells", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await setup(projects, request, ["text", "number", "percent", "date", "single", "longText"]);
  await page.goto(path);
  const cell = (row: number, col: number) => page.locator('[data-position="' + row + "-" + col + '"]');
  const input = page.locator(".pw-cell-input");
  const paste = (element: Locator, text: string) =>
    element.evaluate((node, value) => {
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", value);
      node.dispatchEvent(new ClipboardEvent("paste", { bubbles: true, clipboardData, cancelable: true }));
    }, text);
  let writes = 0;
  page.on("request", (request) => {
    if (request.url().endsWith("/projects.work.change")) writes++;
  });
  await cell(0, 0).focus();
  await page.keyboard.type("Plan");
  await page.mouse.click(8, 8);
  await expect(input).toHaveValue("Plan");
  await expect(input).toBeFocused();
  expect(writes).toBe(0);
  await page.screenshot({ path: info.outputPath("cell-input.png") });
  await page.keyboard.press("Tab");
  await expect(cell(0, 1)).toBeFocused();
  expect(writes).toBe(1);
  await page.keyboard.type("4.5");
  await expect(input).toHaveValue("4.5");
  await input.press("Enter");
  await expect(cell(1, 1)).toBeFocused();
  expect(writes).toBe(2);
  await page.keyboard.press("F2");
  await expect(input).toHaveValue("6");
  await input.fill("9");
  await page.mouse.click(8, 8);
  await expect(input).toHaveValue("9");
  await page.keyboard.press("Backspace");
  await page.mouse.click(8, 8);
  await expect(input).toHaveValue("");
  expect(writes).toBe(2);
  await page.keyboard.press("Escape");
  await expect(cell(1, 1)).toHaveText("6");
  await cell(1, 1).press("F2");
  await input.fill("7");
  await page.mouse.click(8, 8);
  await cell(1, 0).focus();
  await expect(cell(1, 1)).toHaveText("7");
  expect(writes).toBe(3);
  await expect(cell(0, 1)).toHaveText("4.5");
  await cell(0, 2).press("9");
  await input.fill("120");
  await input.press("Tab");
  await expect(input).toBeFocused();
  await expect(input).toHaveAttribute("aria-invalid", "true");
  await input.fill("75");
  await input.press("Shift+Tab");
  await expect(cell(0, 1)).toBeFocused();
  await expect(cell(0, 2)).toHaveText("75%");
  await cell(0, 0).press("Escape");
  await paste(cell(0, 0), "Draft\t5\nFinal\t8");
  await expect(cell(1, 1)).toHaveText("8");
  await cell(0, 0).press("Shift+ArrowRight");
  await page.keyboard.press("Shift+ArrowDown");
  await cell(1, 1).locator(".pw-fill").dragTo(cell(5, 1));
  await expect(cell(4, 0)).toHaveText("Draft");
  await expect(cell(5, 1)).toHaveText("8");
  await page.screenshot({ path: info.outputPath("cell-fill.png") });
  await paste(cell(0, 0), "Updated\t12");
  await expect(cell(5, 1)).toHaveText("12");
  await expect(cell(4, 0)).toHaveText("Updated");
  await cell(0, 0).press("Escape");
  await paste(cell(0, 0), "Bad\t100\t101");
  await expect(page.getByText(/Check row 1, column 3/).first()).toBeVisible();
  await expect(cell(0, 0)).toHaveText("Updated");
  await paste(cell(0, 3), '2027-02-28\tMobile\t"One\nTwo"');
  await expect(cell(0, 4)).toHaveText("Mobile");
  await cell(0, 5).press("F2");
  await expect(input).toHaveValue("One\nTwo");
  await input.press("Escape");
  await cell(0, 1).press("Shift+ArrowRight");
  await page.keyboard.press("Control+r");
  await expect(cell(0, 2)).toHaveText("12%");
  await cell(0, 1).press("Escape");
  await cell(0, 4).press("F2");
  await page.locator(".pw-values button").first().press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(cell(0, 4)).toHaveText("Web");
  await cell(0, 4).press("Escape");
  await cell(1, 0).click({ modifiers: ["ControlOrMeta"] });
  await cell(4, 0).click({ modifiers: ["ControlOrMeta"] });
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(2);
  await paste(cell(4, 0), "Flagged");
  await expect(cell(1, 0)).toHaveText("Flagged");
  await expect(cell(4, 0)).toHaveText("Flagged");
  await expect(cell(2, 0)).toHaveText("Updated");
  await capture(page, info, "cell-areas");
  await cell(4, 0).press("Delete");
  await expect(cell(4, 0)).toHaveText("—");
  await expect(cell(1, 0)).toHaveText("—");
  await page.reload();
  await expect(cell(5, 0)).toHaveText("Updated");
  await expect(cell(0, 2)).toHaveText("12%");
  await expect(cell(0, 4)).toHaveText("Web");
});

test("the field picker and range editor fit both packs at desktop and phone widths", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await setup(projects, request, ["range", "text", "number"]);
  await setLanguage(request, "zh-CN");
  for (const pack of ["google", "slack"]) {
    await page.goto("/?pack=" + pack + path);
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
          document.documentElement.style.colorScheme = theme;
        }, theme);
        const shot = (surface: string) => capture(page, info, [surface, pack, theme, width].join("-"));
        await page.locator(".pw-plus").click();
        const dialog = page.locator(".pw-dialog");
        await dialog.getByRole("button", { name: "\u5b57\u6bb5\u7c7b\u578b" }).click();
        await expect(dialog.locator("[data-kind]")).toHaveCount(fieldKinds.length);
        await dialog.locator("[data-kind=number]").hover();
        await expectContrast(dialog.locator("[data-kind=number] span"));
        expect(await dialog.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(1);
        await shot("field-type");
        await dialog.locator("[data-kind=range]").click();
        await page.keyboard.press("Escape");
        await expect(dialog).toHaveCount(0);
        const button = page.getByRole("button", { name: "Test window · Launch", exact: true });
        await center(button);
        await button.click();
        const dates = page.locator(".pw-popup input[type=date]");
        await dates.first().fill("2027-03-23");
        await dates.last().fill("2027-03-02");
        await expect(page.locator(".pw-popup [role=alert]")).toContainText("\u8bf7\u68c0\u67e5");
        await expect(dates.last()).toBeInViewport({ ratio: 0.99 });
        await shot("field-range");
        await page.keyboard.press("Escape");
        await expect(page.locator(".pw-popup")).toHaveCount(0);
      }
    }
  }
});

test("a date and a choice stay in sync across the list, task panel and board", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await setup(projects, request, ["single", "date", "percent"]);
  await page.goto(path);
  const button = (name: string) => page.getByRole("button", { name: name + " · Launch", exact: true });
  const popup = page.locator(".pw-value-surface .pw-popup");
  await button("Channel").click();
  await popup.getByRole("button", { name: "Mobile" }).click();
  await expect(button("Channel")).toHaveText("Mobile");
  await button("Launch date").click();
  await popup.locator("input[type=date]").fill("2028-02-29");
  await popup.getByRole("button", { name: "Save" }).click();
  await expect(button("Launch date")).toHaveText("2028-02-29");
  await page.locator(".pt-entry .pw-subject a").first().click();
  const drawer = page.locator(".pw-drawer");
  await expect(drawer.locator(".pw-task-fields")).toContainText("2028-02-29");
  await drawer.getByRole("button", { name: "Channel · Launch" }).click();
  await popup.getByRole("button", { name: "Web" }).click();
  await expect(drawer.getByRole("button", { name: "Channel · Launch" })).toHaveText("Web");
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
  await chooseLayout(page, "Board");
  await expect(button("Channel")).toHaveText("Web");
  await button("Launch date").click();
  await popup.locator("input[type=date]").fill("2028-03-01");
  await capture(page, info, "cell-board-date");
  await popup.getByRole("button", { name: "Save" }).click();
  await expect(button("Launch date")).toContainText("2028-03-01");
  await page.goto(path);
  await page.reload();
  await expect(button("Channel")).toHaveText("Web");
  await expect(button("Launch date")).toHaveText("2028-03-01");
});

test("dragging beyond the visible columns extends the range without moving frozen cells", async ({
  projects,
  request,
  page,
}, info) => {
  const { path } = await setup(projects, request, fieldKinds);
  await page.setViewportSize({ width: 980, height: 780 });
  await page.goto(path);
  const grid = page.locator(".pw-scroll");
  const cell = grid.locator('[data-position="0-0"]');
  await expect(cell).toBeVisible();
  const start = (await cell.boundingBox())!;
  const edge = (await grid.boundingBox())!;
  const subject = page.locator(".pw-subject").first();
  const before = (await subject.boundingBox())!.x;
  await page.mouse.move(start.x + 4, start.y + 8);
  await page.mouse.down();
  await page.mouse.move(edge.x + edge.width - 3, start.y + 10, { steps: 5 });
  await expect.poll(() => grid.evaluate((el) => el.scrollLeft)).toBeGreaterThan(900);
  await page.mouse.up();
  expect(await grid.locator(".pw-data[data-selected=true]").count()).toBeGreaterThan(8);
  expect((await subject.boundingBox())!.x).toBe(before);
  await page.screenshot({ path: info.outputPath("cell-horizontal.png") });
});
