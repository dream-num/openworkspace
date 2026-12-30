import type { ConversationView } from "@open-workspace/chat-contracts";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { api, call, closeAccounts, make, prepareAccounts, remove, setAccountLanguage, visit } from "./support/accounts";

/*
 * LK3 Playwright E2E tests (CHAT-130, CHAT-134 to CHAT-138):
 *  - Pasting a workspace Docs link in the Chat composer previews a dismissible card and applies CHAT-041 check
 *  - Sent message keeps the pasted link text inside the bubble with the ResourceCard hanging underneath
 *  - Owner sees header (title + Copy link -> "Link copied"), cover well, "You are the owner", activity row,
 *    and inline manager access chip ("1 member can't open" -> grant "Can comment" -> "Group members can comment" -> remove)
 *  - Unauthorized member sees a lock and "You don't have access" without any file details, and "shared a file"
 *    in the conversation list preview (while the owner sees "[Docs] <title>")
 *  - Granting access from the access chip menu upgrades the other member's card to "You can comment" and updates
 *    their conversation list preview to "[Docs] <title>"; removing access reverts them to restricted
 */

const idOf = async (page: Page): Promise<string> =>
  (await (await page.request.get(api("session"))).json()).principal.user.id as string;

async function openConversation(page: Page, conversation: string) {
  await visit(page, `#/chat/c/${conversation}`);
  await expect(page.getByRole("textbox", { name: "Message", exact: true })).toBeVisible();
}

test.describe("Chat file cards and link previews (LK3; CHAT-130, CHAT-134 to CHAT-138)", () => {
  let accounts: Page[];
  let ids: Record<"hedy" | "ada" | "grace", string>;

  test.beforeAll(async ({ browser }) => {
    accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
    const [hedy, ada, grace] = accounts;
    ids = { hedy: await idOf(hedy), ada: await idOf(ada), grace: await idOf(grace) };
  });

  test.afterAll(async () => {
    await closeAccounts(accounts ?? []);
  });

  test("the last file's access menu stays above the composer and fits long translations", async () => {
    test.setTimeout(90_000);
    const [, ada] = accounts;
    const size = ada.viewportSize()!;
    const { id: conversation } = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: "File review",
      people: [ids.grace],
    });
    const file = await make(ada, "doc", "Review");
    try {
      await call(ada, "chat.file.grant", { conversation, files: [file], to: "conversation", role: "viewer" });
      await call(ada, "chat.message.send", { conversation, files: [file], text: "Review" });
      await ada.setViewportSize({ width: 320, height: 640 });
      for (const locale of ["ja-JP", "fr-FR", "ar-SA"]) {
        await setAccountLanguage(ada, locale);
        await visit(ada, `#/chat/c/${conversation}`);
        await expect(ada.locator("html")).toHaveAttribute("lang", locale);
        const card = ada.getByTestId("resource-card");
        const chip = card.getByTestId("card-access-chip");
        await expect(chip).toBeVisible();
        expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
        await chip.click();
        const menu = ada.locator(".ch-access-menu");
        await expect(menu).toBeInViewport({ ratio: 1 });
        await expect(menu.getByRole("menuitemradio", { checked: true })).toHaveCount(1);
        // Visibility alone does not catch a composer painting over the last action.
        const settings = menu.getByRole("menuitem").last();
        await settings.click({ trial: true });
        if (locale === "ja-JP")
          await test.info().attach("file-access", { contentType: "image/png", body: await menu.screenshot() });
        await ada.keyboard.press("Escape");
        await expect(menu).toBeHidden();
        await expect(chip).toBeFocused();
      }
    } finally {
      await ada.setViewportSize(size);
      await setAccountLanguage(ada, "en-US");
      await call(ada, "chat.conversation.delete", { conversation });
      await remove(ada, file);
    }
  });

  test("pasted Docs link card renders owner/activity/access chip/copy-link toast, restricted card isolates unauthorized readers, and conversation list previews adapt per reader", async () => {
    test.setTimeout(120_000);
    const [hedy, ada, grace] = accounts;

    // Create a Doc as Ada via API.
    const docName = `LK3 Launch Plan ${Date.now()}`;
    const created = await ada.request.post(api("files"), {
      data: { kind: "doc", name: docName, parentId: null },
    });
    expect(created.status()).toBe(201);
    const docId = ((await created.json()) as { id: string }).id;
    let groupId: string | undefined;
    try {
      const saved = await ada.request.put(api(`files/${docId}/content`), {
        data: { content: { id: docId, title: docName }, preview: docName },
      });
      expect(saved.status()).toBe(200);

      // Create a group conversation with Ada, Hedy, and Grace (neither Hedy nor Grace has access to docId yet; share with Hedy so strictly 1 member — Grace — cannot open).
      await call(ada, "drive.access.grant", { id: docId, subject: { kind: "user", id: ids.hedy }, role: "viewer" });
      const group = await call<ConversationView>(ada, "chat.conversation.create", {
        kind: "group",
        people: [ids.hedy, ids.grace],
      });
      groupId = group.id;

      await openConversation(ada, group.id);
      const origin = new URL(ada.url()).origin;
      const docUrl = `${origin}/#/file/${docId}`;

      const composer = ada.getByRole("textbox", { name: "Message", exact: true });
      await ada.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin });
      await ada.bringToFront();
      // Only the outside metadata is a fixture. Copying and dismissing a preview both keep the draft.
      const guide = "https://events.example.org/guide";
      await ada.route(
        api("capabilities/chat.link.preview"),
        (route) => route.fulfill({ json: { preview: { url: guide, title: "Visitor guide", siteName: "Events" } } }),
        { times: 1 },
      );
      await composer.fill(guide);
      const outside = ada.getByTestId("outside-link-preview-card");
      await expect(outside).toContainText("events.example.org");
      await expect(outside.getByRole("link")).toHaveAttribute("target", "_blank");
      await outside.hover();
      await outside.getByRole("button", { name: "Copy the link of Visitor guide" }).click();
      await expect(outside.getByRole("button", { name: "Link copied" })).toBeVisible();
      expect(await ada.evaluate(() => navigator.clipboard.readText())).toBe(guide);
      await outside.getByRole("button", { name: "Remove link preview" }).click();
      await expect(outside).toHaveCount(0);
      await expect(composer).toHaveValue(guide);

      // Paste/type the Docs URL into the composer and verify live composer link preview with dismiss button.
      await composer.fill(`Please review ${docUrl}`);

      const previewArea = ada.getByTestId("composer-link-previews");
      await expect(previewArea).toBeVisible();
      await expect(previewArea.getByRole("link", { name: docName, exact: true })).toBeVisible();
      await expect(previewArea.getByRole("button", { name: "Remove link preview" })).toBeVisible();

      // Pressing Enter triggers the CHAT-041 FileAccessDialog because Grace cannot open the file.
      await composer.press("Enter");
      const shareDialog = ada.getByRole("dialog");
      await expect(shareDialog).toBeVisible();
      // Choose "Don't share" and send without sharing so Grace initially sees the restricted card.
      await shareDialog.getByLabel("Don't share").click();
      await shareDialog.getByRole("button", { name: "Send without sharing" }).click();
      await expect(shareDialog).toBeHidden();

      // Owner (Ada) sees the pasted URL inside the bubble and the full ResourceCard hanging underneath.
      const adaCard = ada.getByTestId("resource-card").filter({ hasText: docName }).first();
      await expect(adaCard).toBeVisible();
      await expect(adaCard).toHaveAttribute("data-state", "ok");
      await expect(adaCard.getByRole("link", { name: docName, exact: true })).toBeVisible();
      await expect(adaCard).toContainText("You are the owner");
      await expect(adaCard).toContainText(/You haven't opened this file|No changes since last viewed by you/);

      // Use the file's canonical URL, without the private return route to this conversation.
      await ada.mouse.move(4, 4);
      await expect(adaCard.locator(".ow-copy-action")).toHaveCSS("opacity", "0");
      await adaCard.locator(".ow-rc-well").hover();
      await expect(adaCard.locator(".ow-copy-action")).toHaveCSS("opacity", "1");
      await adaCard.getByRole("button", { name: "Copy link" }).click();
      await expect(adaCard.getByRole("button", { name: "Link copied" })).toBeVisible();
      expect(await ada.evaluate(() => navigator.clipboard.readText())).toBe(docUrl);

      // Unauthorized reader (Grace) sees strictly the restricted card with ZERO title or owner metadata leaked.
      await openConversation(grace, group.id);
      const graceRestricted = grace.getByTestId("resource-card").first();
      await expect(graceRestricted).toBeVisible();
      await expect(graceRestricted).toHaveAttribute("data-state", "restricted");
      await expect(graceRestricted.locator(".ow-restricted-file-cover svg")).toBeVisible();
      await expect(graceRestricted.locator("img, .ow-rc-well, .ow-copy-action")).toHaveCount(0);
      await expect(graceRestricted).toContainText("You don't have access");
      await expect(graceRestricted.getByRole("button", { name: "Request access" })).toBeVisible();
      await expect(graceRestricted).not.toContainText(docName);
      await expect(graceRestricted).not.toContainText("Ada Lovelace");

      // Conversation list previews (CHAT-138): Ada sees "[Docs] <title>", Grace sees "shared a file".
      await visit(grace, "#/chat");
      await expect(grace.getByRole("list", { name: "Home" })).toContainText("shared a file");
      await expect(grace.getByRole("list", { name: "Home" })).not.toContainText(docName);

      // Owner uses the inline access chip menu to grant "Can comment" to the group.
      const accessChip = adaCard.getByTestId("card-access-chip");
      await expect(accessChip).toBeVisible();
      await expect(accessChip).toContainText("1 member can't open");
      await accessChip.click();

      const menu = ada.getByRole("menu", { name: "File access for this conversation" });
      await expect(menu).toBeVisible();
      await expect(menu.getByRole("menuitemradio", { name: "Can view" })).toBeVisible();
      await expect(menu.getByRole("menuitemradio", { name: "Can comment" })).toBeVisible();
      await expect(menu.getByRole("menuitemradio", { name: "Can edit" })).toBeVisible();
      await expect(menu.getByRole("menuitem", { name: "Open sharing settings" })).toBeVisible();
      await menu.getByRole("menuitemradio", { name: "Can comment" }).click();

      await expect(accessChip).toContainText("Group members can comment");

      // Grace now sees the full card with "Ada Lovelace is the owner · You can comment" and "[Docs] <title>" on Home!
      await visit(grace, "#/chat");
      await expect(grace.getByRole("list", { name: "Home" })).toContainText(`[Docs] ${docName}`);
      await openConversation(grace, group.id);
      const graceCard = grace.getByTestId("resource-card").filter({ hasText: docName }).first();
      await expect(graceCard).toBeVisible();
      await expect(graceCard).toHaveAttribute("data-state", "ok");
      await expect(graceCard.locator(".ow-restricted-file-cover")).toHaveCount(0);
      await expect(graceCard.locator(".ow-rc-well")).toBeVisible();
      await expect(graceCard).toContainText("Ada Lovelace is the owner");
      await expect(graceCard).toContainText("You can comment");

      // Owner removes the group's access from the access chip menu -> Grace returns to restricted!
      await accessChip.click();
      const menuAfter = ada.getByRole("menu", { name: "File access for this conversation" });
      await menuAfter.getByRole("menuitem", { name: "Remove the group's access" }).click();
      await expect(accessChip).toContainText("1 member can't open");

      await openConversation(grace, group.id);
      const graceRevoked = grace.getByTestId("resource-card").first();
      await expect(graceRevoked).toHaveAttribute("data-state", "restricted");
      await expect(graceRevoked.locator(".ow-restricted-file-cover svg")).toBeVisible();
      await expect(graceRevoked.locator("img, .ow-rc-well")).toHaveCount(0);
      await expect(graceRevoked).not.toContainText(docName);
      await expect(graceRevoked).toContainText("You don't have access");
    } finally {
      if (groupId) {
        await call(ada, "chat.conversation.leave", { conversation: groupId }).catch(() => {});
        await call(grace, "chat.conversation.leave", { conversation: groupId }).catch(() => {});
        await call(hedy, "chat.conversation.leave", { conversation: groupId }).catch(() => {});
      }
      await call(ada, "drive.file.trash", { id: docId }).catch(() => {});
    }
  });
});
