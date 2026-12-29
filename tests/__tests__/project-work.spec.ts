import { expect } from "@playwright/test";
import { addDays, calendarDays } from "../../platform/intl/src/time";
import { chooseLayout, test } from "../support/project-work";
import { SERVER, startEmpty, tool } from "../support/workspace";

test.beforeEach(startEmpty);

test("a project field and a saved board track the same task through Tasks and Calendar", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Spring release");
  const title = "Review launch brief";
  // Use a future civil date across the server and browser midnight boundary.
  const due = addDays(calendarDays("UTC").today, 2);
  const item = await tool(request, "todos_item_create", { title, list: project.scheduleId, due });
  for (const name of ["Confirm typography", "Verify mobile layout", "Draft change log", "Prepare release notes"]) {
    await tool(request, "todos_item_create", { title: name, list: project.scheduleId });
  }
  const path = "/#/projects/p/" + project.id + "?section=progress";
  await page.goto(path);
  await expect(page.locator(".pt-entry")).toHaveCount(5, { timeout: 20000 });
  await page.locator(".pw-tools").getByRole("button", { name: "Fields" }).click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByRole("button", { name: "Add field" }).click();
  await dialog.getByLabel("Field name").fill("Team");
  await dialog.getByLabel("Option name").fill("Design");
  await dialog.getByRole("button", { name: "Add option" }).click();
  await dialog.getByLabel("Option name").last().fill("Product");
  await page.mouse.click(8, 8);
  await expect(dialog.getByLabel("Option name").last()).toHaveValue("Product");
  await page.screenshot({ path: info.outputPath("field-options.png") });
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const entry = page.locator(".pt-entry").filter({ hasText: title });
  await entry.getByRole("button", { name: "Team · " + title }).click();
  await page.locator(".pw-values").getByRole("button", { name: "Design" }).click();
  await expect(entry).toContainText("Design");
  await chooseLayout(page, "Board");
  const card = page.locator(".pw-card").filter({ hasText: title });
  const review = page.locator(".pw-lane").filter({ hasText: "In review" });
  await card.getByRole("button", { name: "Move task" }).click();
  await page.locator(".pw-values").getByRole("button", { name: "In review" }).press("Enter");
  await expect(review.locator(".pw-card")).toHaveCount(1);
  await expect(review).toContainText("Design");
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  await dialog.getByLabel("View name").fill("Weekly review");
  await dialog.getByRole("checkbox", { name: "Open this view by default" }).check();
  await expect(dialog.getByRole("checkbox", { name: "Open this view by default" })).toBeChecked();
  await page.screenshot({ path: info.outputPath("personal-view.png") });
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".pw-view")).toContainText("Weekly review");
  await page.screenshot({ path: info.outputPath("before-leaving.png") });
  const savedViews = await tool(request, "projects_preferences_get", { scope: project.id });
  expect(savedViews.value.views[0].name).toBe("Weekly review");
  await page.goto("/#/tasks");
  await expect(page.locator(".cal-card").filter({ hasText: title }).first()).toBeVisible();
  const taskRow = page.locator(".cal-todo-row").filter({ hasText: title }).first();
  await taskRow.hover();
  await taskRow.getByRole("button", { name: "Task options" }).click();
  const projectLink = page.getByRole("menuitem", { name: "Open project" });
  await expect(projectLink).toBeVisible();
  await expect(taskRow.getByRole("menu")).toBeInViewport({ ratio: 0.99 });
  await page.screenshot({ path: info.outputPath("tasks-project.png") });
  await projectLink.click();
  await expect(page.locator(".pw-drawer .pt-task-name")).toHaveText(title);
  await page.keyboard.press("Escape");
  await page.goto("/#/tasks");
  await tool(request, "todos_item_complete", { item: item.id });
  await page.goto(path);
  await expect(page.locator(".pw-view")).toContainText("Weekly review");
  await expect(review.locator(".pw-card[data-state=done]")).toContainText(title);
  await expect(card).toContainText("Design");
  await card.getByRole("button", { name: "Reopen" }).click();
  await expect(card).toHaveAttribute("data-state", "planned");
  const current = await tool(request, "todos_item_get", { item: item.id });
  expect(current.due.date).toBe(due);
  expect(current.state).toBe("open");
  await page.screenshot({ path: info.outputPath("project-board.png") });
  await page.setViewportSize({ width: 390, height: 844 });
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("project-board-mobile.png") });
  await card.getByRole("button", { name: title, exact: true }).click();
  await expect(page.locator(".pt-task-name")).toHaveText(title);
  await page.keyboard.press("Escape");
  await chooseLayout(page, "Calendar");
  await expect(page.locator(".pt-native .cal-app, .pt-native .cal-view-btn").first()).toBeVisible();
});

test("linking a Chat and a personal task preserves each source and its calendar dates", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Packaging");
  const room = await tool(request, "chat_conversation_create", { kind: "space", name: "Brand reviews", people: [] });
  const board = await tool(request, "chat_todos_board", { conversation: room.id });
  const due = calendarDays("UTC").today;
  const spaceTask = await tool(request, "todos_item_create", { title: "Approve colors", list: board.list, due });
  const personal = await tool(request, "todos_item_create", { title: "Check print proof", due });
  const link = async (source: string) => {
    const dialog = page.getByRole("dialog", { name: "Add task to project" });
    await expect(dialog).toBeVisible();
    // A meeting in progress can suggest a different project. Confirm the intended one by ID.
    const choose = dialog.getByRole("combobox");
    const change = dialog.getByRole("button", { name: "Change project" });
    await expect(choose.or(dialog.locator("strong"))).toBeVisible();
    if (await change.isVisible()) await change.click();
    if (await choose.isVisible()) await choose.selectOption(project.id);
    await expect(dialog.locator("strong")).toHaveText(project.title);
    await page.screenshot({ path: info.outputPath(source + "-link.png") });
    await dialog.getByRole("button", { name: "Add task to project" }).click();
    await dialog.getByRole("link", { name: "Open project" }).click();
    await expect(page.locator(".pw-view")).toBeVisible();
  };
  await page.goto("/?pack=google#/chat/c/" + room.id);
  await page.locator(".ch-conversation-head").getByRole("button", { name: "Tasks", exact: true }).click();
  const task = page.locator(".ch-task-row").filter({ hasText: spaceTask.title });
  await task.hover();
  await task.getByRole("button", { name: "Add to project" }).click();
  await link("chat");
  await page.getByRole("link", { name: spaceTask.title }).first().click();
  const origin = page.locator(".pw-drawer").getByRole("link", { name: "Chat", exact: true });
  await expect(page.locator(".pt-task-menu")).not.toHaveAttribute("open", "");
  await expect(origin).toBeVisible();
  await expect(origin).toHaveAttribute("href", new RegExp(room.id));
  await page.screenshot({ path: info.outputPath("task-detail.png") });
  await page.keyboard.press("Escape");
  await page.goto("/#/tasks");
  const row = page.locator(".cal-todo-row").filter({ hasText: personal.title }).first();
  await row.hover();
  await row.locator(".cal-task-menu-wrap button").first().click();
  await row.getByRole("menuitem", { name: "Add to project" }).click();
  await link("task");
  for (const item of [spaceTask, personal]) {
    await expect(page.locator(".pt-entry").filter({ hasText: item.title })).toHaveCount(1);
    const original = await tool(request, "todos_item_get", { item: item.id });
    expect(original.list).toBe(item.list);
    expect(original.due.date).toBe(due);
  }
  await page.goto("/#/calendar?projectCalendar=" + encodeURIComponent(project.scheduleId));
  await expect(page.locator(".cal-project-filter")).toContainText(project.title);
  await expect(page.getByRole("link", { name: "Open project", exact: true })).toBeVisible();
  for (const item of [personal, spaceTask]) {
    await expect(page.getByRole("button", { name: new RegExp(item.title) }).first()).toBeVisible();
  }
  await page.screenshot({ path: info.outputPath("project-calendar.png") });
});

test("stage drops, team defaults, quick add and filters survive a fresh page", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Documentation");
  const task = await tool(request, "todos_item_create", { title: "Review copy", list: project.scheduleId });
  const path = "/#/projects/p/" + project.id + "?section=progress";
  await page.goto(path);
  await chooseLayout(page, "Board");
  const lane = page.locator(".pw-lane").filter({ hasText: "In progress" });
  const card = page.locator(".pw-card").filter({ hasText: task.title });
  await card.dragTo(lane);
  await expect(lane.locator(".pw-card")).toContainText(task.title);
  await page.locator(".pw-tools").getByRole("button", { name: "Undo" }).click();
  await expect(lane.locator(".pw-card")).toHaveCount(0);
  await lane.getByRole("button", { name: "Add task" }).click();
  await lane.getByRole("textbox").fill("Check copy");
  await lane.getByRole("textbox").press("Enter");
  await expect(lane.locator(".pw-card")).toContainText("Check copy");
  await page.locator(".pw-tools").getByRole("button", { name: "Filter", exact: true }).click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByRole("button", { name: "Add filter" }).click();
  await dialog.getByLabel("Field", { exact: true }).selectOption("stage");
  await dialog.getByLabel("Value", { exact: true }).selectOption("active");
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(card).toHaveCount(0);
  await expect(lane.locator(".pw-card")).toHaveCount(1);
  await page.locator(".pw-tools").getByRole("button", { name: "Save view" }).click();
  await dialog.getByLabel("View name").fill("Active work");
  await dialog.locator("select").selectOption("team");
  await dialog.getByRole("checkbox", { name: "Open this view by default" }).check();
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await page.locator(".pw-dialog").getByRole("button", { name: "Save for team" }).click();
  await expect(dialog).toHaveCount(0);
  await page.goto("/#/projects");
  await expect(page.locator(".prj-row").first()).toBeVisible();
  await page.goto(path);
  await expect(page.locator(".pw-view")).toHaveText("Active work");
  await expect(lane.locator(".pw-card")).toContainText("Check copy");
  await expect(card).toHaveCount(0);
  await chooseLayout(page, "List");
  await expect(page.locator(".pt-entry")).toHaveCount(1);
  await page.screenshot({ path: info.outputPath("project-list.png") });
});

test("custom fields can be pasted, grouped, edited in bulk and recovered after a failed edit", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Design handoff");
  const ids: string[] = [];
  for (const title of [
    "Homepage illustrations",
    "Navigation icons",
    "Search states",
    "Empty states",
    "Accessibility pass",
    "Color tokens",
  ]) {
    const item = await tool(request, "todos_item_create", {
      title,
      list: project.scheduleId,
      due: calendarDays("UTC").today,
    });
    ids.push(item.id);
  }
  const current = await tool(request, "projects_project_get", { projectId: project.id });
  const stages = ["Planned", "In progress", "In review", "Ready"].map((name, index) => ({
    name,
    id: String(index),
    color: ["slate", "blue", "purple", "teal"][index],
  }));
  const options = [
    { id: "web", name: "Web", color: "blue" },
    { id: "brand", name: "Brand", color: "pink" },
  ];
  const fields = [
    { id: "team", name: "Team", kind: "single", options },
    { id: "effort", name: "Effort", kind: "number", options: [] },
  ];
  const rows = ids.map((taskId, i) => ({
    taskId,
    stage: String(i % 4),
    priority: ["medium", "high", "low"][i % 3],
    values: [{ fieldId: "team", values: [i % 3 ? "web" : "brand"] }],
  }));
  await tool(request, "projects_project_update", {
    projectId: project.id,
    expectedVersion: current.version,
    work: { stages, fields, rows, views: [] },
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  const tasks = page.locator(".pt-entry");
  await expect(tasks).toHaveCount(6);
  const effort = tasks.first().getByRole("button", { name: /Effort ·/ });
  await effort.focus();
  const paste = (value: string) =>
    effort.evaluate((element, value) => {
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", value);
      element.dispatchEvent(new ClipboardEvent("paste", { bubbles: true, clipboardData }));
    }, value);
  await paste("3\n5\n8");
  await expect(tasks.nth(2).getByRole("button", { name: /Effort ·/ })).toHaveText("8");
  await paste("2\ninvalid");
  await expect(page.locator(".pw-tools + [role=alert]")).toContainText("row 2, column 1");
  await expect(effort).toHaveText("3");
  await effort.click();
  const value = page.locator(".pw-popup").getByLabel("Effort");
  await value.fill("13");
  await page.mouse.click(8, 8);
  await expect(value).toHaveValue("13");
  await page.locator(".pw-popup").getByRole("button", { name: "Save" }).click();
  await expect(effort).toHaveText("13");
  for (const index of [0, 1])
    await tasks
      .nth(index)
      .getByRole("checkbox", { name: /^Select ·/ })
      .check();
  await page.getByRole("button", { name: /Edit selected/ }).click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByLabel("Field", { exact: true }).selectOption("priority");
  await dialog.getByLabel("Value", { exact: true }).selectOption("high");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("batch.png") });
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(tasks.first()).toContainText("High");
  await expect(page.locator(".pw-response output")).toContainText("Updated 2 cells across 2 tasks.");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(tasks.first()).not.toContainText("High");
  await expect(effort).toHaveText("13");
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await expect(tasks.nth(1)).toContainText("High");
  await chooseLayout(page, "Board");
  await expect(page.locator(".pw-card")).toHaveCount(6);
  await page.screenshot({ path: info.outputPath("design-board.png") });
  await page.locator(".pw-group-button").click();
  const grouping = page.locator(".pw-grouping");
  await grouping.getByRole("combobox", { name: "Group by" }).selectOption("team");
  const swimlane = grouping.getByRole("combobox", { name: "Swimlanes" });
  await expect(swimlane.locator('option[value="team"]')).toHaveCount(0);
  await swimlane.selectOption("priority");
  await expect(page.locator(".pw-swimlanes")).toBeVisible();
  await swimlane.selectOption("");
  await page.keyboard.press("Escape");
  await expect(page.locator(".pw-lane")).toHaveCount(2);
  await page.screenshot({ path: info.outputPath("group.png") });
  await expect(page.locator(".pw-lane").filter({ hasText: "Brand" }).locator(".pw-card")).toHaveCount(2);
  await page.getByRole("button", { name: "Group by · Brand" }).click();
  await page.getByRole("button", { name: "Hide group", exact: true }).click();
  await expect(page.locator(".pw-lane")).toHaveCount(1);
  await page.locator(".pw-group-button").click();
  await grouping.getByRole("button", { name: "Show hidden groups" }).click();
  await expect(page.locator(".pw-lane")).toHaveCount(2);
  await page.keyboard.press("Escape");
  expect((await tool(request, "todos_item_get", { item: ids[0] })).state).toBe("open");
});

test("Chat, Calendar and My Tasks work independently when Projects is disabled", async ({ page, request }) => {
  async function projects(enabled: boolean) {
    const result = await request.post(SERVER + "/workspace-api/capabilities/admin.featureSuites.set", {
      data: { suiteId: "projects.core", enabled },
    });
    expect(result.status()).toBe(200);
  }
  await projects(false);
  try {
    const room = await tool(request, "chat_conversation_create", { kind: "space", name: "Release notes", people: [] });
    const board = await tool(request, "chat_todos_board", { conversation: room.id });
    const title = "Check the download link";
    const item = await tool(request, "todos_item_create", { title, list: board.list, due: calendarDays("UTC").today });
    await page.goto("/?pack=google#/chat/c/" + room.id);
    await page.locator(".ch-conversation-head").getByRole("button", { name: "Tasks", exact: true }).click();
    const task = page.locator(".ch-task-row").filter({ hasText: title });
    await task.hover();
    await expect(task.getByRole("button", { name: "Add to project" })).toHaveCount(0);
    await page.goto("/#/calendar");
    await expect(page.getByRole("button", { name: new RegExp(title) }).first()).toBeVisible();
    await page.goto("/#/tasks");
    const row = page.locator(".cal-todo-row").filter({ hasText: title }).first();
    await row.hover();
    await row.locator(".cal-task-menu-wrap button").first().click();
    await expect(row.getByRole("menu")).toBeVisible();
    await expect(row.getByRole("menuitem", { name: /project/i })).toHaveCount(0);
    await row.locator(".cal-task-menu-wrap button").first().click();
    await row.locator(".cal-ring").click();
    await expect.poll(async () => (await tool(request, "todos_item_get", { item: item.id })).state).toBe("done");
  } finally {
    await projects(true);
  }
});

test("a board edits fields and timed deadlines in place, moves with keys and keeps quick entry focused", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Product launch");
  const item = await tool(request, "todos_item_create", {
    title: "Write release notes",
    list: project.scheduleId,
    due: "2031-04-20T14:30",
    dueTimeZone: "Asia/Shanghai",
  });
  await tool(request, "projects_project_update", {
    projectId: project.id,
    expectedVersion: (await tool(request, "projects_project_get", { projectId: project.id })).version,
    work: {
      fields: [],
      views: [],
      stages: [
        { id: "start", name: "Drafting", color: "blue" },
        { id: "review", name: "Editorial", color: "purple" },
      ],
      rows: [{ taskId: item.id, stage: "start", priority: "low", values: [] }],
    },
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await chooseLayout(page, "Board");
  const card = page.locator('.pw-card[data-id="' + item.id + '"]');
  await card.locator(".pw-title").press("F2");
  const title = card.getByRole("textbox");
  await title.fill("Review release notes");
  await title.press("Enter");
  await expect(card.locator(".pw-title")).toHaveText("Review release notes");
  await card.getByRole("button", { name: /^Priority ·/ }).click();
  await page.locator(".pw-values").getByRole("button", { name: "High", exact: true }).click();
  await expect(card).toContainText("High");
  await card.getByRole("button", { name: /^Due date ·/ }).click();
  const tomorrow = addDays(calendarDays("Asia/Shanghai").today, 1);
  const picker = page.locator(".pw-popup");
  const due = picker.locator('input[type="date"]');
  await due.fill("2031-04-21");
  await page.mouse.click(8, 8);
  await expect(due).toHaveValue("2031-04-21");
  await picker.getByRole("button", { name: "Tomorrow" }).click();
  await expect(picker).toBeHidden();
  await expect(card.getByRole("button", { name: `Due date · Review release notes · ${tomorrow}` })).toBeVisible();
  const updated = await tool(request, "todos_item_get", { item: item.id });
  expect(updated.due.date).toBe(tomorrow);
  expect(updated.due.timeZone).toBe("Asia/Shanghai");
  expect(updated.due.time).toMatch(/^14:30/);
  expect(updated.title).toBe("Review release notes");
  expect(updated.state).toBe("open");
  await card.locator(".pw-title").press("Alt+ArrowRight");
  const next = page.getByRole("region", { name: "Editorial", exact: true });
  await expect(next.locator(".pw-title")).toHaveText(updated.title);
  await expect(card.locator(".pw-title")).toBeFocused();
  await next.locator(".pw-quick").click();
  const input = next.locator(".pw-new input");
  for (const text of ["Verify instructions", "Proofread"]) {
    await input.fill(text);
    await input.press("Enter");
    await expect(input).toHaveValue("");
    await expect(input).toBeFocused();
    await expect(next.locator(".pw-title").first()).toHaveText(text);
  }
  await input.press("Escape");
  await next.locator(".pw-title").first().press("Alt+ArrowDown");
  await expect(next.locator(".pw-title")).toHaveText(["Verify instructions", "Proofread", updated.title]);
  await next.locator("header").getByRole("button", { name: "Group by · Editorial" }).click();
  await page.getByRole("button", { name: "Edit · Editorial" }).click();
  const stage = next.locator("header input");
  await stage.fill("Quality control");
  await stage.press("Enter");
  await expect(page.locator(".pw-lane").nth(1).locator(".pw-fold")).toContainText("Quality control");
  await page.locator(".pw-extend button").click();
  await page.locator(".pw-extend input").fill("Ready to publish");
  await page.locator(".pw-extend input").press("Enter");
  await expect(page.locator(".pw-lane")).toHaveCount(3);
  await page.reload();
  await expect(page.locator(".pw-lane").nth(1).locator(".pw-title")).toHaveText([
    "Verify instructions",
    "Proofread",
    updated.title,
  ]);
  await expect(page.locator(".pw-lane").last()).toContainText("Ready to publish");
  await expect(page.locator(".pw-drawer")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("board-inline.png"), animations: "disabled" });
  const last = page.locator(".pw-lane").last();
  await last.locator(".pw-add").click();
  await last.locator(".pw-new input").fill("Publish the notes");
  await last.locator('.pw-new button[type="submit"]').click();
  await expect(last.locator(".pw-title")).toHaveText("Publish the notes");
  await expect(last.locator(".pw-new input")).toHaveCount(0);
});

test("a long lane keeps its header visible while dragging, and the phone menu works without dragging", async ({
  page,
  request,
  projects,
}) => {
  const project = await projects.create("Copy desk");
  for (let n = 1; n <= 10; n++) {
    await tool(request, "todos_item_create", { title: "Article " + n, list: project.scheduleId });
  }
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await chooseLayout(page, "Board");
  const lane = page.locator(".pw-lane").first();
  const card = lane.locator(".pw-card").first();
  await expect(lane.locator(".pw-card")).toHaveCount(10);
  const title = await card.locator(".pw-title").innerText();
  const id = await card.getAttribute("data-id");
  const start = (await card.boundingBox())!;
  const area = (await lane.boundingBox())!;
  await page.mouse.move(start.x + 16, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(area.x + 60, area.y + area.height - 18, { steps: 12 });
  await expect.poll(() => lane.evaluate((element) => element.scrollTop)).toBeGreaterThan(60);
  await expect(lane.locator("header")).toBeInViewport({ ratio: 0.95 });
  await page.mouse.move(area.x + 66, area.y + area.height - 42);
  await page.mouse.up();
  await expect(card.locator(".pw-title")).not.toHaveText(title);
  await page.setViewportSize({ width: 390, height: 844 });
  const moved = page.locator('.pw-card[data-id="' + id + '"]');
  await moved.getByRole("button", { name: "Move task" }).click();
  await page.locator(".pw-values").getByRole("button", { name: "In review" }).click();
  await expect(page.getByRole("region", { name: "In review", exact: true }).locator(".pw-title")).toHaveText(title);
  await moved.getByRole("button", { name: "Move task" }).click();
  await page.locator(".pw-values").getByRole("button", { name: "Edit", exact: true }).click();
  await moved.getByRole("textbox").fill("Check quotes");
  await moved.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".pw-title").filter({ hasText: "Check quotes" })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("table and board share inline renaming and preserve keyboard focus", async ({ page, request, projects }, info) => {
  const project = await projects.create("Launch checklist");
  const item = await tool(request, "todos_item_create", { title: "Validate sample", list: project.scheduleId });
  await tool(request, "todos_item_create", { title: "Review sample", list: project.scheduleId });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  const title = page.locator(".pw-subject a").filter({ hasText: "Validate sample" });
  await title.press("F2");
  const editor = page.locator(".pw-subject .pw-rename input");
  await expect(editor).toBeFocused();
  await editor.fill("Cancelled change");
  await editor.press("Escape");
  await expect(title).toBeFocused();
  await title.hover();
  await title.locator("..").locator(".pw-edit").click();
  await editor.fill("Validate release candidate");
  await page.screenshot({ path: info.outputPath("table-rename.png") });
  await editor.press("Enter");
  await expect
    .poll(async () => (await tool(request, "todos_item_get", { item: item.id })).title)
    .toBe("Validate release candidate");
  await chooseLayout(page, "Board");
  const titles = page.locator(".pw-title");
  await expect(titles).toHaveCount(2);
  await expect(titles.filter({ hasText: "Validate release candidate" })).toBeVisible();
  await titles.first().press("End");
  await expect(titles.last()).toBeFocused();
  await titles.last().press("Home");
  await expect(titles.first()).toBeFocused();
  await titles.first().press("Enter");
  const drawer = page.locator(".pw-drawer");
  const previous = drawer.getByRole("button", { name: "Previous task", exact: true });
  const next = drawer.getByRole("button", { name: "Next task", exact: true });
  await expect(previous).toBeVisible();
  await expect(next).toBeVisible();
  const first = await drawer.locator(".pt-task-name").innerText();
  const forward = await next.isEnabled();
  const move = forward ? next : previous;
  await move.hover();
  await page.screenshot({ path: info.outputPath("task-navigation.png") });
  await move.press("Enter");
  await expect(drawer.locator(".pt-task-name")).toHaveText(
    first === "Review sample" ? "Validate release candidate" : "Review sample",
  );
  await (forward ? previous : next).press("Enter");
  await expect(drawer.locator(".pt-task-name")).toHaveText(first);
});
