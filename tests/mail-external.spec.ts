import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { createInterface } from "node:readline";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { call, closeAccounts, prepareAccounts, setAccountLanguage, visit } from "./support/accounts";

/*
 * BP40 — External mail accounts (MAT-EXT-02): Admin toggles `mail.externalAccounts.allowed` and provider allowlist;
 * Web Mail shows Gmail and Microsoft 365 disabled with exact reasons when unconfigured or forbidden by org policy,
 * connects both accounts via OAuth 2.0 + PKCE against deterministic local fakes, switches between unified All inboxes
 * and per-account inboxes, syncs on refresh, verifies responsive layouts at 1440x900 and 390x844
 * with zero horizontal overflow, and disconnects cleanly.
 */

let providers: { http: string; imap: number; smtp: number; child: ChildProcess } | undefined;
test.afterAll(() => {
  providers?.child.kill();
});

async function startProviders() {
  if (providers) return providers;
  const child = spawn(process.execPath, ["tests/support/mail-providers.mjs"], {
    env: { ...process.env, PORT: "0", CLIENT_ID: "org-app", CLIENT_SECRET: "org-app-secret" },
    stdio: ["ignore", "pipe", "inherit"],
  });
  const line = await new Promise<string>((resolve) => createInterface({ input: child.stdout! }).once("line", resolve));
  providers = { ...JSON.parse(line.slice(line.indexOf("{"))), child };
  return providers!;
}

const control = (path: string, body: object) =>
  fetch(`${providers!.http}/control/${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

async function setting(page: Page, key: string, value: unknown) {
  const settings = await call<{ key: string; own?: { version: number } }[]>(page, "admin.setting.list", {
    scope: "organization",
  });
  const expectedVersion = settings.find((entry) => entry.key === key)?.own?.version ?? 0;
  await call(
    page,
    "admin.setting.change",
    value === undefined ? { key, expectedVersion } : { key, value, expectedVersion },
  );
}

async function saveSetting(page: Page, name: string, value: string) {
  const row = page.getByRole("region", { name, exact: true });
  const change = row.getByRole("button", { name: "Change", exact: true });
  await change.click();
  await row.getByLabel(name, { exact: true }).fill(value);
  await row.getByRole("button", { name: "Save", exact: true }).click();
  await expect(change).toBeVisible();
}

test("MAIL-010: Mail setup explains incoming routes, preserves saved settings and separates notifications", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser);
  const [admin] = accounts;
  const domain = `setup-${Date.now()}.example.test`;
  try {
    // Provider tests can share this organization. Start with no published OAuth application.
    await setting(admin, "mail.google.clientId", undefined);
    await setting(admin, "mail.microsoft.clientId", undefined);
    await visit(admin, "#/admin/p/mail.settings/overview");
    await admin.getByRole("link", { name: "Start setup" }).click();
    await admin.getByRole("radio", { name: /Host mailboxes in OWS/ }).check();
    const guide = admin.getByRole("navigation", { name: "Setup steps" });
    await guide.getByRole("button", { name: /Domain and people/ }).click();
    await admin.getByRole("textbox", { name: "New domain" }).fill(domain);
    await admin.getByRole("button", { name: "Add domain" }).click();
    await expect(admin.getByText(/^open-workspace-verification=/)).toBeVisible();
    await expect(admin.getByRole("button", { name: "Verify domain" })).toBeEnabled();
    await guide.getByRole("button", { name: /Incoming mail/ }).click();
    await expect(admin.getByText(domain, { exact: true })).toBeVisible();
    const gateway = admin.getByRole("button", { name: /Help for .*security gateway/ });
    await gateway.hover();
    await expect(admin.getByRole("tooltip")).toContainText("Amazon SES Mail Manager");
    await admin.keyboard.press("Escape");
    const scanner = admin.getByRole("button", { name: /Help for .*scanning services/ });
    await scanner.focus();
    await expect(admin.getByRole("tooltip")).toContainText("ClamAV");
    await admin.keyboard.press("Escape");
    const choices = admin.getByRole("group", { name: "Incoming mail route" }).getByRole("radio");
    const positions = () =>
      choices.evaluateAll((inputs) =>
        inputs.map((input) => {
          const { x, y } = input.getBoundingClientRect();
          return [x, y];
        }),
      );
    const before = await positions();
    expect(before[0][1]).toBe(before[1][1]);
    expect(before[2][1]).toBe(before[3][1]);
    expect(before[0][0]).toBe(before[2][0]);
    await scanner.click();
    await expect(admin.getByRole("status").filter({ hasText: "ClamAV" })).toBeVisible();
    expect(await positions()).toEqual(before);
    await expect(scanner).toHaveAttribute("aria-expanded", "true");
    await expect(admin.getByRole("radio", { name: "Use a security gateway" })).toBeChecked();
    await admin.getByRole("radio", { name: "Connect scanning services" }).check();
    await expect(admin.getByRole("group", { name: "Mail flow" })).toContainText("Scan result");
    await expect(admin.getByText(/WORKSPACE_MAIL_CLAMAV_ADDR/)).toBeHidden();
    await admin.getByText("Advanced settings · Scanner configuration").click();
    await expect(admin.getByText(/WORKSPACE_MAIL_CLAMAV_ADDR/)).toBeVisible();
    await admin.getByRole("radio", { name: "Receive internal mail only" }).check();
    await expect(guide.getByRole("button", { name: /Outgoing mail/ })).toBeEnabled();
    await expect(admin.getByRole("button", { name: "Only accept internal mail for this organization" })).toBeVisible();
    await expect(admin.getByRole("button", { name: "Next", exact: true })).toBeDisabled();
    await admin.getByRole("radio", { name: "Receive directly" }).check();
    await guide.getByRole("button", { name: /Outgoing mail/ }).click();
    await admin.getByRole("radio", { name: "Use an SMTP relay" }).check();
    await expect(admin.getByText(/Advanced settings ·/)).toBeVisible();
    await expect(admin.getByRole("spinbutton", { name: "Port" })).toBeHidden();
    await admin.getByText("Amazon SES", { exact: true }).click();
    await admin.getByLabel("Amazon SES region").fill("us-east-1");
    await admin.getByRole("button", { name: "Use SES SMTP endpoint" }).click();
    await expect(admin.getByRole("textbox", { name: "SMTP host" })).toHaveValue("email-smtp.us-east-1.amazonaws.com");
    await expect(admin.getByRole("button", { name: "Next", exact: true })).toBeDisabled();
    await admin.getByRole("button", { name: "Discard changes" }).click();
    await admin.getByRole("link", { name: "Finish later" }).click();
    await expect(admin.getByRole("link", { name: "Resume setup" })).toBeVisible();
    await admin.getByRole("button", { name: "Discard draft" }).click();
    await expect(admin.getByRole("link", { name: "Start setup" })).toBeVisible();
    await expect(admin.getByRole("link", { name: "Open Workspace mail" })).toHaveAttribute(
      "href",
      "#/admin/p/outbound.settings",
    );
    await admin.setViewportSize({ width: 390, height: 844 });
    await setAccountLanguage(admin, "zh-CN");
    await visit(admin, "#/admin/p/mail.settings/setup");
    await admin.getByRole("radio", { name: /由 OWS 托管邮箱/ }).check();
    await admin.getByRole("button", { name: /收信与安全/ }).click();
    await admin.getByRole("button", { name: /了解.*检测服务/ }).click();
    await expect(admin.getByText(/Rspamd.*ClamAV/).first()).toBeVisible();
    expect(await admin.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  } finally {
    await call(admin, "organization.domain.remove", { domain }).catch(() => undefined);
    await setAccountLanguage(admin, "en-US");
    await closeAccounts(accounts);
  }
});

test("MAIL-007: resume a service draft, edit the saved domain and suggest it only while enabled", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, member] = accounts;
  try {
    await setting(admin, "mail.imap.servers", ["*.example.test"]);
    // Provider tests can share this organization. Start with no published OAuth application.
    await setting(admin, "mail.google.clientId", undefined);
    await setting(admin, "mail.microsoft.clientId", undefined);
    await visit(admin, "#/admin/p/mail.settings/overview");
    await admin.getByRole("link", { name: "Start setup" }).click();
    await expect(admin.getByRole("radio")).toHaveCount(2);
    await admin.getByRole("button", { name: "Next", exact: true }).click();
    await admin.getByRole("radio", { name: "Other provider" }).check();
    await admin.getByLabel("Service name").fill("Research");
    await admin.getByLabel("Email domain").fill("example.com");
    await admin.getByRole("textbox", { name: "Incoming mail (IMAP)", exact: true }).fill("imap.example.test");
    await admin.getByRole("link", { name: "Finish later" }).click();
    await expect(admin.getByRole("link", { name: "Resume setup" })).toBeVisible();
    await admin.getByRole("link", { name: "Resume setup" }).click();
    await expect(admin.getByLabel("Service name")).toHaveValue("Research");
    await expect(admin.getByRole("textbox", { name: "Incoming mail (IMAP)", exact: true })).toHaveValue(
      "imap.example.test",
    );
    await admin.getByRole("textbox", { name: "Outgoing mail (SMTP)", exact: true }).fill("smtp.example.test");
    await admin.getByRole("button", { name: "Save service" }).click();
    await admin.getByRole("link", { name: "Back to overview" }).click();
    await expect(admin.getByRole("link", { name: "Add mail service" })).toBeVisible();
    await expect(admin.getByRole("link", { name: "Resume setup" })).toHaveCount(0);
    await admin.getByRole("link", { name: "Manage", exact: true }).click();
    const services = admin.getByRole("region", { name: "Mail services", exact: true });
    await services.getByRole("button", { name: "Edit", exact: true }).click();
    await services.getByLabel("Service name").fill("Science");
    await services.getByRole("button", { name: "Save service" }).click();
    await expect(services.getByText("Science", { exact: true })).toBeVisible();
    await services.getByRole("searchbox").fill("other");
    await expect(services.getByText("Science", { exact: true })).toHaveCount(0);
    await services.getByRole("searchbox").fill("example.com");
    await visit(member, "#/mail?setup=1");
    const dialog = member.getByRole("dialog", { name: "Add a mailbox" });
    await expect(dialog.getByText("Science", { exact: true })).toBeVisible();
    await expect(dialog.getByLabel("Email address")).toHaveValue("ada@example.com");
    await services.getByRole("button", { name: "Disable", exact: true }).click();
    await expect(services.getByRole("button", { name: "Enable", exact: true })).toBeVisible();
    await visit(member, "#/mail?setup=1");
    await expect(dialog.getByRole("button", { name: "Other mail (IMAP)" })).toBeVisible();
    await expect(dialog.getByText("Science", { exact: true })).toHaveCount(0);

    // An archived department remains visible until removed. Another sign-in option keeps the picker open.
    const legacy = await call<{ id: string }>(admin, "organization.department.create", { name: "Legacy mail" });
    const { directory } = await call<{ directory: { version: number; services: object[] } }>(
      admin,
      "mail.admin.overview.get",
    );
    const service = { ...directory.services[0], domain: "other.test", enabled: true, departments: [legacy.id] };
    await call(admin, "mail.external.policy.set", {
      directory: { ...directory, services: [service], additional: true },
    });
    await call(admin, "organization.department.archive", { id: legacy.id });
    await setting(admin, "mail.google.clientId", "org-app");
    await setting(admin, "mail.google.clientSecret", "org-app-secret");
    await visit(admin, "#/admin/p/mail.settings/external");
    await services.getByRole("button", { name: "Edit", exact: true }).click();
    const audience = services.locator("details").filter({ hasText: "Unavailable department" });
    await expect(audience).toContainText(legacy.id);
    await audience.getByRole("button", { name: "Remove", exact: true }).click();
    await services.getByRole("button", { name: "Save service" }).click();
    await expect(services.getByRole("button", { name: "Edit", exact: true })).toBeEnabled();
    await visit(member, "#/mail?setup=1");
    await expect(dialog.getByRole("button", { name: "Gmail", exact: true })).toBeEnabled();
    await dialog.getByRole("button", { name: /Science.*other\.test/ }).click();
    await expect(dialog.getByLabel("Email address")).toHaveValue("");
  } finally {
    await setting(admin, "mail.google.clientId", undefined);
    await setting(admin, "mail.google.clientSecret", undefined);
    const { directory } = await call<{ directory: { version: number } }>(admin, "mail.admin.overview.get");
    await call(admin, "mail.external.policy.set", {
      directory: { version: directory.version, additional: true, services: [], primary: [] },
    });
    await setting(admin, "mail.imap.servers", undefined);
    await closeAccounts(accounts);
  }
});

test("MAIL-007: an administrator suggests approved servers and an employee can still choose manual setup", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, member] = accounts;
  try {
    await setting(admin, "mail.imap.servers", ["legacy.example.test"]);
    await visit(admin, "#/admin/p/mail.settings/setup?suggestion=1");
    await admin.getByRole("radio", { name: "Gmail" }).check();
    await expect(admin.getByText(/workspace-api\/mail\/oauth\/callback/)).toBeVisible();
    await expect(admin.getByRole("link", { name: "Configure sign-in" })).toHaveAttribute("href", /provider=google$/);
    await expect(admin.getByRole("textbox", { name: "Incoming mail (IMAP)" })).toHaveCount(0);
    await admin.getByRole("radio", { name: "Other provider" }).check();
    await admin.getByText("Advanced settings", { exact: true }).click();
    await admin.getByLabel("Name shown to employees").fill("Research mail");
    await expect(admin.getByRole("radio", { name: "Gmail" })).toBeDisabled();
    await admin.getByRole("textbox", { name: "Incoming mail (IMAP)", exact: true }).fill("imap.example.test");
    await admin.getByRole("textbox", { name: "Outgoing mail (SMTP)", exact: true }).fill("smtp.example.test");
    const port = admin.getByRole("spinbutton", { name: /Incoming mail .*Port/ });
    await port.fill("0");
    await expect(port).toHaveValue("0");
    await expect(port).toHaveAccessibleDescription(/1.*65535/);
    await expect(admin.getByRole("button", { name: "Add hosts to allowlist" })).toBeDisabled();
    await port.fill("993");
    await admin.getByRole("button", { name: "Add hosts to allowlist" }).click();
    await expect(admin.getByText(/legacy.example.test, imap.example.test, smtp.example.test/)).toBeVisible();
    await admin.getByRole("button", { name: "Save suggested servers" }).click();
    await expect(admin.getByRole("button", { name: "Remove suggestion" })).toBeVisible();
    await visit(member, "#/mail?setup=1");
    const dialog = member.getByRole("dialog", { name: "Add a mailbox" });
    await expect(dialog.getByText("Research mail", { exact: true })).toBeVisible();
    await expect(dialog.getByLabel("Email address")).toHaveValue("ada@example.com");
    await expect(dialog.getByLabel("Password for apps")).toHaveValue("");
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" })).toBeHidden();
    await dialog.getByText(/Advanced settings/).click();
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" }).getByLabel("Server")).toHaveValue(
      "imap.example.test",
    );
    const outgoing = dialog.getByRole("group", { name: "Outgoing mail (SMTP)" }).getByLabel("Port");
    await expect(outgoing).toHaveValue("587");
    const addMailbox = dialog.getByRole("button", { name: "Add mailbox" });
    const actions = await addMailbox.boundingBox();
    await outgoing.fill("65536");
    await expect(outgoing).toHaveAccessibleDescription(/1.*65535/);
    const feedback = dialog.getByRole("alert").filter({ hasText: /1.*65535/ });
    await expect(feedback).toBeInViewport();
    await expect(addMailbox).toBeDisabled();
    expect(await addMailbox.boundingBox()).toEqual(actions);
    await outgoing.press("Escape");
    await expect(feedback).toBeHidden();
    await expect(outgoing).toBeFocused();
    await outgoing.fill("587");
    await dialog.getByRole("button", { name: "Back", exact: true }).click();
    await expect(dialog.getByRole("button", { name: "Research mail" })).toBeVisible();
    await dialog.getByRole("button", { name: "Other mail (IMAP)" }).click();
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" }).getByLabel("Server")).toHaveValue("");
    await setAccountLanguage(member, "zh-CN");
    await visit(member, "#/mail?setup=1");
    const translated = member.getByRole("dialog", { name: "添加邮箱" });
    await expect(translated.getByText("Research mail", { exact: true })).toBeVisible();
    await expect(translated.getByLabel("应用授权码")).toHaveValue("");
    await setAccountLanguage(member, "en-US");
    await admin.getByRole("button", { name: "Remove suggestion" }).click();
    await expect(admin.getByRole("button", { name: "Remove suggestion" })).toHaveCount(0);
    await visit(member, "#/mail?setup=1");
    await expect(dialog.getByRole("button", { name: "Other mail (IMAP)" })).toBeEnabled();
    await expect(dialog.getByText("Research mail")).toHaveCount(0);
  } finally {
    await setAccountLanguage(member, "en-US");
    await call(admin, "mail.external.policy.set", { clearPreset: true }).catch(() => undefined);
    await setting(admin, "mail.imap.servers", undefined).catch(() => undefined);
    await closeAccounts(accounts);
  }
});

test("MAIL-007: a business provider can be previewed, approved and recommended without granting mailbox access", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, member] = accounts;
  const suggestion = async () => {
    const policy = await call<{ options: { provider: string; preset?: unknown }[] }>(admin, "mail.external.policy.get");
    return policy.options.find((entry) => entry.provider === "imap")?.preset;
  };
  try {
    await setting(admin, "mail.imap.servers", []);
    await admin.setViewportSize({ width: 1440, height: 900 });
    await setAccountLanguage(admin, "zh-CN");
    await visit(admin, "#/admin/p/mail.settings/setup?suggestion=1");
    const tencent = admin.getByRole("radio", { name: "腾讯企业邮箱" });
    await tencent.hover();
    await tencent.focus();
    await admin.keyboard.press("Space");
    await expect(tencent).toBeChecked();
    await expect(admin.getByText(/imap.exmail.qq.com \/ smtp.exmail.qq.com/)).toBeVisible();
    await expect(admin.getByLabel("员工看到的名称")).toBeHidden();
    await expect(admin.getByRole("spinbutton")).toHaveCount(0);
    expect(await suggestion()).toBeUndefined();
    await admin.setViewportSize({ width: 390, height: 844 });
    expect(await admin.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    const next = admin.getByRole("button", { name: "下一步", exact: true });
    await expect(next).toBeDisabled();
    await admin.getByRole("button", { name: "允许员工连接" }).click();
    const save = admin.getByRole("button", { name: "保存推荐" });
    await expect(save).toBeEnabled();
    expect(await suggestion()).toBeUndefined();
    await save.click();
    await expect(admin.getByRole("button", { name: "取消推荐" })).toBeVisible();
    await expect(next).toBeEnabled();
    expect(await suggestion()).toEqual({
      imap: { host: "imap.exmail.qq.com", port: 993, security: "tls" },
      smtp: { host: "smtp.exmail.qq.com", port: 465, security: "tls" },
    });
    await setAccountLanguage(member, "zh-CN");
    await member.setViewportSize({ width: 390, height: 844 });
    await visit(member, "#/mail?setup=1");
    const dialog = member.getByRole("dialog", { name: "添加邮箱" });
    await expect(dialog.getByText("腾讯企业邮箱")).toBeVisible();
    await expect(dialog.getByLabel("电子邮件地址")).toHaveValue("ada@example.com");
    await expect(dialog.getByLabel("应用授权码")).toHaveValue("");
    await expect(dialog.locator("input:visible")).toHaveCount(2);
    await expect(dialog.locator("details")).not.toHaveAttribute("open");
    expect(await dialog.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await dialog.getByText(/高级设置/).click();
    await expect(dialog.locator('input[value="imap.exmail.qq.com"]')).toBeVisible();
    const port = dialog.getByRole("group", { name: "发件服务器（SMTP）" }).getByLabel("端口");
    await member.setViewportSize({ width: 320, height: 844 });
    await port.scrollIntoViewIfNeeded();
    await port.focus();
    const before = await port.boundingBox();
    await port.fill("65536");
    await expect(dialog.getByRole("alert").filter({ hasText: /65535/ })).toBeInViewport();
    expect(await port.boundingBox()).toEqual(before);
    expect(await dialog.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await port.fill("465");
    await expect(dialog.getByText("腾讯企业邮箱")).toBeVisible();
    await dialog.locator('input[value="smtp.exmail.qq.com"]').fill("smtp.example.test");
    await expect(dialog.getByText("腾讯企业邮箱")).toHaveCount(0);
  } finally {
    await call(admin, "mail.external.policy.set", { clearPreset: true }).catch(() => undefined);
    await setting(admin, "mail.imap.servers", undefined).catch(() => undefined);
    await setAccountLanguage(admin, "en-US");
    await setAccountLanguage(member, "en-US");
    await closeAccounts(accounts);
  }
});

test("MAIL-010: saving allowed servers enables Mail setup without a reload and the iCloud preset uses both hosts", async ({
  browser,
}) => {
  const accounts = await prepareAccounts(browser);
  const [admin] = accounts;
  try {
    await admin.setViewportSize({ width: 390, height: 844 });
    await setting(admin, "mail.imap.servers", []);
    await visit(admin, "#/admin/p/mail.settings/external");
    await admin.getByRole("link", { name: /^iCloud Mail/ }).click();
    const providers = admin.getByRole("list", { name: "Where people may connect a mailbox" });
    const imap = providers.getByRole("listitem").filter({ hasText: "IMAP" });
    await expect(imap).toContainText("Not offered");
    await saveSetting(admin, "IMAP and SMTP servers allowed", "imap.mail.me.com, smtp.mail.me.com");
    await expect(imap).toContainText("Offered");
    await admin.getByRole("link", { name: "Connect my mailbox in Mail" }).click();
    const dialog = admin.getByRole("dialog", { name: "Add a mailbox" });
    await dialog.getByRole("button", { name: "Other mail (IMAP)" }).click();
    await dialog.getByRole("button", { name: "iCloud Mail" }).click();
    for (const [name, host, port, security] of [
      ["Incoming mail (IMAP)", "imap.mail.me.com", "993", "tls"],
      ["Outgoing mail (SMTP)", "smtp.mail.me.com", "587", "starttls"],
    ]) {
      const server = dialog.getByRole("group", { name });
      await expect(server.getByLabel("Server")).toHaveValue(host);
      await expect(server.getByLabel("Port")).toHaveValue(port);
      await expect(server.getByLabel("Security")).toHaveValue(security);
    }
    await expect(dialog.getByLabel("Password for apps")).toBeVisible();
    expect(await admin.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  } finally {
    await setting(admin, "mail.imap.servers", undefined).catch(() => undefined);
    await closeAccounts(accounts);
  }
});

test("MAIL-EXT-003: smart sync is automatic and only administrators see the advanced options", async ({ browser }) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, member] = accounts;
  try {
    await visit(admin, "#/admin/p/mail.settings/external");
    const settings = admin.locator(".ml-sync-settings");
    const mode = settings.getByRole("combobox", { name: "Sync mode" });
    const days = settings.getByRole("combobox", { name: "Cache recent mail" });
    const alerts = settings.getByRole("switch");
    await expect(settings).toBeVisible();
    await expect(mode).toBeHidden();
    await settings.getByText("Advanced sync settings").click();
    await expect(mode).toHaveValue("smart");
    await expect(days).toHaveValue("30");
    await expect(alerts).toBeChecked();
    await days.selectOption("7");
    await expect(days).toHaveValue("7");
    await alerts.click();
    await expect(alerts).not.toBeChecked();
    await mode.selectOption("onDemand");
    await expect(settings.getByText(/Background notifications and caching are off/)).toBeVisible();
    await expect(days).toBeDisabled();
    await expect(alerts).toBeDisabled();
    await setAccountLanguage(admin, "zh-CN");
    await visit(admin, "#/admin/p/mail.settings/external");
    await admin.setViewportSize({ width: 390, height: 844 });
    await settings.getByText("同步高级设置").click();
    const translated = settings.getByRole("combobox", { name: "同步方式" });
    await expect(translated).toHaveValue("onDemand");
    await translated.selectOption("smart");
    await expect(alerts).toBeEnabled();
    await expect(alerts).not.toBeChecked();
    await expect(settings.getByRole("combobox", { name: "缓存范围" })).toHaveValue("7");
    expect(await settings.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
    await visit(member, "#/mail");
    await expect(member.locator(".ml-setup")).toBeVisible();
    await expect(member.locator(".ml-sync-settings")).toHaveCount(0);
  } finally {
    for (const key of ["mail.sync.days", "mail.sync.background", "mail.sync.mode"])
      await setting(admin, key, undefined).catch(() => undefined);
    await setAccountLanguage(admin, "en-US");
    await closeAccounts(accounts);
  }
});

test("MAT-EXT-02: Admin toggles external mail accounts policy while Web Mail connects Gmail and Microsoft 365, switches unified and per-account inboxes, syncs, and disconnects", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [hedy, ada] = accounts;
  try {
    const stand = await startProviders();
    await call(hedy, "mailfixture.provider.point", {
      endpoints: {
        "mail.google.authorizeEndpoint": `${stand.http}/google/authorize`,
        "mail.google.tokenEndpoint": `${stand.http}/google/token`,
        "mail.google.revokeEndpoint": `${stand.http}/google/revoke`,
        "mail.google.apiEndpoint": stand.http,
        "mail.microsoft.loginEndpoint": `${stand.http}/microsoft`,
        "mail.microsoft.graphEndpoint": stand.http,
      },
    });
    // Ensure OAuth credentials start unset so Ada sees disabled buttons with exact unconfigured reasons.
    await setting(hedy, "mail.google.clientId", undefined);
    await setting(hedy, "mail.microsoft.clientId", undefined);
    await call(hedy, "mail.external.policy.set", { allowed: true, providers: ["gmail", "microsoft", "imap"] });

    // 1. The setup requirements explain why Gmail and Microsoft 365 cannot be connected.
    await visit(ada, "#/mail");
    await ada.getByRole("button", { name: "View setup requirements" }).click();
    const unconfiguredDialog = ada.getByRole("dialog", { name: "View setup requirements" });
    await expect(unconfiguredDialog.getByRole("button", { name: "Gmail" })).toBeDisabled();
    await expect(unconfiguredDialog.getByRole("button", { name: "Microsoft 365" })).toBeDisabled();
    await expect(unconfiguredDialog).toContainText("The organization has not set its application at Google.");
    await expect(unconfiguredDialog).toContainText("The organization has not set its application at Microsoft.");
    await expect(unconfiguredDialog.getByRole("button", { name: "Close" })).toBeFocused();
    await ada.keyboard.press("Escape");
    await expect(unconfiguredDialog).toHaveCount(0);

    // 2. Configure Google & Microsoft OAuth apps, then Admin disables external mail accounts org-wide in Admin › Apps › Mail.
    await visit(hedy, "#/admin/p/mail.settings/external");
    const connectedRegion = hedy.getByRole("region", { name: "Mailboxes people connect" });
    const providersList = connectedRegion.getByRole("list", { name: "Where people may connect a mailbox" });
    for (const [provider, name] of [
      ["Google", "Gmail"],
      ["Microsoft", "Microsoft 365"],
    ]) {
      await hedy.getByRole("link", { name: new RegExp(`^${name}`) }).click();
      await saveSetting(hedy, `${provider} application's client id`, "org-app");
      await saveSetting(hedy, `${provider} application's client secret`, "org-app-secret");
      await expect(providersList.getByRole("listitem").filter({ hasText: name })).toContainText("Offered");
    }
    const allowExternal = connectedRegion.getByRole("switch", { name: "Allow external mail accounts" });
    const imap = connectedRegion.getByRole("checkbox", { name: "IMAP" });
    await expect(allowExternal).toBeChecked();
    await allowExternal.uncheck();
    await expect(imap).toBeDisabled();
    await expect(connectedRegion).toContainText("Disabled by organization policy.");

    // A direct bookmark still explains which policy disabled the providers.
    await visit(ada, "#/mail");
    await ada.getByRole("button", { name: "View setup requirements" }).click();
    const policyDialog = ada.getByRole("dialog", { name: "View setup requirements" });
    await expect(policyDialog.getByRole("button", { name: "Gmail" })).toBeDisabled();
    await expect(policyDialog.getByRole("button", { name: "Microsoft 365" })).toBeDisabled();
    await expect(policyDialog).toContainText("External mail accounts are disabled by your organization administrator.");
    await policyDialog.getByRole("button", { name: "Close" }).click();

    // 3. Admin re-enables external mail accounts in Admin › Apps › Mail.
    await allowExternal.check();
    await expect(imap).toBeEnabled();
    await expect(connectedRegion.getByRole("list", { name: "Where people may connect a mailbox" })).toContainText(
      "Offered",
    );

    // Seed fake messages for both Gmail and Microsoft 365.
    await control("next", { provider: "gmail", address: "ada@gmail.test" });
    await control("next", { provider: "microsoft", address: "ada@contoso.test" });
    await control("deliver", {
      provider: "gmail",
      to: "ada@gmail.test",
      from: "dave@example.com",
      subject: "Gmail Launch Brief",
      text: "Ready for launch.",
    });
    await control("deliver", {
      provider: "microsoft",
      to: "ada@contoso.test",
      from: "erin@contoso.test",
      subject: "M365 Budget Sheet",
      text: "Budget approved.",
    });

    // A recommendation next to OAuth must keep the provider picker for the first mailbox.
    await setting(hedy, "mail.imap.servers", ["imap.example.test", "smtp.example.test"]);
    await call(hedy, "mail.external.policy.set", {
      preset: {
        displayName: "Research mail",
        imap: { host: "imap.example.test", port: 993, security: "tls" },
        smtp: { host: "smtp.example.test", port: 465, security: "tls" },
      },
    });

    // 4. Ada connects Gmail and Microsoft 365 through OAuth callbacks.
    await visit(ada, "#/mail");
    await ada.getByRole("button", { name: "Add another mailbox" }).click();
    const choices = ada.getByRole("dialog", { name: "Add a mailbox" });
    await expect(choices.getByRole("button", { name: "Research mail" })).toBeEnabled();
    await expect(ada.locator(".ml-sync-settings")).toHaveCount(0);
    await expect(choices.getByRole("button", { name: "Microsoft 365" })).toBeEnabled();
    await choices.getByRole("button", { name: "Gmail" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40gmail\.test\/inbox$/);
    await expect(ada.getByRole("list", { name: "Messages" })).toContainText("Gmail Launch Brief");

    // Refresh syncs the current account. Connection details stay in settings, away from folder navigation.
    const settings = ada.getByRole("button", { name: "Mail settings" });
    const panel = ada.getByRole("dialog", { name: "Mail settings" });
    const refresh = ada.getByRole("button", { name: "Refresh", exact: true });
    const retry = Promise.withResolvers<void>();
    await ada.route(
      "**/capabilities/mail.external.sync",
      async (route) => {
        await retry.promise;
        await route.fulfill({ status: 503, json: { code: "unavailable", message: "Sync failed temporarily." } });
      },
      { times: 1 },
    );
    await refresh.click();
    await expect(refresh).toBeDisabled();
    await expect(refresh).toHaveAttribute("aria-busy", "true");
    await expect(ada.getByRole("list", { name: "Messages" })).toContainText("Gmail Launch Brief");
    retry.resolve();
    const failure = ada.getByRole("status").filter({ hasText: "Sync failed temporarily." });
    await expect(failure).toBeVisible();
    const synced = ada.waitForResponse((response) => response.url().endsWith("/mail.external.sync"));
    await refresh.click();
    const response = await synced;
    expect(await response.json()).toMatchObject({ mailbox: "ada@gmail.test", inboxTotal: 1, inboxUnread: 1 });
    await expect(refresh).toBeEnabled();
    await expect(failure).toHaveCount(0);
    await expect(ada.locator(".ml-nav")).not.toContainText(/Connected at|Last synced|Sync now|Disconnect mailbox/);
    await settings.click();
    await expect(panel).toContainText("ada@gmail.test");
    await expect(panel).toContainText("Last synced");
    await expect(panel.getByRole("button", { name: "Disconnect mailbox" })).toBeEnabled();
    await ada.keyboard.press("Escape");
    await expect(settings).toBeFocused();

    // The gear opens the same provider picker as the mailbox switcher.
    const addMailbox = panel.getByRole("button", { name: "Add another mailbox" });
    await settings.click();
    await addMailbox.click();
    await expect(choices.getByRole("button", { name: "Research mail" })).toBeEnabled();
    await choices.getByRole("button", { name: "Microsoft 365" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40contoso\.test\/inbox$/);
    await expect(ada.getByRole("list", { name: "Messages" })).toContainText("M365 Budget Sheet");

    await visit(hedy, "#/admin/p/mail.settings/mailboxes");
    const microsoft = hedy.getByRole("row").filter({ hasText: "ada@contoso.test" });
    await microsoft.getByRole("button", { name: "Set as primary" }).click();
    await expect(microsoft.getByText("Primary", { exact: true })).toBeVisible();
    await ada.reload();

    // 5. Switch to Unified ("All inboxes") view and verify messages from both accounts appear with account pills.
    await ada.getByRole("button", { name: "Mailbox: ada@contoso.test" }).click();
    await ada
      .getByRole("menu", { name: "Mailboxes" })
      .getByRole("menuitemradio", { name: /All inboxes/ })
      .click();
    await expect(ada).toHaveURL(/#\/mail\/__all__\/inbox$/);
    const unifiedList = ada.getByRole("list", { name: "Messages" });
    await expect(unifiedList).toContainText("Gmail Launch Brief");
    await expect(unifiedList).toContainText("M365 Budget Sheet");
    await expect(unifiedList).toContainText("ada@gmail.test");
    await expect(unifiedList).toContainText("ada@contoso.test");
    await settings.click();
    await expect(addMailbox).toBeEnabled();
    await expect(panel.getByRole("button", { name: "Disconnect mailbox" })).toHaveCount(0);
    await ada.keyboard.press("Escape");

    await ada.getByRole("button", { name: "Compose", exact: true }).click();
    const composer = ada.locator(".ml-composer");
    await expect(composer.getByLabel("From", { exact: true })).toContainText("ada@contoso.test");
    await composer.getByRole("button", { name: "Discard draft" }).click();

    // Open a message from unified inbox -> routes to its owning account.
    await unifiedList.getByRole("link", { name: /Gmail Launch Brief/ }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40gmail\.test\/inbox\//);

    // 6. Responsive zero-overflow checks at 1440x900 and 390x844.
    await ada.setViewportSize({ width: 1440, height: 900 });
    expect(await ada.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await ada.setViewportSize({ width: 390, height: 844 });
    const sender = ada.getByRole("region", { name: "Message from dave@example.com" }).locator(".ml-message-who");
    await expect(sender).toBeVisible();
    expect(await sender.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await settings.click();
    await expect(addMailbox).toBeInViewport();
    await expect(panel.getByRole("button", { name: "Disconnect mailbox" })).toBeInViewport();
    await ada.keyboard.press("Escape");
    expect(await ada.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await ada.setViewportSize({ width: 1440, height: 900 });

    // Admin sees connected accounts with Last synced column and zero overflow at 390x844.
    await visit(hedy, "#/admin/p/mail.settings/mailboxes");
    const table = hedy.getByRole("table", { name: "Connected mailboxes" });
    await expect(table).toContainText("ada@gmail.test");
    await expect(table).toContainText("ada@contoso.test");
    await hedy.setViewportSize({ width: 390, height: 844 });
    expect(await hedy.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await hedy.setViewportSize({ width: 1440, height: 900 });

    // Leaving Mail must not stop delivery to the member's notification center.
    await visit(ada, "#/files");
    await expect(ada.locator(".ml-message-who")).toHaveCount(0);
    const arrivals = async () => {
      const page = await call<{ notifications: { link?: string; title: string }[] }>(
        ada,
        "notifications.notification.list",
        { app: "mail" },
      );
      return page.notifications
        .filter((entry) => entry.link === "/#/mail/ada%40gmail.test/inbox")
        .map((entry) => entry.title);
    };
    const before = await arrivals();
    await control("deliver", {
      provider: "gmail",
      to: "ada@gmail.test",
      from: "dave@example.com",
      subject: "Private update",
      text: "Private body",
    });
    await expect
      .poll(arrivals, { timeout: 50_000, intervals: [1000, 2000] })
      .toEqual(["You have new mail.", ...before]);

    // 7. Disconnect the selected account from Mail settings, only after confirmation.
    await visit(ada, `#/mail/${encodeURIComponent("ada@gmail.test")}/inbox`);
    await settings.click();
    ada.once("dialog", (dialog) => dialog.dismiss());
    await panel.getByRole("button", { name: "Disconnect mailbox" }).click();
    await expect(ada.getByRole("button", { name: "Mailbox: ada@gmail.test" })).toBeVisible();
    await settings.click();
    ada.once("dialog", (dialog) => dialog.accept());
    await panel.getByRole("button", { name: "Disconnect mailbox" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40contoso\.test\/inbox$/);
    await ada.getByRole("button", { name: "Mailbox: ada@contoso.test" }).click();
    await expect(ada.getByRole("menu", { name: "Mailboxes" })).not.toContainText("ada@gmail.test");

    // The selected provider can be blocked while another provider remains available.
    await call(hedy, "mail.external.policy.set", { providers: ["gmail"] });
    await ada.reload();
    await settings.click();
    await expect(panel).toContainText("The organization does not let people connect mailboxes here.");
    await expect(addMailbox).toBeEnabled();
    await call(hedy, "mail.external.policy.set", { allowed: false });
    await ada.reload();
    await settings.click();
    await expect(panel).toContainText("External mail accounts are disabled by your organization administrator.");
    await expect(addMailbox).toHaveCount(0);
    await expect(panel.getByRole("button", { name: "Disconnect mailbox" })).toBeEnabled();
  } finally {
    const members = await call<{ userId: string; name: string }[]>(hedy, "organization.member.list").catch(() => []);
    const adaId = members.find((member) => member.name === "Ada Lovelace")?.userId;
    if (adaId) await call(hedy, "mail.admin.account.end", { user: adaId }).catch(() => undefined);
    await setting(hedy, "mail.imap.servers", undefined).catch(() => undefined);
    await call(hedy, "mail.external.policy.set", {
      clearPreset: true,
      allowed: true,
      providers: ["gmail", "microsoft", "imap"],
    }).catch(() => undefined);
    await setting(hedy, "mail.google.clientId", undefined).catch(() => undefined);
    await setting(hedy, "mail.google.clientSecret", undefined).catch(() => undefined);
    await setting(hedy, "mail.microsoft.clientId", undefined).catch(() => undefined);
    await setting(hedy, "mail.microsoft.clientSecret", undefined).catch(() => undefined);
    await call(hedy, "mailfixture.provider.point", { endpoints: {} }).catch(() => undefined);
    await closeAccounts(accounts);
  }
});
