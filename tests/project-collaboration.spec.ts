import { expect } from "@playwright/test";
import { test } from "./support/project-work";
import { startEmpty, tool } from "./support/workspace";

test.beforeEach(startEmpty);

test("one Chat thread feeds a reviewable project update without publishing the conversation", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Atlas · Import review");
  const projectId = project.id;
  const room = await tool(request, "chat_conversation_create", {
    kind: "space",
    name: "Atlas engineering",
    people: [],
  });
  const task = await tool(request, "todos_item_create", {
    title: "Verify the import sample",
    list: project.scheduleId,
  });
  await tool(request, "projects_project_bind", {
    projectId,
    resource: { workspace: project.workspaceId, type: "chat.conversation", id: room.id },
    bindingRole: "chat_space",
  });
  const get = () => tool(request, "projects_project_get", { projectId });
  const path = "/#/projects/p/" + projectId + "?section=";
  const shot = (name: string) => page.screenshot({ path: info.outputPath(name + ".png"), animations: "disabled" });
  await page.goto(path + "progress&task=" + task.id);
  const discussion = page.locator(".pc-discussion");
  await discussion.getByRole("combobox").selectOption(room.id);
  await discussion.getByRole("textbox").fill("Can you send a private validation sample?");
  await shot("01-task-audience");
  await discussion.getByRole("button", { name: "Send message", exact: true }).click();
  await expect(discussion.locator(".pc-message").last()).toContainText("private validation sample");
  await shot("02-task-thread");
  const [ref] = (await get()).threads;
  expect(ref.taskId).toBe(task.id);
  await page.goto("/#/chat/c/" + room.id + "/t/" + ref.root);
  await expect(discussion).toHaveCount(0);
  await expect(page.getByText("Can you send a private validation sample?", { exact: false }).first()).toBeVisible();
  const reply = page.getByRole("textbox", { name: "Reply in thread", exact: true });
  await expect(page.locator(".ow-rc-actions").first()).toContainText("Open the task");
  await reply.fill("Sent via our internal folder.");
  await reply.press("Enter");
  await expect(page.getByText("Sent via our internal folder.", { exact: true }).first()).toBeVisible();
  await expect(page.getByRole("link", { name: /2 replies/ }).first()).toBeVisible();
  await shot("03-chat-thread");
  await page.goto("/#/tasks/item/" + task.id);
  await expect(discussion).toContainText("Sent via our internal folder.");
  await discussion.scrollIntoViewIfNeeded();
  await shot("03b-global-tasks");
  await page.goto(path + "communication");
  await page.locator(".pc-thread summary").click();
  await expect(discussion).toContainText("Sent via our internal folder.");
  await shot("04-communication");
  await discussion.locator(".pc-message").last().getByRole("button", { name: "Submit update" }).click();
  await expect(discussion.getByRole("button", { name: "Withdraw update" })).toBeVisible();
  await shot("05-submission");
  expect((await get()).progress.updates).toEqual([]);
  await discussion.getByRole("button", { name: "Withdraw update" }).click();
  await expect(discussion.getByRole("button", { name: "Submit update" }).first()).toBeVisible();
  await discussion.locator(".pc-message").last().getByRole("button", { name: "Submit update" }).click();
  await expect.poll(async () => (await get()).progress.pending.length).toBe(1);
  const digest = Promise.withResolvers<void>();
  await page.route("**/capabilities/projects.project.digest", async (route) => {
    await digest.promise;
    await route.continue();
  });
  await page.goto(path + "overview");
  const summary = page.locator(".pd-updates");
  await expect(summary.locator(".pc-reference a").first()).toHaveText(task.title);
  await expect(summary.getByRole("link", { name: "View original" })).toHaveAttribute("href", /\/t\/[^/]+\/m\//);
  const chat = page.locator(".po-side .po-chat");
  await expect(chat).toBeVisible();
  const loading = page.locator(".po-summary > [role=progressbar]");
  await expect(loading).toBeVisible();
  const chatTop = (await chat.boundingBox())!.y;
  digest.resolve();
  await expect(loading).toHaveCount(0);
  expect((await chat.boundingBox())!.y).toBeCloseTo(chatTop, 0);
  await shot("06-overview");
  await summary.getByRole("button", { name: "Share progress" }).click();
  await expect(summary.locator("textarea")).toHaveValue("Completed 0 of 1 · Open 1 · Overdue 0");
  expect((await chat.boundingBox())!.y).toBeCloseTo(chatTop, 0);
  await summary.locator("textarea").fill("Import verification has started. Review is scheduled after validation.");
  await shot("07-review");
  await summary.getByRole("button", { name: "Confirm and share" }).click();
  await expect(summary.locator("article")).toContainText("Import verification");
  await shot("08-published");
  const result = await get();
  expect(result.progress.pending).toEqual([]);
  expect(result.progress.updates).toHaveLength(1);
  expect(JSON.stringify(result.progress.updates)).not.toContain("internal folder");
  expect(result.threads).toEqual([ref]);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(path + "progress&task=" + task.id);
  await expect(discussion).toContainText("Sent via our internal folder.");
  await discussion.scrollIntoViewIfNeeded();
  await shot("09-phone-discussion");
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("the private summary follows live tasks and sharing never requires a written post", async ({
  page,
  request,
  projects,
}, info) => {
  const project = await projects.create("Atlas · Weekly review");
  const makeTask = (title: string) => tool(request, "todos_item_create", { title, list: project.scheduleId });
  const first = await makeTask("Check the sample");
  const second = await makeTask("Prepare the internal handoff");
  const get = () => tool(request, "projects_project_get", { projectId: project.id });
  const shot = (name: string) => page.screenshot({ path: info.outputPath(name + ".png"), animations: "disabled" });
  await page.goto("/#/projects/p/" + project.id + "?section=overview");
  const summary = page.locator(".pd-updates");
  const live = summary.locator(".pc-live");
  const share = summary.getByRole("button", { name: "Share progress", exact: true });
  const confirm = summary.getByRole("button", { name: "Confirm and share" });
  const preview = summary.getByRole("textbox", { name: "Project progress", exact: true });
  const refresh = summary.getByRole("button", { name: "Refresh", exact: true });
  const counts = page.locator(".po-counts strong");
  await expect(counts).toHaveText(["0", "2", "0"]);
  await expect(live).toContainText("Only confirmed updates are shared");
  await expect(page.locator(".pb-section")).toHaveCount(0);
  await expect(preview).toHaveCount(0);
  await shot("01-private");
  await tool(request, "todos_item_complete", { item: first.id });
  const updated = "Completed 1 of 2 · Open 1 · Overdue 0";
  await expect(counts).toHaveText(["1", "1", "0"]);
  await expect(page.locator(".po-focus")).toContainText("Prepare the internal handoff");
  expect((await get()).progress.updates).toEqual([]);
  await shot("02-live");
  await share.press("Enter");
  await expect(preview).toBeFocused();
  await expect(preview).toHaveValue(updated);
  await expect(confirm).toBeEnabled();
  await shot("03-prepared");
  await tool(request, "todos_item_complete", { item: second.id });
  await expect(refresh).toBeVisible();
  await expect(confirm).toBeDisabled();
  await expect(preview).toHaveValue(updated);
  await summary.scrollIntoViewIfNeeded();
  await shot("04-changed");
  await refresh.click();
  const ready = "Completed 2 of 2 · Open 0 · Overdue 0";
  await expect(preview).toHaveValue(ready);
  await summary.getByRole("combobox").selectOption("atRisk");
  await confirm.click();
  await expect(summary.locator("article")).toContainText(ready);
  await expect(summary.locator("article .pc-chip")).toBeVisible();
  await expect(live).toContainText("Completed since the last share · 0");
  await shot("05-shared");
  const next = await makeTask("Verify the final measurements");
  await tool(request, "todos_item_complete", { item: next.id });
  await expect(live).toContainText("Completed since the last share · 1");
  await expect(summary.locator("article")).toContainText(ready);
  await page.setViewportSize({ width: 390, height: 844 });
  await summary.scrollIntoViewIfNeeded();
  await shot("06-phone");
  await share.click();
  // A historical risk with no requested follow-up must not turn the whole update into a new task.
  await expect(page.locator(".pc-follow > header")).toHaveCount(0);
  await expect(summary.getByRole("combobox")).toHaveValue("");
  await expect(confirm).toBeDisabled();
  await preview.fill("Keep my note");
  const last = await makeTask("Check the envelope");
  await expect(refresh).toBeVisible();
  await refresh.click();
  await tool(request, "projects_work_change", {
    projectId: project.id,
    expectedVersion: (await get()).version,
    changes: [{ taskId: last.id, field: "priority", previous: [], values: ["high"] }],
  });
  await expect(summary.locator(".pc-stale")).toContainText("High priority 1");
  await expect(confirm).toBeDisabled();
  await shot("07-priority-changed");
  await refresh.click();
  await expect(preview).toHaveValue("Keep my note");
  await summary.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(share).toBeFocused();
  await share.click();
  await expect(preview).toHaveValue(/Completed 3 of 4/);
  expect((await get()).progress.updates.map((row: { text: string }) => row.text)).toEqual([ready]);
});
