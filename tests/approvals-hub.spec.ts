import { readFile } from "node:fs/promises";
import { readZipArchive } from "../platform/server-core/src/data-export.ts";
import { expect, test, type Locator, type Page } from "@playwright/test";
import type { ApprovalStarterTemplate } from "../platform/core/src/approvals.ts";
import { accountRoutes } from "../platform/core/src/accounts.ts";
import { CORE, freshServer, makeAdministrator, skipStarterPack } from "./support/first-run";
import { captureApproval, expectBeside } from "./support/approval-layout";

async function postCap<T = unknown>(page: Page, origin: string, id: string, input: object = {}): Promise<T> {
  const res = await page.request.post(`${origin}/workspace-api/capabilities/${id}`, {
    headers: { origin },
    data: input,
  });
  expect(res.ok(), `${id} failed (${res.status()}): ${await res.text()}`).toBe(true);
  return res.json() as Promise<T>;
}

async function joinMember(browser: Parameters<Parameters<typeof test>[1]>[0]["browser"], origin: string, inviteLink: string, name: string) {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const token = /#\/join\/([\w-]+)/.exec(inviteLink)![1];
  const created = await page.request.post(`${origin}${accountRoutes.create}`, {
    headers: { origin },
    data: { token, name, password: "copper lantern orchard river" },
  });
  expect(created.ok(), `account create failed: ${await created.text()}`).toBe(true);
  const session = await page.request.get(`${origin}/workspace-api/session`).then((r) => r.json());
  return { ctx, page, id: session.principal.user.id as string };
}

test("Approvals Hub E2E: publish Discover starter template, live pre-submit route preview, return & resubmit, approve, and zh-CN parity", async ({ browser, page }) => {
  test.setTimeout(180_000);
  const server = await freshServer(`${CORE},files,drive,office,automation,notifications,approvals`, "embedded");
  const extraContexts: Awaited<ReturnType<typeof browser.newContext>>[] = [];
  try {
    // 1. Admin Ada sets up workspace and invites Grace (requester) and Linus (manager)
    await page.goto(server.link);
    await makeAdministrator(page);
    await skipStarterPack(page);
    await expect(page.getByRole("heading", { name: "Your workspace is ready" })).toBeVisible();
    await page.getByRole("button", { name: "Open the workspace" }).click();

    const graceInvite = await postCap<{ link: string }>(page, server.origin, "organization.invitation.create", {
      email: "grace@example.com",
      role: "member",
      link: true,
    });
    const linusInvite = await postCap<{ link: string }>(page, server.origin, "organization.invitation.create", {
      email: "linus@example.com",
      role: "member",
      link: true,
    });
    const grace = await joinMember(browser, server.origin, graceInvite.link, "Grace Hopper");
    const linus = await joinMember(browser, server.origin, linusInvite.link, "Linus Torvalds");
    extraContexts.push(grace.ctx, linus.ctx);

    await postCap(page, server.origin, "organization.member.profile.update", {
      userId: grace.id,
      managerId: linus.id,
      title: "Staff Engineer",
    });

    // 2. Admin opens Templates, sees the 5 Discover starter templates, and publishes "Expense claim"
    await page.goto(`${server.origin}/#/approvals/templates`);
    await expect(page.getByRole("heading", { name: "Approval templates" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Discover starter templates" })).toBeVisible();
    await expect(page.locator(".ap-starter")).toHaveCount(5);

    const expenseStarterCard = page.locator(".ap-starter", { hasText: "Expense claim" });
    await expenseStarterCard.getByRole("button", { name: "Use & publish" }).click();
    await expect(page.getByText("Template version published.")).toBeVisible();
    await expect(page.locator(".ap-card", { hasText: "Expense claim" })).toContainText("v1");

    // 3. Grace opens Approvals Hub, clicks "New request", fills Expense claim, sees LIVE pre-submit route preview with Linus's name!
    await grace.page.goto(`${server.origin}/#/approvals`);
    await expect(grace.page.getByRole("heading", { name: "Awaiting me" })).toBeVisible();
    await grace.page.getByRole("button", { name: "Delegations", exact: true }).click();
    const delegations = grace.page.getByRole("dialog", { name: "Approval delegations" });
    await captureApproval(grace.page, "approval-delegation-desktop", delegations);
    await grace.page.setViewportSize({ width: 375, height: 812 });
    const agentTab = delegations.getByRole("button", { name: /Personal agent/ });
    await agentTab.click();
    await expect(agentTab).toHaveAttribute("aria-pressed", "true");
    await captureApproval(grace.page, "approval-delegation-phone", delegations.locator(".ap-modal-body"));
    await grace.page.keyboard.press("Escape");
    await expect(delegations).toBeHidden();
    await grace.page.setViewportSize({ width: 1440, height: 900 });
    await grace.page.getByRole("button", { name: "New request" }).first().click();

    const modal = grace.page.getByRole("dialog", { name: "New approval request" });
    await expect(modal.getByRole("heading", { name: "New approval request" })).toBeVisible();
    await modal.getByLabel(/Expense title/).fill("Q4 Customer Visit");
    const lineRow = modal.locator(".ap-line-row").first();
    await lineRow.getByLabel("Description").fill("Flight ticket");
    await lineRow.getByLabel("Category").fill("Travel");
    await lineRow.getByLabel("Amount").fill("4200");

    const preview = modal.locator(".ap-modal-grid > aside");
    const form = modal.locator(".ap-modal-grid > .ap-form");
    const submit = modal.getByRole("button", { name: "Submit request" });
    await expect(preview).toContainText("Linus Torvalds");
    await expectBeside(form, preview);
    await captureApproval(grace.page, "approval-form-desktop", modal.locator(".ap-modal-grid"));

    await grace.page.setViewportSize({ width: 375, height: 812 });
    await expect(modal).toHaveCSS("width", "375px");
    await expect(lineRow.getByLabel("Amount")).toHaveValue("4200");
    await expect(submit).toBeInViewport({ ratio: 1 });
    await captureApproval(grace.page, "approval-form-phone", modal.locator(".ap-modal-grid"));
    await modal.getByRole("button", { name: "Approval route preview" }).click();
    await expect(preview).toBeFocused();
    const formBox = (await form.boundingBox())!;
    expect((await preview.boundingBox())!.y).toBeGreaterThanOrEqual(formBox.y + formBox.height - 1);
    await expect(submit).toBeInViewport({ ratio: 1 });
    await captureApproval(grace.page, "approval-route-phone", preview);
    const fields = await lineRow.locator("label").evaluateAll(labels => labels.map(label => label.getBoundingClientRect().width));
    expect(fields).toHaveLength(4);
    expect(Math.min(...fields)).toBeGreaterThanOrEqual(130);
    await grace.page.setViewportSize({ width: 1440, height: 900 });

    const { templates } = await postCap<{ templates: { id: string; slug: string }[] }>(
      grace.page, server.origin, "approvals.template.list", { status: "published" },
    );
    const templateId = templates.find(item => item.slug === "expense-claim")!.id;
    for (const title of ["Airfare estimate", "Hotel reservation"]) {
      const prior = await postCap<{ id: string }>(grace.page, server.origin, "approvals.request.create", {
        templateId, title, formValues: { title, currency: "USD", items: [{ description: title, category: "Travel", amount: 300 }] },
      });
      await postCap(linus.page, server.origin, "approvals.request.decide", { id: prior.id, decision: "approved" });
    }
    async function sharedFile(kind: string, name: string) {
      const created = await grace.page.request.post(server.origin + "/workspace-api/files", {
        headers: { origin: server.origin }, data: { kind, name, parentId: null },
      });
      expect(created.status(), await created.text()).toBe(201);
      const { id } = await created.json();
      await postCap(grace.page, server.origin, "drive.access.grant", { id, subject: { kind: "user", id: linus.id }, role: "viewer" });
      return id as string;
    }
    const attachments = [await sharedFile("doc", "Visit itinerary"), await sharedFile("sheet", "Visit expenses")];
    await postCap(grace.page, server.origin, "office.doc.write", {
      id: attachments[0], text: "Customer visit itinerary\n\n09:00  Product workshop\n11:30  Customer feedback session\n14:00  Implementation review\n16:30  Next steps and owners",
    });
    await postCap(grace.page, server.origin, "office.sheet.write", {
      id: attachments[1], cell: "A1", rows: [["Item", "Estimate", "Actual"], ["Flight", 4200, 3800], ["Hotel", 300, 280]],
    });
    await postCap(grace.page, server.origin, "office.sheet.write", {
      id: attachments[1], cell: "AA65", rows: [["Final reconciliation"]],
    });
    const links = grace.page.getByRole("dialog", { name: "Link approvals" });
    async function attachAndOpenLinks(dialog: Locator) {
      await dialog.getByRole("button", { name: "Attach files" }).click();
      const picker = grace.page.locator(".fp-dialog");
      await picker.getByRole("searchbox").fill("Visit");
      await picker.getByRole("option", { name: /Visit itinerary/ }).click();
      await picker.getByRole("option", { name: /Visit expenses/ }).click();
      await picker.getByRole("button", { name: "Select", exact: true }).click();
      await dialog.getByRole("button", { name: "Link approvals" }).click();
    }
    await attachAndOpenLinks(modal);
    await links.getByText("Airfare estimate").click();
    await links.getByText("Hotel reservation").click();
    const options = links.locator(".am-options label:has(:checked)");
    await expect(options).toHaveCount(2);
    const firstOption = (await options.first().boundingBox())!;
    expect((await options.last().boundingBox())!.y).toBeGreaterThanOrEqual(firstOption.y + firstOption.height + 8);
    await links.getByRole("button", { name: "Filters" }).click();
    await links.getByLabel("Status").selectOption("approved");
    await expect(options).toHaveCount(2);
    await links.getByLabel("Template").selectOption(templateId);
    await links.locator('input[type="date"]').first().fill("2020-01-01");
    await expect(options).toHaveCount(2);
    await captureApproval(grace.page, "approval-search-desktop", links);
    await grace.page.setViewportSize({ width: 375, height: 812 });
    await captureApproval(grace.page, "approval-search-phone", links);
    await links.getByRole("button", { name: "Clear filters" }).click();
    await links.getByRole("button", { name: "Filters", exact: true }).click();
    await links.getByRole("button", { name: "Preview Hotel reservation" }).click();
    const beforeAdding = grace.page.locator(".am-linked");
    await expect(beforeAdding).toContainText("300");
    await beforeAdding.getByRole("button", { name: "Close" }).click();
    await expect(options).toHaveCount(2);
    await grace.page.setViewportSize({ width: 1440, height: 900 });
    await captureApproval(grace.page, "approval-picker-desktop", links);
    await grace.page.setViewportSize({ width: 375, height: 812 });
    await expect.poll(() => options.evaluateAll(([first, second]) =>
      second.getBoundingClientRect().top - first.getBoundingClientRect().bottom
    )).toBeGreaterThanOrEqual(8);
    await captureApproval(grace.page, "approval-picker-phone", links);
    await links.getByRole("button", { name: "Add selected (2)" }).click();
    const materials = modal.locator(".am-materials");
    await expect(materials.locator(".am-preview")).toHaveCount(4);
    await materials.evaluate(node => node.scrollIntoView({ block: "center" }));
    await captureApproval(grace.page, "approval-materials-phone", materials);
    await grace.page.setViewportSize({ width: 1440, height: 900 });
    await materials.evaluate(node => node.scrollIntoView({ block: "center" }));
    await captureApproval(grace.page, "approval-materials-desktop", materials);

    // Pre-submit route preview MUST resolve server-computed total & approver name BEFORE submit!
    await expect(modal).toContainText("Server-computed total: $4,200.00");
    await expect(modal).toContainText("Linus Torvalds");
    await submit.click();

    // Lands on request detail page showing chain & pending status
    await expect(grace.page.getByRole("heading", { name: "Q4 Customer Visit" })).toBeVisible();
    await expect(grace.page.locator(".ap-step-active")).toContainText("Linus Torvalds");
    const requestUrl = grace.page.url();

    // 4. Linus sees the pending approval in "Awaiting me", opens it, runs Secretary Summary, and Returns for changes
    await linus.page.setViewportSize({ width: 375, height: 812 });
    await linus.page.goto(`${server.origin}/#/approvals`);
    const filters = linus.page.getByRole("button", { name: "Filters", exact: true });
    await expect(filters).toHaveAttribute("aria-expanded", "false");
    await filters.click();
    await expect(linus.page.locator(".ap-filters")).toBeVisible();
    await filters.click();
    await expect(linus.page.locator(".ap-filters")).toBeHidden();
    await linus.page.setViewportSize({ width: 1440, height: 900 });
    await expect(linus.page.getByRole("link", { name: "Q4 Customer Visit" })).toBeVisible();
    await linus.page.getByRole("link", { name: "Q4 Customer Visit" }).click();
    await expect(linus.page.getByRole("heading", { name: "Q4 Customer Visit" })).toBeVisible();

    const queue = linus.page.locator(".ap-queue");
    const pane = linus.page.locator(".ap-reading-pane");
    await expectBeside(queue, pane);
    await expect(queue.locator('[aria-current="page"]')).toContainText("Q4 Customer Visit");
    await expect(linus.page.getByRole("button", { name: "Approve", exact: true })).toHaveCount(1);
    await expect(pane.locator(".am-preview")).toHaveCount(4);
    await expect(pane.getByRole("button", { name: "Secretary summary" })).toBeHidden();
    const linked = linus.page.locator(".am-linked");
    await captureApproval(linus.page, "approval-detail-desktop", pane);
    await pane.getByRole("button", { name: "Hotel reservation", exact: true }).click();
    await expect(linked).toContainText("300");
    await captureApproval(linus.page, "approval-linked-desktop", linked);
    await linked.getByRole("button", { name: "Close" }).click();
    const archive = linus.page.waitForEvent("download");
    await pane.getByRole("button", { name: "Download ZIP (2)" }).click();
    const download = await archive;
    expect(download.suggestedFilename()).toMatch(/\.zip$/);
    expect(await download.failure()).toBeNull();
    const entries = readZipArchive(await readFile(await download.path()));
    expect(entries.size).toBe(2);
    expect(entries.get("1 - Visit itinerary.univer.json")?.toString()).toContain("Customer visit itinerary");
    expect(entries.get("2 - Visit expenses.univer.json")?.toString()).toContain("Final reconciliation");
    await linus.page.evaluate(() => window.scrollTo(0, 0));
    await linus.page.setViewportSize({ width: 375, height: 812 });
    await expect(queue).toBeHidden();
    await expect(pane.getByRole("button", { name: "Secretary summary" })).toBeHidden();
    await expect(pane.getByRole("button", { name: "Approve", exact: true })).toBeInViewport();
    await captureApproval(linus.page, "approval-detail-phone", pane);
    await pane.getByRole("button", { name: "Hotel reservation", exact: true }).click();
    await expect(linked).toContainText("300");
    await captureApproval(linus.page, "approval-linked-phone", linked);
    await linked.getByRole("button", { name: "Close" }).click();
    await pane.getByRole("button", { name: "More actions" }).click();
    await expect(pane.getByRole("button", { name: "Secretary summary" })).toBeVisible();
    await captureApproval(linus.page, "approval-more-phone", pane);
    await pane.getByRole("button", { name: "Fewer actions" }).click();
    await pane.getByRole("button", { name: "Approval chain" }).click();
    await expect(pane.locator(".ap-detail-grid > aside")).toBeFocused();
    await linus.page.setViewportSize({ width: 1440, height: 900 });

    const originalReview = await linus.ctx.newPage();
    await originalReview.goto(requestUrl);
    await expect(originalReview.locator(".ap-step-active")).toBeVisible();
    await pane.getByRole("button", { name: "More actions" }).click();
    await captureApproval(linus.page, "approval-more-desktop", pane);
    await linus.page.getByRole("button", { name: "Secretary summary" }).click();
    await expect(linus.page.locator(".ap-secretary")).toContainText("4,200");
    await expect(linus.page.locator(".ap-secretary")).toContainText("person's decision");

    await linus.page.getByRole("button", { name: "Return for changes" }).click();
    await linus.page.getByLabel("Required changes").fill("Please lower airfare to 3,800");
    await linus.page.getByRole("button", { name: "Send back to submitter" }).click();
    await expect(linus.page.getByText("Request returned to submitter for revision.")).toBeVisible();

    // 5. Grace reloads, edits & resubmits, preserving returned history!
    await grace.page.reload();
    await expect(grace.page.getByRole("button", { name: "Edit and resubmit" })).toBeVisible();
    await grace.page.getByRole("button", { name: "Edit and resubmit" }).click();
    await grace.page.locator(".ap-line-row").first().getByLabel("Amount").fill("3800");
    await grace.page.getByLabel("Summary of changes").fill("Adjusted airfare to 3,800");
    await grace.page.getByRole("button", { name: "Resubmit request" }).click();
    await expect(grace.page.getByText("Request revised and resubmitted.")).toBeVisible();
    await expect(grace.page.getByText("Revision #1")).toBeVisible();

    // An open copy of the original must not sign off on a different amount after resubmission.
    await originalReview.getByRole("button", { name: "Approve", exact: true }).click();
    await originalReview.getByRole("button", { name: "Confirm approval" }).click();
    await expect(originalReview.getByRole("alert")).toContainText("Review the latest details");
    await expect(originalReview.getByText("Revision #1")).toBeVisible();
    await originalReview.close();

    // 6. Linus reloads and approves the resubmitted request -> status becomes Approved!
    await linus.page.reload();
    const references = pane.locator(".am-materials");
    for (const name of ["Airfare estimate", "Hotel reservation", "Visit itinerary", "Visit expenses"]) {
      await expect(references.getByRole("button", { name, exact: true })).toBeVisible();
    }
    await linus.page.getByRole("button", { name: "Approve", exact: true }).click();
    await captureApproval(linus.page, "approval-confirm-desktop", linus.page.locator(".ow-confirm-action"));
    await linus.page.getByRole("button", { name: "Confirm approval" }).click();
    await expect(linus.page.getByText("Approval recorded.")).toBeVisible();
    await expect(linus.page.locator(".ap-pill-status-approved").first()).toBeVisible();

    // Drive keeps its primary version and shows the same supporting documents and restricted links.
    const report = await sharedFile("sheet", "Travel budget");
    await postCap(grace.page, server.origin, "office.sheet.write", {
      id: report, cell: "A1", rows: [["Expense", "Budget", "Actual"], ["Airfare", 4200, 3800], ["Lodging", 300, 280], ["Total", 4500, 4080]],
    });
    await grace.page.goto(server.origin + "/#/files");
    await grace.page.getByRole("button", { name: "Actions for Travel budget" }).click();
    await grace.page.getByRole("menuitem", { name: "Request approval" }).click();
    const draft = grace.page.getByRole("dialog", { name: "Request file approval" });
    await draft.getByLabel("Select person").fill("Linus Torvalds");
    await draft.getByRole("option", { name: /Linus Torvalds/ }).click();
    await draft.getByLabel("Message for approvers").fill("Please check the final travel costs against the approved estimates.");
    await attachAndOpenLinks(draft);
    await links.getByRole("searchbox").fill("Airfare");
    await links.getByText("Airfare estimate").click();
    await links.getByRole("searchbox").fill("Hotel");
    await links.getByText("Hotel reservation").click();
    await links.getByRole("button", { name: "Add selected (2)" }).click();
    await expect(draft.locator(".am-row")).toHaveCount(4);
    await draft.locator(".am-materials").scrollIntoViewIfNeeded();
    await captureApproval(grace.page, "drive-materials-desktop", draft.locator("form"));
    await grace.page.setViewportSize({ width: 375, height: 812 });
    await draft.locator(".am-materials").evaluate(node => node.scrollIntoView({ block: "center" }));
    await captureApproval(grace.page, "drive-materials-phone", draft.locator("form"));
    await draft.getByRole("button", { name: "Send request" }).click();
    await expect(draft).toBeHidden();

    await linus.page.goto(server.origin + "/#/shared");
    await linus.page.getByRole("button", { name: "Actions for Travel budget" }).click();
    await linus.page.getByRole("menuitem", { name: "Version history & approvals" }).click();
    const review = linus.page.locator(".dr-review");
    const comment = review.getByLabel("Approval comment");
    await expect(review.getByRole("cell", { name: "4080" })).toBeVisible();
    const source = review.locator(".dr-review-source");
    const groups = review.locator(".am-group");
    await expect(source).toContainText("Main file");
    await expect(source).toContainText("Travel budget");
    await expect(review.locator(".am-preview")).toHaveCount(4);
    await expectBeside(groups.first(), groups.last());
    await comment.fill("Checked the itinerary and receipts");
    await captureApproval(linus.page, "drive-combined-desktop", review);
    await review.locator(".am-materials").getByRole("button", { name: "Visit itinerary" }).click();
    await expect(review.getByText(/Product workshop/)).toBeVisible();
    await expect(source).toContainText("Visit itinerary");
    await expect(review.locator(".am-materials").getByRole("button", { name: "Visit itinerary" })).toHaveAttribute("aria-current", "true");
    await captureApproval(linus.page, "drive-attachment-desktop", review);
    await review.getByRole("button", { name: "Next file" }).click();
    await expect(source).toContainText("Visit expenses");
    await review.getByRole("button", { name: "Zoom in" }).click();
    await expect(review.getByRole("button", { name: "Reset zoom" })).toHaveText("125%");
    await review.getByRole("button", { name: "Reset zoom" }).click();
    await review.getByRole("button", { name: "Full screen" }).click();
    const expanded = linus.page.locator(".dr-review-expanded");
    await expect(expanded.getByRole("cell", { name: "Flight", exact: true })).toBeVisible();
    await expanded.getByRole("button", { name: "Next rows" }).click();
    await expanded.getByRole("button", { name: "Next columns" }).click();
    await expect(expanded.getByRole("cell", { name: "Final reconciliation" })).toBeVisible();
    await captureApproval(linus.page, "drive-full-desktop", expanded);
    await expanded.getByRole("button", { name: "Back to approval" }).click();
    await review.getByRole("button", { name: "Back to main file" }).click();
    await expect(review.getByRole("cell", { name: "4080" })).toBeVisible();
    await linus.page.setViewportSize({ width: 375, height: 812 });
    await review.getByRole("button", { name: "Approvals & version history" }).click();
    await review.locator(".am-materials").getByRole("button", { name: "Visit itinerary" }).click();
    await expect(expanded).toContainText("Product workshop");
    await captureApproval(linus.page, "drive-attachment-phone", expanded);
    await expanded.getByRole("button", { name: "Next file" }).click();
    await expect(expanded.getByRole("cell", { name: "Flight", exact: true })).toBeVisible();
    await expanded.getByRole("button", { name: "Next rows" }).click();
    await expanded.getByRole("button", { name: "Next columns" }).click();
    await expect(expanded.getByRole("cell", { name: "Final reconciliation" })).toBeVisible();
    await captureApproval(linus.page, "drive-full-phone", expanded);
    await expanded.getByRole("button", { name: "Back to approval" }).click();
    await expect(comment).toHaveValue("Checked the itinerary and receipts");
    await expect(review.locator(".am-preview[aria-current]")).toHaveCount(0);
    const filesBox = (await groups.first().boundingBox())!;
    expect((await groups.last().boundingBox())!.y).toBeGreaterThanOrEqual(filesBox.y + filesBox.height + 8);
    await captureApproval(linus.page, "drive-combined-phone", review);
    await review.getByRole("button", { name: "Approve", exact: true }).click();
    await expect(linus.page.locator(".ow-confirm-action")).toContainText("Travel budget");
    await captureApproval(linus.page, "approval-confirm-phone", linus.page.locator(".ow-confirm-action"));
    await linus.page.getByRole("button", { name: "Confirm approval" }).click();
    await expect(review.getByRole("button", { name: "Approve", exact: true })).toHaveCount(0);

    // Recreate the mixed-language snapshot written by older Chinese starter packs.
    const { starters } = await postCap<{ starters: ApprovalStarterTemplate[] }>(page, server.origin, "approvals.template.starters");
    const leave = starters.find(item => item.slug === "leave-request")!;
    const template = await postCap<{ id: string }>(page, server.origin, "approvals.template.create", {
      slug: leave.slug, name: leave.nameZh, description: leave.descriptionZh, category: leave.category,
      formSchema: leave.formSchema, chainSpec: leave.chainSpec, specialCases: leave.specialCases, publish: true,
    });
    const original = await postCap<{ id: string }>(grace.page, server.origin, "approvals.request.create", {
      templateId: template.id, title: "年假申请", formValues: {
        leaveType: "Annual", days: 2, startDate: "2026-12-17", endDate: "2026-12-18", reason: "休假期间由 Pat 代为处理日常咨询。",
      },
    });

    const reviewerPrefs = await postCap<{ preferences: { uiLocale: { version: number } } }>(
      linus.page, server.origin, "localization.preferences.get", {},
    );
    await postCap(linus.page, server.origin, "localization.preferences.update", {
      changes: { uiLocale: { value: "zh-CN", expectedVersion: reviewerPrefs.preferences.uiLocale.version } },
    });
    await linus.page.reload();
    await expect(linus.page.locator("html")).toHaveAttribute("lang", "zh-CN");

    // A form without attachments or money needs no empty document pane.
    await linus.page.goto(server.origin + "/#/approvals/" + original.id);
    await expect(pane.getByText("休假期间由 Pat 代为处理日常咨询。")).toBeVisible();
    await expect(pane.locator(".am-materials")).toHaveCount(0);
    await captureApproval(linus.page, "approval-plain-phone", pane);
    await linus.page.setViewportSize({ width: 1440, height: 900 });
    await captureApproval(linus.page, "approval-plain-desktop", pane);

    // A custom non-financial request can be reviewed with its own document.
    const publication = await postCap<{ id: string }>(page, server.origin, "approvals.template.create", {
      slug: "release-review", name: "内容发布审批", category: "operations", publish: true,
      formSchema: { fields: [
        { id: "scope", label: "发布范围", type: "short_text", required: true },
        { id: "notes", label: "发布说明", type: "paragraph" },
      ] },
      chainSpec: { nodes: [{ ...leave.chainSpec.nodes[0], label: "负责人审批" }] },
      specialCases: leave.specialCases,
    });
    const checklist = await sharedFile("doc", "发布检查清单");
    await postCap(grace.page, server.origin, "office.doc.write", {
      id: checklist, text: "帮助中心发布检查清单\n\n1. 核对桌面和手机上的操作步骤。\n2. 验证所有帮助链接与截图。\n3. 确认客服团队已收到更新通知。",
    });
    const release = await postCap<{ id: string }>(grace.page, server.origin, "approvals.request.create", {
      templateId: publication.id, title: "帮助中心新版发布", attachments: [{ fileId: checklist }],
      formValues: { scope: "中文帮助中心", notes: "更新新成员入门指南和常见问题，审核通过后发布。" },
    });
    await linus.page.goto(server.origin + "/#/approvals/" + release.id);
    const documentButton = pane.getByRole("button", { name: "发布检查清单" });
    await expect(documentButton).toBeVisible();
    await expect(queue.locator('[aria-current="page"]')).toContainText("帮助中心新版发布");
    await expect(pane).not.toContainText(/USD|费用明细|行程安排|关联审批单/);
    for (const [layout, width, height] of [["desktop", 1440, 900], ["phone", 375, 812]] as const) {
      await linus.page.setViewportSize({ width, height });
      await captureApproval(linus.page, "approval-release-" + layout, pane);
      await documentButton.click();
      await expect(expanded).toContainText("验证所有帮助链接与截图");
      await captureApproval(linus.page, "approval-document-" + layout, expanded);
      await expanded.getByRole("button", { name: "返回审批" }).click();
    }
    await pane.getByRole("button", { name: "同意", exact: true }).click();
    await expect(linus.page.locator(".ow-confirm-action")).toContainText("帮助中心新版发布");
    await linus.page.getByRole("button", { name: "确认同意", exact: true }).click();
    const next = pane.locator(".am-next");
    await expect(next).toContainText("年假申请");
    await captureApproval(linus.page, "approval-next-phone", pane);
    await linus.page.setViewportSize({ width: 1440, height: 900 });
    await captureApproval(linus.page, "approval-next-desktop", pane);
    await next.click();
    await expect(pane.getByRole("heading", { name: "年假申请" })).toBeVisible();
    await expect(pane.locator(".am-materials, .am-next, .ap-notice")).toHaveCount(0);

    // 7. Simplified Chinese (zh-CN) UI parity with zero missing translation keys
    const prefs = await postCap<{ preferences: { uiLocale: { version: number } } }>(
      page,
      server.origin,
      "localization.preferences.get",
      {},
    );
    await postCap(page, server.origin, "localization.preferences.update", {
      changes: { uiLocale: { value: "zh-CN", expectedVersion: prefs.preferences.uiLocale.version } },
    });
    await page.goto(`${server.origin}/#/approvals`);
    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
    await expect(page.getByRole("heading", { name: "待我审批" })).toBeVisible();
    await expect(page.getByRole("button", { name: "发起审批" }).first()).toBeVisible();
    await page.goto(`${server.origin}/#/flows/approvals`);
    await expect(page.getByRole("heading", { name: "待我审批" })).toBeVisible();
    await expect(page.getByRole("button", { name: "发起审批" })).toHaveCount(0);
    await page.getByRole("link", { name: "打开审批中心" }).click();
    await page.getByRole("button", { name: "发起审批" }).first().click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("combobox", { name: "审批模板" }).selectOption(template.id);
    await expect(dialog.getByLabel(/请假类型/)).toHaveValue("Annual");
    await expect(dialog.getByLabel(/请假类型/).locator("option:checked")).toHaveText("年假");
    await expect(dialog).toContainText("直属主管审批");
    await expect(dialog).not.toContainText(/is required|Leave type|Direct manager|non-submitter/);
    await expect(dialog).not.toContainText("请填写“开始日期”");
    await dialog.getByLabel(/开始日期/).focus();
    await dialog.getByLabel(/总天数/).focus();
    await expect(dialog).toContainText("请填写“开始日期”");
    await dialog.getByRole("button", { name: "取消" }).click();
    await expect(dialog).toHaveCount(0);
    await page.goto(`${server.origin}/#/approvals/${original.id}`);
    await expect(page.getByRole("heading", { name: "年假申请" })).toBeVisible();
    await expect(page.getByText("年假", { exact: true })).toBeVisible();
    await expect(page.locator(".ap-step-active")).toContainText("直属主管审批");
    await expect(page.getByText("休假期间由 Pat 代为处理日常咨询。", { exact: true })).toBeVisible();
    await page.goto(`${server.origin}/#/approvals/templates`);
    await expect(page.getByRole("heading", { name: "审批模板", exact: true })).toBeVisible();
    const savedLeave = page.locator(".ap-card").filter({ has: page.getByText("请假申请", { exact: true }) });
    await savedLeave.getByRole("button", { name: "编辑", exact: true }).click();
    await expect(page.getByText("长期请假升级审批", { exact: true })).toBeVisible();
    const designer = page.locator(".ap-designer");
    await expect(designer.locator('input[value="USD"]')).toHaveCount(0);
    await expect(designer.locator(".ap-field-settings select")).toBeHidden();
    await designer.getByRole("button", { name: "审批流程", exact: true }).click();
    await expect(designer.locator('[data-section="chain"]')).toBeFocused();
    const nav = designer.locator(".ap-designer-nav");
    const bar = page.locator(".ph-bar");
    await expect.poll(async () => (await nav.boundingBox())!.y).toBeGreaterThanOrEqual((await bar.boundingBox())!.height - 1);
    await captureApproval(page, "approval-designer-desktop", designer);
    await page.setViewportSize({ width: 375, height: 812 });
    await designer.getByRole("button", { name: "基本信息", exact: true }).click();
    await expect(designer.locator('[data-section="basics"]')).toBeFocused();
    await expect.poll(async () => (await nav.boundingBox())!.y).toBeGreaterThanOrEqual((await bar.boundingBox())!.height - 1);
    const navBox = (await nav.boundingBox())!;
    expect((await designer.locator('[data-section="basics"]').boundingBox())!.y).toBeGreaterThanOrEqual(navBox.y + navBox.height - 1);
    await expect(designer.locator(".ap-designer-actions")).toBeInViewport();
    await captureApproval(page, "approval-designer-phone", designer);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByRole("button", { name: "取消", exact: true }).click();
    await page.getByRole("button", { name: "新建模板" }).click();
    await designer.getByRole("button", { name: "表单字段", exact: true }).click();
    await expect(designer.getByLabel("字段标识")).toHaveCount(2);
    await expect(designer.getByLabel("字段标识").first()).toHaveValue("title");
    await expect(designer.getByLabel("字段标识").last()).toHaveValue("reason");
    await expect(designer.locator(".ap-field-settings")).toHaveCount(0);
    await captureApproval(page, "approval-blank-desktop", designer);
    await page.setViewportSize({ width: 375, height: 812 });
    await designer.getByRole("button", { name: "表单字段", exact: true }).click();
    await captureApproval(page, "approval-blank-phone", designer);
    await designer.getByRole("button", { name: "添加条件分支" }).click();
    await expect(designer.getByLabel("判断字段")).toHaveValue("title");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByRole("button", { name: "取消", exact: true }).click();
    await page.goto(`${server.origin}/#/flows/approvals/templates?starter=expense-claim`);
    await expect(page).toHaveURL(/#\/approvals\/templates\?starter=expense-claim$/);
    await expect(page.locator('input[value="报销标题"]')).toBeVisible();
    await expect(designer.locator(".ap-field-settings select")).toHaveValue("totalAmount");
    await expect(designer.locator('.ap-field-settings input[value="USD"]')).toBeVisible();
    await expect(page.locator('input[value="直属主管审核"]')).toBeVisible();
    const missingZh = await page.evaluate(() =>
      (globalThis as unknown as { openWorkspaceMessages?: { missing: (locale: string) => { id: string }[] } })
        .openWorkspaceMessages?.missing("zh-CN") ?? [],
    );
    expect(missingZh.filter((m) => m.id.startsWith("approvals."))).toEqual([]);
  } finally {
    await Promise.all(extraContexts.map((c) => c.close().catch(() => undefined)));
    await server.stop();
  }
});
