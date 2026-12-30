import { expect } from "@playwright/test";
import type { APIRequestContext, Page } from "@playwright/test";
import type { ProjectWork } from "../platform/core/src/projects";
import { chooseLayout, test } from "./support/project-work";
import type { TestProjects } from "./support/project-work";
import { startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);

async function openGrid(
  page: Page,
  projects: TestProjects,
  request: APIRequestContext,
  count = 4,
  columns = 1,
  schedule = false,
) {
  const goal = await projects.create("Launch checklist");
  const projectId = goal.id;
  const ids: string[] = [];
  for (let i = 0; i < count; i++) {
    const item = await tool(request, "todos_item_create", {
      title: "Review " + (i + 1),
      list: goal.scheduleId,
      ...(schedule && i === 0 && { due: "2030-03-12" }),
    });
    ids.push(item.id);
  }
  const fields = Array.from({ length: columns }, (_, index) => ({
    id: "points" + index,
    name: index ? "Estimate " + index : "Points",
    kind: "number",
    options: [],
  }));
  const stages = [
    { id: "draft", name: "Draft", color: "slate" },
    { id: "ready", name: "Ready", color: "teal" },
  ];
  const rows = ids.map((taskId, i) => ({
    taskId,
    stage: i < count / 2 ? "draft" : "ready",
    values: [{ fieldId: "points0", values: [String(i + 10)] }],
  }));
  const view = {
    id: "planning",
    name: "Planning",
    layout: "list",
    scope: "open",
    query: "",
    any: false,
    sorts: [],
    hidden: [],
    group: "stage",
    filters: [],
    columns: [...fields.map(({ id: field }) => ({ field })), ...(schedule ? [{ field: "due" }] : [])],
  };
  const read = () => tool(request, "projects_project_get", { projectId });
  await tool(request, "projects_project_update", {
    projectId,
    expectedVersion: (await read()).version,
    work: { fields, stages, rows, views: [view] },
  });
  await page.goto("/#/projects/p/" + projectId + "?section=progress&view=planning");
  const grid = page.locator(".pw-scroll");
  const cell = (row: number, col = 0) => grid.locator('[data-position="' + row + "-" + col + '"]');
  await expect(cell(0)).toHaveText("10");
  const stored = async () => {
    const work: ProjectWork = (await read()).plan.work;
    return ids.map((id) => work.rows.find((row) => row.taskId === id));
  };
  return { grid, cell, stored, projectId, read, ids };
}

test("group boundaries protect paste and batch edits require an explicit choice", async ({
  page,
  projects,
  request,
}, info) => {
  const { grid, cell, stored } = await openGrid(page, projects, request);
  await cell(1).evaluate((el) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", "22\n33");
    el.dispatchEvent(new ClipboardEvent("paste", { bubbles: true, clipboardData }));
  });
  await expect(page.getByText("Paste or fill within one group at a time.")).toBeVisible();
  await expect(cell(1)).toHaveText("11");
  await expect(cell(2)).toHaveText("12");
  const rows = grid.locator(".pt-entry");
  const select = (index: number) => rows.nth(index).getByRole("checkbox", { name: /^Select ·/ });
  await select(0).check();
  await select(2).click({ modifiers: ["Shift"] });
  const edit = page.getByRole("button", { name: /Edit selected/ });
  await expect(edit).toHaveText("Edit selected · 3");
  await grid.locator(".pw-heading").first().click();
  await expect(edit).toHaveCount(0);
  await select(0).check();
  await select(1).check();
  await edit.click();
  const dialog = page.locator(".pw-dialog");
  const apply = dialog.getByRole("button", { name: "Apply" });
  await expect(apply).toBeDisabled();
  await dialog.getByRole("button", { name: "Clear" }).click();
  await expect(dialog.getByRole("status")).toContainText("2 tasks");
  await expect(apply).toBeEnabled();
  await page.screenshot({ path: info.outputPath("grid-batch.png") });
  await apply.click();
  await expect(dialog).toHaveCount(0);
  const saved = await stored();
  expect(saved.map((row) => row?.stage || "")).toEqual(["draft", "draft", "", ""]);
  expect(saved.map((row) => row?.values[0].values[0])).toEqual(["10", "11", "12", "13"]);
});

test("a virtual grid retains drafts, focus and both scroll axes without mounting every cell", async ({
  page,
  projects,
  request,
}, info) => {
  await page.setViewportSize({ width: 1280, height: 740 });
  const { grid, cell, stored } = await openGrid(page, projects, request, 72, 26);
  const input = grid.locator(".pw-cell-input");
  const scroll = (top: number, left = 0) => grid.evaluate((el, [y, x]) => el.scrollTo(x, y), [top, left]);
  const value = async () => (await stored())[0]?.values[0].values[0];
  await expect(grid).toHaveAttribute("data-virtual", "true");
  await expect(cell(0, 25)).toHaveCount(0);
  await cell(0).focus();
  await page.keyboard.type("128");
  await expect(input).toHaveValue("128");
  await scroll(1400);
  await expect(input).toHaveCount(0);
  await scroll(0);
  await expect(input).toHaveValue("128");
  expect(await value()).toBe("10");
  await input.press("Enter");
  await expect.poll(value).toBe("128");
  await expect(cell(1)).toBeFocused();
  await page.keyboard.press("Control+z");
  await expect.poll(value).toBe("10");
  await expect(page.locator(".pw-response").getByRole("button", { name: "Redo" })).toBeVisible();
  await cell(1).press("Control+Shift+z");
  await expect.poll(value).toBe("128");
  await expect(cell(0)).toHaveText("128");
  await cell(0).press("F2");
  await input.fill("246");
  await scroll(1400);
  await expect(input).toHaveCount(0);
  await scroll(0);
  await expect(input).toHaveValue("246");
  await input.press("Escape");
  await expect(cell(0)).toHaveText("128");
  await grid.getByRole("link", { name: "Review 1", exact: true }).press("F2");
  const name = grid.locator(".pw-rename input");
  await name.fill("Unfinished title");
  await scroll(1400);
  await expect(name).toHaveCount(0);
  await scroll(0);
  await expect(name).toHaveValue("Unfinished title");
  await name.press("Escape");
  await expect(grid.getByRole("link", { name: "Review 1", exact: true })).toBeFocused();
  await cell(1).focus();
  await scroll(875, 1800);
  await expect(cell(1)).toHaveCount(0);
  await expect(grid.locator(".pw-trail > div")).toBeVisible();
  await page.screenshot({ path: info.outputPath("grid-trail.png") });
  await scroll(0);
  await expect(cell(1)).toBeFocused();
  await page.keyboard.press("Control+End");
  await expect(cell(71, 25)).toBeFocused();
  await expect(cell(71, 25)).toBeInViewport();
  await page.keyboard.press("Control+Home");
  await expect(cell(0)).toBeFocused();
  await scroll(1200, 240);
  const position = () => grid.evaluate((el) => [el.scrollTop, el.scrollLeft]);
  await expect.poll(position).toEqual([1200, 240]);
  // Playwright's default scroll-into-view would move the sticky header before the press.
  const header = grid.locator(".pw-column-head").nth(3).locator("button").first();
  const hit = (await header.boundingBox())!;
  await page.mouse.click(hit.x + hit.width / 2, hit.y + hit.height / 2);
  await expect(header).toHaveAttribute("aria-pressed", "true");
  await expect.poll(position).toEqual([1200, 240]);
  await chooseLayout(page, "Board");
  await expect(page.locator(".pw-lane").first()).toBeVisible();
  await chooseLayout(page, "List");
  await expect.poll(position).toEqual([1200, 240]);
});

test("column resizing can be cancelled and search, grouping and the side panel follow visible rows", async ({
  page,
  projects,
  request,
}, info) => {
  await page.setViewportSize({ width: 1440, height: 830 });
  const { grid } = await openGrid(page, projects, request, 6, 6);
  const handle = grid.locator(".pw-resize").first();
  const box = (await handle.boundingBox())!;
  const before = await handle.getAttribute("aria-valuenow");
  await page.mouse.move(box.x + box.width / 2, box.y + 10);
  await page.mouse.down();
  await page.mouse.move(box.x + 106, box.y + 10, { steps: 5 });
  await expect(page.locator(".pw-size-preview")).toBeVisible();
  await page.screenshot({ path: info.outputPath("grid-resize.png") });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(page.locator(".pw-size-preview")).toHaveCount(0);
  await expect(handle).toHaveAttribute("aria-valuenow", before!);
  const group = grid.locator(".pw-heading").first();
  await group.click();
  const search = page.locator(".pw-commands").getByRole("button", { name: "Find a task or event" });
  await search.click();
  const input = page.locator(".pw-search-box").getByRole("combobox");
  await input.fill("Review");
  await expect(grid.locator("mark")).toHaveCount(6);
  await input.press("Enter");
  const current = grid.locator(".pt-entry[data-current=true] .pw-subject a");
  await expect(current).toHaveText("Review 1");
  await input.press("Shift+Enter");
  await expect(current).toHaveText("Review 6");
  await search.click();
  await expect(group).toHaveAttribute("aria-expanded", "false");
  await grid.getByRole("link", { name: "Review 4" }).click();
  const panel = page.locator(".pw-inspector");
  await expect(panel.locator(".pt-task-name")).toHaveText("Review 4");
  await expect(panel.getByRole("button", { name: "Previous task" })).toBeDisabled();
  await panel.getByRole("button", { name: "Next task" }).click();
  await expect(current).toHaveText("Review 5");
  await search.click();
  await input.fill("Review");
  await input.press("Enter");
  await expect(current).toHaveText("Review 1");
  await expect(panel.locator(".pt-task-name")).toHaveText("Review 5");
  await input.press("Shift+Enter");
  await expect(current).toHaveText("Review 6");
  await search.click();
  await expect(current).toHaveText("Review 5");
  const divider = panel.getByRole("separator", { name: "Resize task details" });
  const width = (await panel.boundingBox())!.width;
  await divider.press("ArrowLeft");
  await expect.poll(async () => (await panel.boundingBox())!.width).toBe(width + 8);
  await page.mouse.move(20, 20);
  await grid.getByRole("link", { name: "Review 5" }).focus();
  await page.screenshot({ path: info.outputPath("grid-inspector.png") });
  await panel.getByRole("button", { name: "Expand task details to half screen" }).click();
  await expect.poll(async () => (await panel.boundingBox())!.width).toBe(720);
  await expect(grid.getByRole("link", { name: "Review 6" })).toBeEnabled();
  await expect(panel).toHaveAttribute("data-expanded", "true");
  await page.keyboard.press("Escape");
  await expect(panel).toHaveAttribute("data-expanded", "false");
  await expect.poll(async () => (await panel.boundingBox())!.width).toBe(width + 8);
  await grid.getByRole("link", { name: "Review 6" }).click();
  await expect(panel.locator(".pt-task-name")).toHaveText("Review 6");
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
});

test("a later change to the same cell cannot be overwritten by an open editor", async ({ page, projects, request }) => {
  const { grid, cell, stored, projectId, read, ids } = await openGrid(page, projects, request);
  await cell(0).press("F2");
  const editor = grid.locator(".pw-cell-input");
  await editor.fill("53");
  await tool(request, "projects_work_change", {
    projectId,
    expectedVersion: (await read()).version,
    changes: [{ taskId: ids[0], field: "points0", previous: ["10"], values: ["82"] }],
  });
  await editor.press("Enter");
  await expect(page.locator(".pw-failure")).toBeVisible();
  await expect(editor).toHaveValue("53");
  expect((await stored())[0]?.values[0].values).toEqual(["82"]);
  await editor.press("Escape");
  await expect(cell(0)).toHaveText("82");
});

test("a drag skips previously selected tasks that have left the open list", async ({ page, projects, request }) => {
  const { grid, stored } = await openGrid(page, projects, request);
  const rows = grid.locator(".pt-entry");
  for (const index of [0, 1])
    await rows
      .nth(index)
      .getByRole("checkbox", { name: /^Select ·/ })
      .check();
  await rows.first().locator(".pw-ring").click();
  await expect(rows).toHaveCount(3);
  await expect(page.getByRole("button", { name: /Edit selected/ })).toHaveText("Edit selected · 1");
  const source = rows.filter({ hasText: "Review 2" });
  await source.hover();
  await source.locator(".pw-handle").dragTo(grid.locator(".pw-heading").filter({ hasText: "Ready" }));
  await expect
    .poll(async () => (await stored()).map((row) => row?.stage))
    .toEqual(["draft", "ready", "ready", "ready"]);
});

test("grouping stops at the shared depth limit and offers choices again after removal", async ({
  page,
  projects,
  request,
}) => {
  await openGrid(page, projects, request);
  await page.locator(".pw-group-button").click();
  const menu = page.locator(".pw-grouping");
  const add = menu.getByRole("button", { name: "Add subgroup" });
  for (const name of ["Priority", "Status", "Parent task", "Assignee"]) {
    await add.click();
    await menu.getByRole("button", { name, exact: true }).click();
  }
  await expect(menu.locator(".pw-level")).toHaveCount(5);
  await expect(menu.getByRole("status")).toHaveText("Up to 5 grouping levels");
  await menu.locator(".pw-level").last().getByRole("button").last().click();
  await add.click();
  await expect(menu.getByRole("button", { name: "Assignee", exact: true })).toBeVisible();
});

test("a schedule cell edits a time range without opening task details or changing the deadline", async ({
  page,
  projects,
  request,
}, info) => {
  const { grid, ids } = await openGrid(page, projects, request, 2, 1, true);
  const trigger = grid.locator(".pt-edit-date").first();
  const form = page.locator(".pw-schedule-editor");
  const read = () => tool(request, "todos_item_get", { item: ids[0] });
  await trigger.focus();
  await trigger.press("Enter");
  await expect(page.locator(".pw-inspector")).toHaveCount(0);
  const first = form.getByLabel("Start date", { exact: true });
  const last = form.getByLabel("End date", { exact: true });
  await first.fill("2030-03-04");
  await last.fill("2030-03-07");
  await form.getByLabel("End time").fill("18:30");
  await page.screenshot({ path: info.outputPath("schedule-cell.png") });
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toHaveCount(0);
  await expect.poll(async () => (await read()).planned?.endAt).toBeTruthy();
  await trigger.click();
  await expect(first).toHaveValue("2030-03-04");
  await expect(last).toHaveValue("2030-03-07");
  await expect(form.getByLabel("End time")).toHaveValue("18:30");
  await last.fill("2030-03-03");
  await expect(form.getByRole("button", { name: "Save" })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(form).toHaveCount(0);
  await trigger.click();
  await expect(last).toHaveValue("2030-03-07");
  await form.getByRole("button", { name: "Clear", exact: true }).click();
  await form.getByRole("button", { name: "Save" }).click();
  await expect.poll(async () => (await read()).planned).toBeFalsy();
  expect((await read()).due.date).toBe("2030-03-12");
  const empty = grid.locator(".pt-edit-date").last();
  await expect(empty).toHaveText("Unscheduled");
  await empty.click();
  await expect(first).toHaveValue("");
  await expect(last).toHaveValue("");
  await form.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".pw-inspector")).toHaveCount(0);
});
