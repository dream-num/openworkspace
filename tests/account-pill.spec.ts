import { expect, test } from "@playwright/test";
import type { Page, Route } from "@playwright/test";
import { call, closeAccounts, PAGE, prepareAccounts, visit, workIn } from "./support/accounts";
import { expectContrast } from "./support/contrast";
import { resetPreferences, setLanguage } from "./support/localization";

/*
 * Top-right account trigger pill (`Name + Avatar`), dark multi-line hover tooltip (organization, name & role,
 * department/title, email), silent post-sign-in directory prefetch, and expanded AccountPanel identity card.
 */

test("local single-person workspace renders a bare circular avatar without a named pill", async ({ page }) => {
  await page.goto("/#/files");
  const trigger = page.locator(".popover.account > .popover-trigger");
  await expect(trigger).toBeVisible();
  await expect(page.locator(".popover.account.account-named")).toHaveCount(0);
  await expect(page.locator(".account-trigger-name")).toHaveCount(0);

  const box = await trigger.boundingBox();
  expect(box).not.toBeNull();
  expect(Math.round(box!.width)).toBe(40);
  expect(Math.round(box!.height)).toBe(40);

  await trigger.hover();
  const tooltip = page.locator(".account-tooltip");
  await expect(tooltip).toBeVisible();
  await expect(tooltip.locator(".account-tooltip-org")).toHaveText("Account");
  await expect(tooltip.locator(".account-tooltip-person")).toHaveText("Local user");
  await expect(page.locator(".ow-tooltip")).toHaveCount(0);

  await trigger.click();
  const menu = page.locator(".account-panel");
  await expect(menu).toBeVisible();
  const themes = menu.locator(".account-appearance-theme button");
  await expect(themes).toHaveCount(3);
  const segments = await themes.evaluateAll((buttons) => buttons.map((button) => button.getBoundingClientRect().width));
  expect(Math.max(...segments) - Math.min(...segments)).toBeLessThan(1);
  await expect(menu.locator(".account-appearance-palettes")).toHaveCount(0);
  const original = await menu
    .locator(".account-appearance-theme button[aria-pressed=true]")
    .getAttribute("data-testid");
  try {
    for (const theme of ["dark", "light", "system"]) {
      const button = menu.getByTestId("appearance-theme-" + theme);
      await button.click();
      await expect(button).toHaveAttribute("aria-pressed", "true");
      await expectContrast(button.locator("span"));
      await expectContrast(button.locator("svg"), 3);
    }
  } finally {
    if (original) await menu.getByTestId(original).click();
  }
  const settings = menu.getByRole("link", { name: "Settings", exact: true });
  const connect = menu.getByRole("link", { name: "MCP / CLI settings", exact: true });
  const settingsLabel = await settings.locator(".account-row-label").boundingBox();
  const connectLabel = await connect.locator(".account-row-label").boundingBox();
  expect(connectLabel!.x).toBe(settingsLabel!.x);
  expect(connectLabel!.y).toBeGreaterThan(settingsLabel!.y);
  await connect.hover();
  await expectContrast(connect.locator(".account-row-label"));
  await connect.click();
  await expect(page.locator('.ac-nav-link[href="#/connect"]')).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("heading", { name: "MCP / CLI settings", level: 1 })).toBeVisible();
  await expect(tooltip).toHaveCount(0);
});

test("the account theme switch fits a narrow phone in both packs", async ({ page, request }) => {
  await page.setViewportSize({ width: 320, height: 760 });
  await setLanguage(request, "zh-CN");
  try {
    for (const pack of ["google", "slack"]) {
      await page.goto(`/?pack=${pack}#/files`);
      if (pack === "slack") await page.getByRole("button", { name: "工作区导航" }).click();
      await page.locator(".popover.account > .popover-trigger").click();
      const menu = page.locator(".account-panel");
      const modes = menu.locator(".account-appearance-theme button");
      await expect(modes).toHaveText(["跟随系统", "浅色", "深色"]);
      expect(await modes.evaluateAll((items) => items.every((item) => item.scrollWidth <= item.clientWidth))).toBe(
        true,
      );
      await expect(menu.getByTestId("appearance-theme-dark")).toBeInViewport({ ratio: 1 });
      await page.keyboard.press("Escape");
    }
  } finally {
    await resetPreferences({ request });
  }
});

test("only unfinished setup shares the account menu with Settings", async ({ browser }) => {
  const accounts = await prepareAccounts(browser);
  const [member] = accounts;
  try {
    const org = await call<{ id: string }>(member, "organization.organization.create", {
      name: `First-time setup ${Date.now()}`,
    });
    await workIn(member, org.id);
    await visit(member, "#/files");
    const account = member.getByRole("button", { name: /^Account:/ });
    const openMenu = () =>
      Promise.all([
        member.waitForResponse((response) => response.url().endsWith("/identity.onboarding.get") && response.ok()),
        account.click(),
      ]);
    await openMenu();
    const actions = member.getByRole("group", { name: "Quick actions" });
    const setup = actions.getByRole("link", { name: "First-time setup" });
    await expect(actions.locator(":scope > :first-child")).toHaveAccessibleName("First-time setup");
    await expect(setup).toHaveAccessibleDescription("Steps remaining: 2");
    await account.click();
    await call(member, "identity.onboarding.step.complete", { step: "profile" });
    await openMenu();
    await expect(setup).toHaveAccessibleDescription("Steps remaining: 1");
    await account.click();
    await call(member, "identity.onboarding.defer");
    await openMenu();
    await expect(setup).toHaveAccessibleDescription("Steps remaining: 1");
    await account.click();
    await call(member, "identity.onboarding.finish");
    await openMenu();
    await expect(setup).toHaveCount(0);
    const panel = member.locator(".account-panel");
    await expect(actions.getByRole("link")).toHaveText(["Settings", "MCP / CLI settings"]);
    await expect(panel.getByText("Edit profile")).toHaveCount(0);
    await expect(panel.getByText("Appearance")).toHaveCount(0);
    await expect(
      panel.locator('a[href="#/agents"], a[href="#/security"], a[href="#/notifications"], a[href="#/settings"]'),
    ).toHaveCount(0);
    const settings = actions.getByRole("link", { name: "Settings", exact: true });
    await settings.hover();
    await expectContrast(settings.locator("span"));
    await expectContrast(settings.locator("svg").first(), 3);
    await settings.press("Enter");
    await expect(panel).toHaveCount(0);
    const nav = member.getByRole("navigation", { name: "Account settings" });
    await expect(nav.getByRole("link", { name: "Profile and appearance" })).toHaveAttribute("aria-current", "page");
    await expect(nav.getByRole("link", { name: "First-time setup" })).toHaveCount(0);
    await expect(member.getByRole("region", { name: "Edit profile" }).getByLabel("Display name")).toHaveValue(
      "Hedy Lamarr",
    );
    const themes = member.locator(".account-appearance-theme button");
    await expect(themes).toHaveCount(3);
    expect(
      await themes.evaluateAll((items) => new Set(items.map((item) => item.getBoundingClientRect().top)).size),
    ).toBe(1);
  } finally {
    await closeAccounts(accounts);
  }
});

test("personal settings wait for profile permissions and retry a failed load on a phone", async ({ browser }) => {
  const accounts = await prepareAccounts(browser);
  const [member] = accounts;
  try {
    await member.setViewportSize({ width: 390, height: 844 });
    await member.emulateMedia({ colorScheme: "dark" });
    await visit(member, "#/files");
    await member.route("**/identity.onboarding.get", (route) => route.abort(), { times: 1 });
    await member.route("**/identity/profile", (route) => route.abort(), { times: 1 });
    await Promise.all([
      member.waitForEvent("requestfailed", (request) => request.url().endsWith("/identity.onboarding.get")),
      member.getByRole("button", { name: /^Account:/ }).click(),
    ]);
    const panel = member.locator(".account-panel");
    await expect(panel.getByRole("link", { name: "First-time setup" })).toHaveCount(0);
    await panel.getByRole("link", { name: "Settings", exact: true }).click();
    const editor = member.getByRole("region", { name: "Edit profile" });
    await expect(editor.getByRole("alert")).toContainText("Couldn’t load your profile.");
    await expect(editor.getByLabel("Display name")).toHaveCount(0);
    await editor.getByRole("button", { name: "Try again" }).click();
    await expect(editor.getByLabel("Display name")).toHaveValue("Hedy Lamarr");
    await editor.getByRole("button", { name: "Choose a portrait" }).click();
    await expect(editor.getByRole("group", { name: "Choose a portrait" })).toBeVisible();
    expect(await member.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await member.getByRole("button", { name: "Open account navigation" }).click();
    const drawer = member.getByRole("dialog", { name: "Account settings" });
    await expect(drawer.getByRole("link", { name: "First-time setup" })).toHaveCount(0);
    await drawer.getByRole("link", { name: "Notifications" }).click();
    await expect(drawer).toHaveCount(0);
    await expect(member).toHaveURL(/#\/notifications$/);
  } finally {
    await closeAccounts(accounts);
  }
});

test("signed-in account pill, hover tooltip and account panel show organization, role, department and job title", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const accounts: Page[] = await prepareAccounts(browser, "Ada Lovelace");
  const [hedyPage, adaPage] = accounts;

  try {
    // Isolate department setup inside a dedicated organization so the shared default organization stays untouched.
    const orgName = `Acme Labs ${Date.now()}`;
    const org = await call<{ id: string }>(hedyPage, "organization.organization.create", { name: orgName });
    await workIn(hedyPage, org.id);
    const rootDept = await call<{ id: string }>(hedyPage, "organization.department.create", { name: "Engineering" });
    const teamDept = await call<{ id: string }>(hedyPage, "organization.department.create", {
      name: "Core Platform",
      parentId: rootDept.id,
    });
    const invite = await call<{ id: string }>(hedyPage, "organization.invitation.create", {
      email: "ada@example.com",
      role: "member",
      primaryDepartmentId: teamDept.id,
    });
    await adaPage.request.post(`${PAGE}/workspace-api/invitations/${invite.id}`);
    await workIn(adaPage, org.id);

    const members = await call<{ userId: string; email?: string }[]>(hedyPage, "organization.member.list");
    const ada = members.find((member) => member.email === "ada@example.com");
    expect(ada).toBeTruthy();
    await call(hedyPage, "organization.member.profile.update", {
      userId: ada!.userId,
      title: "Staff Engineer",
    });

    const expectedDetails = "Engineering / Core Platform · Staff Engineer";

    // Reload Ada's workspace so AccountMenu performs its silent background prefetch right after sign-in.
    await visit(adaPage, "#/files");
    const namedPopover = adaPage.locator(".popover.account.account-named");
    const trigger = namedPopover.locator("> .popover-trigger");
    await expect(trigger).toBeVisible();
    await expect(trigger.locator(".account-trigger-name")).toHaveText("Ada Lovelace");

    const pillBox = await trigger.boundingBox();
    expect(pillBox).not.toBeNull();
    expect(pillBox!.width).toBeGreaterThan(80);
    expect(Math.round(pillBox!.height)).toBe(40);

    // Hover the named pill once and verify the dark multi-line tooltip (including silently prefetched department & title).
    await trigger.hover();
    const tooltip = adaPage.locator(".account-tooltip");
    await expect(tooltip).toBeVisible();
    await expect(tooltip.locator(".account-tooltip-org")).toHaveText(orgName);
    await expect(tooltip.locator(".account-tooltip-person")).toHaveText("Ada Lovelace · Member");
    await expect(tooltip).toContainText(expectedDetails, { timeout: 10_000 });
    await expect(tooltip).toContainText("ada@example.com");
    await expect(adaPage.locator(".ow-tooltip")).toHaveCount(0);

    // Clicking opens AccountPanel, immediately hides the hover tooltip, and shows org, role, department & title.
    await trigger.click();
    await expect(tooltip).toHaveCount(0);
    const person = adaPage.locator(".account-person");
    await expect(person).toBeVisible();
    await expect(person.locator(".account-organization")).toHaveText(orgName);
    await expect(person.locator(".account-pill")).toHaveText("Member");
    await expect(person.locator(".account-person-details")).toHaveText(expectedDetails);
    // Verify the panel opens cleanly below the pill and aligns to its right edge rather than jumping sideways.
    const panelBox = await adaPage.locator(".popover.account .popover-items").boundingBox();
    expect(panelBox).not.toBeNull();
    expect(panelBox!.y).toBeGreaterThanOrEqual(pillBox!.y + pillBox!.height);
    expect(Math.abs(panelBox!.x + panelBox!.width - (pillBox!.x + pillBox!.width))).toBeLessThanOrEqual(16);

    expect(panelBox!.width).toBeLessThanOrEqual(360);
    await expect(adaPage.locator(".account-card").first()).toHaveCSS("border-top-width", "0px");

    // Close panel and check Hedy (Owner role).
    await adaPage.keyboard.press("Escape");
    await visit(hedyPage, "#/files");
    const hedyTrigger = hedyPage.locator(".popover.account.account-named > .popover-trigger");
    await expect(hedyTrigger.locator(".account-trigger-name")).toHaveText("Hedy Lamarr");
    await hedyTrigger.hover();
    await expect(hedyPage.locator(".account-tooltip .account-tooltip-org")).toHaveText(orgName);
    await expect(hedyPage.locator(".account-tooltip .account-tooltip-person")).toHaveText("Hedy Lamarr · Owner");
    await hedyTrigger.click();
    await expect(hedyPage.locator(".account-person .account-pill")).toHaveText("Owner");
    await hedyPage.keyboard.press("Escape");

    // Narrow viewport collapses the named pill cleanly back to a 40x40 circular avatar.
    await adaPage.setViewportSize({ width: 500, height: 800 });
    await expect(trigger.locator(".account-trigger-name")).toBeHidden();
    const compactBox = await trigger.boundingBox();
    expect(compactBox).not.toBeNull();
    expect(Math.round(compactBox!.width)).toBe(40);
    expect(Math.round(compactBox!.height)).toBe(40);
    await adaPage.setViewportSize({ width: 1440, height: 900 });

    // An account with an unset display name renders a bare circular avatar instead of an empty pill.
    const blankNameHandler = async (route: Route) => {
      const res = await route.fetch();
      const json = await res.json();
      if (json?.principal?.user) json.principal.user.name = "";
      await route.fulfill({ response: res, json });
    };
    await adaPage.route("**/workspace-api/session", blankNameHandler);
    try {
      await visit(adaPage, "#/files");
      const unnamedTrigger = adaPage.locator(".popover.account > .popover-trigger");
      await expect(unnamedTrigger).toBeVisible();
      await expect(adaPage.locator(".popover.account.account-named")).toHaveCount(0);
      const unnamedBox = await unnamedTrigger.boundingBox();
      expect(unnamedBox).not.toBeNull();
      expect(Math.round(unnamedBox!.width)).toBe(40);
    } finally {
      await adaPage.unroute("**/workspace-api/session", blankNameHandler);
    }
  } finally {
    await workIn(hedyPage, "default").catch(() => undefined);
    await workIn(adaPage, "default").catch(() => undefined);
    await closeAccounts(accounts);
  }
});

test("the Meet date strip leaves the first launcher row clickable", async ({ page }, info) => {
  await page.setViewportSize({ width: 1256, height: 800 });
  await page.goto("/?pack=google#/meet");
  await expect(page.locator(".mh-day-head")).toBeVisible();
  await page.getByRole("button", { name: "Apps", exact: true }).click();
  const first = page.locator(".apps-card a").first();
  await first.click({ trial: true, position: { x: 8, y: 8 } });
  await info.attach("Meet launcher", { body: await page.screenshot(), contentType: "image/png" });
});
