import { expect, test } from "@playwright/test";
import { api, call, closeAccounts, make, prepareAccounts, remove, sessionUserId, visit } from "./support/accounts";
import { captureApproval, expectBeside, expectReview } from "./support/approval-layout";

/*
 * BP55 Step 1 — Drive File Approvals end-to-end acceptance scenarios (Part B.1, Part F):
 *   - Request sequential approval on a Sheet via Drive's Request approval modal (2 approvers in order);
 *   - Sequential enforcement in UI (Approver 2 cannot decide until Approver 1 approves);
 *   - Edit between approvals automatically resets Approver 1's approval and bumps to Version 2;
 *   - Both approvers approve Version 2 -> permanent stamp & automatic file lock + Locked badge in Drive;
 *   - Editor unlocks file with audited reason, subsequent edit creates Version 3 while Version 2 keeps
 *     "Approved by … on …, version 2" permanently in Version history.
 */

test("BP55-AT-01: sequential Sheet approval, reset on edit, auto-lock, audited unlock, and version history stamp", async ({
  browser,
}) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [hedy, ada, grace] = pages;
  const sheetName = `Q4 Budget Approval ${Date.now()}`;
  let sheetId: string | undefined;

  try {
    // Look up member IDs for sharing.
    const members = await call<{ userId: string; name: string }[]>(hedy, "organization.member.list", {});
    const adaMember = members.find((m) => m.name === "Ada Lovelace");
    const graceMember = members.find((m) => m.name === "Grace Hopper");
    expect(adaMember && graceMember).toBeTruthy();

    // Hedy creates a Sheet, writes initial data, and shares editor access with Ada (Approver 1) and Grace (Approver 2).
    sheetId = await make(hedy, "sheet", sheetName);
    await call(hedy, "office.sheet.write", {
      id: sheetId,
      cell: "A1",
      rows: [
        ["Item", "Cost"],
        ["Cloud", 500],
      ],
    });
    await call(hedy, "drive.access.grant", {
      id: sheetId,
      subject: { kind: "user", id: adaMember!.userId },
      role: "editor",
    });
    await call(hedy, "drive.access.grant", {
      id: sheetId,
      subject: { kind: "user", id: graceMember!.userId },
      role: "editor",
    });

    // Step 1: Hedy opens Drive, opens actions menu -> Request approval modal, adds Ada then Grace in sequential order.
    await visit(hedy, "#/files");
    const hedyRow = hedy.locator(".dr-item", { hasText: sheetName }).first();
    await expect(hedyRow).toBeVisible();
    await hedyRow.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await hedy.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await hedy.getByRole("menuitem", { name: "Request approval" }).click();

    const modal = hedy.getByRole("dialog", { name: "Request file approval" });
    await expect(modal).toBeVisible();
    await modal.getByLabel("Select person").fill("Ada Lovelace");
    await modal.getByRole("option", { name: /Ada Lovelace/ }).click();
    await modal.getByLabel("Select person").fill("Grace Hopper");
    await modal.getByRole("option", { name: /Grace Hopper/ }).click();
    await modal.getByLabel("Approval order").selectOption("sequential");
    await modal.getByLabel("Message for approvers").fill("Please approve Q4 budget in order");
    const requestWidth = (await modal.boundingBox())!.width;
    expect(requestWidth).toBeGreaterThanOrEqual(560);
    expect(requestWidth).toBeLessThanOrEqual(640);
    await captureApproval(hedy, "drive-request-desktop", modal.locator("form"));
    // The native write may already be visible while Drive still has no mirrored body.
    const [preview] = await Promise.all([
      hedy.waitForResponse(api("capabilities/office.version.snapshot")),
      modal.getByRole("button", { name: "Preview", exact: true }).click(),
    ]);
    const live = await preview.json();
    expect(live).toMatchObject({ fileId: sheetId, isHistorical: false });
    expect(JSON.stringify(live.snapshot)).toContain("Cloud");
    const beforeSend = hedy.locator(".dr-review-expanded");
    await expect(beforeSend.locator(".dv-office-host")).toHaveAttribute("data-state", "ready", { timeout: 20000 });
    await captureApproval(hedy, "before-send-desktop", beforeSend);
    await beforeSend.getByRole("button", { name: "Back to approval" }).click();
    await expect(modal.getByLabel("Message for approvers")).toHaveText("Please approve Q4 budget in order");
    await modal.getByRole("button", { name: "Send request" }).click();
    await expect(modal).toBeHidden();
    await expect(hedy.getByText("Approval request sent.")).toBeVisible();

    // Step 2: Grace (Step 2) opens Shared with me -> File information; Approve button is NOT yet actionable.
    await visit(grace, "#/shared");
    const graceRow = grace.locator(".dr-item", { hasText: sheetName }).first();
    await expect(graceRow).toBeVisible();
    await graceRow.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await grace.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await grace.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const graceDialog = grace.getByRole("dialog");
    await expect(graceDialog.getByText("Please approve Q4 budget in order")).toBeVisible();
    await expect(graceDialog.getByRole("button", { name: "Approve", exact: true })).toHaveCount(0);
    await graceDialog.getByRole("button", { name: "Close" }).click();

    // Step 3: Ada (Step 1) opens Shared with me -> Version history & approvals, approves Step 1.
    await visit(ada, "#/shared");
    const adaRow = ada.locator(".dr-item", { hasText: sheetName }).first();
    await expect(adaRow).toBeVisible();
    await adaRow.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await ada.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await ada.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const adaDialog = ada.getByRole("dialog");
    await expect(adaDialog.getByRole("button", { name: "Approve", exact: true })).toBeVisible();
    const info = adaDialog.locator("#dr-review-info");
    const reviews = adaDialog.locator("#dr-review-approvals");
    await expectBeside(info, reviews);
    await expectReview(info, 1);
    const original = await call<{ snapshot: unknown }>(ada, "office.version.snapshot", { id: sheetId, docVersion: 1 });
    expect(JSON.stringify(original.snapshot)).toContain("Cloud");
    expect(JSON.stringify(original.snapshot)).toContain("500");
    const snapshot = reviews.getByRole("link", { name: "Version 1", exact: true });
    await expect(snapshot).toHaveAttribute("href", /viewSnapshot=1&docVersion=1&revision=/);
    await expect(snapshot).toHaveAttribute("target", "_blank");
    const comment = adaDialog.getByLabel("Approval comment");
    await comment.fill("First pass looks good");
    await captureApproval(ada, "drive-review-desktop", reviews);

    await ada.setViewportSize({ width: 375, height: 812 });
    const approvalTab = adaDialog.getByRole("button", { name: "Approvals & version history" });
    await expect(approvalTab).toHaveAttribute("aria-pressed", "true");
    await expect(info).toBeHidden();
    await captureApproval(ada, "drive-review-phone", reviews);
    await adaDialog.getByRole("button", { name: "File information" }).click();
    await expect(info).toBeVisible();
    await expect(reviews).toBeHidden();
    await expectReview(info, 1);
    await captureApproval(ada, "drive-info-phone", info);
    await approvalTab.click();
    await expect(comment).toHaveValue("First pass looks good");
    await adaDialog.getByRole("button", { name: "Approve", exact: true }).click();
    await ada.getByRole("button", { name: "Confirm approval" }).click();
    await expect(adaDialog.getByText("Approval recorded.")).toBeVisible();
    await expect(adaDialog.locator(".dr-approval-decision-approved")).toContainText("Approved");
    await adaDialog.getByRole("button", { name: "Close" }).click();
    await ada.setViewportSize({ width: 1440, height: 900 });

    // Step 4: Hedy edits the Sheet BEFORE Grace approves -> resets Ada's approval and bumps to Version 2!
    await call(hedy, "office.sheet.write", { id: sheetId, cell: "B2", rows: [[650]] });
    await visit(hedy, "#/files");
    const hedyRowAfterEdit = hedy.locator(".dr-item", { hasText: sheetName }).first();
    await hedyRowAfterEdit.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await hedy.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await hedy.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const hedyResetDialog = hedy.getByRole("dialog");
    await expect(hedyResetDialog.getByText(/Reset 1 time\(s\) after edits — now reviewing version 2/)).toBeVisible();
    await expect(hedyResetDialog.locator(".dr-approval-decision-pending")).toHaveCount(2);
    await expectReview(hedyResetDialog, 2);
    const updated = await call<{ snapshot: unknown }>(hedy, "office.version.snapshot", { id: sheetId, docVersion: 2 });
    expect(JSON.stringify(updated.snapshot)).toContain("650");
    await captureApproval(hedy, "drive-reset-desktop", hedyResetDialog);
    await hedyResetDialog.getByRole("button", { name: "Close" }).click();

    // Step 5: Ada re-approves Version 2, then Grace approves Version 2 -> completes & locks automatically!
    await visit(ada, "#/shared");
    await ada
      .locator(".dr-item", { hasText: sheetName })
      .first()
      .getByRole("button", { name: `Actions for ${sheetName}` })
      .click();
    await ada.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await ada.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const adaV2Dialog = ada.getByRole("dialog");
    await adaV2Dialog.getByLabel("Approval comment").fill("Updated 650 approved");
    await adaV2Dialog.getByRole("button", { name: "Approve", exact: true }).click();
    await ada.getByRole("button", { name: "Confirm approval" }).click();
    await expect(adaV2Dialog.getByText("Approval recorded.")).toBeVisible();
    await adaV2Dialog.getByRole("button", { name: "Close" }).click();

    await visit(grace, "#/shared");
    await grace
      .locator(".dr-item", { hasText: sheetName })
      .first()
      .getByRole("button", { name: `Actions for ${sheetName}` })
      .click();
    await grace.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await grace.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const graceV2Dialog = grace.getByRole("dialog");
    await expect(graceV2Dialog.getByRole("button", { name: "Approve", exact: true })).toBeVisible();
    await graceV2Dialog.getByLabel("Approval comment").fill("Final sign-off");
    await graceV2Dialog.getByRole("button", { name: "Approve", exact: true }).click();
    await grace.getByRole("button", { name: "Confirm approval" }).click();
    await expect(graceV2Dialog.getByText("Locked after approval")).toBeVisible();
    await expect(graceV2Dialog.locator(".dr-approval-stamp").first()).toContainText(
      /Approved by Ada Lovelace, Grace Hopper on .*, version 2/,
    );
    await graceV2Dialog.getByRole("button", { name: "Close" }).click();

    // Step 6: Hedy sees the Locked badge in Drive, unlocks with an audited reason, then edits to Version 3.
    await visit(hedy, "#/files");
    const lockedRow = hedy.locator(".dr-item", { hasText: sheetName }).first();
    await expect(lockedRow.locator(".dr-lock-badge")).toContainText("Locked");

    // Verify edit is blocked while locked.
    const blockedWrite = await hedy.request.post(api("capabilities/office.sheet.write"), {
      data: { id: sheetId, cell: "B2", rows: [[999]] },
    });
    expect(blockedWrite.status()).toBe(409);

    await lockedRow.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await hedy.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await hedy.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const unlockDialog = hedy.getByRole("dialog");
    await expect(unlockDialog.getByText("Locked after approval")).toBeVisible();
    await unlockDialog.getByLabel("Reason for unlocking").fill("Applying Q4 tax adjustment");
    await unlockDialog.getByRole("button", { name: "Unlock file" }).click();
    await expect(unlockDialog.getByText("File unlocked and recorded in the audit log.")).toBeVisible();
    await expect(unlockDialog.getByText("Locked after approval")).toHaveCount(0);
    await unlockDialog.getByRole("button", { name: "Close" }).click();

    // Edit after unlock creates Version 3 while Version 2 keeps its permanent approval stamp!
    await call(hedy, "office.sheet.write", { id: sheetId, cell: "B2", rows: [[700]] });
    await visit(hedy, "#/files");
    const unlockedRow = hedy.locator(".dr-item", { hasText: sheetName }).first();
    await expect(unlockedRow.locator(".dr-lock-badge")).toHaveCount(0);
    await unlockedRow.getByRole("button", { name: `Actions for ${sheetName}` }).click();
    await hedy.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await hedy.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const versionsDialog = hedy.getByRole("dialog");
    await versionsDialog.locator(".dr-versions-section summary").click();
    const versionItems = versionsDialog.locator(".dr-version-item");
    await expect(versionItems.filter({ hasText: "Version 3" })).toBeVisible();
    const v2Item = versionItems.filter({ hasText: "Version 2" });
    await expect(v2Item).toBeVisible();
    await expect(v2Item.locator(".dr-approval-stamp")).toContainText(
      /Approved by Ada Lovelace, Grace Hopper on .*, version 2/,
    );
    await versionsDialog.getByRole("button", { name: "Close" }).click();
  } finally {
    if (sheetId) {
      await call(hedy, "drive.file.unlock", { id: sheetId, reason: "Test cleanup" }).catch(() => undefined);
      await remove(hedy, sheetId).catch(() => undefined);
    }
    await closeAccounts(pages);
  }
});

test("Drive checks access before sending and the inbox cannot approve an unseen edit", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Ada Lovelace");
  const [owner, reviewer] = pages;
  const name = `Travel review ${Date.now()}`;
  const id = await make(owner, "sheet", name);
  const supporting: string[] = [];
  try {
    const revise = (amount: number) =>
      call(owner, "office.sheet.write", { id, cell: "A1", rows: [["Travel", amount]] });
    await revise(1200);
    await visit(owner, "#/files");
    await owner.getByRole("button", { name: `Actions for ${name}` }).click();
    await owner.getByRole("menuitem", { name: "Information & approvals" }).hover();
    await owner.getByRole("menuitem", { name: "Request approval" }).click();
    const dialog = owner.getByRole("dialog", { name: "Request file approval" });
    await dialog.getByLabel("Select person").fill("Ada Lovelace");
    await dialog.getByRole("option", { name: /Ada Lovelace/ }).click();
    await dialog.getByLabel("Message for approvers").fill("Check the travel total");
    await owner.setViewportSize({ width: 375, height: 812 });
    const send = dialog.getByRole("button", { name: "Send request" });
    await expect(dialog).toHaveCSS("width", "375px");
    await expect(send).toBeInViewport({ ratio: 1 });
    await dialog.getByLabel("Select person").scrollIntoViewIfNeeded();
    await expect(send).toBeInViewport({ ratio: 1 });
    await captureApproval(owner, "drive-request-phone", dialog.locator("form"));
    await send.click();
    const access = owner.getByRole("dialog", { name: "Share with them?" });
    await expect(access).toContainText("Ada Lovelace");
    await captureApproval(owner, "drive-sharing-check-phone", access);
    await owner.setViewportSize({ width: 1440, height: 900 });
    await captureApproval(owner, "drive-sharing-check-desktop", access);
    await owner.setViewportSize({ width: 375, height: 812 });
    await access.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog.getByLabel("Message for approvers")).toHaveText("Check the travel total");
    await send.click();
    await access.getByRole("button", { name: "Share and send" }).click();
    await expect(owner.getByText("Approval request sent.")).toBeVisible();

    await visit(reviewer, "#/approvals");
    const item = reviewer.getByRole("article").filter({ hasText: name });
    await expect(item).toContainText("Version 1");
    await expect(item.getByRole("link", { name: "Review request" })).toHaveAttribute("href", /^\/#\/requests\//);
    await item.getByRole("link", { name: "Review request" }).click();
    const inbox = reviewer.locator(".dr-review");
    await expectReview(inbox, 1);
    await captureApproval(reviewer, "inbox-drive-desktop", inbox);
    await reviewer.setViewportSize({ width: 390, height: 844 });
    await inbox.getByRole("button", { name: "File information" }).click();
    await expectReview(inbox, 1);
    await captureApproval(reviewer, "inbox-drive-phone", inbox);
    await inbox.getByRole("button", { name: "Close", exact: true }).click();
    await reviewer.setViewportSize({ width: 1440, height: 900 });
    await revise(1900);
    // Even after the live list advances, the last preview and its confirmation still refer to version 1.
    await expect(item).toContainText("Version 2");
    await item.getByRole("button", { name: "Approve", exact: true }).click();
    await expect(reviewer.getByRole("dialog")).toContainText("Version 1");
    await reviewer.getByRole("button", { name: "Confirm approval" }).click();
    await expect(reviewer.getByRole("alert")).toContainText("Review the latest details");
    await expect(item).toContainText("Version 2");
    await captureApproval(reviewer, "drive-conflict-desktop", item);
    await reviewer.setViewportSize({ width: 390, height: 844 });
    await captureApproval(reviewer, "drive-conflict-phone", item);
    await reviewer.setViewportSize({ width: 1440, height: 900 });

    // A batch must not silently switch the selected file to the unreviewed revision either.
    const reviewerId = await sessionUserId(reviewer);
    const policy = await make(owner, "doc", "Travel policy");
    supporting.push(policy);
    await call(owner, "drive.access.grant", { id: policy, subject: { kind: "user", id: reviewerId }, role: "viewer" });
    const second = await call<{ id: string }>(owner, "drive.approval.request", {
      fileId: policy,
      approvers: [{ kind: "user", userId: reviewerId }],
    });
    await reviewer.getByRole("button", { name: "Select requests" }).click();
    await item.getByRole("checkbox").check();
    await reviewer.getByRole("button", { name: "Approve selected (1)" }).click();
    await expect(reviewer.getByRole("dialog")).toContainText("Version 1");
    await reviewer.getByRole("button", { name: "Confirm approval" }).click();
    await expect(reviewer.getByRole("alert")).toContainText("Review each one again");
    await call(owner, "drive.approval.cancel", { id: second.id });

    await item.getByRole("link", { name: "Review request" }).click();
    await expectReview(inbox, 2);
    await inbox.getByRole("button", { name: "Close", exact: true }).click();
    await item.getByRole("button", { name: "Approve", exact: true }).click();
    await expect(reviewer.getByRole("dialog")).toContainText("Version 2");
    await reviewer.getByRole("button", { name: "Cancel", exact: true }).click();
    await visit(reviewer, "#/flows/approvals");
    await expect(item).toContainText("Version 2");
    await item.getByRole("button", { name: "Decline", exact: true }).click();
    await reviewer.getByRole("button", { name: "Confirm decline" }).click();
    await expect(reviewer.getByText("Request declined.")).toBeVisible();
    await expect(item).toHaveCount(0);
    const result = await call<{ approvals: { status: string; versionNumber: number }[]; lock: { locked: boolean } }>(
      owner,
      "drive.file.versions",
      { id },
    );
    expect(result.approvals).toHaveLength(1);
    expect(result.approvals[0]).toMatchObject({ status: "declined", versionNumber: 2 });
    expect(result.lock.locked).toBe(false);

    // A fresh request with a review deadline must also work from the phone link.
    const dueAt = Date.now() + 7 * 86_400_000;
    supporting.push(await make(owner, "sheet", "Private forecast"));
    const next = await call<{ steps: { requestId: string }[] }>(owner, "drive.approval.request", {
      fileId: id,
      approvers: [{ kind: "user", userId: reviewerId }],
      dueAt,
      attachmentIds: supporting,
    });
    await visit(reviewer, `#/requests/${next.steps[0].requestId}`);
    const review = reviewer.locator(".rq-review");
    await expectBeside(review.locator(".rq-paper"), review.locator(".rq-decision"));
    await expect(review.getByRole("button", { name: "Travel policy" })).toBeVisible();
    await expect(review).toContainText("Restricted or unavailable file");
    await expect(review).not.toContainText("Private forecast");
    await captureApproval(reviewer, "drive-link-desktop", review);
    await reviewer.setViewportSize({ width: 375, height: 812 });
    await expect(review).toHaveCSS("display", "block");
    await captureApproval(reviewer, "drive-link-phone", review);
    await expect(reviewer.getByRole("heading", { name })).toBeVisible();
    await expect(reviewer.getByText("Review due")).toBeVisible();
    await expect(reviewer.locator(".rq-file-link")).toHaveAttribute("href", `#/file/${id}?viewSnapshot=1&docVersion=2`);
    await reviewer.getByRole("button", { name: "Approve version" }).click();
    await reviewer.getByRole("button", { name: "Confirm approval" }).click();
    await expect(reviewer.getByRole("button", { name: "Decline" })).toHaveCount(0);
    const approved = await call<{ lock: { locked: boolean } }>(owner, "drive.file.versions", { id });
    expect(approved.lock.locked).toBe(true);
  } finally {
    await call(owner, "drive.file.unlock", { id }).catch(() => undefined);
    await remove(owner, id, ...supporting).catch(() => undefined);
    await closeAccounts(pages);
  }
});
