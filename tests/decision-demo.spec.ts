import { expect, test } from "@playwright/test";
import { SERVER, startEmpty } from "./support/workspace";

test("Project dialogs contain focus and restore it after Escape", async ({ page, request }) => {
  await startEmpty({ request });
  await page.goto("/#/projects");
  await page.getByRole("button", { name: "New project", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("New project");
  await dialog.getByLabel("Project name", { exact: true }).fill("Plan the workshop");
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/capabilities/projects.project.create") && response.request().method() === "POST",
  );
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const response = await created;
  expect(response.ok()).toBeTruthy();
  const { id: projectId, primaryDecisionId, decisionIds } = await response.json();
  try {
    await expect(dialog).toBeHidden();
    expect(primaryDecisionId).toBeUndefined();
    expect(decisionIds).toBeUndefined();
    await expect(page.getByTestId("goal-dashboard-title")).toHaveText("Plan the workshop");

    await page.setViewportSize({ width: 320, height: 700 });
    for (const id of ["goal-share-btn", "goal-open-report-modal-btn", "goal-start-approval-btn"]) {
      if (id === "goal-start-approval-btn") {
        await page.getByRole("navigation", { name: "Plan the workshop" }).getByRole("button", { name: "More" }).click();
        await page.getByRole("button", { name: "Approvals", exact: true }).click();
      }
      const trigger = page.getByTestId(id);
      const returnTo =
        id === "goal-open-report-modal-btn" ? page.getByRole("button", { name: "Project actions" }) : trigger;
      if (id === "goal-open-report-modal-btn") await returnTo.click();
      await trigger.click();
      await expect(dialog.locator(":focus")).toHaveCount(1);
      expect(await dialog.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
      if (id === "goal-share-btn") {
        await page.getByTestId("goal-share-role-select").click();
        await page.keyboard.press("Escape");
        await expect(dialog).toBeVisible();
      }
      await page.keyboard.press("Escape");
      await expect(dialog).toBeHidden();
      await expect(returnTo).toBeFocused();
    }
  } finally {
    // Active projects survive the file reset and add a switcher to every subsequent page header.
    const archived = await request.post(`${SERVER}/workspace-api/capabilities/projects.project.archive`, {
      data: { projectId },
    });
    expect(archived.ok()).toBeTruthy();
  }
});
