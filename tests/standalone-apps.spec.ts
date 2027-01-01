import { expect, test } from "@playwright/test";
import { CORE, freshServer } from "./support/first-run";

test.use({ locale: "en-US" });

test("EXT-11: service switches update the open page and keep drafts in unaffected apps", async ({ page }) => {
  const server = await freshServer(`${CORE},files,drive,calendar,todos`, "off", { WORKSPACE_AUTH: "local" });
  const turn = async (module: string, on: boolean) => {
    const response = await page.request.post(server.origin + "/workspace-api/capabilities/workspace.module.turn", {
      headers: { origin: server.origin },
      data: { module, on },
    });
    expect(response.status()).toBe(200);
  };
  try {
    await page.goto(server.origin + "/#/calendar/tasks");
    const switcher = page.locator(".cal-app-switch");
    await expect(switcher).toBeVisible();
    const document = await page.evaluateHandle(() => window.document);
    const card = page.getByRole("region", { name: "My Tasks" });
    await card.getByRole("button", { name: "Add a task" }).click();
    const draft = card.getByLabel("Title");
    await draft.fill("Keep this draft");
    await turn("calendar", false);
    await expect(switcher).toHaveCount(0);
    await expect(draft).toHaveValue("Keep this draft");
    // Lose one session response. The open document must recover without a focus or navigation event.
    const failed = page.waitForResponse((response) => response.url().endsWith("/session") && response.status() === 503);
    await page.route("**/workspace-api/session", (route) => route.fulfill({ status: 503 }), { times: 1 });
    await turn("calendar", true);
    await failed;
    await expect(draft).toHaveValue("Keep this draft");
    await expect(switcher).toBeVisible();
    await expect(draft).toHaveValue("Keep this draft");
    await draft.press("Enter");
    const saved = card.getByRole("button", { name: "Keep this draft", exact: true });
    await expect(saved).toBeVisible();
    await turn("todos", false);
    await expect(page.getByRole("heading", { name: "Tasks is turned off for your organization" })).toBeVisible();
    await turn("todos", true);
    await expect(saved).toBeVisible();
    const created = await page.request.post(server.origin + "/workspace-api/capabilities/todos.item.create", {
      headers: { origin: server.origin },
      data: { title: "Send the update", due: "2037-11-26" },
    });
    expect(created.ok()).toBe(true);
    await page.goto(server.origin + "/#/calendar/week/2037-11-26");
    const deadline = page.getByRole("button", { name: /^Due: Send the update,/ });
    await deadline.click();
    const detail = page.getByRole("dialog", { name: "Task", exact: true });
    await expect(detail).toBeVisible();
    await turn("todos", false);
    await expect(deadline).toHaveCount(0);
    await expect(detail).toHaveCount(0);
    await turn("todos", true);
    await expect(deadline).toBeVisible();
    await expect(detail).toHaveCount(0);
    await page.locator('.cal-column[data-day="2037-11-26"]').click({ position: { x: 20, y: 10 * 48 } });
    await page.getByRole("tab", { name: "Task", exact: true }).click();
    const quick = page.getByRole("dialog", { name: "New task", exact: true });
    await expect(quick).toBeVisible();
    await turn("todos", false);
    await expect(quick).toHaveCount(0);
    await expect(switcher).toHaveCount(0);
    expect(await document.evaluate((before) => before === window.document)).toBe(true);
  } finally {
    await server.stop();
  }
});

// The same client must work with either half of the shared calendar page (EXT-11, CAL-001).
for (const service of ["todos", "calendar"]) {
  test(`${service} runs without the other scheduling service`, async ({ page }) => {
    const server = await freshServer(`${CORE},files,drive,${service}`, "off", { WORKSPACE_AUTH: "local" });
    const tasks = service === "todos";
    const missing = tasks ? "calendar" : "todos";
    const requested: string[] = [];
    page.on("request", (request) => {
      const path = new URL(request.url()).pathname;
      if (path.includes("/capabilities/")) requested.push(path.split("/").pop()!);
    });
    try {
      await page.goto(server.origin + (tasks ? "/#/tasks" : "/#/calendar"));
      if (tasks) {
        await expect(page.getByRole("heading", { level: 1, name: "All tasks" })).toBeVisible();
        const card = page.getByRole("region", { name: "My Tasks" });
        await card.getByRole("button", { name: "Add a task" }).click();
        await card.getByLabel("Title").fill("Review the checklist");
        const created = page.waitForResponse((response) => response.url().endsWith("/capabilities/todos.item.create"));
        await card.getByLabel("Title").press("Enter");
        const { id } = await (await created).json();
        const item = card.getByRole("button", { name: "Review the checklist", exact: true });
        await expect(item).toBeVisible();
        await page.reload();
        await expect(item).toBeVisible();
        await page.goto(server.origin + "/#/calendar/tasks/item/" + id + "?anchor=1");
        await expect(page.getByRole("dialog", { name: "Task", exact: true })).toBeVisible();
        await page.keyboard.press("Escape");
      } else {
        await page.getByRole("button", { name: "Create", exact: true }).click();
        await expect(page.getByRole("menuitem", { name: "Event", exact: true })).toBeVisible();
        await expect(page.getByRole("menuitem", { name: "Task", exact: true })).toHaveCount(0);
        await page.keyboard.press("Escape");
      }
      await expect(page.locator(".cal-app-switch")).toHaveCount(0);
      await page.getByLabel("Apps", { exact: true }).click();
      const launcher = page.locator(".apps-card");
      await expect(launcher.getByRole("link", { name: tasks ? "Tasks" : "Calendar", exact: true })).toBeVisible();
      await expect(launcher.getByRole("link", { name: tasks ? "Calendar" : "Tasks", exact: true })).toHaveCount(0);
      expect(requested.filter((id) => id.startsWith(missing + "."))).toEqual([]);
      expect(requested).not.toContain("notifications.mention.pending");
      expect(requested).not.toContain("contacts.addressbook.resolve");
      await page.goto(server.origin + (tasks ? "/#/calendar" : "/#/tasks"));
      const app = tasks ? "Calendar" : "Tasks";
      await expect(page.getByRole("heading", { name: `${app} is unavailable on this server` })).toBeVisible();
    } finally {
      await server.stop();
    }
  });
}
