import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import type { Response } from "@playwright/test";
import { call, closeAccounts, PAGE, prepareAccounts, visit, workIn } from "../support/accounts";
import { attachChatScreen, openChatPlatforms } from "../support/chat-platforms";

/*
 * BAT-04 on the page (BRG-001, BRG-003, BRG-004): an administrator adds a webhook in Admin › Connections › Chat
 * platforms (the console's Connections section), sees that it can only send, is told in words that its webhook was removed, replaces the address, sends a
 * test message and removes the target; the address is never shown again, in the page or in any answer it reads. The
 * testing server answers the two Discord-shaped addresses below itself (apps/api/src/chat-platform-fixture.ts).
 */

const removed = "https://discord.com/api/webhooks/100000000000000002/test-fixture-removed";
const accepting = "https://discord.com/api/webhooks/100000000000000001/test-fixture-accepting";
const disclosing = (text: string) => text.includes("test-fixture-removed") || text.includes("test-fixture-accepting");

test("BAT-04: a webhook target only sends, says it was removed and never shows its address", async ({
  browser,
}, info) => {
  test.setTimeout(120_000);
  const pages = await prepareAccounts(browser);
  const [page] = pages;
  const answers: Response[] = [];
  let disclosed = false;
  try {
    const organization = await call<{ id: string }>(page, "organization.organization.create", {
      name: "Targets " + randomUUID(),
    });
    await workIn(page, organization.id);
    page.on("console", (message) => {
      disclosed ||= disclosing(message.text());
    });
    // Observe the real answers. A refresh can cancel a request while a route handler is reissuing it.
    page.on("response", (response) => {
      if (response.url().includes("/workspace-api/capabilities/identity.platform.")) answers.push(response);
    });

    await visit(page, "#/admin");
    // Chat platforms is in the console's Connections section, not Apps.
    await openChatPlatforms(page);
    const main = page.getByRole("main");
    await expect(main.getByRole("heading", { name: "Targets" })).toBeVisible();
    await expect(main.getByText("Your organization has no chat targets.")).toBeVisible();
    await attachChatScreen(page, info, "Chat platforms with targets");

    // Adding a webhook: the platform, its address in a password field, and the conversation's name.
    await main.getByRole("link", { name: "Add webhook" }).click();
    await expect(main.getByRole("heading", { name: "Add webhook" })).toBeVisible();
    await main.getByLabel("Platform").selectOption({ label: "Discord" });
    const address = main.getByLabel("Webhook address", { exact: true });
    await expect(address).toHaveAttribute("type", "password");
    await expect(main.getByText("Kept secret: it is never shown again, to you or anyone.")).toBeVisible();
    await address.fill("https://example.com/not-a-webhook");
    await main.getByLabel("Conversation name").fill("Sales");
    await main.getByRole("button", { name: "Add", exact: true }).click();
    await expect(main.getByRole("alert")).toContainText("the address must be a valid webhook URL for the platform");
    await address.fill(removed);
    await page.setViewportSize({ width: 390, height: 844 });
    await attachChatScreen(page, info, "Add webhook");
    await main.getByRole("button", { name: "Add", exact: true }).click();

    // It can only send, and its address is said to be set and never shown.
    await expect(main.getByRole("heading", { name: "Discord · Sales" })).toBeVisible();
    const can = main.getByLabel("What it can do", { exact: true });
    await expect(can.locator("div").filter({ hasText: "Send messages" }).locator("dd")).toHaveText("Supported");
    for (const label of [
      "Reply in threads",
      "Edit sent messages",
      "Receive mentions",
      "Receive all messages",
      "Direct messages",
      "Send files",
    ]) {
      await expect(can.locator("div").filter({ hasText: label }).locator("dd")).toHaveText("Not supported");
    }
    const kept = main.getByLabel("Webhook address", { exact: true });
    await expect(kept).toHaveValue("");
    await expect(main.getByText("Set, never shown again")).toBeVisible();

    // BAT-04: "Send test message" says in words that the webhook was removed.
    await main.getByRole("button", { name: "Send test message" }).click();
    await expect(main.getByRole("status").filter({ hasText: "Not sent" })).toHaveText(
      "Not sent: The webhook or the conversation was removed on the platform.",
    );
    await attachChatScreen(page, info, "Webhook removed");

    // A new address, then a test that is sent.
    await kept.fill(accepting);
    await main.getByRole("button", { name: "Replace" }).click();
    await expect(kept).toHaveValue("");
    await main.getByRole("button", { name: "Send test message" }).click();
    await expect(main.getByRole("status").filter({ hasText: "Test message sent." })).toBeVisible();
    expect(disclosing(await page.content())).toBe(false);

    await main.getByRole("link", { name: "Chat platforms" }).click();
    const row = main.getByRole("row").filter({ has: page.getByRole("link", { name: "Discord · Sales" }) });
    await expect(row).toContainText("Webhook, sends only");
    await expect(row).toContainText("Everyone in the organization");
    await expect(row).toContainText("Sent at");
    expect(await main.evaluate((pane) => pane.scrollWidth <= pane.clientWidth)).toBe(true);
    await attachChatScreen(page, info, "Targets listed");

    await row.getByRole("link").click();
    await main.getByRole("button", { name: "Remove" }).click();
    const dialog = page.getByRole("dialog", { name: "Remove Discord · Sales?" });
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Remove" }).click();
    await expect(main.getByText("Your organization has no chat targets.")).toBeVisible();
    expect(page.url().startsWith(PAGE)).toBe(true);
    for (const action of ["create", "update"]) {
      expect(answers.some((answer) => answer.ok() && answer.url().endsWith("identity.platform.target." + action))).toBe(
        true,
      );
    }
    for (const answer of answers) {
      expect(disclosing(await answer.text()), "a webhook address appeared in an answer").toBe(false);
    }
    expect(disclosed, "a webhook address appeared in the console").toBe(false);
  } finally {
    await closeAccounts(pages);
  }
});
