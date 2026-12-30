import { expect } from "@playwright/test";
import type { Page } from "@playwright/test";
import { turnOnWithDefaults } from "./support/features";
import { CORE, freshServer, makeAdministrator } from "./support/first-run";
import { startModelStub, STUB_KEY } from "./support/model-stub.mjs";
import { chooseLayout, test } from "./support/project-work";
import { startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);

test("a status post, personal portfolio and task discussion survive navigation and reload", async ({
  page,
  request,
  projects,
}, info) => {
  const edition = String(Date.now()).slice(-6);
  const goal = await projects.create("Aurora launch · " + edition);
  const name = "Design releases · " + edition;
  const portfolioCard = page
    .locator(".pd-summary")
    .filter({ has: page.locator('a[href="#/projects/p/' + goal.id + '"]') });
  const task = await tool(request, "todos_item_create", { title: "Review print proof", list: goal.scheduleId });
  const path = "/#/projects/p/" + goal.id + "?section=";
  await page.goto(path + "overview");
  const updates = page.locator(".pd-updates");
  await updates.getByRole("button", { name: "Follow", exact: true }).click();
  await expect(updates.getByRole("button", { name: "Following" })).toBeVisible();
  await expect(updates.getByRole("textbox")).toHaveCount(0);
  await expect(page.locator(".pd-stage")).toBeHidden();
  await expect(page.locator(".pd-tool > summary", { hasText: "Suggest tasks" })).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("overview-progress.png") });
  await updates.getByRole("button", { name: "Share progress" }).click();
  await updates.getByRole("textbox", { name: "Project progress" }).fill("Proofs ready for review");
  await updates.locator("summary").click();
  await updates.getByRole("textbox", { name: "Next up" }).fill("Schedule a review");
  await updates.getByRole("textbox", { name: "Help needed" }).fill("One final sign-off");
  await updates.getByRole("combobox").selectOption("atRisk");
  await page.screenshot({ path: info.outputPath("compose.png") });
  await updates.getByRole("button", { name: "Confirm and share", exact: true }).click();
  await expect(updates.locator("article")).toContainText("One final sign-off");
  await page.locator(".pc-follow details:not(.pd-tool) > summary").first().click();
  await expect(page.locator(".pc-follow").getByRole("textbox", { name: "Task name" })).toHaveValue("Schedule a review");
  await expect(updates.getByRole("textbox")).toHaveCount(0);
  await page.goto(path + "progress");
  await page.locator(".pp-overview").click();
  const rules = page.locator(".pd-rules");
  await rules.locator("> summary").click();
  const destination = rules.getByRole("combobox", { name: "Move to" });
  await destination.selectOption("review");
  await rules.getByRole("checkbox").check();
  await expect(destination).toBeDisabled();
  await rules.getByRole("button", { name: "Cancel" }).click();
  await expect(rules.getByRole("checkbox")).not.toBeChecked();
  await rules.getByRole("checkbox").check();
  await rules.getByRole("button", { name: "Save", exact: true }).click();
  await expect(rules.getByRole("button", { name: "Save", exact: true })).toHaveCount(0);
  await page.reload();
  await expect(rules.getByRole("checkbox")).toBeHidden();
  await page.locator(".pp-overview").click();
  await rules.locator("> summary").click();
  await expect(destination).toHaveValue("review");
  await expect(rules.getByRole("checkbox")).toBeChecked();
  await rules.locator("> summary").click();
  await page.goto(path + "overview");
  await expect(
    page
      .locator(".po-lead .pd-card")
      .filter({ has: page.locator(".pd-tool") })
      .first(),
  ).toContainText("One final sign-off");
  await page.screenshot({ path: info.outputPath("overview-published.png") });
  const followUp = page
    .locator(".po-lead .pd-card")
    .filter({ has: page.locator(".pd-tool") })
    .first()
    .locator("details")
    .filter({ hasText: "Follow up" });
  await followUp.locator("summary").click();
  await expect(followUp.getByRole("textbox", { name: "Task name" })).toHaveValue("Schedule a review");
  await followUp.getByRole("button", { name: "Add task" }).click();
  await expect(followUp.getByRole("link", { name: "Open in Tasks" })).toBeVisible();
  await page.goto(path + "progress");
  const column = page.locator(".pw-resize").first();
  const width = Number(await column.getAttribute("aria-valuenow"));
  await column.press("ArrowRight");
  await expect(column).toHaveAttribute("aria-valuenow", String(width + 8));
  await page.locator(".pt-entry").getByText(task.title, { exact: true }).click();
  await updates.getByRole("button", { name: "Submit update" }).click();
  await expect(updates.getByRole("button", { name: "Withdraw update" })).toBeVisible();
  await updates.getByRole("button", { name: "Follow", exact: true }).click();
  await expect(updates.getByRole("button", { name: "Following" })).toBeVisible();
  await page.goto("/#/projects/portfolio");
  // The account may already follow more projects than fit on the first page.
  const portfolios = page.locator(".pd-portfolios");
  await expect(portfolios.getByRole("button", { name: "Create" })).toBeEnabled();
  const next = portfolios
    .locator(":scope > .prj-actions")
    .getByRole("button", { name: "Next", exact: true, disabled: false });
  await expect(portfolios.locator(".pd-grid")).toBeVisible();
  while (!(await portfolioCard.count()) && (await next.count())) {
    await next.click();
    await expect(portfolios.locator(".pd-grid")).toBeVisible();
  }
  await expect(portfolioCard).toContainText("Proofs ready for review");
  await expect(portfolioCard).toContainText(task.title);
  await page.locator(".pd-portfolios").getByRole("button", { name: "Create" }).click();
  await page.locator(".pd-portfolios").getByRole("textbox", { name: "Portfolios" }).fill(name);
  await page.getByRole("checkbox", { name: goal.title }).check();
  await page.locator(".pd-portfolios").getByRole("button", { name: /Save/ }).click();
  await expect(page.locator(".pd-choices")).toHaveCount(0);
  await expect(portfolioCard).toContainText("At risk");
  await expect(portfolioCard).toContainText("Schedule a review");
  await page.screenshot({ path: info.outputPath("portfolio.png") });
  await page.reload();
  await page.locator(".pd-portfolios").getByRole("combobox").selectOption({ label: name });
  await expect(portfolioCard).toContainText(goal.title);
  const before = await tool(request, "projects_project_get", { projectId: goal.id });
  expect(before.progress.pending[0].taskId).toBe(task.id);
});

test("form intake requires confirmation and creates a disabled workflow with one form filter", async ({
  request,
  page,
  projects,
}, info) => {
  const goal = await projects.create("Design requests");
  const form = await tool(request, "forms_form_create", {
    title: "Design intake",
    questions: [{ id: "brief", title: "Brief", type: "short_answer", sectionId: "sec-1", order: 0, required: true }],
  });
  await tool(request, "forms_form_publish", { id: form.id, audience: { kind: "organization" } });
  await tool(request, "forms_response_submit", { formId: form.id, answers: { brief: "Design packaging" } });
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  await page.locator(".pp-overview").click();
  const intake = page.locator(".pd-intake");
  await intake.locator("summary").click();
  await intake.getByRole("combobox", { name: "Form intake" }).selectOption(form.id);
  await expect(intake.getByRole("textbox", { name: "Task name" })).toHaveValue("Design packaging");
  await intake.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("intake.png") });
  await intake.getByRole("combobox", { name: "Personal review" }).selectOption("clarify");
  await expect(intake.getByRole("textbox", { name: "Task name" })).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("triage.png") });
  await intake.getByRole("button", { name: "Return to queue" }).click();
  await intake.getByRole("button", { name: "Add task" }).click();
  await expect(intake.getByRole("link", { name: "Open in Tasks" })).toBeVisible();
  await intake.getByRole("button", { name: /Studio draft/ }).click();
  await expect(intake.getByRole("link", { name: "Open Studio" })).toBeVisible();
  await intake.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("linked-form.png") });
  await expect
    .poll(async () => {
      const data = await tool(request, "projects_project_get", { projectId: goal.id });
      return data.bindings.length;
    })
    .toBe(2);
  const id = (await intake.getByRole("link", { name: "Open Studio" }).getAttribute("href"))!.split("/").pop();
  const flow = await tool(request, "automation_flow_get", { id });
  expect(flow.enabled).toBe(false);
  const checked = await tool(request, "automation_flow_verify", { id, revision: flow.draftRevision });
  expect(checked.findings.filter((finding: { severity: string }) => finding.severity === "error")).toEqual([]);
  expect(flow.definition.schedule.on.one.with.data.formId).toBe(form.id);
  expect(flow.definition.do[0].intake.with.list).toBe(goal.scheduleId);
  expect(JSON.stringify(flow.definition)).not.toContain("Design packaging");
});

test("a model proposal needs explicit confirmation and a weekly document uses the report service", async ({
  page,
  request,
  projects,
}) => {
  const goal = await projects.create("Autumn conference");
  await page.route("**/workspace-api/session", async (route) => {
    const response = await route.fetch();
    const session = await response.json();
    await route.fulfill({
      response,
      json: { ...session, modelsConfigured: true, enabledSuites: [...session.enabledSuites, "ai.assistant"] },
    });
  });
  await page.route("**/capabilities/projects.project.actions", (route) =>
    route.fulfill({
      json: {
        actions: [{ title: "Prepare badges", href: "#/chat", quote: "Please prepare badges." }],
      },
    }),
  );
  await page.goto("/#/projects/p/" + goal.id + "?section=overview");
  const panel = page
    .locator(".po-lead .pd-card")
    .filter({ has: page.locator(".pd-tool") })
    .first();
  await panel.locator(".pd-tool > summary", { hasText: "Suggest tasks" }).click();
  await panel.getByRole("button", { name: "Suggest tasks" }).click();
  const title = panel.getByRole("textbox", { name: "Task name" });
  await expect(title).toHaveValue("Prepare badges");
  expect((await tool(request, "projects_project_get", { projectId: goal.id })).bindings).toEqual([]);
  await title.fill("Print conference badges");
  await panel.getByRole("button", { name: "Add task" }).click();
  await expect(panel.getByRole("link", { name: "Open in Tasks" })).toBeVisible();
  await panel.locator(".pd-tool > summary", { hasText: "Draft weekly report" }).click();
  await expect(panel).not.toContainText("prevents permanent project deletion");
  const generated = page.waitForResponse((response) => response.url().endsWith("/projects.project.report.generate"));
  await panel.getByRole("button", { name: "Draft weekly report" }).click();
  expect((await (await generated).json()).title).toBe("Autumn conference · Weekly report");
  await expect(panel.getByRole("link", { name: "Open report" })).toBeVisible({ timeout: 30000 });
});

async function repeatProjectedTask(page: Page, count: number) {
  await page.route("**/capabilities/projects.project.get", async (route) => {
    const response = await route.fetch();
    const source = await response.json();
    const task = source.bindings[0];
    source.bindings = Array.from({ length: count }, (_, index) => ({
      ...task,
      id: "binding-" + index,
      title: "Packaging " + index,
      resource: { ...task.resource, id: "task-" + index },
    }));
    await route.fulfill({ response, json: source });
  });
}

test("the progress list fills the remaining space and scrolls independently of the project", async ({
  page,
  request,
  projects,
}, info) => {
  const goal = await projects.create("Release plan");
  await tool(request, "todos_item_create", { title: "Packaging", list: goal.scheduleId });
  await repeatProjectedTask(page, 64);
  await page.setViewportSize({ width: 1440, height: 820 });
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  const grid = page.locator(".pw-scroll[data-virtual=true]");
  const toolbar = page.locator(".pw-tools");
  const header = grid.locator(".pt-columns");
  const sources = page.locator(".pt-sources button[aria-expanded]");
  await expect(sources).toBeVisible();
  await page.locator(".pw-group-button").click();
  await page.locator(".pw-grouping").getByRole("button", { name: "Stage", exact: true }).click();
  await page.keyboard.press("Escape");
  await toolbar.getByRole("button", { name: "Find a task or event", exact: true }).click();
  await expect(toolbar.getByRole("combobox")).toBeVisible();

  async function expectFit() {
    await expect(grid).toBeInViewport({ ratio: 0.99 });
    await expect(sources).toBeInViewport({ ratio: 0.99 });
    for (const selector of ["html", ".prj-body", ".pt-schedule", ".pw-tools", ".pt-support"]) {
      const element = page.locator(selector);
      expect(await element.evaluate((el) => el.scrollHeight - el.clientHeight), selector).toBe(0);
    }
    const box = (await grid.boundingBox())!;
    const support = (await page.locator(".pt-support").boundingBox())!;
    expect(support.y - box.y - box.height).toBeLessThanOrEqual(14);
    expect(page.viewportSize()!.height - support.y - support.height).toBeLessThanOrEqual(10);
    return box;
  }

  const box = await expectFit();
  await expect(grid).toHaveCSS("overscroll-behavior-y", "contain");
  const controls = await toolbar.boundingBox();
  const columns = await header.boundingBox();
  await page.mouse.move(box.x + box.width - 5, box.y + 60);
  const thumb = page.locator(".ow-scroll-thumb[data-axis=y][data-state=visible]");
  await expect(thumb).toHaveCount(1);
  const bar = (await thumb.boundingBox())!;
  expect(bar.x + bar.width).toBeCloseTo(box.x + box.width, 0);
  const x = bar.x + bar.width / 2;
  await page.mouse.move(x, bar.y + bar.height / 2);
  await page.mouse.down();
  await page.mouse.move(x, box.y + box.height - 2, { steps: 6 });
  await page.mouse.up();
  await expect(grid.locator(".pt-entry").last().locator(".pw-index")).toContainText("64");
  await expect(grid.locator(".pt-entry").last()).toBeInViewport({ ratio: 0.99 });
  await expect(grid.locator('[data-position="0-0"]')).toHaveCount(0);
  await page.mouse.wheel(0, 500);
  expect(await header.boundingBox()).toEqual(columns);
  expect(await toolbar.boundingBox()).toEqual(controls);
  await page.screenshot({ path: info.outputPath("scrolled-list.png") });
  await sources.click();
  expect((await expectFit()).height).toBeLessThan(box.height);
  const plan = page.getByRole("button", { name: "Project plan", exact: true });
  await plan.click();
  await page.setViewportSize({ width: 390, height: 700 });
  await expectFit();
  const planning = page.locator(".pt-planning");
  await expect(planning).toBeInViewport({ ratio: 0.99 });
  expect((await planning.boundingBox())!.height).toBeGreaterThan(80);
  await expect(page.locator(".pt-sources .psect-tools")).toBeInViewport({ ratio: 0.99 });
  await plan.click();
  await sources.click();
  await expectFit();
  await page.setViewportSize({ width: 1440, height: 360 });
  await expectFit();
  await page.unrouteAll({ behavior: "wait" });
});

test("a thousand projected tasks keep list and board rendering bounded and searchable on mobile", async ({
  page,
  request,
  projects,
}, info) => {
  const goal = await projects.create("Launch checklist");
  await tool(request, "todos_item_create", { title: "Packaging", list: goal.scheduleId });
  await repeatProjectedTask(page, 1000);
  await page.goto("/#/projects/p/" + goal.id + "?section=progress");
  const grid = page.locator(".pw-scroll[data-virtual=true]");
  const entries = grid.locator(".pt-entry");
  await expect(entries.first()).toBeVisible();
  expect(await entries.count()).toBeLessThan(50);
  await expect(page.locator(".pt-entry").nth(12)).toBeInViewport({ ratio: 0.99 });
  await page.screenshot({ path: info.outputPath("full-table.png") });
  const cells = grid.locator(".pw-data");
  await cells.first().press("Control+End");
  await expect(grid.locator('[data-position="999-4"]')).toBeFocused();
  await expect(entries.last().locator(".pw-index")).toContainText("1,000");
  expect(await entries.count()).toBeLessThan(50);
  await page.screenshot({ path: info.outputPath("virtual-end.png") });
  await page.keyboard.press("Control+Home");
  await expect(grid.locator('[data-position="0-0"]')).toBeFocused();
  const first = await grid.locator('[data-position="0-3"]').boundingBox();
  const bounds = await grid.boundingBox();
  await page.mouse.move(first!.x + 5, first!.y + 6);
  await page.mouse.down();
  await page.mouse.move(first!.x + 5, bounds!.y + bounds!.height - 3, { steps: 6 });
  await expect.poll(() => grid.evaluate((node) => node.scrollTop)).toBeGreaterThan(1600);
  await page.mouse.up();
  await expect(grid.locator(".pw-data[data-selected=true]").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("drag-scroll.png") });
  const copied = await grid.locator(".pw-data:focus").evaluate((cell) => {
    const clipboardData = new DataTransfer();
    cell.dispatchEvent(new ClipboardEvent("copy", { bubbles: true, clipboardData }));
    return clipboardData.getData("text/plain").split("\n").length;
  });
  expect(copied).toBeGreaterThan(50);
  await grid.evaluate((node) => {
    node.scrollTop = 0;
  });
  const groupButton = page.locator(".pw-group-button");
  const grouping = page.locator(".pw-grouping");
  await groupButton.click();
  await grouping.getByRole("button", { name: "Stage", exact: true }).click();
  await page.keyboard.press("Escape");
  const group = page.locator(".pw-heading");
  await expect(group.locator(".pw-count")).toHaveText("1,000");
  await group.click();
  await expect(page.locator(".pt-entry")).toHaveCount(0);
  await expect(page.locator(".pt-pages")).toHaveCount(0);
  await group.click();
  await expect(entries.first()).toBeVisible();
  expect(await entries.count()).toBeLessThan(50);
  await groupButton.click();
  await grouping.getByRole("button", { name: "Add subgroup" }).click();
  await grouping.getByRole("button", { name: "Priority", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(group).toHaveCount(2);
  await cells.first().press("Control+End");
  await expect(grid.locator('[data-position="999-4"]')).toBeFocused();
  await page.keyboard.press("Control+Home");
  await expect(grid.locator('[data-position="0-0"]')).toBeFocused();
  await expect(group.first()).toBeInViewport();
  await chooseLayout(page, "Board");
  const lane = page.locator(".pw-lane").first();
  await expect(lane.locator(".pw-card")).toHaveCount(50);
  await lane.getByRole("button", { name: "Show more" }).click();
  await expect(lane.locator(".pw-card")).toHaveCount(100);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator(".pw-commands").getByRole("button", { name: "Find a task or event", exact: true }).click();
  await page.getByRole("combobox", { name: "Find a task or event" }).fill("Packaging 999");
  await expect(page.locator(".pw-card")).toHaveCount(1);
  await expect(page.locator(".pw-card")).toContainText("Packaging 999");
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: info.outputPath("mobile.png") });
  // Archiving the project during cleanup triggers a real refresh of its bindings.
  await page.unrouteAll({ behavior: "wait" });
});

test("the project assistant reads a linked space through the model service and keeps the suggestion private", async ({
  page,
}) => {
  test.setTimeout(160000);
  const modules =
    CORE +
    ",files,drive,office,exchange,features,models,copilot,chat,knowledge,automation,rtc,meet,recording,transcription,minutes,projects,todos,calendar";
  const server = await freshServer(modules, "embedded", { WORKSPACE_DATABASE: "sqlite", WORKSPACE_TESTING: "1" });
  const model = await startModelStub();
  const admin = async (id: string, data: object = {}) => {
    const response = await page.request.post(server.origin + "/workspace-api/capabilities/" + id, {
      data,
      headers: { origin: server.origin },
    });
    expect(response.ok(), id + " " + response.status()).toBe(true);
    return response.json();
  };
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: /A model that works|Your workspace is ready/ })).toBeVisible({
      timeout: 30000,
    });
    const connection = await admin("models.connection.create", {
      preset: "openai-compatible",
      name: "Local model",
      address: model.url,
      key: STUB_KEY,
    });
    await admin("models.connection.test", { id: connection.id });
    for (const [kind, name] of [
      ["chat", "gpt-4.1"],
      ["fast", "gpt-4.1-mini"],
    ]) {
      await admin("models.default.set", { kind, model: { connection: connection.id, model: name } });
    }
    await turnOnWithDefaults(admin, ["copilot.assistant", "copilot.agentWork", "projects.assistant"]);
    const project = await admin("projects.project.create", { title: "Conference" });
    const room = await admin("chat.conversation.create", { kind: "space", name: "Booth", people: [] });
    const text = "Please print the booth signs.";
    await admin("chat.message.send", { conversation: room.id, text });
    await admin("projects.project.bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "chat.conversation", id: room.id },
      bindingRole: "chat_space",
      title: room.name,
    });
    for (const name of ["gpt-4.1", "gpt-4.1-mini"]) {
      await page.request.post("http://127.0.0.1:" + model.port + "/stub/script", {
        data: {
          model: name,
          responses: [
            {
              text: JSON.stringify({
                actions: [
                  { index: 0, title: "Print signs" },
                  { index: 10, title: "Unknown" },
                ],
              }),
            },
          ],
        },
      });
    }
    const result = await admin("projects.project.actions", { projectId: project.id });
    expect(result.actions).toEqual([
      {
        title: "Print signs",
        quote: text,
        href: expect.stringContaining("#/chat/"),
        source: { type: "chat.conversation", id: room.id, anchor: { kind: "message", id: expect.any(String) } },
      },
    ]);
    expect((await admin("projects.project.get", { projectId: project.id })).bindings).toHaveLength(1);
    const confirmed = await admin("todos.item.create", {
      list: project.scheduleId,
      title: result.actions[0].title,
      source: result.actions[0].source,
    });
    expect(confirmed.source).toMatchObject({ ...result.actions[0].source, available: true });
  } finally {
    await model.close();
    await server.stop();
  }
});
