import { expect, test } from "@playwright/test";
import { CORE, freshServer, makeAdministrator } from "./support/first-run";
import { createHomeserver } from "./support/matrix-homeserver.mjs";
import { clickOnceWhilePending } from "./support/pending-action";

test("an employee reviews one recipient, source, local time and expiry before enabling or stopping the daily report", async ({
  page,
  browser,
}, info) => {
  test.setTimeout(120_000);
  const key = "daily-report-browser";
  const matrix = createHomeserver({ jwtKey: key, jwtIssuer: "open-workspace", jwtAudience: "open-workspace-chat" });
  const port = await matrix.listen(0);
  const server = await freshServer(CORE + ",files,drive,automation,todos,calendar,chat,models,copilot", "off", {
    WORKSPACE_CHAT_MATRIX_URL: "http://127.0.0.1:" + port,
    WORKSPACE_CHAT_MATRIX_JWT_KEY: key,
  }).catch(async (problem) => {
    await matrix.close();
    throw problem;
  });
  const grace = await browser.newPage();
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: /A model that works|Your workspace is ready/ })).toBeVisible({
      timeout: 30_000,
    });
    const invited = await page.request.post(
      server.origin + "/workspace-api/capabilities/organization.invitation.create",
      {
        headers: { origin: server.origin },
        data: { email: "grace@example.test", role: "member", link: true },
      },
    );
    expect(invited.ok()).toBeTruthy();
    await grace.goto((await invited.json()).link);
    await grace.getByLabel("Your name").fill("Grace Hopper");
    const instead = grace.getByRole("button", { name: "Use a password instead" });
    if (await instead.isVisible()) await instead.click();
    await grace.getByLabel("Create a password").fill("bronze birch violet river");
    await grace.getByLabel("Confirm", { exact: true }).fill("bronze birch violet river");
    await grace.getByRole("button", { name: "Create account" }).click();
    await expect
      .poll(
        async () =>
          (await (await grace.request.get(server.origin + "/workspace-api/session")).json()).principal?.user?.name,
      )
      .toBe("Grace Hopper");
    await page.goto(server.origin + "/#/copilot/scheduled");
    const panel = page.getByRole("group", { name: "Daily report in Chat" });
    const setup = panel.getByRole("button", { name: "Set up a daily report" });
    await setup.click();
    const dialog = page.getByRole("dialog", { name: "Daily report in Chat" });
    const field = dialog.getByRole("combobox", { name: "Recipient" });
    const bounds = await dialog.boundingBox();
    await field.fill("Grace");
    const graceOption = dialog.getByRole("option", { name: /Grace Hopper/ });
    await expect(graceOption).toBeInViewport();
    expect(await dialog.boundingBox()).toEqual(bounds);
    await field.press("Escape");
    await expect(graceOption).toBeHidden();
    await expect(field).toBeFocused();
    await field.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(setup).toBeFocused();
    await setup.click();
    await dialog.getByLabel("Delivery days").selectOption("workingDays");
    await field.fill("Grace");
    await graceOption.click();
    const remove = dialog.getByRole("button", { name: "Remove Grace Hopper" });
    await remove.click();
    await expect(field).toBeFocused();
    await field.fill("Grace");
    await expect(graceOption).toBeInViewport();
    await field.press("Enter");
    await expect(remove).toBeVisible();
    const through = new Date().getUTCFullYear() + 1 + "-12-31";
    await dialog.getByLabel("Last delivery date").fill(through);
    const next = dialog.getByRole("button", { name: "Review delivery rule" });
    const zone = dialog.getByLabel("Time zone");
    await zone.fill("Invalid/Zone");
    const position = await next.boundingBox();
    await next.click();
    await expect(zone).toBeFocused();
    await expect(zone).toHaveAccessibleDescription(/valid time zone/);
    await expect(dialog.getByRole("alert")).toContainText("valid time zone");
    await expect(dialog.getByRole("alert")).toBeInViewport();
    expect(await next.boundingBox()).toEqual(position);
    await zone.press("Escape");
    await expect(dialog.getByRole("alert")).toBeHidden();
    await expect(zone).toBeFocused();
    await next.click();
    await expect(dialog.getByRole("alert")).toBeInViewport();
    await zone.fill("Asia/Shanghai");
    const review = page.getByRole("dialog", { name: "Review delivery rule" });
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      expect(await dialog.evaluate((node) => node.scrollWidth - node.clientWidth)).toBe(0);
      await next.click();
      await expect(review).toContainText(/Grace Hopper.*18:00.*Asia\/Shanghai/);
      await expect(review).toContainText(through);
      const box = await review.boundingBox();
      expect(box && box.x + box.width).toBeLessThanOrEqual(width);
      await info.attach("review-daily-report-" + width, { body: await review.screenshot(), contentType: "image/png" });
      if (width === 1440) await review.getByRole("button", { name: "Edit rule" }).click();
    }
    await clickOnceWhilePending(
      review.getByRole("button", { name: "Confirm recurring delivery" }),
      "copilot.dailyreport.confirm",
    );
    await expect(panel.getByRole("button", { name: "Stop daily delivery" })).toBeVisible();
    await page.reload();
    await expect(panel).toContainText("Grace Hopper");
    await expect(panel).toContainText("My Calendar working days");
    await panel.getByRole("button", { name: "Stop daily delivery" }).click();
    await expect(panel.getByRole("button", { name: "Set up a daily report" })).toBeVisible();
  } finally {
    await grace.close();
    await server.stop();
    await matrix.close();
  }
});
