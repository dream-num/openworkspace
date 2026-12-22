import { spawn, type ChildProcess } from "node:child_process";
import { createInterface } from "node:readline";
import { expect, test, type Page } from "@playwright/test";
import { call, closeAccounts, prepareAccounts, setAccountLanguage, visit } from "./support/accounts";

/*
 * BP40 — External mail accounts (MAT-EXT-02): Admin toggles `mail.externalAccounts.allowed` and provider allowlist;
 * Web Mail shows Gmail and Microsoft 365 disabled with exact reasons when unconfigured or forbidden by org policy,
 * connects both accounts via OAuth 2.0 + PKCE against deterministic local fakes, switches between unified All inboxes
 * and per-account inboxes, triggers Sync now updating sync status, verifies responsive layouts at 1440x900 and 390x844
 * with zero horizontal overflow, and disconnects cleanly.
 */

let providers: { http: string; imap: number; smtp: number; child: ChildProcess } | undefined;
test.afterAll(() => { providers?.child.kill(); });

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
  fetch(`${providers!.http}/control/${path}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

async function setting(page: Page, key: string, value: unknown) {
  const settings = await call<{ key: string; own?: { version: number } }[]>(page, "admin.setting.list", { scope: "organization" });
  const expectedVersion = settings.find((entry) => entry.key === key)?.own?.version ?? 0;
  await call(page, "admin.setting.change", value === undefined ? { key, expectedVersion } : { key, value, expectedVersion });
}

async function saveSetting(page: Page, name: string, value: string) {
  const row = page.getByRole("region", { name, exact: true });
  const change = row.getByRole("button", { name: "Change", exact: true });
  await change.click();
  await row.getByLabel(name, { exact: true }).fill(value);
  await row.getByRole("button", { name: "Save", exact: true }).click();
  await expect(change).toBeVisible();
}

test("MAIL-010: Mail setup explains incoming routes, preserves saved settings and separates notifications", async ({ browser }) => {
  const accounts = await prepareAccounts(browser);
  const [admin] = accounts;
  const domain = `setup-${Date.now()}.example.test`;
  try {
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
    const positions = () => choices.evaluateAll(inputs => inputs.map(input => {
      const { x, y } = input.getBoundingClientRect();
      return [x, y];
    }));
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
    await admin.getByRole("textbox", { name: "SMTP host" }).fill("relay.example.test");
    await expect(admin.getByRole("button", { name: "Next", exact: true })).toBeDisabled();
    await admin.getByRole("button", { name: "Discard changes" }).click();
    await guide.getByRole("button", { name: /Purpose/ }).click();
    await admin.getByRole("radio", { name: /Send system notifications only/ }).check();
    await admin.getByRole("button", { name: "Next", exact: true }).click();
    await expect(admin.getByRole("link", { name: "Open Workspace mail" })).toHaveAttribute("href", "#/admin/p/outbound.settings");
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

test("MAIL-007: an administrator suggests approved servers and an employee can still choose manual setup", async ({ browser }) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, member] = accounts;
  try {
    await setting(admin, "mail.imap.servers", ["legacy.example.test"]);
    await visit(admin, "#/admin/p/mail.settings/setup");
    await admin.getByRole("radio", { name: /Connect existing mailboxes/ }).check();
    await admin.getByRole("button", { name: "Next", exact: true }).click();
    await admin.getByRole("radio", { name: /Provider sign-in/ }).check();
    await expect(admin.getByText(/workspace-api\/mail\/oauth\/callback/)).toBeVisible();
    await admin.getByRole("radio", { name: "App password" }).check();
    await admin.getByRole("textbox", { name: "Incoming mail (IMAP)", exact: true }).fill("imap.example.test");
    await admin.getByRole("textbox", { name: "Outgoing mail (SMTP)", exact: true }).fill("smtp.example.test");
    await admin.getByRole("button", { name: "Add hosts to allowlist" }).click();
    await expect(admin.getByText("legacy.example.test, imap.example.test, smtp.example.test")).toBeVisible();
    await admin.getByRole("button", { name: "Save suggested servers" }).click();
    await expect(admin.getByRole("button", { name: "Remove suggestion" })).toBeVisible();
    await visit(member, "#/mail?setup=1");
    const dialog = member.getByRole("dialog", { name: "Add a mailbox" });
    await dialog.getByRole("button", { name: "Connect my work mailbox" }).click();
    await expect(dialog.getByLabel("Email address")).toHaveValue("ada@example.com");
    await expect(dialog.getByLabel("Password for apps")).toHaveValue("");
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" })).toBeHidden();
    await dialog.getByText(/Advanced settings/).click();
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" }).getByLabel("Server")).toHaveValue("imap.example.test");
    await expect(dialog.getByRole("group", { name: "Outgoing mail (SMTP)" }).getByLabel("Port")).toHaveValue("587");
    await dialog.getByRole("button", { name: "Back", exact: true }).click();
    await dialog.getByRole("button", { name: "Other mail (IMAP)" }).click();
    await expect(dialog.getByRole("group", { name: "Incoming mail (IMAP)" }).getByLabel("Server")).toHaveValue("");
    await admin.getByRole("button", { name: "Remove suggestion" }).click();
    await expect(admin.getByRole("button", { name: "Remove suggestion" })).toHaveCount(0);
    await visit(member, "#/mail?setup=1");
    await expect(dialog.getByRole("button", { name: "Other mail (IMAP)" })).toBeEnabled();
    await expect(dialog.getByRole("button", { name: "Connect my work mailbox" })).toHaveCount(0);
  } finally {
    await call(admin, "mail.external.policy.set", { clearPreset: true }).catch(() => undefined);
    await setting(admin, "mail.imap.servers", undefined).catch(() => undefined);
    await closeAccounts(accounts);
  }
});

test("MAIL-010: saving allowed servers enables Mail setup without a reload and the iCloud preset uses both hosts", async ({ browser }) => {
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

test("MAT-EXT-02: Admin toggles external mail accounts policy while Web Mail connects Gmail and Microsoft 365, switches unified and per-account inboxes, syncs, and disconnects", async ({ browser }) => {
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
    for (const [provider, name] of [["Google", "Gmail"], ["Microsoft", "Microsoft 365"]]) {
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
    await expect(connectedRegion.getByRole("list", { name: "Where people may connect a mailbox" })).toContainText("Offered");

    // Seed fake messages for both Gmail and Microsoft 365.
    await control("next", { provider: "gmail", address: "ada@gmail.test" });
    await control("next", { provider: "microsoft", address: "ada@contoso.test" });
    await control("deliver", { provider: "gmail", to: "ada@gmail.test", from: "dave@example.com", subject: "Gmail Launch Brief", text: "Ready for launch." });
    await control("deliver", { provider: "microsoft", to: "ada@contoso.test", from: "erin@contoso.test", subject: "M365 Budget Sheet", text: "Budget approved." });

    // 4. Ada connects Gmail and Microsoft 365 through OAuth callbacks.
    await visit(ada, "#/mail");
    await ada.getByRole("button", { name: "Add another mailbox" }).click();
    await ada.getByRole("dialog", { name: "Add a mailbox" }).getByRole("button", { name: "Gmail" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40gmail\.test\/inbox$/);
    await expect(ada.getByRole("list", { name: "Messages" })).toContainText("Gmail Launch Brief");

    // Trigger manual Sync now and verify sync notice & Last synced metadata.
    await ada.getByRole("button", { name: "Sync now" }).click();
    await expect(ada.getByRole("status").filter({ hasText: /Synced \(1 messages, 1 unread\)\./ })).toBeVisible();
    await expect(ada.locator(".ml-sync-meta")).toContainText("Last synced");

    // Connect Microsoft 365 via Accounts switcher.
    await ada.getByRole("button", { name: "Mailbox: ada@gmail.test" }).click();
    await ada.getByRole("menu", { name: "Mailboxes" }).getByRole("menuitem", { name: "Add another mailbox" }).click();
    await ada.getByRole("dialog", { name: "Add a mailbox" }).getByRole("button", { name: "Microsoft 365" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40contoso\.test\/inbox$/);
    await expect(ada.getByRole("list", { name: "Messages" })).toContainText("M365 Budget Sheet");

    // 5. Switch to Unified ("All inboxes") view and verify messages from both accounts appear with account pills.
    await ada.getByRole("button", { name: "Mailbox: ada@contoso.test" }).click();
    await ada.getByRole("menu", { name: "Mailboxes" }).getByRole("menuitemradio", { name: /All inboxes/ }).click();
    await expect(ada).toHaveURL(/#\/mail\/__all__\/inbox$/);
    const unifiedList = ada.getByRole("list", { name: "Messages" });
    await expect(unifiedList).toContainText("Gmail Launch Brief");
    await expect(unifiedList).toContainText("M365 Budget Sheet");
    await expect(unifiedList).toContainText("ada@gmail.test");
    await expect(unifiedList).toContainText("ada@contoso.test");

    // Open a message from unified inbox -> routes to its owning account.
    await unifiedList.getByRole("link", { name: /Gmail Launch Brief/ }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40gmail\.test\/inbox\//);

    // 6. Responsive zero-overflow checks at 1440x900 and 390x844.
    await ada.setViewportSize({ width: 1440, height: 900 });
    expect(await ada.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await ada.setViewportSize({ width: 390, height: 844 });
    const sender = ada.getByRole("region", { name: "Message from dave@example.com" }).locator(".ml-message-who");
    await expect(sender).toBeVisible();
    expect(await sender.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
    expect(await ada.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await ada.setViewportSize({ width: 1440, height: 900 });

    // Admin sees connected accounts with Last synced column and zero overflow at 390x844.
    await visit(hedy, "#/admin/p/mail.settings/external");
    const table = hedy.getByRole("table", { name: "Connected mailboxes" });
    await expect(table).toContainText("ada@gmail.test");
    await expect(table).toContainText("ada@contoso.test");
    await hedy.setViewportSize({ width: 390, height: 844 });
    expect(await hedy.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await hedy.setViewportSize({ width: 1440, height: 900 });

    // 7. Disconnect Gmail cleanly from Web Mail sidebar.
    await visit(ada, `#/mail/${encodeURIComponent("ada@gmail.test")}/inbox`);
    ada.once("dialog", (dialog) => dialog.accept());
    await ada.getByRole("button", { name: "Disconnect mailbox" }).click();
    await expect(ada).toHaveURL(/#\/mail\/ada%40contoso\.test\/inbox$/);
    await ada.getByRole("button", { name: "Mailbox: ada@contoso.test" }).click();
    await expect(ada.getByRole("menu", { name: "Mailboxes" })).not.toContainText("ada@gmail.test");
  } finally {
    const members = await call<{ userId: string; name: string }[]>(hedy, "organization.member.list").catch(() => []);
    const adaId = members.find((member) => member.name === "Ada Lovelace")?.userId;
    if (adaId) await call(hedy, "mail.admin.account.end", { user: adaId }).catch(() => undefined);
    await call(hedy, "mail.external.policy.set", { allowed: true, providers: ["gmail", "microsoft", "imap"] }).catch(() => undefined);
    await setting(hedy, "mail.google.clientId", undefined).catch(() => undefined);
    await setting(hedy, "mail.google.clientSecret", undefined).catch(() => undefined);
    await setting(hedy, "mail.microsoft.clientId", undefined).catch(() => undefined);
    await setting(hedy, "mail.microsoft.clientSecret", undefined).catch(() => undefined);
    await call(hedy, "mailfixture.provider.point", { endpoints: {} }).catch(() => undefined);
    await closeAccounts(accounts);
  }
});
