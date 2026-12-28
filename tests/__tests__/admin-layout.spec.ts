import { expect, test } from "@playwright/test";
import type { Locator } from "@playwright/test";
import { call, closeAccounts, prepareAccounts, setAccountLanguage, visit, workIn } from "../support/accounts";
import { openSettingChoices } from "../support/admin";
import { colors, expectContrast, expectReadableHover } from "../support/contrast";
import { resetPreferences, setLanguage } from "../support/localization";
import { startEmpty } from "../support/workspace";

// The shell can fit the window even when the page or a dialog scrolls sideways inside it.
async function expectToFit(panel: Locator) {
  await expect.poll(() => panel.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(1);
}

test("filtering settings and searching the console preserve a draft until Escape cancels it", async ({
  page,
  request,
}) => {
  await startEmpty({ request });
  await page.goto("/#/admin/files");
  const filter = page.getByRole("searchbox", { name: "Filter settings on this page" });
  const upload = page.getByRole("region", { name: "Largest upload", exact: true });
  const change = upload.getByRole("button", { name: "Change", exact: true });
  const field = upload.getByRole("spinbutton", { name: "Largest upload" });
  const count = page.locator('.ad-setting-filter [aria-live="polite"]');
  await filter.fill("files.maxUploadMegabytes");
  await expect(count).toHaveText("1 setting");
  await expect(page.locator(".ad-setting:visible")).toHaveCount(1);
  await change.click();
  await expect(field).toBeFocused();
  await field.fill("25");
  await filter.fill("no-such-setting");
  await expect(count).toHaveText("0 settings");
  await expect(upload).toBeHidden();
  await page.getByRole("button", { name: "Clear filter" }).click();
  await expect(filter).toBeFocused();
  await expect(field).toHaveValue("25");
  const search = page.getByRole("searchbox", { name: "Search pages and settings" });
  await search.fill("Largest upload");
  await expect(upload).toContainText("Drive");
  await search.clear();
  await expect(field).toHaveValue("25");
  await field.press("Escape");
  await expect(change).toBeFocused();
  await change.click();
  await expect(field).toHaveValue("1024");
});

test("service switches and record actions fit a compact Admin pane", async ({ page, request }) => {
  await startEmpty({ request });
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/#/admin/p/console.apps");
  const filter = page.getByRole("searchbox", { name: "Search by service name or ID" });
  await filter.fill("Calendar");
  const service = page.getByRole("row").filter({ has: page.getByRole("cell", { name: "Calendar", exact: true }) });
  await expect(service.locator("code")).toHaveText("calendar");
  await expect(service.getByRole("switch")).toBeEnabled();
  await expect(service.getByText("On for everyone")).toBeVisible();
  await expectToFit(service);
  await filter.fill("missing-service");
  await expect(page.getByText("No services match.")).toBeVisible();
  await filter.clear();
  await expect(service).toBeVisible();

  await page.goto("/#/admin/p/notifications.settings/attention");
  const main = page.getByRole("main");
  await expect(main.getByRole("heading", { level: 1, name: "Notifications and attention" })).toBeVisible();
  const group = main.locator(".nt-kind-group").first();
  await group.locator("summary").click();
  await group.getByRole("button").first().click();
  const editor = group.locator(".nt-kind-editor");
  await expect(editor).toBeVisible();
  for (const panel of [main, group, editor]) await expectToFit(panel);

  for (const [id, heading] of [
    ["region.operations", "Operations"],
    ["console.storage", "Storage"],
    ["localization.packs", "Language packs"],
  ]) {
    await test.step(id, async () => {
      await page.goto(`/#/admin/p/${id}`);
      await expect(page.getByRole("heading", { level: 1, name: heading, exact: true })).toBeVisible();
      const tables = page.locator("main .ad-records:visible");
      await expect(tables.first()).toBeVisible();
      for (const table of await tables.all()) {
        await expectToFit(table);
        await expectToFit(table.locator(".."));
      }
    });
  }
});

test("organization service choices show names, keep essential services on and cancel a draft", async ({
  page,
  request,
}) => {
  await startEmpty({ request });
  await page.goto("/#/admin/workspace");
  const row = page.locator('[data-setting-key="workspace.servicesOff"]');
  await expect(row).toContainText("turn off for everyone");
  await row.getByRole("button", { name: "Change" }).click();
  const panel = await openSettingChoices(row);
  const calendar = panel.getByRole("checkbox", { name: /Calendar/ });
  await expect(calendar).toBeVisible();
  await expect(panel.getByRole("checkbox", { name: /Identity/ })).toHaveCount(0);
  await calendar.check();
  await panel.getByRole("searchbox").fill("chat");
  await expect(calendar).toBeHidden();
  await panel.getByRole("searchbox").clear();
  await expect(calendar).toBeChecked();
  await panel.getByRole("button", { name: "Done" }).click();
  await row.getByRole("button", { name: "Cancel" }).click();
  await row.getByRole("button", { name: "Change" }).click();
  await openSettingChoices(row);
  await expect(calendar).not.toBeChecked();
});

test("the flow module picker fits both packs and keeps keyboard selections readable", async ({ page, request }) => {
  await startEmpty({ request });
  for (const pack of ["google", "slack"]) {
    await page.goto(`/?pack=${pack}#/admin/automation`);
    const row = page.locator('[data-setting-key="automation.blockedModules"]');
    const change = row.getByRole("button", { name: "Change" });
    await change.click();
    const trigger = row.locator(".ad-choice-trigger");
    await expect(trigger).toBeFocused();
    await expect(trigger).toHaveAttribute("aria-expanded", "false");
    const panel = await openSettingChoices(row);
    const search = panel.getByRole("searchbox");
    await expect(search).toBeFocused();
    await expect(trigger).toHaveCSS("box-shadow", "none");
    const review = panel.getByRole("button", { name: "Show selected only" });
    await expect(review).toBeDisabled();
    await search.fill("chat");
    const chat = panel.getByRole("checkbox", { name: "Chat", exact: true });
    await chat.press("Space");
    await expect(chat).toBeChecked();
    await expect(review).toBeEnabled();
    const label = panel.locator("label").filter({ has: page.getByRole("checkbox", { name: "Chat", exact: true }) });
    const heading = panel.getByRole("group", { name: "Communication" }).locator(".ad-choice-heading");
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: 844 });
      await expectToFit(row);
      await expectToFit(panel);
      await expect(panel).toBeInViewport({ ratio: 0.99 });
      for (const theme of ["light", "dark"]) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme;
        }, theme);
        await search.hover();
        const selected = await colors(label, true);
        expect(selected.fill).not.toEqual((await colors(heading, true)).fill);
        await expectContrast(label);
        await expectContrast(heading.locator("span").last());
        await label.hover();
        expect((await colors(label, true)).ink).toEqual(selected.ink);
        await expectContrast(label);
        await expectContrast(search, 4.5, "::placeholder");
        await expectReadableHover(panel.getByRole("button", { name: "Done" }));
      }
    }
    await chat.press("Escape");
    await expect(panel).toBeHidden();
    await expect(trigger).toBeFocused();
    await expect(trigger).toHaveText("Chat");
    await trigger.press("Escape");
    await expect(change).toBeFocused();
    await change.click();
    await openSettingChoices(row);
    await expect(chat).not.toBeChecked();
  }
});

test("flow restrictions use module names, preserve unavailable choices and keep ids across languages", async ({
  browser,
}) => {
  const pages = await prepareAccounts(browser);
  const [admin] = pages;
  const key = "automation.blockedModules";
  try {
    const org = await call<{ id: string }>(admin, "organization.organization.create", { name: "Flow choices" });
    await workIn(admin, org.id);
    await call(admin, "admin.setting.change", { key, value: ["retired, legacy"], expectedVersion: 0 });
    await visit(admin, "#/admin/automation");
    const row = admin.locator(`[data-setting-key="${key}"]`);
    await expect(row).toContainText("retired, legacy (unavailable)");
    await row.getByRole("button", { name: "Change" }).click();
    const panel = await openSettingChoices(row);
    const search = panel.getByRole("searchbox", { name: "Search modules" });
    await search.fill("drive");
    // Both the files event prefix and the Drive capabilities can be blocked, even though Drive is essential.
    const files = panel.getByRole("group", { name: "Files & creation" });
    await expect(files.getByRole("checkbox", { name: "Drive · File events" })).toBeVisible();
    await expect(files.getByRole("checkbox", { name: "Drive · Actions and other events" })).toBeVisible();
    await search.fill("Mail");
    await search.press("Enter");
    await panel.getByRole("checkbox", { name: "Communication" }).check();
    await expect(panel.getByRole("checkbox", { name: "Mail", exact: true })).toBeChecked();
    await search.fill("no-such-module");
    await expect(panel.getByRole("status")).toHaveText("No matches. Try a different search.");
    await panel.getByRole("button", { name: "Show selected only" }).click();
    await expect(panel.getByRole("checkbox", { checked: true })).toHaveCount(2);
    await panel.getByRole("button", { name: "Done" }).click();
    await row.getByRole("button", { name: "Save" }).click();
    await expect(row.locator(".ad-value")).toContainText("Mail");
    await setAccountLanguage(admin, "zh-CN");
    await admin.setViewportSize({ width: 390, height: 844 });
    await visit(admin, "#/admin/automation");
    await expect(row.locator(".ad-value")).toContainText("邮件");
    await expect(row).not.toContainText("按 ID 填写");
    await row.getByRole("button", { name: "更改" }).click();
    await openSettingChoices(row);
    const retired = panel.getByRole("checkbox", { name: /retired, legacy/ });
    await retired.click();
    await expect(retired).toHaveCount(0);
    const communication = panel.getByRole("checkbox", { name: "沟通与日程" });
    await expect(communication).toBeChecked({ indeterminate: true });
    await expect(panel.getByRole("group", { name: "云盘与文档" })).toBeVisible();
    const workflows = panel.getByRole("group", { name: "工作流" });
    await expect(workflows.getByRole("checkbox", { name: "自动化流程" })).toBeVisible();
    await communication.click();
    await expect(communication).toBeChecked();
    await expect(panel.getByRole("checkbox", { name: "聊天", exact: true })).toBeChecked();
    await communication.uncheck();
    await expect(panel.getByRole("checkbox", { name: "邮件", exact: true })).not.toBeChecked();
    await panel.getByRole("checkbox", { name: "邮件", exact: true }).check();
    await panel.getByRole("searchbox", { name: "搜索模块" }).fill("聊天");
    await panel.getByRole("checkbox", { name: "聊天", exact: true }).check();
    await panel.getByRole("button", { name: "完成" }).click();
    await expectToFit(row);
    await row.getByRole("button", { name: "保存" }).click();
    await expect(row.locator(".ad-value")).toContainText("聊天");
    const settings = await call<{ key: string; own?: { value: string[] } }[]>(admin, "admin.setting.list", {
      scope: "organization",
    });
    expect(settings.find((item) => item.key === key)?.own?.value).toEqual(["mail", "chat"]);
  } finally {
    await closeAccounts(pages);
  }
});

test("personal data connections select departments by path and groups by name with retry", async ({ browser }) => {
  const pages = await prepareAccounts(browser);
  const [admin] = pages;
  try {
    const org = await call<{ id: string }>(admin, "organization.organization.create", { name: "Connection choices" });
    await workIn(admin, org.id);
    const sales = await call<{ id: string }>(admin, "organization.department.create", { name: "Sales" });
    const team = await call<{ id: string }>(admin, "organization.department.create", {
      name: "North",
      parentId: sales.id,
    });
    const group = await call<{ id: string }>(admin, "organization.group.save", { name: "Data, analytics" });
    await visit(admin, "#/admin/automation");
    const departments = "automation.personalConnections.departmentIds";
    const groups = "automation.personalConnections.groupIds";
    const row = admin.locator(`[data-setting-key="${departments}"]`);
    await row.getByRole("button", { name: "Change" }).click();
    const panel = await openSettingChoices(row);
    await panel.getByRole("searchbox").fill("north");
    await panel.getByRole("checkbox", { name: "/Sales/North" }).check();
    await panel.getByRole("button", { name: "Done" }).click();
    await row.getByRole("button", { name: "Preview" }).click();
    await expect(row.getByRole("status").last()).toContainText("/Sales/North");
    await row.getByRole("button", { name: "Save" }).click();
    await expect(row.locator(".ad-value")).toHaveText("/Sales/North");

    const list = admin.locator(`[data-setting-key="${groups}"]`);
    await admin.route("**/capabilities/organization.group.list", (route) => route.abort(), { times: 1 });
    await list.getByRole("button", { name: "Change" }).click();
    await expect(list.getByRole("alert")).toContainText("Could not load");
    await expect(list.getByRole("button", { name: "Save" })).toBeDisabled();
    await list.getByRole("button", { name: "Reload" }).click();
    await openSettingChoices(list);
    await panel.getByRole("searchbox").fill("analytics");
    await panel.getByRole("checkbox", { name: "Data, analytics" }).check();
    await panel.getByRole("button", { name: "Done" }).click();
    await list.getByRole("button", { name: "Save" }).click();
    await expect(list.locator(".ad-value")).toHaveText("Data, analytics");
    const settings = await call<{ key: string; own?: { value: string[] } }[]>(admin, "admin.setting.list", {
      scope: "organization",
    });
    expect(settings.find((item) => item.key === departments)?.own?.value).toEqual([team.id]);
    expect(settings.find((item) => item.key === groups)?.own?.value).toEqual([group.id]);
  } finally {
    await closeAccounts(pages);
  }
});

test("Admin forms and tables fit beside the open navigation", async ({ page, request }) => {
  await startEmpty({ request });
  const main = page.getByRole("main");
  for (const [id, table] of [
    ["region.settings", "Regions of this deployment"],
    ["rtc.settings", "Checks"],
    ["console.cluster", "This cluster"],
  ]) {
    await test.step(id, async () => {
      await page.goto(`/#/admin/p/${id}`);
      const records = main.getByRole("table", { name: table, exact: true });
      await expect(records).toBeVisible();
      for (const width of [861, 768, 620]) {
        await page.setViewportSize({ width, height: 768 });
        await expectToFit(main);
        await expectToFit(records.locator(".."));
      }
    });
  }
});

test("Chinese SCIM endpoint names wrap inside their card beside the navigation", async ({ page, request }) => {
  await startEmpty({ request });
  await setLanguage(request, "zh-CN");
  try {
    await page.setViewportSize({ width: 620, height: 768 });
    await page.goto("/#/admin/p/identity.scim");
    const guide = page.getByText(/支持端点.*ServiceProviderConfig/);
    await expect(guide).toBeVisible();
    await expectToFit(guide);
  } finally {
    await resetPreferences({ request });
  }
});

test("the feature suite notice and custom role privileges fit a small phone", async ({ page, request }) => {
  await startEmpty({ request });
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/#/admin/p/workspace.featureSuites");
  const notice = page.getByTestId("feature-suites-no-model-banner");
  await expect(notice.getByRole("link")).toBeInViewport({ ratio: 1 });
  await expectToFit(notice);

  await page.goto("/#/admin/p/console.roles");
  await page.getByRole("button", { name: "Create custom role" }).click();
  const dialog = page.getByRole("dialog", { name: "Create custom role" });
  const category = dialog.locator(".og-privilege-heading button").first();
  await category.hover();
  await expectContrast(category);
  await category.press("Enter");
  await expect(dialog.locator(".og-privilege-group label").first()).toBeVisible();
  await expectToFit(dialog);
  await expectToFit(dialog.locator(".og-dept-checklist"));
});

test("populated Admin pages and a rule with multiple deciders fit narrow screens", async ({ browser }) => {
  const pages = await prepareAccounts(browser);
  const [admin] = pages;
  try {
    const org = await call<{ id: string }>(admin, "organization.organization.create", {
      name: `Admin layout ${Date.now()}`,
    });
    await workIn(admin, org.id);
    const main = admin.getByRole("main");

    const connector = await call<{ id: string }>(admin, "automation.admin.connector.create", {
      kind: "http",
      name: "Team library",
      address: "https://example.com",
      signIn: { kind: "none" },
      audience: { everyone: true },
    });
    await admin.setViewportSize({ width: 320, height: 640 });
    await visit(admin, "#/admin/p/automation.connectors");
    const catalog = main.getByRole("table").filter({ has: admin.getByRole("link", { name: "Team library" }) });
    await expectToFit(catalog);
    await expectToFit(catalog.locator(".."));
    await visit(admin, "#/admin/p/automation.connections");
    await expect(admin.getByTestId(`health-card-${connector.id}`)).toBeVisible();
    await expectToFit(admin.getByTestId("connection-health-panel"));
    await expectToFit(main);

    await admin.setViewportSize({ width: 961, height: 768 });
    await call(admin, "admin.feedback.submit", {
      category: "usability",
      summary: "Toolbar spacing",
      description: "Check the spacing between actions.",
      pagePath: "#/projects",
    });
    await visit(admin, "#/admin/p/console.feedback");
    await main.getByRole("button", { name: /Toolbar spacing/ }).click();
    await expect(main.getByRole("heading", { name: "Toolbar spacing" })).toBeVisible();
    await expectToFit(main);

    await visit(admin, "#/admin/p/drive.labels");
    await admin.getByLabel("Label name").fill("Confidential");
    await expectToFit(main);
    await admin.setViewportSize({ width: 768, height: 900 });
    await expect(main.getByRole("button", { name: "Remove", exact: true })).toBeInViewport({ ratio: 1 });
    await main.getByRole("button", { name: "Create label" }).click();
    await expect(main.getByRole("table", { name: "Classification labels" })).toContainText("Confidential");
    await admin.setViewportSize({ width: 620, height: 768 });
    await expectToFit(main);
    await expectToFit(main.locator(".ad-scroll").filter({ hasText: "Confidential" }));
    await visit(admin, "#/admin/p/projects.settings");
    await expect(admin.getByTestId("goal-policy-mode-everyone")).toBeVisible();
    await admin.setViewportSize({ width: 390, height: 844 });
    await expectToFit(main);
  } finally {
    await closeAccounts(pages);
  }
});
