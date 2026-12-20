import { expect, test } from "@playwright/test";
import { call, closeAccounts, prepareAccounts, sessionUserId, visit, workTogetherInNewOrganization } from "./support/accounts";

test("a library type can publish an upload that a member finds, previews and copies", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [admin, member] = pages;
  const type = `Field reports ${Date.now()}`;
  const title = `Autumn report ${Date.now()}`;
  try {
    await visit(admin, "#/admin/p/office.document-management");
    await admin.getByRole("button", { name: "Template categories" }).click();
    await admin.getByLabel("Category name").fill(type);
    await admin.getByLabel("Visible to", { exact: true }).selectOption("organization");
    await admin.getByLabel("Target editor").selectOption("doc");
    await admin.getByRole("button", { name: "Create category" }).click();
    await expect(admin.getByText("Template category saved.")).toBeVisible();
    await admin.getByRole("button", { name: "Templates", exact: true }).click();
    await admin.getByRole("button", { name: "Add templates" }).click();
    const typeId = await admin.getByLabel("Template category").inputValue();
    expect(typeId).toBeTruthy();
    await admin.getByLabel("Template title").fill(title);
    await admin.getByLabel("Description", { exact: true }).fill("Use after a field visit.");
    await admin.getByLabel("Upload a template file").setInputFiles({
      name: "field.txt", mimeType: "text/plain", buffer: Buffer.from("Morning count\nWe spotted nine swifts."),
    });
    await admin.getByLabel(/I can share this content/).check();
    await admin.getByRole("button", { name: "Publish template" }).click();
    await expect(admin.getByRole("table", { name: "Organization template gallery" })).toContainText(title);

    await visit(member, "#/doc");
    await member.getByRole("tab", { name: /Organization templates/ }).click();
    await member.getByRole("button", { name: "Template gallery" }).click();
    await member.getByLabel("Published for").selectOption("organization");
    const categories = member.getByRole("group", { name: "Template category" });
    await categories.getByRole("button", { name: type + " · Organization", exact: true }).click();
    const search = member.getByRole("searchbox", { name: "Search templates" });
    await search.fill("absent");
    await expect(member.getByText("No matching templates.")).toBeVisible();
    await search.fill("field visit");
    await member.getByRole("button", { name: `Preview ${title}` }).click();
    const dialog = member.getByRole("dialog", { name: title });
    await expect(dialog).toContainText("We spotted nine swifts.");
    await dialog.getByRole("button", { name: "Use template" }).click();
    await expect(member.getByRole("menubar")).toBeVisible({ timeout: 60_000 });
    const id = member.url().split("/").at(-1);
    await call(admin, "office.template.type.update", { id: typeId, expectedVersion: 1, archived: true });
    expect(await call(member, "office.doc.read", { id })).toContain("We spotted nine swifts.");
    expect(await call(member, "office.template.org.list", { typeId })).toEqual([]);
  } finally {
    await closeAccounts(pages);
  }
});

test("built-ins keep their defaults and only populated categories appear to members", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [admin, member] = pages;
  const name = "Registration desk";
  const kind = "form";
  const visibility = (hidden: boolean) => call(admin, "office.template.builtin.visibility", {
    id: "event-registration", kind, scope: "organization", hidden,
  });
  try {
    await workTogetherInNewOrganization(admin, member, `Starter library ${Date.now()}`);
    const unavailable = "Previous starters";
    await call(admin, "office.template.type.create", {
      name: unavailable, kind, scope: "organization", starterIds: ["previous-starter"],
    });
    await visit(admin, "#/admin/p/office.document-management");
    await admin.getByRole("button", { name: "Template categories" }).click();
    await admin.getByLabel("Category name").fill(name);
    await admin.getByLabel("Visible to", { exact: true }).selectOption("organization");
    await admin.getByLabel("Target editor").selectOption(kind);
    await admin.getByText(/Built-in templates \(0 selected\)/).click();
    await admin.getByRole("checkbox", { name: "Event registration", exact: true }).check();
    await test.info().attach("assign-starters", { contentType: "image/png", body: await admin.screenshot({ animations: "disabled" }) });
    await admin.getByRole("button", { name: "Create category" }).click();
    await expect(admin.getByText("Template category saved.")).toBeVisible();
    const type = member.getByRole("group", { name: "Template category" });
    async function gallery(route: string) {
      await visit(member, route);
      await member.getByRole("button", { name: "Template gallery" }).click();
      await expect(type).toBeVisible();
    }
    await gallery("#/doc");
    await expect(type).not.toContainText(name);
    await expect(member.locator(".ph-template-choice")).toHaveCount(20);
    await type.getByRole("button", { name: "Reports", exact: true }).click();
    await expect(member.getByRole("button", { name: /^Annual report / })).toBeVisible();
    await member.locator(".ph-template-choice img").evaluateAll(images => Promise.all(images.map(image => (image as HTMLImageElement).decode())));
    await test.info().attach("doc-reports", { contentType: "image/png", body: await member.screenshot() });
    await gallery("#/forms");
    await expect(member.locator(".ph-template-choice")).toHaveCount(20);
    await expect(type).not.toContainText(unavailable);
    await type.getByRole("button", { name: name + " · Organization", exact: true }).click();
    await expect(member.locator(".ph-template-choice")).toHaveCount(1);
    await member.getByRole("button", { name: "Preview Event registration" }).click();
    await expect(member.getByRole("dialog", { name: "Event registration" }).locator("canvas")).toBeVisible();
    await member.keyboard.press("Escape");
    await visibility(true);
    await member.emulateMedia({ reducedMotion: "reduce" });
    const resume = Promise.withResolvers<void>();
    await member.route("**/capabilities/office.template.builtin.gallery", async route => {
      await resume.promise;
      await route.fulfill({ status: 503, json: { message: "Unavailable" } });
    }, { times: 1 });
    const progress = member.getByRole("progressbar", { name: "Template gallery" });
    const featuredTitles = member.locator(".fm-featured .fm-template-title");
    try {
      await visit(member, "#/forms");
      await expect(progress).toBeVisible();
      await expect(progress).toHaveCSS("animation-duration", "0s");
      await expect(featuredTitles).toHaveText(["Blank form"]);
    } finally {
      resume.resolve();
    }
    await expect(member.getByRole("alert")).toContainText("Couldn’t load templates.");
    await expect(progress).toHaveCount(0);
    await expect(featuredTitles).toHaveText(["Blank form"]);
    await member.getByRole("button", { name: "Try again" }).click();
    await member.getByRole("button", { name: "Template gallery" }).click();
    await expect(type).toBeVisible();
    await expect(member.locator(".ph-template-choice")).toHaveCount(19);
    await expect(type).not.toContainText(name);
    await expect(admin.getByText(name, { exact: true })).toBeVisible();
    await visibility(false);
    await gallery("#/forms");
    await expect(type).toContainText(name);
    await expect(member.locator(".ph-template-choice")).toHaveCount(20);
    const edit = admin.locator(".odm-type-item").filter({ hasText: unavailable }).getByRole("button", { name: "Edit" });
    await edit.click();
    const previous = admin.getByRole("checkbox", { name: "previous-starter" });
    if (!await previous.isVisible()) await admin.getByText(/Built-in templates \(1 selected\)/).click();
    await previous.uncheck();
    await admin.getByRole("button", { name: "Save changes" }).click();
    await expect(admin.getByText("Template category saved.")).toBeVisible();
    await edit.click();
    await expect(previous).toHaveCount(0);
  } finally {
    await closeAccounts(pages);
  }
});

test("removing a built-in from the organization gallery leaves existing files intact", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [admin, member] = pages;
  const starter = { id: "annualreport", kind: "doc", scope: "organization" };
  try {
    await visit(member, "#/doc");
    const report = member.getByRole("button", { name: /^Annual report / });
    await report.click();
    await expect(member.getByRole("menubar")).toBeVisible({ timeout: 60_000 });
    const id = member.url().split("/").at(-1);
    const original = await call<string>(member, "office.doc.read", { id });
    expect(original.length).toBeGreaterThan(50);
    await visit(admin, "#/admin/p/office.document-management");
    const pane = admin.locator(".ad-main");
    const table = pane.getByRole("table", { name: "Organization template gallery" });
    for (const width of [1920, 768, 390]) {
      await admin.setViewportSize({ width, height: 844 });
      await expect(table).toBeVisible();
      await expect.poll(() => pane.evaluate(node => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(1);
      const available = await pane.evaluate(node => {
        const style = getComputedStyle(node);
        return node.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      });
      await expect.poll(() => table.evaluate(node => node.getBoundingClientRect().width)).toBeGreaterThan(available - 4);
    }
    await admin.getByLabel("All templates").selectOption("builtin");
    await expect(pane.getByText("1–12 of 180", { exact: true })).toBeVisible();
    await admin.getByRole("searchbox", { name: "Search templates" }).fill("Annual report");
    const row = admin.getByRole("row").filter({ hasText: "Operations and outlook" });
    async function toggle(name: string) {
      await row.getByRole("button", { name, exact: true }).click();
      await admin.getByRole("dialog").getByRole("button", { name, exact: true }).click();
      await expect(admin.getByRole("dialog")).toHaveCount(0);
      await visit(member, "#/doc");
      await expect(member.getByRole("button", { name: /^Creative proposal / })).toBeVisible();
    }
    await toggle("Remove");
    await expect(report).toHaveCount(0);
    expect(await call(member, "office.doc.read", { id })).toBe(original);
    await admin.getByLabel("All templates").selectOption("removed");
    await toggle("Restore");
    await expect(report).toBeVisible();
  } finally {
    await call(admin, "office.template.builtin.visibility", { ...starter, hidden: false });
    await closeAccounts(pages);
  }
});

test("a mixed upload keeps successful files exactly once and supports replacement, archive and deletion", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser);
  const [admin] = pages;
  const prefix = `Dispatch ${Date.now()}`;
  const textFile = (name: string, text: string) => ({ name: `${prefix} ${name}.txt`, mimeType: "text/plain", buffer: Buffer.from(text) });
  const first = `${prefix} East`;
  const second = `${prefix} West`;
  try {
    await visit(admin, "#/admin/p/office.document-management");
    await admin.getByRole("button", { name: "Add templates" }).click();
    await admin.getByLabel("Upload a template file").setInputFiles([
      textFile("East", "Morning count"), textFile("Empty", ""), textFile("West", "Evening count"),
    ]);
    const dialog = admin.getByRole("dialog");
    await dialog.getByLabel(/I can share this content/).check();
    await dialog.getByRole("button", { name: "Publish 3 templates" }).click();
    const retry = dialog.getByRole("button", { name: "Retry failed files" });
    await expect(retry).toBeEnabled();
    await retry.click();
    await expect(retry).toBeEnabled();
    await expect(dialog.getByText("Published", { exact: true })).toHaveCount(2);
    await expect(dialog.getByText("Failed", { exact: true })).toHaveCount(1);
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await admin.getByRole("searchbox", { name: "Search templates" }).fill(prefix);
    const rows = admin.getByRole("row").filter({ hasText: prefix });
    await expect(rows).toHaveCount(2);
    const east = rows.filter({ hasText: first });
    if (process.env.WORKSPACE_TEST_EXPECT_COVERS === "ready") {
      await expect(rows.locator("img.file-cover")).toHaveCount(2, { timeout: 60_000 });
    }
    await east.getByRole("button", { name: "Edit", exact: true }).click();
    await dialog.getByLabel("Replace content (optional)").setInputFiles(textFile("Revised", "Revised count"));
    await dialog.getByLabel(/I can share this content/).check();
    await dialog.getByRole("button", { name: "Save changes" }).click();
    await expect(dialog).toHaveCount(0);
    const list = await call<{ title: string; preview: string }[]>(admin, "office.template.org.list");
    expect(list.find(entry => entry.title === first)?.preview).toContain("Revised count");
    const actions = (title: string) => admin.getByRole("button", { name: `Actions for ${title}` });
    await actions(first).click();
    await admin.getByRole("button", { name: "Archive", exact: true }).click();
    await expect(east.getByText("Archived", { exact: true })).toBeVisible();
    await actions(first).click();
    await admin.getByRole("button", { name: "Publish", exact: true }).click();
    await expect(east.getByText("Published", { exact: true })).toBeVisible();
    for (const title of [first, second]) {
      await actions(title).click();
      await admin.getByRole("button", { name: "Delete", exact: true }).click();
      await dialog.getByRole("button", { name: "Delete", exact: true }).click();
      await expect(rows.filter({ hasText: title })).toHaveCount(0);
    }
  } finally {
    await closeAccounts(pages);
  }
});

test("a delegated template manager can open the library but cannot enter document branding", async ({ browser }) => {
  test.slow();
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [owner, manager] = pages;
  try {
    await workTogetherInNewOrganization(owner, manager, `Templates ${Date.now()}`);
    const role = await call<{ id: string }>(owner, "admin.role.create", {
      name: "Template manager", description: "Manage shared templates", privileges: ["office.library.manage"],
    });
    await call(owner, "admin.role.assignment.assign", {
      roleId: role.id, principalKind: "user", principalId: await sessionUserId(manager), scopeKind: "organization",
    });
    await visit(manager, "#/admin/p/office.document-management");
    await expect(manager.getByRole("heading", { name: "Template library", level: 1 })).toBeVisible();
    await expect(manager.getByRole("button", { name: "Add templates" })).toBeEnabled();
    await expect(manager.getByRole("link", { name: "Document branding" })).toHaveCount(0);
    await visit(manager, "#/admin/p/office.document-branding");
    await expect(manager.getByRole("alert")).toHaveText("You do not have permission to open this Admin page.");
  } finally {
    await closeAccounts(pages);
  }
});
