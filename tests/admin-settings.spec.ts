import { expect, test } from "@playwright/test";
import {
  call,
  closeAccounts,
  prepareAccounts,
  sessionUserId,
  setAccountLanguage,
  visit,
  workTogetherInNewOrganization,
} from "./support/accounts";

test("Admin opens the selected settings panel and only requests a conversation roster on demand", async ({
  browser,
}) => {
  const pages = await prepareAccounts(browser, "Ada Lovelace");
  const [admin, ada] = pages;
  const name = `Admin settings ${Date.now()}`;
  let conversation = "";
  try {
    conversation = (
      await call<{ id: string }>(admin, "chat.conversation.create", {
        kind: "space",
        name,
        people: [await sessionUserId(ada)],
      })
    ).id;
    const rosters: Record<string, unknown>[] = [];
    const views: string[] = [];
    admin.on("request", (request) => {
      if (request.url().endsWith("/capabilities/chat.admin.conversation.list")) rosters.push(request.postDataJSON());
      if (request.url().endsWith("/capabilities/mail.admin.overview.get")) views.push(request.postDataJSON().view);
    });
    await admin.setViewportSize({ width: 390, height: 844 });
    await visit(admin, "#/admin/p/mail.settings");
    await expect(admin.getByRole("region", { name: "Status" })).toBeVisible();
    expect(views).toEqual(["summary"]);
    await admin.getByRole("tab", { name: "Mail services", exact: true }).click();
    await expect(admin.getByRole("link", { name: "Manage company domains" }).first()).toHaveAttribute(
      "href",
      "#/admin/p/organization.domains",
    );
    await expect(admin.getByRole("region", { name: "Mailboxes people connect" })).toBeVisible();
    expect(views).toEqual(["summary", "external"]);
    await admin.locator('a[href$="?provider=microsoft"]').click();
    await expect(admin.getByRole("combobox", { name: "Provider settings" })).toHaveValue("microsoft");
    await expect(admin.getByRole("region", { name: "Microsoft application's client id", exact: true })).toBeVisible();
    await admin.goBack();
    await expect(admin.getByRole("tab", { name: "Mail services", exact: true })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await expect(admin.getByRole("combobox", { name: "Provider settings" })).not.toHaveValue("microsoft");
    await admin.goBack();
    await expect(admin.getByRole("tab", { name: "Setup", exact: true })).toHaveAttribute("aria-selected", "true");
    await visit(admin, "#/admin/p/chat.settings/spaces");
    const search = admin.getByRole("searchbox", { name: "Search by name or ID" });
    await expect(admin.getByRole("table", { name: "Group conversations and spaces" })).toBeVisible();
    expect(rosters).toEqual([{ limit: 21, summary: true }]);
    await search.fill(name);
    await expect.poll(() => rosters.at(-1)).toEqual({ query: name, limit: 21, summary: true });
    const row = admin.getByRole("row").filter({ hasText: name });
    await expect(row).toBeVisible();
    expect(rosters.every((request) => request.summary)).toBe(true);
    await row.getByText("View members").click();
    await expect(row).toContainText("Ada Lovelace");
    expect(rosters.at(-1)).toMatchObject({ conversation, memberLimit: 20 });
    await visit(admin, "#/admin/p/notifications.settings/push");
    await admin.getByLabel("Delivery channel").selectOption("apns");
    await expect(admin.getByRole("region", { name: "FCM service account", exact: true })).toBeHidden();
    await expect(admin.locator("main")).toContainText("APNs");
    expect(await admin.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  } finally {
    if (conversation) await call(admin, "chat.admin.conversation.delete", { conversation });
    await closeAccounts(pages);
  }
});

test("Chat Admin pages groups and spaces, keeping private chats out of searches and rosters", async ({ browser }) => {
  test.setTimeout(120_000);
  const pages = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [admin, ada, grace] = pages;
  try {
    await workTogetherInNewOrganization(admin, [ada, grace], `Chat Admin ${Date.now()}`);
    const people = [await sessionUserId(ada), await sessionUserId(grace)];
    const direct = await call<{ id: string }>(admin, "chat.conversation.create", {
      kind: "direct",
      people: [people[0]],
    });
    await call(admin, "chat.conversation.self");
    await visit(admin, "#/admin/p/chat.settings/spaces");
    await expect(admin.getByText("No groups or spaces yet")).toBeVisible();
    expect(await call(admin, "chat.admin.conversation.list", { conversation: direct.id })).toEqual([]);

    const group = await call<{ id: string }>(admin, "chat.conversation.create", {
      kind: "group",
      people,
      id: "group-internal",
    });
    for (let i = 1; i <= 20; i++) {
      const number = String(i).padStart(2, "0");
      await call(admin, "chat.conversation.create", {
        kind: "space",
        people: [],
        name: `Review ${number}`,
        id: `space-${number}`,
      });
    }
    await admin.reload();
    const rows = admin.getByRole("table").locator("tbody tr");
    const next = admin.getByRole("button", { name: "Next page", exact: true });
    const previous = admin.getByRole("button", { name: "Previous page", exact: true });
    await expect(rows).toHaveCount(20);
    await expect(previous).toBeDisabled();
    await expect(rows.first()).toContainText(group.id);
    await next.click();
    await expect(rows).toHaveCount(1);
    await expect(next).toBeDisabled();
    await expect(rows).toContainText("Review 20");
    await previous.click();
    await expect(rows).toHaveCount(20);
    await expect(rows.first()).toContainText(group.id);
    const search = admin.getByRole("searchbox", { name: "Search by name or ID" });
    await search.fill("Review 20");
    await expect(rows).toHaveCount(1);
    await expect(rows).toContainText("Review 20");
    await search.fill("review");
    await expect(rows).toHaveCount(20);
    await expect(next).toHaveCount(0);
    await search.fill(group.id);
    await expect(rows).toHaveCount(1);
    await expect(rows).toContainText(group.id);
    await rows.getByText("View members").click();
    await expect(rows).toContainText("Grace Hopper");
    await expect(rows.getByRole("button", { name: "Delete space" })).toHaveCount(0);
    await setAccountLanguage(admin, "zh-CN");
    await admin.setViewportSize({ width: 390, height: 844 });
    await admin.reload();
    await expect(admin.getByRole("heading", { name: "群聊与聊天室" })).toBeVisible();
    await expect(rows).toHaveCount(20);
    await expect(admin.getByText("第 1 页", { exact: true })).toBeVisible();
    expect(await admin.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await admin.getByRole("searchbox", { name: "按名称或 ID 搜索" }).fill(direct.id);
    await expect(admin.getByText("未找到匹配项，请尝试其他关键词。")).toBeVisible();
  } finally {
    await setAccountLanguage(admin, "en-US");
    await closeAccounts(pages);
  }
});

test("Shared external contacts preview an import before publishing and skip repeated addresses", async ({
  browser,
}) => {
  const pages = await prepareAccounts(browser);
  const [admin] = pages;
  const email = `contact-${Date.now()}@example.test`;
  try {
    await visit(admin, "#/admin/p/contacts.external");
    const preview = async () => {
      await admin.getByRole("button", { name: "Import CSV" }).click();
      const dialog = admin.getByRole("dialog");
      await dialog.locator('input[type="file"]').setInputFiles({
        name: "contacts.csv",
        mimeType: "text/csv",
        buffer: Buffer.from(
          `Name,Given Name,Family Name,E-mail 1 - Value,E-mail 2 - Value,Mobile Phone,Business Phone\r\nAlex Smith,Alex,Smith,${email},office-${email},12345,67890\r\n`,
        ),
      });
      await dialog.getByRole("button", { name: "Preview import" }).click();
      return dialog;
    };
    const dialog = await preview();
    await expect(dialog.getByRole("status")).toContainText("1 to add");
    await expect(dialog).toContainText(email);
    await dialog.getByRole("button", { name: "Confirm import" }).click();
    const row = admin.locator(".ct-admin-row").filter({ hasText: email });
    await row.getByRole("button", { name: "Edit external contact" }).click();
    await dialog.getByLabel("Notes").fill("Edited after import");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
    const saved = await call<{ contacts: { emails: string[] }[] }>(admin, "contacts.external.list");
    expect(saved.contacts.find((entry) => entry.emails.includes(email))).toMatchObject({
      name: { full: "Alex Smith", given: "Alex", family: "Smith" },
      emails: [email, `office-${email}`],
      phones: [
        { value: "12345", kind: "mobile" },
        { value: "67890", kind: "work" },
      ],
      notes: "Edited after import",
    });
    const duplicate = await preview();
    await expect(duplicate.getByRole("status")).toContainText("1 duplicates to skip");
    await expect(duplicate.getByRole("button", { name: "Confirm import" })).toBeDisabled();
  } finally {
    const result = await call<{ contacts: { id: string; emails: string[]; version: number }[] }>(
      admin,
      "contacts.external.list",
    );
    const contact = result.contacts.find((row) => row.emails.includes(email));
    if (contact) await call(admin, "contacts.external.delete", { id: contact.id, expectedVersion: contact.version });
    await closeAccounts(pages);
  }
});
