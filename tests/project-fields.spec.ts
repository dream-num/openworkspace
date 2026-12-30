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

test("copying a saved field to a different type preserves its original values", async ({ page, projects, request }) => {
  const { path, read } = await setup(projects, request, ["number"]);
  await page.goto(path);
  const dialog = page.locator(".pw-dialog");
  await page.locator(".pw-column-menu").first().click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(dialog.getByRole("button", { name: "Field type" })).toBeDisabled();
  await dialog.getByRole("button", { name: "Copy", exact: true }).click();
  await dialog.locator('[data-kind="percent"]').click();
  await expect(dialog.getByRole("button", { name: "Field type" })).toHaveText("Progress (%)");
  await dialog.getByLabel("Field name").fill("Completion");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const saved = await read();
  expect(saved.fields.map((field) => field.kind)).toEqual(["number", "percent"]);
  expect(saved.rows.flatMap((row) => row.values)).toEqual([{ fieldId: "f-number", values: ["6"] }]);
});

test("checkbox defaults distinguish an empty value from both saved states", async ({ page, request, projects }) => {
  const { path, read } = await setup(projects, request, ["checkbox"]);
  await page.goto(path);
  const dialog = page.locator(".pw-dialog");
  const cell = page.locator('[data-position="0-0"]');
  const edit = async (name: string) => {
    await page.locator(".pw-column-menu").click();
    await page.getByRole("menuitem", { name, exact: true }).click();
  };
  await expect(cell).toHaveText("—");
  await edit("Edit");
  const value = dialog.getByRole("combobox", { name: "Default value" });
  await expect(value.locator("option:checked")).toHaveText("Not set");
  const save = dialog.getByRole("button", { name: "Save", exact: true });
  await dialog.getByRole("checkbox", { name: /Required/ }).check();
  await expect(save).toBeDisabled();
  await value.selectOption({ label: "Unchecked" });
  await save.click();
  await expect(cell).toHaveText("No");
  expect((await read()).fields[0]).toMatchObject({ required: true, defaults: ["0"] });

  await setLanguage(request, "zh-CN");
  await page.reload();
  await edit("\u7f16\u8f91");
  const translated = dialog.getByRole("combobox", { name: "\u9ed8\u8ba4\u503c" });
  await expect(translated.locator("option:checked")).toHaveText("\u672a\u52fe\u9009");
  await translated.selectOption({ label: "\u5df2\u52fe\u9009" });
  const confirm = dialog.getByRole("button", { name: "\u4fdd\u5b58", exact: true });
  await confirm.click();
  await expect(cell).toHaveText("\u662f");
  expect((await read()).fields[0].defaults).toEqual(["1"]);
  await edit("\u7f16\u8f91");
  await dialog.getByRole("checkbox").uncheck();
  await translated.selectOption({ label: "\u672a\u8bbe\u7f6e" });
  await confirm.click();
  await expect(cell).toHaveText("—");
  await page.reload();
  await expect(cell).toHaveText("—");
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
    await expect(kind === "checkbox" ? first.locator(".pw-boolean label") : button).toHaveText("—");
  }
  await page.reload();
  await expect(first).toContainText("Launch");
  // An explicit empty list overrides the field default. Removing the cell would restore it.
  const cleared = (await read()).rows.find((row) => row.taskId === ids[0])!;
  // Access-filtered references are left out once there are no visible targets.
  const stored = writable.filter((kind) => kind !== "relation" && kind !== "file");
  expect(cleared.values.map((cell) => cell.fieldId).sort()).toEqual(stored.map((kind) => "f-" + kind).sort());
  for (const kind of writable) {
    const button = first.getByRole("button", { name: names[kind] + " · Launch", exact: true });
    await expect(kind === "checkbox" ? first.locator(".pw-boolean label") : button).toHaveText("—");
  }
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

test("column settings persist per view and stage options remain editable from the list", async ({
  page,
  request,
  projects,
}, info) => {
  const { path, projectId, read } = await setup(projects, request, ["checkbox"]);
  const project = await tool(request, "projects_project_get", { projectId });
  const work = project.plan.work;
  const view = {
    ...work.views[0],
    columns: [{ field: "due" }, { field: "state" }, { field: "stage" }, { field: "f-checkbox" }],
  };
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: project.version,
    work: { ...work, views: [view, { ...view, id: "other", name: "Other" }] },
  });
  await page.goto(path);
  const menu = page.locator(".pw-menu");
  const dialog = page.locator(".pw-dialog");
  const header = (name: string) => page.getByRole("button", { name: "Column options · " + name, exact: true });
  await header("Schedule").click();
  await expect(menu.locator(".pw-menu-title")).toHaveText("Schedule");
  await menu.getByRole("menuitem", { name: "Column settings" }).click();
  const name = dialog.getByLabel("Column name in this view");
  await expect(name).toHaveValue("Schedule");
  const width = dialog.getByLabel("Column width");
  const position = await width.boundingBox();
  await name.fill("Status");
  const apply = dialog.getByRole("button", { name: "Apply" });
  await expect(apply).toBeDisabled();
  await expect(name).toHaveAccessibleDescription("This name is already in use.");
  await expect(page.getByRole("alert").filter({ hasText: "This name is already in use." })).toBeInViewport();
  expect(await width.boundingBox()).toEqual(position);
  await name.fill("Delivery");
  await width.fill("40");
  await expect(width).toHaveAccessibleDescription(/96.*480/);
  await width.press("Escape");
  await expect(width).toBeFocused();
  await expect(apply).toBeDisabled();
  await width.fill("236");
  await page.screenshot({ path: info.outputPath("column-settings.png") });
  await apply.click();
  await expect(page.getByRole("separator", { name: "Column width · Delivery" })).toHaveAttribute(
    "aria-valuenow",
    "236",
  );
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  const viewName = dialog.getByLabel("View name");
  const original = await viewName.inputValue();
  await viewName.fill("Other");
  await expect(viewName).toHaveAccessibleDescription("This name is already in use.");
  await expect(dialog.getByRole("button", { name: "Save", exact: true })).toBeDisabled();
  await viewName.fill(original);
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await dialog.getByRole("button", { name: "Save for team" }).click();
  await expect(dialog).toHaveCount(0);
  await page.reload();
  await expect(header("Delivery")).toBeVisible();
  const saved = await read();
  expect(saved.views[0].columnNames).toEqual([{ field: "due", name: "Delivery" }]);
  expect(saved.views[0].columns[0]).toEqual({ field: "due", width: 236 });
  expect(saved.views[1].columnNames).toBeUndefined();
  await header("Delivery").click();
  await menu.getByRole("menuitem", { name: "Hide column" }).click();
  await page.locator(".pw-tools").getByRole("button", { name: "Fields", exact: true }).click();
  await dialog.getByRole("checkbox", { name: "Delivery", exact: true }).check();
  await apply.click();
  await expect(header("Delivery")).toBeVisible();
  await header("Stage").click();
  await menu.getByRole("menuitem", { name: "Edit stages" }).click();
  await dialog.getByLabel("Option name").first().fill("Queued");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".pt-entry").first()).toContainText("Queued");
  expect((await read()).stages[0]).toMatchObject({ id: "planned", name: "Queued" });
  await page.goto(path.replace("view=list", "view=other"));
  await expect(header("Schedule")).toBeVisible();
  await setLanguage(request, "zh-CN");
  await page.goto(path);
  await page.reload();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator(".pw-column-menu").first().click();
  await menu.getByRole("menuitem", { name: "\u5217\u8bbe\u7f6e" }).click();
  await expect(dialog).toBeInViewport({ ratio: 0.99 });
  await expect(dialog.getByRole("textbox")).toHaveValue("Delivery");
  await dialog.getByRole("textbox").fill("");
  await dialog.getByRole("button", { name: "\u5e94\u7528" }).click();
  await expect(page.locator(".pw-column-head").first()).toContainText("\u6392\u671f");
});

test("status labels and column settings stay readable across themes and narrow screens", async ({
  page,
  projects,
  request,
}, info) => {
  const project = await projects.create("Release queue");
  await tool(request, "todos_item_create", { title: "Check accessibility", list: project.scheduleId });
  const done = await tool(request, "todos_item_create", { title: "Test tablet layout", list: project.scheduleId });
  await tool(request, "todos_item_complete", { item: done.id });
  await setLanguage(request, "zh-CN");
  for (const pack of ["google", "slack"]) {
    await page.goto("/?pack=" + pack + "#/projects/p/" + project.id + "?section=progress");
    const tags = page.locator(".pw-toggle .pw-tag");
    await expect(tags).toHaveCount(2);
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: 844 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
          document.documentElement.style.colorScheme = theme;
        }, theme);
        const owner = page.locator(".pw-column-head").filter({ hasText: "\u8d1f\u8d23\u4eba" });
        const label = owner.locator("button").first();
        await center(owner);
        await owner.hover({ position: { x: 42, y: 6 } });
        const handle = label.locator(".pw-column-grip svg").last();
        await expect(handle).toBeVisible();
        await expectContrast(label.locator("bdi"));
        await expectContrast(handle, 3);
        await expect(owner.locator(".pw-column-menu")).toHaveCSS("opacity", "1");
        await owner.screenshot({ path: info.outputPath(["heading", pack, theme, width].join("-") + ".png") });
        await expect(label).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
        await center(tags.first());
        for (const tag of await tags.all()) {
          await tag.hover();
          await expectContrast(tag.locator("bdi"));
        }
        const header = page.locator(".pw-column-head").filter({ hasText: "\u72b6\u6001" });
        await header.locator(".pw-column-menu").click();
        const settings = page.getByRole("menuitem", { name: "\u5217\u8bbe\u7f6e" });
        await settings.hover();
        await expectContrast(settings.locator("span"));
        await settings.click();
        const dialog = page.locator(".pw-dialog");
        await expect(dialog).toBeInViewport({ ratio: 0.99 });
        await expect(dialog.getByRole("textbox")).toHaveValue("\u72b6\u6001");
        await page.screenshot({
          path: info.outputPath(["column", pack, theme, width].join("-") + ".png"),
          animations: "disabled",
        });
        await page.keyboard.press("Escape");
        await expect(dialog).toHaveCount(0);
      }
    }
  }
});

test("a failed completion restores the status and a read-only task keeps a plain badge", async ({
  projects,
  request,
  page,
}) => {
  const goal = await projects.create("Release checks");
  const task = await tool(request, "todos_item_create", {
    title: "Verify build",
    list: goal.scheduleId,
    due: "2024-01-05",
  });
  await tool(request, "todos_item_create", { title: "Read only", list: goal.scheduleId });
  await page.route("**/capabilities/projects.project.get", async (route) => {
    const response = await route.fetch();
    const project = await response.json();
    for (const binding of project.bindings) {
      if (binding.title === "Read only" && binding.taskSchedule) binding.taskSchedule.editable = false;
    }
    await route.fulfill({ response, json: project });
  });
  const release = Promise.withResolvers<void>();
  await page.route(
    "**/capabilities/todos.item.complete",
    async (route) => {
      await release.promise;
      await route.fulfill({ status: 403, json: { code: "forbidden", message: "Task cannot be edited" } });
    },
    { times: 1 },
  );
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  const row = page.locator(".pt-entry").filter({ hasText: "Verify build" });
  const other = page.locator(".pt-entry").filter({ hasText: "Read only" });
  await expect(other).toContainText("Open");
  await expect(other.getByRole("checkbox", { name: "Status · Read only" })).toHaveCount(0);
  const status = row.getByRole("checkbox", { name: "Status · Verify build" });
  await expect(row).toContainText("Overdue");
  await status.click();
  try {
    await expect(status).toBeChecked();
    await expect(status).toBeDisabled();
  } finally {
    release.resolve();
  }
  await expect(page.locator(".pw-failure")).toBeVisible();
  await expect(status).not.toBeChecked();
  await expect(status).toBeEnabled();
  await expect(row).toContainText("Overdue");
  expect((await tool(request, "todos_item_get", { item: task.id })).state).toBe("open");
});

test("task status and a custom checkbox toggle independently with a click or Space", async ({
  page,
  request,
  projects,
}, info) => {
  const { path, projectId, ids, read } = await setup(projects, request, ["checkbox"]);
  const project = await tool(request, "projects_project_get", { projectId });
  const work = project.plan.work;
  const view = { ...work.views[0], scope: "", group: "state", columns: [{ field: "state" }, { field: "f-checkbox" }] };
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: project.version,
    work: { ...work, views: [view] },
  });
  await page.goto(path);
  const row = page.locator(".pt-entry").filter({ hasText: "Launch" });
  const status = row.getByRole("checkbox", { name: "Status · Launch" });
  const checked = row.getByRole("checkbox", { name: "Approved · Launch" });
  const task = () => tool(request, "todos_item_get", { item: ids[0] });
  const values = async () => (await read()).rows.find((item) => item.taskId === ids[0])?.values;
  await expect(status).not.toBeChecked();
  await row.locator(".pw-boolean label").click();
  await expect(checked).toBeChecked();
  await expect.poll(values).toEqual([{ fieldId: "f-checkbox", values: ["1"] }]);
  expect((await task()).state).toBe("open");
  await row.locator(".pw-toggle .pw-tag").click();
  await expect(status).toBeChecked();
  await expect(row.locator(".pw-ring")).toHaveAccessibleName("Reopen · Launch");
  await expect(page.locator(".pw-heading")).toHaveCount(2);
  expect((await task()).state).toBe("done");
  await page.reload();
  await expect(status).toBeChecked();
  await expect(checked).toBeChecked();
  await capture(page, info, "task-status");
  await row.locator(".pw-data").first().press("Space");
  await expect(status).not.toBeChecked();
  await expect(page.locator(".pw-heading")).toHaveCount(1);
  expect((await task()).state).toBe("open");
  await row.locator(".pw-data").last().press("Space");
  await expect(checked).not.toBeChecked();
  await expect.poll(values).toEqual([{ fieldId: "f-checkbox", values: ["0"] }]);
  await status.check();
  await expect(row.locator(".pw-ring")).toHaveAccessibleName("Reopen · Launch");
  await row.locator(".pw-ring").click();
  await expect(status).not.toBeChecked();
  await expect(checked).not.toBeChecked();
  await setLanguage(request, "zh-CN");
  await page.reload();
  await row.getByRole("checkbox", { name: "\u72b6\u6001 · Launch" }).check();
  await expect(row.locator(".pw-tag")).toContainText("\u5df2\u5b8c\u6210");
  await expect(row.locator(".pw-ring")).toBeEnabled();
  expect((await task()).state).toBe("done");
});

test("progress previews one drag before saving and checkbox cells toggle or clear in place", async ({
  page,
  request,
  projects,
}, info) => {
  const { path, read, ids } = await setup(projects, request, ["percent", "checkbox"]);
  await page.goto(path);
  const first = page.locator(".pt-entry").first();
  const slider = first.getByRole("slider", { name: "Completion · Launch" });
  const amount = first.getByRole("button", { name: "Completion · Launch" });
  const stored = async () => (await read()).rows.find((row) => row.taskId === ids[0])?.values;
  await expect(amount).toHaveText("—");
  let track = (await slider.boundingBox())!;
  const move = (ratio: number) =>
    page.mouse.move(track.x + track.width * ratio, track.y + track.height / 2, { steps: 4 });
  await move(0.2);
  await page.mouse.down();
  await move(0.75);
  const preview = Number(await slider.inputValue());
  expect(preview).toBeGreaterThan(70);
  expect(preview).toBeLessThan(85);
  await expect(amount).toHaveText(preview + "%");
  expect(await stored()).toEqual([]);
  await page.mouse.up();
  await expect.poll(stored).toEqual([{ fieldId: "f-percent", values: [String(preview)] }]);
  await expect(page.locator(".pw-data[data-selected=true]")).toHaveCount(0);
  await expect(slider).toBeEnabled();
  await capture(page, info, "slider");
  track = (await slider.boundingBox())!;
  await move(0.25);
  await page.mouse.down();
  await expect(amount).not.toHaveText(preview + "%");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(amount).toHaveText(preview + "%");
  await expect(slider).toBeEnabled();
  await slider.press("End");
  await expect(amount).toHaveText("100%");
  const checkbox = first.getByRole("checkbox", { name: "Approved · Launch" });
  await checkbox.click();
  await expect(checkbox).toBeChecked();
  await first.locator(".pw-subject a").click();
  const panel = page.locator(".pw-drawer");
  const bar = panel.getByRole("slider", { name: "Completion · Launch" });
  await bar.press("ArrowLeft");
  await expect(bar).toHaveValue("99");
  await panel.getByRole("checkbox", { name: "Approved · Launch" }).click();
  const toggle = panel.locator(".pw-boolean label");
  await expect(toggle).toHaveText("No");
  // The drawer stacks form labels, but the checkbox and its value share a line.
  const mark = (await toggle.locator(".ow-checkbox").boundingBox())!;
  const label = (await toggle.boundingBox())!;
  expect(Math.abs(mark.y + mark.height / 2 - label.y - label.height / 2)).toBeLessThanOrEqual(1);
  await capture(page, info, "direct-edit");
  await panel.getByRole("button", { name: "Approved · Launch" }).click();
  await page.locator(".pw-value-surface").getByRole("button", { name: "None", exact: true }).click();
  await expect(panel.locator(".pw-boolean label")).toHaveText("—");
  await page.reload();
  await expect(amount).toHaveText("99%");
  const empty = page.getByRole("slider", { name: "Completion · Design" });
  await empty.click({ position: { x: 3, y: 14 } });
  await expect(page.getByRole("button", { name: "Completion · Design" })).toHaveText("0%");
  await expect(empty).toBeEnabled();
  await page.reload();
  await expect(page.getByRole("button", { name: "Completion · Design" })).toHaveText("0%");
  expect(await stored()).toEqual([
    { fieldId: "f-percent", values: ["99"] },
    { fieldId: "f-checkbox", values: [] },
  ]);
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

test("progress gestures and open value editors respect live changes to the same task", async ({
  page,
  request,
  projects,
}) => {
  const { path, projectId, read, ids } = await setup(projects, request, ["percent"]);
  await page.goto(path);
  const slider = page.getByRole("slider", { name: "Completion · Launch" });
  const amount = page.getByRole("button", { name: "Completion · Launch" });
  const stored = async () => (await read()).rows.find((row) => row.taskId === ids[0])?.values[0].values;
  async function revise(previous: string[], value: string) {
    await tool(request, "projects_work_change", {
      projectId,
      expectedVersion: (await tool(request, "projects_project_get", { projectId })).version,
      changes: ids.slice(0, 2).map((taskId) => ({ taskId, field: "f-percent", previous, values: [value] })),
    });
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(page.getByRole("button", { name: "Completion · Design" })).toHaveText(value + "%");
  }
  await expect(slider).toBeVisible();
  const track = (await slider.boundingBox())!;
  await page.mouse.move(track.x + track.width / 2, track.y + track.height / 2);
  await page.mouse.down();
  await revise([], "82");
  await page.mouse.up();
  await expect(page.locator(".pw-failure")).toContainText("A newer change is available");
  await expect(amount).toHaveText("82%");
  expect(await stored()).toEqual(["82"]);
  await amount.click();
  const popup = page.locator(".pw-value-surface .pw-popup");
  await popup.locator("input").fill("53");
  await revise(["82"], "91");
  await popup.getByRole("button", { name: "Save" }).click();
  await expect(popup.getByRole("alert")).toContainText("A newer change is available");
  await expect(popup.locator("input")).toHaveValue("53");
  expect(await stored()).toEqual(["91"]);
});
