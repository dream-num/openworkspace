import { expect, test } from "@playwright/test";
import { calendarDays } from "../platform/intl/src/time";
import { call, prepareAccounts, sessionUserId, visit } from "./support/accounts";
import { expectReadableHover } from "./support/contrast";
import { chooseLayout } from "./support/project-work";
import { finishProjects } from "./support/projects";

test.use({ hasTouch: true });

test("the project team shows individual cards and the full roster without moving access controls", async ({
  browser,
}, info) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper", "Katherine Johnson");
  const [admin, ada, grace, katherine] = accounts;
  const active: string[] = [];
  try {
    const participants = await Promise.all(
      [admin, grace, katherine].map(async (page) => ({
        userId: await sessionUserId(page),
        role: "contributor",
      })),
    );
    const project = await call<{ id: string }>(ada, "projects.project.create", {
      title: "Team roster " + Date.now(),
      participants,
    });
    active.push(project.id);
    await visit(ada, "#/projects/p/" + project.id + "?section=overview");
    const team = ada.getByRole("group", { name: "Project team" });
    const more = team.getByRole("button", { name: "Project team" });
    await expect(more).toHaveText("+1");
    const faces = team.locator(".pc-face .pc-trigger");
    await expect(faces).toHaveCount(3);
    const access = ada.getByTestId("goal-share-btn");
    await ada.clock.install();
    const before = await access.boundingBox();
    await faces.first().hover();
    const card = team.getByRole("dialog");
    await expect(card).toBeInViewport();
    expect(await access.boundingBox()).toEqual(before);
    await faces.first().click();
    await faces.nth(1).hover();
    await ada.clock.fastForward(500);
    await expect(card).toHaveCount(1);
    await expect(faces.first()).toHaveAttribute("aria-expanded", "true");
    await expect(faces.nth(1)).toHaveAttribute("aria-expanded", "false");
    await ada.keyboard.press("Escape");
    await expect(card).toBeHidden();
    await more.click();
    const roster = ada.getByRole("list", { name: "Project team" });
    await expect(roster.getByRole("listitem")).toHaveCount(4);
    await roster.locator(".pc-trigger").last().focus();
    await expect(roster.getByRole("dialog")).toBeInViewport();
    await info.attach("team-roster", { body: await ada.screenshot(), contentType: "image/png" });
    await ada.keyboard.press("Escape");
    await expect(roster.getByRole("dialog")).toBeHidden();
    await expect(roster).toBeVisible();
    await ada.keyboard.press("Escape");
    await expect(roster).toBeHidden();
    await ada.setViewportSize({ width: 390, height: 844 });
    await expect(faces).toHaveCount(1);
    await expect(more).toHaveText("+3");
    await more.tap();
    await expect(roster).toBeInViewport();
    await expect(roster.getByRole("listitem")).toHaveCount(4);
  } finally {
    await finishProjects(accounts, ada, active);
  }
});

test("project approvals keep inspection local and require confirmation to link or unlink", async ({ browser }) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [admin, ada, grace] = accounts;
  const active: string[] = [];
  try {
    const title = "Launch approval " + Date.now();
    const template = await call<{ id: string }>(admin, "approvals.template.create", {
      name: title,
      category: "finance",
      publish: true,
      formSchema: { fields: [{ id: "amount", label: "Amount", type: "number", required: true }] },
      chainSpec: {
        nodes: [
          {
            id: "review",
            kind: "step",
            label: "Review",
            mode: "any_one",
            target: { kind: "users", userIds: [await sessionUserId(ada)] },
          },
        ],
      },
    });
    const request = await call<{ id: string }>(grace, "approvals.request.create", {
      templateId: template.id,
      title,
      formValues: { amount: 100 },
    });
    const project = await call<{ id: string }>(ada, "projects.project.create", {
      title,
      participants: [{ userId: await sessionUserId(grace), role: "observer" }],
    });
    active.push(project.id);
    for (const link of ["#/projects/records", "#/projects/retired-id", "#/projects?decision=retired-id"]) {
      await visit(ada, link);
      await expect(ada.locator(".prj-main").getByRole("link", { name: new RegExp(title) })).toBeVisible();
      await expect(ada.locator('a[href="#/projects/records"]')).toHaveCount(0);
    }
    await visit(ada, "#/projects/p/" + project.id + "?section=approvals");
    await ada.getByRole("button", { name: "Link existing request" }).click();
    const row = ada.locator(".psect-picker .psect-row").filter({ hasText: title });
    await row.locator(".pc-trigger").focus();
    await expect(row.getByRole("dialog", { name: "Grace Hopper" })).toBeInViewport();
    await ada.keyboard.press("Escape");
    const candidate = row.getByRole("button", { name: new RegExp(title) });
    const confirm = ada.getByRole("button", { name: "Confirm link" });
    await expect(confirm).toBeDisabled();
    await candidate.click();
    await expect(candidate).toHaveAttribute("aria-pressed", "true");
    await expect(ada.locator(".prq-item")).toHaveCount(0);
    await ada.locator(".prq-link input").fill(title);
    await expect(confirm).toBeDisabled();
    await candidate.click();
    await expectReadableHover(confirm);
    await confirm.click();
    const linked = ada.getByTestId("goal-oa-approval-" + request.id);
    await expect(linked).toContainText(title);
    await expect(ada.locator('[data-testid^="goal-linked-decision-"]')).toHaveCount(0);
    const original = ada.url();
    await linked.locator("time").click();
    const preview = ada.locator(".prq-preview");
    await expect(preview).toBeHidden();
    await ada.getByRole("button", { name: /Needs my action/ }).click();
    await linked.getByRole("button", { name: title }).click();
    await expect(preview.locator(".prq-answers")).toContainText("100");
    await expect(preview.locator(".prq-steps")).toContainText("Ada Lovelace");
    await preview.getByRole("button", { name: "Unlink" }).click();
    await expect(ada.getByRole("button", { name: "Keep linked" })).toBeFocused();
    await ada.keyboard.press("Escape");
    const full = preview.getByRole("link", { name: "Handle in Approval Center" });
    await expectReadableHover(full);
    await expect(full).toHaveAttribute("href", "#/approvals/" + request.id);
    const [tab] = await Promise.all([ada.context().waitForEvent("page"), full.click()]);
    await expect(tab.locator("body")).toContainText(title);
    await tab.close();
    await ada.bringToFront();
    await expect(ada).toHaveURL(original);
    await expect(preview).toBeVisible();
    await ada.keyboard.press("Escape");
    await expect(linked).toBeVisible();
    await ada.locator(".prj-tabs").getByRole("button", { name: "Overview" }).click();
    const url = ada.url();
    // The next step names its active reviewer. The request list identifies the requester.
    for (const [area, name] of [
      [".po-focus", "Ada Lovelace"],
      [".po-approvals", "Grace Hopper"],
    ]) {
      const card = ada.locator(area);
      await expect(card.locator(".pc-chip-name")).toHaveText(name);
      await card.locator(".pc-chip-name").tap();
      await expect(card.getByRole("dialog", { name })).toBeInViewport();
      await ada.keyboard.press("Escape");
      await expect(ada).toHaveURL(url);
      await expect(card.getByRole("link")).toContainText(title);
    }
    await visit(ada, "#/projects/p/" + project.id + "?section=approvals");
    await visit(grace, "#/projects/p/" + project.id + "?section=approvals");
    await grace.getByRole("button", { name: /Waiting on others/ }).click();
    await grace.locator(".prq-name button").click();
    await expect(grace.locator(".prq-preview")).toBeVisible();
    await expect(grace.locator(".prq-unlink")).toHaveCount(0);
    await expect(grace.getByTestId("goal-start-approval-btn")).toHaveCount(0);
    await grace.keyboard.press("Escape");
    await call(grace, "approvals.request.withdraw", { id: request.id, reason: "Budget changed" });
    await ada.locator(".prq .psect-tools button").first().click();
    await ada.getByRole("button", { name: /Closed/ }).click();
    await expect(linked.locator(".prq-stage .pc-chip")).toHaveCount(0);
    await linked.getByRole("button", { name: title }).click();
    await expect(preview.locator("[data-step=active]")).toHaveCount(0);
    await preview.getByRole("button", { name: "Unlink" }).click();
    await ada.getByRole("button", { name: "Confirm unlink" }).click();
    await expect(linked).toHaveCount(0);
    const record = await call<{ status: string }>(grace, "approvals.request.get", { id: request.id });
    expect(record.status).toBe("withdrawn");
  } finally {
    await finishProjects(accounts, ada, active);
  }
});

test("the project header stays in place and inspecting a person leaves the current task alone", async ({
  browser,
}, info) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [, page, grace] = accounts;
  const active: string[] = [];
  try {
    const today = calendarDays("UTC").today;
    const task = await call<{ id: string }>(page, "todos.item.create", {
      title: "Review launch materials",
      planned: { start: today + "T09:00", end: today + "T10:00", timeZone: "UTC" },
    });
    const project = await call<{ id: string }>(page, "projects.project.create", {
      title: "Launch planning",
      summary: "Plan the release and review the launch materials.",
      participants: [{ userId: await sessionUserId(grace), role: "contributor" }],
      bindings: [{ resource: { workspace: "default", type: "todos.item", id: task.id }, bindingRole: "supporting" }],
    });
    active.push(project.id);
    await visit(page, "#/projects/p/" + project.id);
    const title = page.getByTestId("goal-dashboard-title");
    const tabs = page.getByRole("navigation", { name: "Launch planning" });
    const content = page.locator(".prj-body");
    const tab = (name: string) => tabs.getByRole("button", { name, exact: true });
    const scrollToEnd = () => content.press(process.platform === "darwin" ? "Meta+ArrowDown" : "Control+End");
    const records = content.getByText("Members and related records", { exact: true });
    const author = content.locator(".po-change .pc-chip").first();
    await expect(author).toBeHidden();
    await records.click();
    await expect(author.locator(".pc-chip-name")).toHaveText("Ada Lovelace");
    await expect(content.locator(".po-focus .pc-chip-name")).toHaveText("Ada Lovelace");
    const url = page.url();
    for (const width of [1240, 390]) {
      await page.setViewportSize({ width, height: 760 });
      await expect(title).toBeInViewport();
      const top = await tabs.boundingBox();
      if (width === 390) expect(top!.height).toBeLessThanOrEqual(46);
      await scrollToEnd();
      await expect.poll(() => content.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
      await expect(title).toBeInViewport();
      expect((await tabs.boundingBox())!.y).toBe(top!.y);
      expect(await content.evaluate((el) => el.scrollWidth)).toBe(await content.evaluate((el) => el.clientWidth));
      await author.locator(".pc-chip-name").hover();
      await expect(author.getByRole("dialog")).toBeInViewport({ ratio: 0.99 });
      await page.screenshot({ path: info.outputPath("project-" + width + ".png"), animations: "disabled" });
      await page.keyboard.press("Escape");
      await expect(author.getByRole("dialog")).toBeHidden();
      await expect(page).toHaveURL(url);
      await tabs.locator(".prj-overflow").click();
      await page.locator(".prj-menu").getByRole("button", { name: "Members & access", exact: true }).click();
      await expect(content.locator(".prj-team")).toBeVisible();
      expect(await content.evaluate((el) => el.scrollTop)).toBe(0);
      await tab("Overview").click();
      await records.click();
      await expect(author).toBeVisible();
    }
    const member = content.locator(".po-extra .pc-chip").filter({ hasText: "Grace Hopper" });
    await member.locator(".pc-chip-name").tap();
    await expect(member.getByRole("dialog")).toBeInViewport();
    await page.keyboard.press("Escape");
    await expect(page).toHaveURL(url);
    await tab("Progress").click();
    const plan = page.getByRole("button", { name: "Project plan" });
    await expect(plan).toHaveAttribute("aria-expanded", "false");
    await expect(plan).toHaveAccessibleDescription("0 of 1 tasks complete");
    await expect(content.locator(".pt-entry")).toBeInViewport();
    await chooseLayout(page, "Gantt");
    await expect(content.getByRole("button", { name: "Compare plan" })).toHaveCount(0);
    const row = content.locator(".pt-byline .pc-chip");
    await row.locator(".pc-trigger").focus();
    await expect(row.getByRole("dialog")).toBeInViewport();
    await page.keyboard.press("Escape");
    await expect(page.locator(".pt-task-name")).toHaveCount(0);
    await content.locator(".pt-caption bdi").click();
    await expect(page.locator(".pt-task-name")).toBeVisible();
    await page.keyboard.press("Escape");
    await tabs.locator(".prj-overflow").click();
    await page.getByRole("button", { name: "Relationship graph", exact: true }).click();
    const node = content.locator(".pg-node[data-kind=person]").filter({ hasText: "Grace Hopper" });
    await expect(node).toBeVisible();
    const selected = await node.getAttribute("aria-pressed");
    await node.locator(".pc-chip-name").hover();
    await expect(node.getByRole("dialog")).toBeInViewport();
    await expect(node).toHaveAttribute("aria-pressed", selected!);
    await page.keyboard.press("Escape");

    await page.setViewportSize({ width: 640, height: 400 });
    await tabs.locator(".prj-overflow").click();
    await expect(page.locator(".prj-menu")).toBeInViewport({ ratio: 0.99 });
    await page.screenshot({ path: info.outputPath("landscape-menu.png"), animations: "disabled" });
    await page.locator(".prj-menu").getByRole("button", { name: "Members & access", exact: true }).click();
    await expect(content.locator(".prj-team")).toBeVisible();
    expect((await tabs.boundingBox())!.height).toBeLessThanOrEqual(46);
    await scrollToEnd();
    await expect.poll(() => content.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    await expect(tab("Members & access")).toBeInViewport();
    await expect(title).toBeInViewport();
  } finally {
    await finishProjects(accounts, page, active);
  }
});
