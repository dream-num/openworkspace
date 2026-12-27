import { expect, type APIRequestContext } from "@playwright/test";
import { test, type TestProjects } from "./support/project-work";
import { startEmpty, tool } from "./support/workspace";
import { resetPreferences, setLanguage } from "./support/localization";

test.beforeEach(startEmpty);
test.afterEach(resetPreferences);

async function release(projects: TestProjects, request: APIRequestContext, title = "Atlas · Product launch", review = "Approve print samples") {
  const project = await projects.create(title);
  const items = [];
  for (const [i, title] of ["Check final artwork", review, "Send to production"].entries()) {
    items.push(await tool(request, "todos_item_create", { list: project.scheduleId, title,
      planned: { start: "2027-04-08T" + (10 + i) + ":00", end: "2027-04-08T" + (12 + i) + ":00", timeZone: "Asia/Shanghai" } }));
  }
  const read = () => tool(request, "projects_project_get", { projectId: project.id });
  const [a, b] = items;
  const plan = {
    milestones: [{ id: "launch", title: "Press check", taskIds: [b.id], date: "2027-04-10", done: false }],
    dependencies: [{ before: a.id, after: b.id }],
    work: { fields: [{ id: "brief", kind: "text", name: "Brief", options: [] }, { id: "score", kind: "percent", name: "Score", options: [] }],
      stages: [{ id: "planned", name: "To do", color: "slate" }, { id: "active", name: "In progress", color: "blue" },
        { id: "review", name: "Review", color: "purple" }],
      rows: [{ taskId: b.id, stage: "active", values: [] }], views: [],
      gates: [{ taskId: b.id, stage: "review", dependencies: true, required: ["brief"] }] },
  };
  await tool(request, "projects_project_update", { projectId: project.id, expectedVersion: (await read()).version, plan });
  return { project, a, b, read, path: "/#/projects/p/" + project.id + "?section=" };
}

test("team load and blocking reasons open the same task and preserve a reply", async ({ request, page, projects }, info) => {
  const { project, a, b, path, read } = await release(projects, request);
  await page.goto("/#/projects/team/" + project.id);
  const controls = page.locator(".pr-focus-tools");
  await expect(page.locator(".pr-focus-row")).toHaveCount(3);
  await page.screenshot({ path: info.outputPath("team.png") });
  await controls.getByRole("button", { name: /Workload/ }).click();
  await expect(page.locator(".pr-load-row").first()).toBeVisible();
  await expect(page.locator(".pr-load-row").first()).toContainText("Overlapping tasks · 3");
  await page.screenshot({ path: info.outputPath("workload.png") });
  await controls.getByRole("button", { name: /Blocked/ }).click();
  await expect(page.locator(".pr-focus-row")).toHaveCount(1);
  await page.getByRole("link", { name: b.title }).click();
  const drawer = page.locator(".pw-drawer");
  await expect(drawer.locator(".pr-check")).toContainText(a.title);
  await expect(drawer.locator(".pr-check")).toContainText("Brief");
  await page.screenshot({ path: info.outputPath("handoff.png") });
  const discussion = drawer.locator(".pd-updates");
  const text = discussion.getByRole("textbox");
  await text.fill("Check the trim and fold.");
  await text.press("Control+Enter");
  await discussion.getByRole("button", { name: "Reply" }).click();
  await text.fill("Trim checked. Fold still pending.");
  await text.press("Control+Enter");
  await expect(discussion.locator("article blockquote")).toContainText("Check the trim");
  await page.reload();
  await expect(discussion.locator("article blockquote")).toContainText("Check the trim");
  await discussion.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("reply.png") });
  const posts = (await read()).plan.posts;
  expect(posts[1].replyTo).toBe(posts[0].id);
  await page.goto(path + "delivery");
  await expect(page.locator(".pd-delivery")).toBeVisible();
  await expect(page.locator(".pd-task a", { hasText: b.title })).toHaveAttribute("href", path.slice(1) + "progress&task=" + b.id);
  await page.locator(".pd-rules > summary").click();
  await expect(page.getByRole("combobox", { name: "Apply to task" })).toHaveValue(b.id);
  const review = page.locator(".pd-stage").filter({ has: page.locator("legend").filter({ hasText: "Review" }) });
  await review.locator(".pr-conditions summary").click();
  await expect(review.getByRole("checkbox", { name: "Brief" })).toBeChecked();
  await review.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("rules.png") });
  await page.goto(path + "progress");
  await page.locator(".pw-tools").getByRole("button", { name: "Fields" }).click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByRole("button", { name: "Edit · Brief" }).click();
  await expect(dialog.getByRole("button", { name: "Delete", exact: true })).toBeDisabled();
  await expect(dialog).toContainText("Stage · Review");
  await page.screenshot({ path: info.outputPath("protected-field.png") });
});

test("a rectangular paste is atomic and Space opens a board card", async ({ request, page, projects }, info) => {
  const { path, read } = await release(projects, request, "Studio · Packaging", "Proofread the packaging");
  await page.goto(path + "progress");
  const cell = page.locator(".pt-entry").first().getByRole("button", { name: /^Brief · / });
  await cell.scrollIntoViewIfNeeded();
  const paste = (value: string) => cell.evaluate((element, data) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", data);
    element.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  }, value);
  await paste("Do not save\t80\nDo not save\t20\tOverflow");
  await expect(page.getByText(/No changes were saved/)).toBeVisible();
  expect((await read()).plan.work.rows[0].values).toEqual([]);
  await paste("Press-ready\t80\nFinishing\t20");
  await expect(cell).toContainText("Press-ready");
  await expect(page.locator(".pt-entry").nth(1)).toContainText("Finishing");
  await page.screenshot({ path: info.outputPath("paste.png") });
  await page.reload();
  await expect(cell).toContainText("Press-ready");
  await page.locator(".pt-switch").getByRole("button", { name: "Board" }).click();
  await expect(page.locator(".pw-card")).toHaveCount(3);
  await page.screenshot({ path: info.outputPath("board.png") });
  await page.locator(".pw-title").first().press("Space");
  await expect(page.locator(".pw-drawer")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.locator(".pw-tools").getByRole("button", { name: "Filter & sort" }).click();
  const dialog = page.locator(".pw-dialog");
  await dialog.getByRole("button", { name: "Add filter" }).click();
  await dialog.getByLabel("Field", { exact: true }).selectOption("due");
  await dialog.getByLabel("Condition", { exact: true }).selectOption("inWeek");
  await page.screenshot({ path: info.outputPath("relative.png") });
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(page.locator(".pw-card")).toHaveCount(0);
});

test("a reusable layout starts clean and the narrow team overview fits both languages", async ({ request, page, projects }, info) => {
  const { project, b } = await release(projects, request, "Aurora · Print campaign", "Review the campaign proof");
  await page.goto("/#/projects");
  await page.getByRole("button", { name: "New project", exact: true }).click();
  await page.getByLabel("Project name", { exact: true }).fill("Orion · Production");
  await page.locator(".pr-template summary").click();
  await page.getByLabel("Choose a project").selectOption(project.id);
  await expect(page.locator(".pr-template")).toContainText("In progress");
  await page.screenshot({ path: info.outputPath("layout.png") });
  await page.getByRole("button", { name: "Create", exact: true }).click();
  await expect(page).toHaveURL(/#\/projects\/p\//);
  const projectId = page.url().split("/p/")[1].split("?")[0];
  projects.track(projectId);
  const next = await tool(request, "projects_project_get", { projectId });
  expect(next.plan.work.fields).toHaveLength(2);
  expect(next.plan.work.rows).toEqual([]);
  expect(next.plan.work.gates).toBeUndefined();
  expect(next.plan.milestones[0].taskIds).toEqual([]);
  await page.goto("/#/projects/focus");
  await expect(page.locator(".pr-focus-tools button").first()).toHaveAttribute("aria-pressed", "true");
  await page.locator(".pr-focus-tools").getByRole("button", { name: /Blocked/ }).click();
  await expect(page.locator(".pr-focus-row").first()).toBeVisible();
  await page.screenshot({ path: info.outputPath("focus.png") });
  await setLanguage(request, "zh-CN");
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?pack=slack#/projects/team/" + project.id);
  await expect(page.locator(".pr-focus-row")).toHaveCount(3);
  await page.evaluate(() => { document.documentElement.dataset.theme = "dark"; document.documentElement.style.colorScheme = "dark"; });
  await page.screenshot({ path: info.outputPath("mobile-team.png") });
  await page.getByRole("link", { name: b.title }).click();
  await expect(page.locator(".pr-check")).toContainText("Brief");
  await page.screenshot({ path: info.outputPath("mobile-review.png") });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
test("a scheduled report remains an unpublished, local-time Studio draft with optional AI", async ({ request, page, projects }, info) => {
  const { path, project } = await release(projects, request, "Spring catalogue", "Check the cover proof");
  await page.goto(path + "delivery");
  await page.locator(".pd-tool > summary", { hasText: "Draft weekly report" }).click();
  const schedule = page.locator(".pr-weekly");
  await schedule.locator("summary").click();
  await expect(schedule.getByRole("checkbox")).toHaveCount(0);
  await schedule.getByRole("combobox").first().selectOption("4");
  await schedule.getByRole("combobox").last().selectOption("16");
  await schedule.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("weekly-schedule.png") });
  await schedule.getByRole("button", { name: /Studio draft/ }).click();
  const href = await schedule.getByRole("link", { name: "Open Studio" }).getAttribute("href");
  const id = href!.split("/").pop();
  const flow = await tool(request, "automation_flow_get", { id });
  expect(flow.enabled).toBe(false);
  expect(flow.definition.schedule.cron).toBe("0 16 * * 4");
  expect(flow.definition.document.metadata.schedule.timeZone).toBeTruthy();
  expect(flow.definition.do[0].progress.with).toMatchObject({ projectId: project.id, weekly: true, useModel: false });
  const checked = await tool(request, "automation_flow_verify", { id, revision: flow.draftRevision });
  expect(checked.findings.filter((finding: { severity: string }) => finding.severity === "error")).toEqual([]);
});
test("project dependencies share a readable overview and a delay can be previewed without rescheduling", async ({ request, page, projects }, info) => {
  const { a, b, path, project } = await release(projects, request, "Atlas · Dispatch", "Release the final proof");
  const other = await projects.create("Atlas · Distribution");
  await tool(request, "todos_item_create", { title: "Reserve transport", list: other.scheduleId });
  await tool(request, "projects_project_bind", { projectId: project.id, title: other.title,
    resource: { workspace: project.workspaceId, type: "projects.project", id: other.id }, bindingRole: "supporting" });
  await page.goto("/#/projects/team/" + project.id);
  await expect(page.locator(".pr-focus-row")).toHaveCount(4);
  await expect(page.locator(".pr-focus-row").filter({ hasText: other.title })).toContainText("Reserve transport");
  await page.goto(path + "progress&task=" + a.id);
  const preview = page.locator(".pr-impact");
  await preview.locator("summary").click();
  await expect(preview).toContainText("Press check");
  await preview.evaluate(node => node.scrollIntoView({ block: "center" }));
  await page.screenshot({ path: info.outputPath("impact.png") });
  const result = await tool(request, "projects_work_query", { projectIds: [project.id], downstreamOf: a.id,
    finishAt: "2027-04-12T02:00:00Z" });
  expect(result.items).toMatchObject([{ taskId: b.id, projectedEnd: "2027-04-12T04:00:00.000Z", milestones: ["launch"] }]);
  expect((await tool(request, "todos_item_get", { item: b.id })).version).toBe(b.version);
});

test("project updates keep a single stage editor on narrow screens and respect disabled tools", async ({ request, page, projects }, info) => {
  const { path } = await release(projects, request, "Product design · 2027", "Review the production layout");
  await setLanguage(request, "zh-CN");
  await page.route("**/workspace-api/session", async route => {
    const response = await route.fetch();
    const session = await response.json();
    await route.fulfill({ response, json: { ...session, modelsConfigured: false, enabledSuites: ["workspace.core", "projects.core"] } });
  });
  await page.goto("/?pack=slack" + path.slice(1) + "delivery");
  const rules = page.locator(".pd-rules");
  await expect(rules).toBeVisible();
  await expect(page.locator(".pd-tool")).toHaveCount(1);
  await page.locator(".pd-tool > summary").click();
  await expect(page.locator(".pr-weekly")).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("updates-zh.png") });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(() => { document.documentElement.dataset.theme = "dark"; document.documentElement.style.colorScheme = "dark"; });
  await rules.locator("> summary").click();
  await expect(rules.locator("fieldset")).toHaveCount(1);
  await rules.locator(".pr-conditions summary").click();
  await rules.scrollIntoViewIfNeeded();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: info.outputPath("updates-mobile.png") });
});
