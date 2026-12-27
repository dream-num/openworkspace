import { expect, test } from "@playwright/test";
import { call, prepareAccounts, sessionUserId, visit } from "./support/accounts";
import { finishProjects } from "./support/projects";
import { expectReadableHover } from "./support/contrast";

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
    await expect(mark).toBeVisible();
    await mail.uncheck();
    await expect(mark).toBeHidden();
    await expect(welcome).toHaveCount(0);
    await mail.check();
    await expect(welcome).toBeVisible();
    await expect(mark).toBeVisible();
    await ada.screenshot({ path: info.outputPath("group-options.png"), animations: "disabled" });
    await group.uncheck();
    const submit = dialog.getByRole("button", { name: "Create", exact: true });
    for (const theme of ["light", "dark"]) {
      await ada.evaluate(value => { document.documentElement.dataset.theme = value; }, theme);
      await expectReadableHover(submit);
    }
    const created = ada.waitForResponse(response => response.url().endsWith("/projects.project.create"));
    await submit.click();
    const project = await (await created).json();
    active.push(project.id);
    expect(project.participants).toHaveLength(2);
    expect(project.participants).toEqual(expect.arrayContaining([
      expect.objectContaining({ userId: await sessionUserId(ada), role: "owner" }),
      expect.objectContaining({ userId: await sessionUserId(grace), role: "contributor" }),
    ]));

    await ada.locator(".prj-overflow").click();
    await ada.locator(".prj-menu").getByRole("button", { name: "Stakeholders", exact: true }).click();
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
      title: "Launch review", participants: [{ userId: await sessionUserId(observer), role: "observer" }],
    });
    active.push(project.id);
    await visit(observer, "#/projects/p/" + project.id + "?section=progress");
    await observer.locator(".pt-switch").getByRole("button", { name: "Calendar" }).click();
    const calendar = observer.locator(".cal-embedded");
    await expect(calendar.getByText("View only", { exact: true })).toBeVisible();
    await calendar.locator(".cal-column").first().click({ position: { x: 20, y: 480 } });
    await expect(observer.getByTestId("cal-ghost-timed")).toHaveCount(0);
    await expect(observer.locator(".cal-quick-popover")).toHaveCount(0);
  } finally {
    await finishProjects(accounts, ada, active);
  }
});
