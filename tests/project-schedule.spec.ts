import { expect, test } from "@playwright/test";
import { addDays, calendarDays } from "../platform/intl/src/time";
import { SERVER, startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);

test("a busy project keeps the month, Gantt, undated tasks and source actions reachable", async ({ page, request }, info) => {
  test.setTimeout(120_000);
  const today = calendarDays("UTC").today;
  const first = today.slice(0, 8) + "01";
  const titles = ["Confirm release scope", "Review migration plan", "Validate access rules", "Migrate pilot data", "Update migration guide",
    "Run regression tests", "Rehearse rollback", "Collect pilot feedback", "Complete security review", "Validate release build",
    "Publish release notes", "Stage production deployment", "Confirm regional readiness", "Prepare support handover", "Monitor adoption"];
  const bindings = [];
  for (let i = 0; i < 86; i++) {
    const day = i < titles.length ? i + 1 : (i % 2 ? 13 : 15 + i % 10);
    const start = addDays(first, day);
    const end = addDays(start, i % 5 + 2);
    const title = titles[i] ?? "Pilot migration " + i;
    const milestone = i === 12 || i === 18;
    const planned = { start: start + "T09:00", end: end + "T17:00", timeZone: "UTC" };
    const task = await tool(request, "todos_item_create", {
      title, ...(milestone && { due: addDays(first, 24 + Number(i === 18)) }), ...(i < 85 && !milestone && { planned }),
    });
    if (i < 6) await tool(request, "todos_item_complete", { item: task.id });
    bindings.push({ resource: { workspace: "default", type: "todos.item", id: task.id }, bindingRole: "supporting" });
  }
  const result = await request.post(SERVER + "/workspace-api/capabilities/projects.project.create", {
    data: { title: "Enterprise rollout", bindings, deadlineAt: addDays(first, 25) + "T18:00:00.000Z" },
  });
  expect(result.ok()).toBe(true);
  const project = await result.json();
  let requests = 0;
  page.on("request", r => { if (r.url().endsWith("/todos.item.get")) requests++; });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  const schedule = page.locator(".pt-schedule");
  await expect(schedule.locator(".pt-entry")).toHaveCount(50, { timeout: 20_000 });
  const idle = schedule.locator(".pt-entry").filter({ hasText: "Pilot migration 85" });
  await idle.getByRole("button", { name: "Unscheduled" }).click();
  await expect(page.locator(".pt-composer form > strong")).toHaveText("Pilot migration 85");
  const tomorrow = addDays(calendarDays("UTC").today, 1);
  await page.getByLabel("Start date", { exact: true }).fill(tomorrow);
  await expect(page.getByLabel("End date", { exact: true })).toHaveValue(tomorrow);
  await expect(page.getByLabel("End time")).toHaveValue("10:00");
  await page.keyboard.press("Escape");
  await schedule.getByRole("button", { name: "Calendar", exact: true }).click();
  await schedule.locator(".cal-view-btn").click();
  await schedule.getByRole("menuitem", { name: /Month/ }).click();
  const month = schedule.locator(".cal-month");
  await expect(month.locator(".cal-task-chip").first()).toBeVisible({ timeout: 20_000 });
  await schedule.evaluate(el => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("calendar.png") });
  await month.locator(".cal-task-chip").first().click();
  await expect(page.locator(".pt-task-name")).toBeVisible();
  await page.keyboard.press("Escape");
  await schedule.getByRole("button", { name: "Gantt", exact: true }).click();
  const view = page.locator(".pt-table");
  await expect(view).toBeInViewport();
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  expect(await view.locator(".pt-row").count()).toBeLessThan(32);
  expect(await view.locator(".pt-track b").evaluateAll(days => days.every(day => day.clientHeight === day.clientWidth))).toBe(true);
  await schedule.evaluate(el => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("gantt.png") });
  await view.evaluate(node => { node.scrollTop = node.scrollHeight; });
  await expect(view.locator(".pt-row").last()).toBeInViewport();
  await expect(view.locator(".pt-header")).toBeInViewport();
  await expect(view.locator(".pt-point").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("gantt-end.png") });
  const scroll = await view.evaluate(node => node.scrollTop);
  const refreshed = page.waitForResponse(response => response.url().endsWith("/projects.project.get"));
  await page.locator(".psect").getByRole("button", { name: "Refresh", exact: true }).first().click();
  await refreshed;
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  await expect.poll(() => view.evaluate(node => node.scrollTop)).toBe(scroll);
  await schedule.getByTitle("Widen day columns").click();
  await view.evaluate(node => { node.scrollLeft = node.scrollWidth; });
  await expect(view.locator(".pt-header .pt-name")).toBeInViewport();
  await schedule.getByRole("searchbox").fill("Rehearse rollback");
  await expect(view.locator(".pt-row")).toHaveCount(1);
  await view.locator(".pt-row .pt-name").click();
  await expect(page.locator(".pt-task-actions").getByRole("link", { name: "View connections" })).toHaveAttribute("href", /section=graph&focus=/);
  await expect(page.locator(".pt-task-actions").getByRole("link", { name: "Open in Tasks" })).toHaveAttribute("href", "#/tasks/item/" + bindings[6].resource.id);
  await page.keyboard.press("Escape");
  await schedule.getByRole("searchbox").fill("");
  await expect(schedule.getByRole("button", { name: "Next month" })).toHaveCount(0);
  await view.evaluate(node => { node.scrollLeft = node.scrollWidth; });
  const edge = await view.evaluate(node => node.scrollLeft);
  expect(edge).toBeGreaterThan(3000);
  await expect.poll(() => view.locator(".pt-add-date").count()).toBeLessThan(90);
  const lane = view.locator(".pt-row").first();
  const arrow = lane.locator(".pt-locate");
  const bar = lane.locator(".pt-bar");
  await expect(view.locator(".pt-name .pt-locate")).toHaveCount(0);
  for (const side of ["left", "right"]) {
    if (side === "right") await view.evaluate(node => { node.scrollLeft = 0; });
    await expect(arrow).toHaveAttribute("data-side", side);
    await expect(arrow).toBeInViewport({ ratio: 1 });
    const gap = await arrow.evaluate((button, side) => {
      const box = button.getBoundingClientRect();
      const table = button.closest(".pt-table")!;
      return side === "left" ? box.left - table.querySelector(".pt-name")!.getBoundingClientRect().right
        : table.getBoundingClientRect().left + table.clientLeft + table.clientWidth - box.right;
    }, side);
    expect(gap).toBeCloseTo(8, 0);
    await arrow.click();
    await expect.poll(() => bar.evaluate(el => {
      const table = el.closest(".pt-table")!;
      const left = table.querySelector(".pt-name")!.getBoundingClientRect().right;
      const right = table.getBoundingClientRect().left + table.clientLeft + table.clientWidth;
      const box = el.getBoundingClientRect();
      return Math.abs((box.left + box.right - left - right) / 2);
    })).toBeLessThan(1);
    await expect(arrow).toHaveCount(0);
    await expect(page.locator(".pt-composer")).toHaveCount(0);
  }
  await schedule.getByRole("button", { name: "Fit project dates" }).click();
  await expect(view).toBeVisible();
  await schedule.getByRole("button", { name: "Today" }).click();
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  await page.setViewportSize({ width: 390, height: 844 });
  await schedule.evaluate(el => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("gantt-mobile.png") });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await schedule.getByRole("button", { name: "Calendar", exact: true }).click();
  await schedule.locator(".cal-view-btn").click();
  await schedule.getByRole("menuitem", { name: /Month/ }).click();
  await schedule.locator(".cal-task-chip").first().click();
  await expect(page.locator(".pt-task-name")).toBeVisible();
  await page.keyboard.press("Escape");
  expect(requests).toBe(0);
});

test("Gantt requests distant occurrences only when their dates scroll into view", async ({ page, request }) => {
  const today = calendarDays("UTC").today;
  const deadline = addDays(today, 220);
  const create = async (id: string, data: object) => {
    const response = await request.post(SERVER + "/workspace-api/capabilities/" + id, { data });
    expect(response.ok()).toBe(true);
    return response.json();
  };
  const project = await create("projects.project.create", { title: "Pilot series", deadlineAt: deadline + "T16:00:00Z" });
  await create("calendar.event.create", {
    calendar: project.scheduleId, title: "Pilot review", recurrence: "FREQ=WEEKLY;COUNT=32",
    time: { kind: "zoned", start: today + "T10:00", end: today + "T11:00", timeZone: "UTC" },
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await expect(page.locator(".pt-entry").filter({ hasText: "Pilot review" }).first()).toBeVisible();
  const windows: { from: string; to: string }[] = [];
  page.on("request", request => {
    if (request.url().endsWith("/calendar.event.list")) windows.push(request.postDataJSON());
  });
  await page.locator(".pt-switch").getByRole("button", { name: "Gantt" }).click();
  const table = page.locator(".pt-table");
  await expect.poll(() => windows.length).toBeGreaterThan(0);
  const distant = addDays(today, 154);
  expect(windows.every(range => range.to < distant)).toBe(true);
  await table.evaluate(node => {
    const width = node.querySelector(".pt-header .pt-track > div")!.getBoundingClientRect().width;
    node.scrollLeft += 150 * width;
  });
  await expect.poll(() => windows.some(range => range.from < distant && range.to > distant)).toBe(true);
  await expect(table.locator(".pt-agenda button").first()).toBeVisible();
  await expect(table.locator('[data-date="' + distant + '"]')).toHaveCount(1);
  expect(await table.locator(".pt-add-date").count()).toBeLessThan(90);
});
