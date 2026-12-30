import { expect, test } from "@playwright/test";
import type { Locator } from "@playwright/test";
import { addDays, calendarDays } from "../platform/intl/src/time";
import { chooseLayout } from "./support/project-work";
import { SERVER, startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);

test.describe("touch navigation in a project", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 }, timezoneId: "UTC" });

  test("swiping across dates, tasks and events scrolls without opening a draft or moving anything", async ({
    page,
    request,
  }) => {
    const today = calendarDays("UTC").today;
    const project = await tool(request, "projects_project_create", { title: "Touch schedule" });
    const planned = { start: today + "T10:00", end: today + "T11:00", timeZone: "UTC" };
    const title = "Check the production build before the public release";
    const task = await tool(request, "todos_item_create", { title, list: project.scheduleId, planned });
    const event = await tool(request, "calendar_event_create", {
      title: "Release review",
      calendar: project.scheduleId,
      time: { kind: "instant", start: today + "T12:00:00.000Z", end: today + "T13:00:00.000Z" },
    });
    await page.goto("/#/projects/p/" + project.id + "?section=progress");
    const route = page.url();
    const touch = await page.context().newCDPSession(page);
    const swipe = async (target: Locator, dx: number, dy: number) => {
      await target.evaluate((el) => el.scrollIntoView({ block: "center", inline: "nearest" }));
      await expect(target).toBeInViewport();
      const rect = (await target.boundingBox())!;
      const x = rect.x + rect.width / 2,
        y = rect.y + rect.height / 2;
      // Release after a short hold so a synthetic fling cannot carry the next target out of view.
      const now = Date.now() / 1000;
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchStart",
        timestamp: now - 0.4,
        touchPoints: [{ x, y }],
      });
      await touch.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        timestamp: now - 0.2,
        touchPoints: [{ x: x + dx, y: y + dy }],
      });
      await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", timestamp: now, touchPoints: [] });
      await expect(page.locator(".cal-details-title, .pt-task-name, .cal-quick-popover")).toHaveCount(0);
      await expect(page).toHaveURL(route);
    };
    await chooseLayout(page, "Gantt");
    const table = page.locator(".pt-table");
    const bar = table.locator(".pt-bar");
    await expect(bar).toBeInViewport();
    const row = table.locator(".pt-row").filter({ hasText: title });
    await expect(row.locator(".pt-byline .pc-chip")).toBeVisible();
    // What begins and ends on one day names it once.
    await expect(row.locator(".pt-byline small")).toHaveText(/^\w{3} \d{1,2}$/);
    expect(
      await row.evaluate((el) => {
        const bounds = el.getBoundingClientRect();
        const caption = el.querySelector(".pt-caption")!.getBoundingClientRect();
        return caption.top >= bounds.top && caption.bottom <= bounds.bottom;
      }),
    ).toBe(true);
    const left = await table.evaluate((el) => el.scrollLeft);
    const day = table.locator(".pt-header [data-today=true] .pt-add-date");
    for (const target of [day, bar]) {
      await swipe(target, left > 100 ? 76 : -76, 0);
      await expect.poll(() => table.evaluate((el) => el.scrollLeft)).not.toBe(left);
      await expect(page.locator(".pt-composer")).toHaveCount(0);
      await table.evaluate((el, x) => {
        el.scrollLeft = x;
      }, left);
    }
    await day.tap();
    await expect(page.locator(".pt-composer").getByLabel("Task name")).toBeVisible();
    await page.keyboard.press("Escape");
    await bar.tap();
    await expect(page.locator(".pt-task-name")).toHaveText(title);
    await page.keyboard.press("Escape");
    await chooseLayout(page, "Calendar");
    const grid = page.locator(".cal-embedded .cal-scroll");
    for (const mark of [grid.locator(".cal-task-open"), grid.locator(".cal-event-body")]) {
      await expect(mark).toBeVisible();
      await mark.evaluate((el) => el.scrollIntoView({ block: "center" }));
      const top = await grid.evaluate((el) => el.scrollTop);
      await swipe(mark, 0, -78);
      await expect.poll(() => grid.evaluate((el) => el.scrollTop)).toBeGreaterThan(top);
    }
    await grid.locator(".cal-event-body").tap();
    await expect(page.locator(".cal-details-title")).toContainText("Release review");
    await expect(page).toHaveURL(route);
    await expect(page.getByRole("dialog").getByRole("button", { name: "Close", exact: true })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.locator(".cal-details-title")).toHaveCount(0);
    expect((await tool(request, "todos_item_get", { item: task.id })).planned).toEqual(task.planned);
    expect((await tool(request, "calendar_event_get", { event: event.id })).version).toBe(event.version);
  });
});

test("scrolling a project calendar extends a drag and saves the event on that project", async ({
  page,
  request,
}, info) => {
  const project = await tool(request, "projects_project_create", { title: "Launch schedule" });
  const ready = Promise.withResolvers<void>();
  await page.route("**/capabilities/calendar.calendar.list", async (route) => {
    await ready.promise;
    await route.continue();
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await chooseLayout(page, "Calendar");
  const calendar = page.locator(".cal-embedded");
  const grid = calendar.locator(".cal-scroll");
  try {
    await expect(calendar.getByRole("progressbar")).toBeVisible();
    await expect(grid).toHaveCount(0);
  } finally {
    ready.resolve();
  }
  await expect(grid).toBeVisible();
  await calendar.evaluate((el) => el.scrollIntoView({ block: "center" }));
  const column = grid.locator(".cal-column").first();
  const ghost = page.getByTestId("cal-ghost-timed");
  await column.dispatchEvent("pointerdown", { button: 0, pointerType: "touch" });
  await expect(ghost).toBeVisible();
  await column.dispatchEvent("pointercancel", { pointerType: "touch" });
  await expect(ghost).toHaveCount(0);
  await expect(page.locator(".cal-quick-popover")).toHaveCount(0);

  const box = (await column.boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + 9 * 48;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 48, { steps: 6 });
  await expect(ghost).toHaveCSS("height", "46px");
  await page.mouse.wheel(0, 48);
  await expect(ghost).toHaveCSS("height", "94px");
  await page.mouse.up();
  const quick = page.locator(".cal-quick-popover");
  await expect(quick).toBeInViewport();
  await quick.getByLabel("Add title").fill("Review launch");
  await expect(ghost.locator(".cal-event-title")).toHaveText("Review launch");
  await quick.locator("summary").click();
  await expect(quick.getByLabel("Start time")).toHaveValue("09:00");
  await expect(quick.getByLabel("End time")).toHaveValue("11:00");
  const save = quick.getByRole("button", { name: "Save", exact: true });
  await expect(save).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: info.outputPath("project-calendar-draft.png"), animations: "disabled" });
  await save.click();
  await expect(ghost).toHaveCount(0);
  const appointment = column.getByText("Review launch");
  await expect(appointment).toBeVisible();
  const route = page.url();
  await appointment.click();
  await expect(calendar.locator(".cal-details-title")).toContainText("Review launch");
  await page.keyboard.press("Escape");
  await expect(calendar.locator(".cal-details-title")).toHaveCount(0);
  await expect(page).toHaveURL(route);
  await expect(grid).toBeVisible();
  const saved = await tool(request, "projects_project_get", { projectId: project.id });
  const events = saved.bindings.filter((row: { resource: { type: string } }) => row.resource.type === "calendar.event");
  expect(events).toHaveLength(1);
  const event = await tool(request, "calendar_event_get", { event: events[0].resource.id });
  expect(event.calendar).toBe(project.scheduleId);
});

test("a busy project keeps the month, Gantt, undated tasks and source actions reachable", async ({
  page,
  request,
}, info) => {
  test.setTimeout(120_000);
  const today = calendarDays("UTC").today;
  const first = today.slice(0, 8) + "01";
  const titles = [
    "Confirm release scope",
    "Review migration plan",
    "Validate access rules",
    "Migrate pilot data",
    "Update migration guide",
    "Run regression tests",
    "Rehearse rollback",
    "Collect pilot feedback",
    "Complete security review",
    "Validate release build",
    "Publish release notes",
    "Stage production deployment",
    "Confirm regional readiness",
    "Prepare support handover",
    "Monitor adoption",
  ];
  const bindings = [];
  for (let i = 0; i < 86; i++) {
    const day = i < titles.length ? i + 1 : i % 2 ? 13 : 15 + (i % 10);
    const start = addDays(first, day);
    const end = addDays(start, (i % 5) + 2);
    const title = titles[i] ?? "Pilot migration " + i;
    const milestone = i === 12 || i === 18;
    const planned = { start: start + "T09:00", end: end + "T17:00", timeZone: "UTC" };
    const task = await tool(request, "todos_item_create", {
      title,
      ...(milestone && { due: addDays(first, 24 + Number(i === 18)) }),
      ...(i < 85 && !milestone && { planned }),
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
  page.on("request", (r) => {
    if (r.url().endsWith("/todos.item.get")) requests++;
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  const schedule = page.locator(".pt-schedule");
  await expect(schedule.locator(".pw-scroll[data-virtual=true] .pt-entry").first()).toBeVisible({ timeout: 20_000 });
  expect(await schedule.locator(".pt-entry").count()).toBeLessThan(50);
  await expect(schedule.locator(".pt-entry").first()).toContainText("Pilot migration 85");
  await expect(schedule.locator(".pt-entry[data-state=done]")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Project plan" })).toHaveAccessibleDescription(
    "6 of 86 tasks complete",
  );
  const idle = schedule.locator(".pt-entry").filter({ hasText: "Pilot migration 85" });
  await idle.getByRole("button", { name: "Unscheduled" }).click();
  await expect(page.locator(".pw-schedule-editor")).toBeVisible();
  await expect(page.locator(".pw-inspector")).toHaveCount(0);
  const tomorrow = addDays(calendarDays("UTC").today, 1);
  await page.getByLabel("Start date", { exact: true }).fill(tomorrow);
  await expect(page.getByLabel("End date", { exact: true })).toHaveValue(tomorrow);
  await expect(page.getByLabel("End time")).toHaveValue("10:00");
  await page.keyboard.press("Escape");
  await chooseLayout(page, "Calendar");
  await schedule.locator(".cal-view-btn").click();
  await schedule.getByRole("menuitem", { name: /Month/ }).click();
  const month = schedule.locator(".cal-month");
  await expect(month.locator(".cal-task-chip").first()).toBeVisible({ timeout: 20_000 });
  await schedule.evaluate((el) => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("calendar.png") });
  await month.locator(".cal-task-chip").first().click();
  await expect(page.locator(".pt-task-name")).toBeVisible();
  await page.keyboard.press("Escape");
  await chooseLayout(page, "Gantt");
  const view = page.locator(".pt-table");
  await expect(view).toBeInViewport();
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  expect(await view.locator(".pt-row").count()).toBeLessThan(32);
  expect(
    await view.locator(".pt-track b").evaluateAll((days) => days.every((day) => day.clientHeight === day.clientWidth)),
  ).toBe(true);
  await schedule.evaluate((el) => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("gantt.png") });
  await view.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  await expect(view.locator(".pt-row").last()).toBeInViewport();
  await expect(view.locator(".pt-header")).toBeInViewport();
  await expect(view.locator(".pt-point").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("gantt-end.png") });
  const scroll = await view.evaluate((node) => node.scrollTop);
  const refreshed = page.waitForResponse((response) => response.url().endsWith("/projects.project.get"));
  await page.locator(".pw-view").click();
  await page.locator(".pw-view-menu").getByRole("button", { name: "Refresh", exact: true }).click();
  await refreshed;
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  await expect.poll(() => view.evaluate((node) => node.scrollTop)).toBe(scroll);
  await schedule.getByTitle("Widen day columns").click();
  await view.evaluate((node) => {
    node.scrollLeft = node.scrollWidth;
  });
  await expect(view.locator(".pt-header .pt-name")).toBeInViewport();
  await page.locator(".pw-commands").getByRole("button", { name: "Find a task or event", exact: true }).click();
  await schedule.getByRole("combobox", { name: "Find a task or event" }).fill("Rehearse rollback");
  await expect(view.locator(".pt-row")).toHaveCount(1);
  const route = page.url();
  await view.locator(".pt-row .pt-line").click({ position: { x: 8, y: 8 } });
  await expect(page.locator(".pt-task-name")).toHaveCount(0);
  await expect(page).toHaveURL(route);
  await view.getByRole("button", { name: "Rehearse rollback", exact: true }).first().press("Enter");
  await page.locator(".pt-task-menu > summary").press("Enter");
  await expect(page.locator(".pt-task-actions").getByRole("link", { name: "View connections" })).toHaveAttribute(
    "href",
    /section=graph&focus=/,
  );
  await expect(page.locator(".pt-task-actions").getByRole("link", { name: "Open in Tasks" })).toHaveAttribute(
    "href",
    "#/tasks/item/" + bindings[6].resource.id,
  );
  await page.keyboard.press("Escape");
  await schedule.getByRole("combobox", { name: "Find a task or event" }).fill("");
  await expect(schedule.getByRole("button", { name: "Next month" })).toHaveCount(0);
  await view.evaluate((node) => {
    node.scrollLeft = node.scrollWidth;
  });
  const edge = await view.evaluate((node) => node.scrollLeft);
  expect(edge).toBeGreaterThan(3000);
  await expect.poll(() => view.locator(".pt-add-date").count()).toBeLessThan(90);
  const lane = view.locator(".pt-row").first();
  const arrow = lane.locator(".pt-locate");
  const bar = lane.locator(".pt-bar");
  await expect(view.locator(".pt-name .pt-locate")).toHaveCount(0);
  for (const side of ["left", "right"]) {
    if (side === "right")
      await view.evaluate((node) => {
        node.scrollLeft = 0;
      });
    await expect(arrow).toHaveAttribute("data-side", side);
    await expect(arrow).toBeInViewport({ ratio: 1 });
    const gap = await arrow.evaluate((button, side) => {
      const box = button.getBoundingClientRect();
      const table = button.closest(".pt-table")!;
      return side === "left"
        ? box.left - table.querySelector(".pt-name")!.getBoundingClientRect().right
        : table.getBoundingClientRect().left + table.clientLeft + table.clientWidth - box.right;
    }, side);
    expect(gap).toBeCloseTo(8, 0);
    await arrow.click();
    await expect
      .poll(() =>
        bar.evaluate((el) => {
          const table = el.closest(".pt-table")!;
          const left = table.querySelector(".pt-name")!.getBoundingClientRect().right;
          const right = table.getBoundingClientRect().left + table.clientLeft + table.clientWidth;
          const box = el.getBoundingClientRect();
          return Math.abs((box.left + box.right - left - right) / 2);
        }),
      )
      .toBeLessThan(1);
    await expect(arrow).toHaveCount(0);
    await expect(page.locator(".pt-composer")).toHaveCount(0);
  }
  await schedule.getByRole("button", { name: "Fit project dates" }).click();
  await expect(view).toBeVisible();
  await schedule.getByRole("button", { name: "Today" }).click();
  await expect(view.locator(".pt-header .pt-name")).toContainText("85");
  await page.setViewportSize({ width: 390, height: 844 });
  await schedule.evaluate((el) => el.scrollIntoView({ block: "start" }));
  await page.screenshot({ path: info.outputPath("gantt-mobile.png") });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await chooseLayout(page, "Calendar");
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
  const project = await create("projects.project.create", {
    title: "Pilot series",
    deadlineAt: deadline + "T16:00:00Z",
  });
  await create("calendar.event.create", {
    calendar: project.scheduleId,
    title: "Pilot review",
    recurrence: "FREQ=WEEKLY;COUNT=32",
    time: { kind: "zoned", start: today + "T10:00", end: today + "T11:00", timeZone: "UTC" },
  });
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await expect(page.locator(".pt-entry").filter({ hasText: "Pilot review" }).first()).toBeVisible();
  const windows: { from: string; to: string }[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/calendar.event.list")) windows.push(request.postDataJSON());
  });
  await chooseLayout(page, "Gantt");
  const table = page.locator(".pt-table");
  await expect.poll(() => windows.length).toBeGreaterThan(0);
  const distant = addDays(today, 154);
  expect(windows.every((range) => range.to < distant)).toBe(true);
  await table.evaluate((node) => {
    const width = node.querySelector(".pt-header .pt-track > div")!.getBoundingClientRect().width;
    node.scrollLeft += 150 * width;
  });
  await expect.poll(() => windows.some((range) => range.from < distant && range.to > distant)).toBe(true);
  await expect(table.locator(".pt-agenda button").first()).toBeVisible();
  await expect(table.locator('[data-date="' + distant + '"]')).toHaveCount(1);
  expect(await table.locator(".pt-add-date").count()).toBeLessThan(90);
});
