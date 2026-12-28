import { expect, test } from "@playwright/test";
import { openAccountSettings } from "../support/workspace";

for (const viewport of [
  { width: 1440, height: 900 },
  { width: 390, height: 844 },
]) {
  test(`the spreadsheet gallery loads both bundled fonts at ${viewport.width}px`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/#/sheet");
    if (viewport.width === 390) {
      await page.getByRole("button", { name: "Main menu" }).click();
      await page.getByRole("dialog", { name: "Main menu" }).getByRole("button", { name: "Template gallery" }).click();
    }
    const heading = page.getByRole("heading", { name: "Start a new spreadsheet" });
    await expect(heading).toBeVisible();
    await expect(heading).toHaveCSS("font-family", /Google Sans Variable/);
    await expect(page.getByRole("searchbox", { name: "Search", exact: true })).toHaveCSS(
      "font-family",
      /Roboto Variable/,
    );

    const bundled = await page.evaluate(async () => {
      const loaded = await Promise.all([
        document.fonts.load('400 16px "Google Sans Variable"', "Open Workspace"),
        document.fonts.load('400 16px "Roboto Variable"', "Open Workspace"),
      ]);
      return loaded.every((fonts) => fonts.some((font) => font.status === "loaded"));
    });
    expect(bundled).toBe(true);
  });
}

for (const pack of ["google", "slack"]) {
  test(`the ${pack} personal agent has one profile link in Settings and no launcher tile`, async ({ page }) => {
    await page.goto(`/?pack=${pack}#/files`);
    await page.getByRole("button", { name: "Apps", exact: true }).click();
    const apps = page.getByRole("dialog", { name: "Apps" });
    await expect(apps).toBeVisible();
    await expect(apps.locator('a[href="#/copilot"], a[href="#/media"], .cp-face')).toHaveCount(0);
    await page.keyboard.press("Escape");
    await openAccountSettings(page, "Permissions & approvals");
    const face = page.getByRole("link", { name: "Agent profile", exact: true }).locator(".cp-face");
    await expect(face).toBeVisible();
    await expect(face).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
    await expect(face).toHaveCSS("box-shadow", "none");
  });
}

test("Chat opens Studio in a panel and the launcher opens it separately", async ({ page }) => {
  const button = page.getByRole("button", { name: "Studio", exact: true });
  for (const route of ["/files", "/mail", "/flows"]) {
    await page.goto(`/#${route}`);
    await expect(page.getByRole("button", { name: "Apps", exact: true })).toBeVisible();
    await expect(button).toHaveCount(0);
  }
  await page.goto("/#/chat");
  const panel = page.getByRole("complementary", { name: "Studio", exact: true });
  await button.hover();
  await expect(page.getByRole("tooltip")).toHaveText("Studio");
  for (const colorScheme of ["light", "dark"] as const) {
    await page.mouse.move(0, 0);
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await button.click();
    await expect(panel.getByRole("heading", { name: "Studio" })).toBeVisible();
    await expect(page).toHaveURL(/#\/chat$/);
    await page.keyboard.press("Escape");
    await expect(panel).toHaveCount(0);
  }
  await page.getByRole("button", { name: "Apps", exact: true }).click();
  const app = page.locator(".apps-card").getByRole("link", { name: "Studio", exact: true });
  const [flows] = await Promise.all([page.waitForEvent("popup"), app.click()]);
  await expect(flows.getByRole("button", { name: "Studio", exact: true })).toHaveCount(0);
  await expect(page).toHaveURL(/#\/chat$/);
  await expect(button).toBeVisible();
  await flows.close();
});

test("the settings header stays in place across assistant pages", async ({ page }) => {
  await page.goto("/#/agents");
  const header = page.locator(".ph-logo");
  await expect(header).toHaveAccessibleName("Settings");
  await expect(page.locator('button[data-panel="copilot"]')).toHaveCount(0);
  await page.locator('.ac-nav-link[href="#/agents/activity"]').click();
  await expect(page.getByRole("heading", { level: 1, name: "Activity log" })).toBeVisible();
  await expect(header).toHaveAccessibleName("Settings");
  await expect(header).toHaveAttribute("href", "#/settings/personal");
});

test("narrow product bars keep the home link named and the account reachable", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 844 });
  for (const [id, name] of [
    ["projects", "Projects"],
    ["agents", "Settings"],
  ]) {
    await page.goto(`/#/${id}`);
    const bar = page.locator(".ph-bar");
    await expect(bar.getByRole("link", { name, exact: true })).toBeVisible();
    const account = bar.locator(".account button").first();
    await expect(account).toBeInViewport({ ratio: 1 });
    await account.click();
    await expect(page.locator(".account-row").first()).toBeVisible();
  }
});

test("choosing Language and region closes the phone drawer and opens Settings", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/agents");
  await page.locator(".ac-drawer-toggle").click();
  const drawer = page.getByRole("dialog");
  const settings = drawer.getByRole("link", { name: "Language and region", exact: true });
  await settings.click();
  await expect(drawer).toHaveCount(0);
  await expect(page.locator(".ph-logo")).toHaveAccessibleName("Settings");
});

test("the project search uses the full filter width on a phone after following an old bookmark", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/projects/records");
  const filters = page.locator(".prj-bar");
  const search = filters.getByRole("searchbox", { name: "Search projects" });
  await expect(search).toBeVisible();
  await expect(filters.getByRole("combobox", { name: "Project scope" })).toBeVisible();
  const barWidth = await filters.evaluate((bar) => bar.clientWidth);
  expect(await filters.locator(".prj-search").evaluate((field) => field.offsetWidth)).toBe(barWidth);
  expect(await filters.evaluate((bar) => bar.scrollWidth)).toBeLessThanOrEqual(barWidth + 1);
  await search.fill("Budget review");
  await expect(search).toHaveValue("Budget review");
});
