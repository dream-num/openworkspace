import { expect, test } from "@playwright/test";
import { api, call, prepareAccounts, sessionUserId, setAccountLanguage, visit } from "./support/accounts";
import { expectReadableHover } from "./support/contrast";
import { chooseLayout } from "./support/project-work";
import { finishProjects } from "./support/projects";

test("a project starts with one owner and only offers people who have not been picked", async ({ browser }, info) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper", "Katherine Johnson");
  const [, ada, grace] = accounts;
  const active: string[] = [];
  try {
    await ada.setViewportSize({ width: 1100, height: 690 });
    await visit(ada, "#/projects");
    const start = ada.getByRole("button", { name: "New project", exact: true });
    await expectReadableHover(start);
    await start.click();
    const dialog = ada.locator(".prj-dialog");
    await dialog.getByLabel("Project name", { exact: true }).fill("Launch planning");
    await expect(dialog.locator(".prj-owner")).toContainText("Ada Lovelace");
    const picker = dialog.getByRole("combobox", { name: "Stakeholders" });
    await picker.click();
    const option = dialog.getByRole("option").filter({ hasText: "Grace Hopper" });
    await expect(option).toBeVisible();
    await expect(dialog.getByRole("option").filter({ hasText: "Ada Lovelace" })).toHaveCount(0);
    for (const width of [1100, 390]) {
      await ada.setViewportSize({ width, height: 690 });
      await picker.scrollIntoViewIfNeeded();
      await expect(dialog.locator(".pp-popup:popover-open")).toBeInViewport({ ratio: 0.99 });
      await expect(dialog.getByRole("option").first()).toBeInViewport({ ratio: 0.99 });
      await ada.screenshot({ path: info.outputPath("people-" + width + ".png"), animations: "disabled" });
    }
    await picker.fill("Grace Hopper");
    await option.locator(".pp-avatar").hover();
    await expect(option.locator(".pc-popup")).toBeInViewport({ ratio: 0.99 });
    await ada.keyboard.press("Escape");
    await expect(option.locator(".pc-popup")).toBeHidden();
    await expect(picker).toBeFocused();
    await option.locator(".pp-name").click();
    await expect(dialog.getByRole("button", { name: "Remove Grace Hopper" })).toHaveCount(1);
    await picker.fill("Grace Hopper");
    await expect(dialog.getByRole("listbox")).toContainText("No one found");
    await picker.press("Escape");
    const group = dialog.getByRole("checkbox", { name: /Create a group with/ });
    await group.check();
    const mail = dialog.getByRole("checkbox", { name: "Enable group email" });
    const mark = mail.locator("..").locator("svg");
    const welcome = dialog.getByRole("checkbox", { name: /Post a welcome message/ });
    await expect(mail).not.toBeChecked();
    await expect(mark).toBeHidden();
    await expect(welcome).toHaveCount(0);
    await mail.check();
    await expect(welcome).toBeVisible();
    await expect(mark).toBeVisible();
    await ada.screenshot({ path: info.outputPath("group-options.png"), animations: "disabled" });
    await group.uncheck();
    const submit = dialog.getByRole("button", { name: "Create", exact: true });
    for (const theme of ["light", "dark"]) {
      await ada.evaluate((value) => {
        document.documentElement.dataset.theme = value;
      }, theme);
      await expectReadableHover(submit);
    }
    const created = ada.waitForResponse((response) => response.url().endsWith("/projects.project.create"));
    await submit.click();
    const project = await (await created).json();
    active.push(project.id);
    expect(project.participants).toHaveLength(2);
    expect(project.participants).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ userId: await sessionUserId(ada), role: "owner" }),
        expect.objectContaining({ userId: await sessionUserId(grace), role: "contributor" }),
      ]),
    );

    await ada.locator(".prj-overflow").click();
    await ada.locator(".prj-menu").getByRole("button", { name: "Members & access", exact: true }).click();
    await ada.getByRole("button", { name: "Add stakeholder", exact: true }).click();
    const team = ada.locator(".prj-team-dialog");
    await team.getByRole("combobox", { name: "Search by name or email" }).click();
    await expect(team.getByRole("option").filter({ hasText: "Katherine Johnson" })).toBeVisible();
    await expect(team.getByRole("option").filter({ hasText: /Ada Lovelace|Grace Hopper/ })).toHaveCount(0);
    await expect(team.locator(".pp-popup:popover-open")).toBeInViewport({ ratio: 0.99 });
    await ada.screenshot({ path: info.outputPath("stakeholders-390.png"), animations: "disabled" });
    await ada.keyboard.press("Escape");
    await expect(team.getByRole("listbox")).toBeHidden();
    await expect(team).toBeVisible();
  } finally {
    await finishProjects(accounts, ada, active);
  }
});

test("an observer can browse a project calendar without starting a draft", async ({ browser }) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Katherine Johnson");
  const [, ada, observer] = accounts;
  const active: string[] = [];
  try {
    const project = await call<{ id: string }>(ada, "projects.project.create", {
      title: "Launch review",
      participants: [{ userId: await sessionUserId(observer), role: "observer" }],
    });
    active.push(project.id);
    await visit(observer, "#/projects/p/" + project.id + "?section=progress");
    await chooseLayout(observer, "Calendar");
    const calendar = observer.locator(".cal-embedded");
    await expect(calendar.getByText("View only", { exact: true })).toBeVisible();
    await calendar
      .locator(".cal-column")
      .first()
      .click({ position: { x: 20, y: 480 } });
    await expect(observer.getByTestId("cal-ghost-timed")).toHaveCount(0);
    await expect(observer.locator(".cal-quick-popover")).toHaveCount(0);
  } finally {
    await finishProjects(accounts, ada, active);
  }
});

test("the execution group grants reversible task access and publications have a separate audience", async ({
  browser,
}, info) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Grace Hopper", "Katherine Johnson");
  const [owner, editor, observer] = accounts;
  let teamId: string | undefined;
  const active: string[] = [];
  const shot = (page: typeof owner, name: string) =>
    page.screenshot({ path: info.outputPath(name + ".png"), animations: "disabled" });
  try {
    const member = await sessionUserId(editor);
    await visit(owner, "#/projects");
    await owner.getByRole("button", { name: "New project", exact: true }).click();
    const dialog = owner.locator(".prj-dialog");
    await dialog.getByLabel("Project name", { exact: true }).fill("Edition review");
    const picker = dialog.getByRole("combobox", { name: "Stakeholders" });
    await picker.fill("Grace Hopper");
    await dialog.getByRole("option").filter({ hasText: "Grace Hopper" }).click();
    await expect(dialog.getByRole("button", { name: "Remove Grace Hopper" })).toBeVisible();
    await expect(dialog.getByRole("checkbox", { name: /Create a group with/ })).toBeChecked();
    await shot(owner, "team-01-create");
    await dialog.getByRole("button", { name: "Create", exact: true }).scrollIntoViewIfNeeded();
    await shot(owner, "team-01b-options");
    const response = owner.waitForResponse((r) => r.url().endsWith("/projects.project.create"));
    await dialog.getByRole("button", { name: "Create", exact: true }).click();
    const project = await (await response).json();
    const projectId = project.id;
    active.push(projectId);
    await expect(dialog).toBeHidden();
    expect(project.participants).toHaveLength(1);
    const goal = () =>
      call<{ progress: { teamId: string; roomId: string }; teamMembers: { userId: string }[] }>(
        owner,
        "projects.project.get",
        { projectId },
      );
    const { progress, teamMembers } = await goal();
    teamId = progress.teamId;
    expect(progress.roomId).toBeTruthy();
    expect(teamMembers.map((row) => row.userId)).toContain(member);
    const current = await call<{ version: number }>(owner, "projects.project.get", { projectId });
    const work = {
      stages: [{ id: "review", name: "Review", color: "blue" }],
      fields: [{ id: "lead", kind: "person", name: "Lead", defaults: [member], options: [] }],
      gates: [{ stage: "review", owner: member }],
      views: [],
      rows: [],
    };
    await call(owner, "projects.project.update", { projectId, expectedVersion: current.version, work });
    await call(owner, "todos.item.create", { title: "Prepare the cover", list: project.scheduleId });
    const task = await call<{ id: string }>(owner, "todos.item.create", {
      title: "Review the internal manuscript",
      list: project.scheduleId,
      projectAssignee: member,
    });
    const route = "#/projects/p/" + projectId + "?section=";
    await visit(editor, route + "overview");
    await expect(editor.locator(".po-focus")).toContainText("My next step");
    await expect(editor.locator(".po-focus")).toContainText("Review the internal manuscript");
    await expect(editor.locator(".pc-share")).toHaveCount(0);
    await visit(editor, route + "progress&task=" + task.id);
    const discussion = editor.locator(".pc-discussion");
    await expect(discussion.locator(".pc-room")).toBeVisible();
    await shot(editor, "team-02-member");
    await discussion.getByRole("textbox").fill("The first review is complete.");
    await discussion.getByRole("button", { name: "Send message", exact: true }).click();
    await expect(discussion.locator(".pc-message").last()).toContainText("The first review is complete.");
    await discussion.locator(".pc-message").last().getByRole("button", { name: "Submit update" }).click();
    await expect(discussion.getByRole("button", { name: "Withdraw update" })).toBeVisible();
    const grant = { projectId, subject: { kind: "user", id: await sessionUserId(observer) }, progressOnly: true };
    await call(owner, "projects.project.share.grant", { ...grant, role: "viewer" });
    await visit(owner, route + "communication");
    await owner.locator(".pc-thread summary").click();
    await expect(owner.locator(".pc-message").last()).toContainText("The first review is complete.");
    await shot(owner, "team-02b-shared");
    await visit(owner, route + "people");
    await expect(owner.locator(".prj-team")).toContainText("Grace Hopper");
    await shot(owner, "team-03-access");
    await owner.locator(".prj-team").getByRole("button", { name: "Access & sharing" }).click();
    await expect(owner.locator(".pc-team")).toBeVisible();
    await expect(owner.locator(".pc-team select").first()).toBeHidden();
    await owner.locator(".pc-team > summary").press("Enter");
    await expect(owner.locator(".pc-team select").first()).toHaveValue(progress.teamId);
    await owner.setViewportSize({ width: 1440, height: 1100 });
    await expect(owner.getByText("Published updates only", { exact: true }).last()).toBeVisible();
    await shot(owner, "team-04-permissions");
    await call(owner, "projects.progress.change", {
      projectId,
      version: 2,
      action: "publish",
      text: "Ready for editorial review.",
      health: "onTrack",
      confirm: true,
      tasks: [task.id],
    });
    await setAccountLanguage(observer, "zh-CN");
    await visit(observer, route + "overview");
    await expect(observer.locator(".pc-public")).toContainText("Ready for editorial review.");
    await expect(observer.locator("body")).not.toContainText("internal manuscript");
    const visible = await call<{ updates: object[] }>(observer, "projects.progress.get", { projectId });
    expect(Object.keys(visible.updates[0]).sort()).toEqual(["at", "health", "id", "text"]);
    await shot(observer, "team-05-publication");
    await call(owner, "projects.project.share.revoke", grant);
    await observer.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(observer.locator(".dc-error")).toHaveText("内容已不可用或无权访问");
    await expect(observer.locator(".pc-public")).toHaveCount(0);
    await shot(observer, "team-06-revoked");
    const group = { id: progress.teamId, kind: "user", member };
    const canRead = async () =>
      (await editor.request.post(api("capabilities/projects.project.get"), { data: { projectId } })).ok();
    await call(owner, "organization.group.member.remove", group);
    await expect.poll(canRead).toBe(false);
    expect((await goal()).teamMembers).toEqual([]);
    // A departed member can remain in the historical definition, but cannot fill a new role.
    const update = async (change: object) => {
      const { version } = await call<{ version: number }>(owner, "projects.project.get", { projectId });
      return owner.request.post(api("capabilities/projects.project.update"), {
        data: { projectId, expectedVersion: version, work: { ...work, ...change } },
      });
    };
    const newRole = { fields: [...work.fields, { ...work.fields[0], id: "reviewer", name: "Reviewer" }] };
    expect((await update({ stages: [{ ...work.stages[0], name: "Review again" }] })).ok()).toBe(true);
    expect((await update(newRole)).status()).toBe(400);
    expect(
      (await update({ gates: [...work.gates, { stage: "review", taskId: task.id, owner: member }] })).status(),
    ).toBe(400);
    await call(owner, "organization.group.member.add", { ...group, role: "member" });
    await expect.poll(canRead).toBe(true);
    expect((await update(newRole)).ok()).toBe(true);
  } finally {
    await setAccountLanguage(observer, "en-US").catch(() => undefined);
    if (teamId) await call(owner, "organization.group.delete", { id: teamId }).catch(() => undefined);
    await finishProjects(accounts, owner, active);
  }
});

test("the progress assignee picker searches only the project and changes the task owner", async ({ browser }, info) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Grace Hopper", "Katherine Johnson");
  const [owner, editor] = accounts;
  const active: string[] = [];
  try {
    const member = await sessionUserId(editor);
    const project = await call<{ id: string; scheduleId: string }>(owner, "projects.project.create", {
      title: "Release checks",
      participants: [{ userId: member, role: "contributor" }],
    });
    active.push(project.id);
    const task = await call<{ id: string }>(owner, "todos.item.create", {
      title: "Review the cover",
      list: project.scheduleId,
    });
    await visit(owner, "#/projects/p/" + project.id + "?section=progress");
    const trigger = owner.locator(".pw-scroll .pw-owner button.ow-ui-popover-trigger").first();
    await trigger.click();
    const panel = owner.locator(".pw-assignees");
    const search = panel.getByRole("combobox");
    const results = panel.getByRole("option");
    await expect(search).toBeFocused();
    await expect(results).toHaveCount(2);
    await expect(results.first()).toContainText("Current assignee");
    await expect(results.locator(".pp-avatar")).toHaveCount(2);
    const left = (await panel.boundingBox())!;
    const box = (await panel.locator(".pw-assignee-search").boundingBox())!;
    expect(box.x - left.x).toBeGreaterThanOrEqual(8);
    expect(left.x + left.width - box.x - box.width).toBeGreaterThanOrEqual(8);
    await expect(panel.locator(".pp-end")).toBeHidden();
    await owner.screenshot({ path: info.outputPath("project-assignees.png") });
    await search.fill("Katherine");
    await expect(results).toHaveCount(0);
    await expect(panel.locator(".pp-end")).toBeVisible();
    await search.press("Enter");
    await panel.getByRole("button", { name: "Clear search" }).click();
    await expect(search).toBeFocused();
    await expect(results).toHaveCount(2);
    await expect(panel).toBeVisible();
    await search.press("Escape");
    await expect(trigger).toBeFocused();
    await trigger.press("Enter");
    await expect(search).toHaveValue("");
    await search.fill("HOPPER grace");
    await expect(results).toHaveCount(1);
    await expect(results.first()).toContainText("Grace Hopper");
    await search.press("Enter");
    await expect(panel).toBeHidden();
    await expect(owner.locator(".pw-scroll .pw-owner").first()).toContainText("Grace Hopper");
    const saved = await call<{ owner: { id: string } }>(owner, "todos.item.get", { item: task.id });
    expect(saved.owner.id).toBe(member);
  } finally {
    await finishProjects(accounts, owner, active);
  }
});
