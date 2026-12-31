import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { knowledgePdf } from "../../apps/api/src/knowledge-pdf.testing";
import { documentRoute, withReturn } from "../../platform/core/src/navigation";
import { instant } from "../../platform/intl/src/time";
import { longAttachment, watchAttachment } from "../support/attachment-ranges";
import { expectReadableHover } from "../support/contrast";
import { clickOnceWhilePending } from "../support/pending-action";
import { chooseLayout } from "../support/project-work";
import { expectSingleFocusRing, madeSheet, openProduct, saved, SERVER, startEmpty, tool } from "../support/workspace";

test.beforeEach(startEmpty);

async function projectAction(page: Page, name: string) {
  await page.getByRole("button", { name: "Project actions", exact: true }).click();
  await page.locator(".prj-project-actions").getByRole("button", { name, exact: true }).click();
}

async function expectArchived(page: Page) {
  await expect(page.getByTestId("goal-dashboard-state")).toHaveText("Archived");
  await page.getByRole("button", { name: "Project actions", exact: true }).click();
  await expect(page.getByTestId("goal-reopen-btn")).toBeVisible();
  await page.keyboard.press("Escape");
}

function editorProjects(page: Page) {
  return page.locator(".editor-header-actions, .editor-float").getByRole("button", { name: "Projects", exact: true });
}

async function checkBoardTools(page: Page) {
  const bar = page.locator(".editor-float");
  const tools = page.locator('[data-board-top-right-menu="true"]');
  await expect(tools).toBeVisible();
  const right = (await tools.boundingBox())!;
  const left = (await bar.boundingBox())!;
  expect(left.x + left.width).toBeLessThan(right.x);
  await page
    .locator('.univer-host button[aria-label="Shape"]:visible, .univer-host button[title="Shape"]:visible')
    .first()
    .click();
  await page.getByText("More shapes", { exact: false }).first().click();
  // Dismiss the shape flyout while leaving its docked panel open.
  const shapes = page.locator("[data-board-shape-panel]").first();
  await shapes.getByRole("textbox", { name: "Search shapes" }).click();
  await expect.poll(async () => (await bar.boundingBox())!.y).toBeGreaterThan(right.y + right.height);
  await bar.getByRole("button", { name: "Share", exact: true }).click({ trial: true });
  await editorProjects(page).click();
  await expect(page.getByTestId("editor-goal-link")).toBeVisible();
  await expect(shapes).toBeVisible();
}

test("adding a message asks only when needed and keeps the user's confirmation", async ({ page, request }) => {
  const first = await tool(request, "projects_project_create", { title: "Design review" });
  const second = await tool(request, "projects_project_create", { title: "Supplier onboarding" });
  try {
    const now = Date.parse("2032-04-05T10:30:00Z");
    await page.clock.setFixedTime(now);
    const room = await tool(request, "chat_conversation_create", { kind: "space", name: "Weekly reviews", people: [] });
    const message = await tool(request, "chat_message_send", { conversation: room.id, text: "Check quantities" });
    await page.goto("/?pack=google#/chat/c/" + room.id);
    const row = page.getByRole("log", { name: "Messages" }).locator(`[id="message-${message.id}"]`);
    const dialog = page.getByRole("dialog", { name: "Add to project" });
    const add = dialog.getByRole("button", { name: "Add to project", exact: true });
    const open = async () => {
      await row.locator("[data-message-content]").hover();
      await row.getByRole("button", { name: "More options" }).click();
      await row.getByTestId("chat-use-as-evidence").click();
      await expect(dialog.locator("blockquote")).toHaveText("Check quantities");
    };
    await open();
    await expect(dialog.getByRole("combobox")).toHaveValue("");
    await expect(add).toBeDisabled();
    await dialog.getByRole("button", { name: "Close", exact: true }).click();

    await tool(request, "calendar_event_create", {
      calendar: second.scheduleId,
      title: "Weekly sync",
      time: { kind: "instant", start: instant(now - 60000), end: instant(now + 3600000) },
    });
    await open();
    await expect(dialog.locator("strong")).toHaveText(second.title);
    await expect(dialog.getByRole("combobox")).toHaveCount(0);
    await dialog.getByRole("button", { name: "Close", exact: true }).click();

    await tool(request, "projects_project_bind", {
      projectId: first.id,
      resource: { workspace: first.workspaceId, type: "chat.conversation", id: room.id },
      bindingRole: "chat_space",
    });
    await open();
    await expect(dialog.locator("strong")).toHaveText(first.title);
    await add.click();
    await expect(dialog.getByRole("status")).toContainText(first.title);
  } finally {
    for (const project of [first, second]) await tool(request, "projects_project_archive", { projectId: project.id });
  }
});

test("the open file and current schedule determine the project only when the match is unique", async ({
  page,
  request,
}) => {
  const { book } = await madeSheet(request);
  const first = await tool(request, "projects_project_create", { title: "Design review" });
  const second = await tool(request, "projects_project_create", { title: "Supplier onboarding" });
  try {
    const bind = (projectId: string) =>
      tool(request, "projects_project_bind", {
        projectId,
        resource: { workspace: first.workspaceId, type: "drive.file", id: book.id },
        bindingRole: "primary_artifact",
      });
    await bind(first.id);
    const link = page.getByTestId("editor-goal-link");
    const projects = editorProjects(page);
    const choice = page.getByRole("button", { name: /Design review/ });
    await page.goto("/?pack=google#/file/" + book.id);
    await projects.click();
    await expect(link).toContainText(first.title);
    await expect(choice).toHaveCount(0);
    await bind(second.id);
    await page.reload();
    await projects.click();
    await expect(choice).toBeVisible();
    await expect(page.getByTestId("editor-goal-pin-version-btn")).toHaveCount(0);
    await choice.click();
    await expect(link).toContainText(first.title);

    const now = Date.now();
    const time = { kind: "instant", start: instant(now - 60000), end: instant(now + 3600000) };
    await tool(request, "calendar_event_create", { calendar: second.scheduleId, title: "Weekly sync", time });
    await page.reload();
    await projects.click();
    await expect(link).toContainText(second.title);
    await expect(choice).toHaveCount(0);
    await page.getByRole("button", { name: "Change project" }).click();
    await choice.click();
    await expect(link).toContainText(first.title);
    await tool(request, "calendar_event_create", { calendar: first.scheduleId, title: "Weekly sync", time });
    await page.reload();
    await projects.click();
    await expect(choice).toBeVisible();
  } finally {
    for (const project of [first, second]) await tool(request, "projects_project_archive", { projectId: project.id });
  }
});

// One standard editor header plus Slides, the compact editors and an imported PDF.
for (const kind of ["doc", "slide", "base", "board", "pdf"]) {
  test(`Projects stays beside the editor actions in both packs for ${kind}`, async ({ page, request }) => {
    test.setTimeout(90_000);
    const name = "Canary release decision";
    let id: string;
    if (kind === "pdf") {
      // A PDF needs an imported revision before it can be linked.
      const file = await request.post("/workspace-api/files", {
        data: { kind, name, parentId: null, importName: name + ".pdf" },
      });
      id = (await file.json()).id;
      const upload = await request.put(`/workspace-api/files/${id}/bytes`, {
        headers: { "content-type": "application/octet-stream" },
        data: Buffer.from(knowledgePdf()),
      });
      expect(upload.ok()).toBe(true);
      await page.goto("/#/file/" + id);
      await saved(page, 30_000);
    } else {
      id = (await tool(request, "office_document_create", { kind, name })).id;
    }
    const project = await tool(request, "projects_project_create", { title: "Canary release" });
    try {
      await tool(request, "projects_project_bind", {
        projectId: project.id,
        resource: { workspace: project.workspaceId, type: "drive.file", id },
        bindingRole: "primary_artifact",
      });
      const fromChat = kind === "slide" || kind === "base";
      const route = fromChat
        ? withReturn(documentRoute(id), { route: "/chat/c/release", label: "conversation" })
        : documentRoute(id);
      for (const pack of ["google", "slack"]) {
        await page.setViewportSize({ width: kind === "slide" ? 1152 : 768, height: 900 });
        await page.goto(`/?pack=${pack}#${route}`);
        await saved(page, 30_000);
        const trigger = editorProjects(page);
        await expect(trigger).toBeInViewport({ ratio: 1 });
        const share = page.locator(".editor-shell").getByRole("button", { name: "Share", exact: true });
        await expect(share).toBeInViewport({ ratio: 1 });
        const button = (await trigger.boundingBox())!;
        const sharing = (await share.boundingBox())!;
        expect(Math.abs(button.y + button.height / 2 - (sharing.y + sharing.height / 2))).toBeLessThanOrEqual(1);
        if (kind === "slide") {
          const menu = page.getByRole("menubar");
          expect((await menu.getByText("File", { exact: true }).boundingBox())!.y).toBe(
            (await menu.getByText("Help", { exact: true }).boundingBox())!.y,
          );
        }
        const canvas = page.locator(".univer-host");
        const before = await canvas.boundingBox();
        await trigger.click();
        await expect(page.getByTestId("editor-goal-link")).toHaveAttribute("href", "#/projects/p/" + project.id);
        expect(await canvas.boundingBox()).toEqual(before);
        await page.keyboard.press("Escape");
        if (kind === "board") {
          await checkBoardTools(page);
          expect(await canvas.boundingBox()).toEqual(before);
        }
        if (fromChat) {
          await page.setViewportSize({ width: 390, height: 844 });
          await expect(page.locator(".editor-mobile")).toBeVisible();
          await saved(page, 30_000);
          await expect(page.getByRole("link", { name: "Back to conversation" })).toHaveAttribute(
            "href",
            "#/chat/c/release",
          );
          await expect(trigger).toBeInViewport({ ratio: 1 });
          await expect(share).toBeInViewport({ ratio: 1 });
          if (kind === "base")
            await expect(page.getByRole("button", { name: "Create form", exact: true })).toBeInViewport({ ratio: 1 });
          const title = page.getByRole("textbox", { name: "File name", exact: true });
          await expect.poll(async () => (await title.boundingBox())?.width).toBeGreaterThan(40);
        }
      }
    } finally {
      await tool(request, "projects_project_archive", { projectId: project.id });
    }
  });
}

test("Slides keeps Projects in the header actions without moving the canvas", async ({ page, request }) => {
  test.setTimeout(90_000);
  const { id } = await tool(request, "office_document_create", { kind: "slide", name: "Design System Review" });
  const first = await tool(request, "projects_project_create", { title: "Design review" });
  const second = await tool(request, "projects_project_create", {
    title: "Product launch and international website review",
  });
  try {
    await page.goto("/?pack=google#/file/" + id);
    await saved(page, 30_000);
    const trigger = editorProjects(page);
    await expect(trigger).toHaveCount(0);
    const canvas = page.locator(".univer-host");
    const initial = await canvas.boundingBox();
    for (const project of [first, second])
      await tool(request, "projects_project_bind", {
        projectId: project.id,
        resource: { workspace: project.workspaceId, type: "drive.file", id },
        bindingRole: "primary_artifact",
      });
    await page.reload();
    await saved(page, 30_000);
    await expect(trigger.getByText("Projects", { exact: true })).toBeVisible();
    await expectReadableHover(trigger);
    const panel = page.getByRole("dialog", { name: "Projects", exact: true });
    const expectProjectArrows = async (count: number) => {
      const arrows = panel.locator(".prj-editor-project > svg");
      await expect(arrows).toHaveCount(count);
      for (const arrow of await arrows.all()) {
        await expect(arrow).toBeInViewport({ ratio: 1 });
        const inset = await arrow.evaluate(
          (icon) => icon.parentElement!.getBoundingClientRect().right - icon.getBoundingClientRect().right,
        );
        expect(inset).toBeGreaterThanOrEqual(12);
      }
    };
    await expect(panel).toBeHidden();
    expect(await canvas.boundingBox()).toEqual(initial);
    await trigger.press("Enter");
    await expect(panel.getByText("Choose a project")).toBeVisible();
    await expectProjectArrows(2);
    await panel.getByRole("button", { name: /Product launch/ }).press("Enter");
    const link = panel.getByRole("link", { name: /Product launch/ });
    await expect(link).toBeFocused();
    await expect(link).toHaveAttribute("href", "#/projects/p/" + second.id);
    await expectProjectArrows(1);
    await expect(panel.getByRole("button", { name: "Pin current version to project" })).toBeVisible();
    expect(await canvas.boundingBox()).toEqual(initial);
    await page.keyboard.press("Escape");
    await expect(panel).toBeHidden();
    await expect(trigger).toBeFocused();
    await trigger.click();
    await expect(link).toBeVisible();
    expect(await canvas.boundingBox()).toEqual(initial);
    await page.keyboard.press("Escape");

    await page.setViewportSize({ width: 1024, height: 900 });
    await expect(trigger).toBeInViewport({ ratio: 1 });
    await expect(trigger.getByText("Projects", { exact: true })).toBeHidden();
    expect((await canvas.boundingBox())!.y).toBe(initial!.y);

    await page.setViewportSize({ width: 768, height: 960 });
    await trigger.hover();
    await expect(page.getByRole("tooltip")).toHaveText("Projects");

    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator(".editor-mobile")).toBeVisible();
    await saved(page, 30_000);
    await expect(page.getByRole("button", { name: "Slideshow", exact: true })).toBeVisible();
    await expect(trigger).toBeVisible();
    const name = page.getByRole("textbox", { name: "File name", exact: true });
    await expect.poll(async () => (await name.boundingBox())?.width).toBeGreaterThan(40);
    await trigger.click();
    await expect(panel).toBeInViewport({ ratio: 1 });
    await expectProjectArrows(2);
    await panel.getByRole("button", { name: /Product launch/ }).click();
    await expectProjectArrows(1);
  } finally {
    for (const project of [first, second]) await tool(request, "projects_project_archive", { projectId: project.id });
  }
});

for (const suffix of ["md", "txt"]) {
  test("an archived project streams a retained " + suffix + " after the file changes", async ({ page, request }) => {
    const project = await tool(request, "projects_project_create", { title: "Report archive" });
    const data = longAttachment("# Reviewed version");
    const file = await request.post("/workspace-api/files", {
      data: {
        kind: "upload",
        name: "Review." + suffix,
        mediaType: "application/octet-stream",
        parentId: null,
        size: data.length,
      },
    });
    const { id } = await file.json();
    const save = async (bytes: Buffer) => {
      const response = await request.put(`/workspace-api/files/${id}/bytes`, {
        headers: { "content-type": "application/octet-stream" },
        data: bytes,
      });
      expect(response.ok()).toBe(true);
      return response.json();
    };
    const { savedAt } = await save(data);
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "drive.file", id },
      bindingRole: "supporting",
      pinnedRevision: String(savedAt),
    });
    await save(Buffer.from("Unreviewed revision"));
    await tool(request, "projects_project_archive", { projectId: project.id });
    const { bindings } = await tool(request, "projects_project_get", { projectId: project.id });
    const bindingId = bindings.find((entry: { resource: { id: string } }) => entry.resource.id === id).id;
    const part = await tool(request, "projects_material_read", {
      projectId: project.id,
      bindingId,
      offset: 131070,
      length: 9,
    });
    expect(part.dataBase64).toBe(data.subarray(131070, 131079).toString("base64"));
    await page.goto("/#/projects/p/" + project.id);
    const read = watchAttachment(page, "projects.material.read");
    await page.getByRole("button", { name: "View linked version", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "View linked version" });
    await expect(dialog).toContainText("Reviewed version");
    if (suffix === "md") await expect(dialog.locator("h1")).toHaveText("Reviewed version");
    await read(dialog, data);
  });
}

test("Slides can pin separate project revisions and lock the file against further edits", async ({ page, request }) => {
  test.setTimeout(90_000);
  const { id } = await tool(request, "office_document_create", { kind: "slide", name: "Design System Review" });
  const project = await tool(request, "projects_project_create", { title: "Website relaunch" });
  const revision = async () => (await tool(request, "office_version_current", { id })).nativeRevision;
  const versions = () => tool(request, "drive_file_versions", { id });
  const change = (text: string) =>
    request.post(SERVER + "/workspace-api/capabilities/office.slide.change", {
      data: { id, change: "set_title", slide: 1, text },
    });
  const trigger = editorProjects(page);
  const panel = page.getByRole("dialog", { name: "Projects", exact: true });
  try {
    await tool(request, "office_slide_add", { id, slides: [{ title: "Draft" }] });
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "drive.file", id },
      bindingRole: "primary_artifact",
    });
    expect((await change("Reviewed")).ok()).toBeTruthy();
    const reviewed = await revision();
    await page.goto("/?pack=google#/file/" + id);
    await saved(page, 30_000);
    await trigger.click();
    await panel.getByRole("button", { name: "Pin current version to project" }).click();
    await expect(panel.getByRole("status")).toContainText("Pinned");
    expect((await versions()).lock.locked).toBe(false);

    expect((await change("Final")).ok()).toBeTruthy();
    const final = await revision();
    expect(final).toBeGreaterThan(reviewed);
    await panel.getByRole("button", { name: "Link version and lock file" }).click();
    await expect(panel.getByRole("status")).toHaveText("Version linked and file locked.");
    expect((await versions()).lock.locked).toBe(true);
    expect((await change("Change after lock")).status()).toBe(409);
    const { bindings } = await tool(request, "projects_project_get", { projectId: project.id });
    for (const pinnedNativeRevision of [reviewed, final]) {
      expect(bindings).toContainEqual(expect.objectContaining({ pinnedNativeRevision, retained: true }));
    }
  } finally {
    await tool(request, "drive_file_unlock", { id });
    await tool(request, "projects_project_archive", { projectId: project.id });
  }
  expect((await change("Next revision")).ok()).toBeTruthy();
});

test("project search fields show a single focus ring and standalone fields keep their border", async ({
  page,
  request,
}) => {
  const project = await tool(request, "projects_project_create", { title: "Launch preparation" });
  // The graph only offers search once it has more than six objects.
  for (let i = 0; i < 7; i++) {
    const task = await tool(request, "todos_item_create", { title: "Review " + i });
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "todos.item", id: task.id },
      bindingRole: "supporting",
    });
  }
  await page.goto("/#/projects");
  await expectSingleFocusRing(page.locator(".prj-search input"));
  await page.getByRole("button", { name: "New project", exact: true }).click();
  const name = page.getByLabel("Project name", { exact: true });
  await name.fill("Another launch");
  await expect(name).toHaveCSS("border-top-width", "1px");
  await expect(name).not.toHaveCSS("box-shadow", "none");
  await page.keyboard.press("Escape");
  await page.goto("/#/projects/p/" + project.id + "?section=progress");
  await page.locator(".pw-commands").getByRole("button", { name: "Find a task or event", exact: true }).click();
  await expectSingleFocusRing(page.locator(".pt-search input"));
  await page.goto("/#/projects/p/" + project.id + "?section=graph");
  const search = page.locator(".pg-search input");
  await search.fill("Review 4");
  await expectSingleFocusRing(search);
  await expect(search).toHaveValue("Review 4");
  const graph = page.locator(".pg");
  await graph.getByRole("button", { name: "List", exact: true }).click();
  await graph.locator(".pg-node").click();
  await expect(search).toHaveValue("Review 4");
  const source = graph.locator(".pg-proof a");
  await expect(source).toHaveAttribute("href", /^#\/tasks\/item\//);
  await expect(source).toHaveAttribute("target", "_blank");
  const location = page.url();
  const [tab] = await Promise.all([page.context().waitForEvent("page"), source.click()]);
  await expect(tab.locator("body")).toContainText("Review 4");
  await tab.close();
  await page.bringToFront();
  await expect(page).toHaveURL(location);
  await expect(search).toHaveValue("Review 4");
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator(".pg-evidence")).toHaveCount(0);
  await graph.locator(".pg-node").click();
  await expect(page.getByRole("dialog", { name: "Review 4" })).toBeInViewport();
  await page.keyboard.press("Escape");
  await expect(page.locator(".pg-evidence")).toHaveCount(0);
  await expect(search).toHaveValue("Review 4");
  await graph.locator(".pg-node").click();
  const close = page.locator(".pg-dialog .pg-kind button");
  await expect(close).toBeInViewport();
  await expect(close).toHaveCSS("border-top-width", "0px");
  await close.click();
  await search.fill("Nothing here");
  await graph.getByRole("button", { name: "Clear filters" }).click();
  await expect(search).toHaveValue("");
  await expect(graph.locator(".pg-node[data-kind=task]")).toHaveCount(7);
});

test("the project counts all readable linked tasks and keeps restricted tasks out of drilldowns", async ({
  page,
  request,
}) => {
  const project = await tool(request, "projects_project_create", { title: "Milestone review" });
  const task = async (title: string, due?: string) => {
    const item = await tool(request, "todos_item_create", { title, due });
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "todos.item", id: item.id },
      bindingRole: "supporting",
    });
    return item.id;
  };
  const finished = await task("Draft completed");
  await tool(request, "todos_item_complete", { item: finished });
  await task("Undated follow-up");
  await task("Old deadline", "2001-01-01");
  const hidden = await task("Restricted notes");
  // Simulate loss of the task after the initial project read. The project may no
  // longer include a schedule, and an individual retry is denied as well.
  await page.route("**/capabilities/projects.project.get", async (route) => {
    const response = await route.fetch();
    const payload = await response.json();
    for (const binding of payload.bindings) if (binding.resource.id === hidden) delete binding.taskSchedule;
    await route.fulfill({ response, json: payload });
  });
  await page.route("**/capabilities/todos.item.get", (route) =>
    route.request().postDataJSON().item === hidden ? route.fulfill({ status: 403, json: {} }) : route.continue(),
  );
  await page.goto("/#/projects/p/" + project.id);
  const card = page.getByRole("region", { name: "Task status" });
  await expect(card.getByRole("status")).toBeVisible();
  await expect(card).toBeInViewport();
  await expect(card.locator(".po-bands i")).toHaveCount(3);
  await expect(page.getByText("Restricted notes")).toHaveCount(0);
  for (const [status, title] of [
    ["Pending", "Undated follow-up"],
    ["Overdue", "Old deadline"],
    ["Done", "Draft completed"],
  ]) {
    const button = card.getByRole("button", { name: new RegExp(status) });
    await expect(button).toContainText("1");
    await button.click();
    await expect(card.getByRole("link")).toHaveCount(1);
    await expect(card.getByRole("link")).toContainText(title);
  }
});

test("the overview reads and posts in a linked space, respects removal and never previews a personal chat", async ({
  page,
  request,
}) => {
  const call = async (id: string, data: object) => {
    const result = await request.post(SERVER + "/workspace-api/capabilities/" + id, { data });
    expect(result.ok(), id).toBeTruthy();
    return result.json();
  };
  const project = await tool(request, "projects_project_create", { title: "Team review" });
  const bind = (id: string) =>
    tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type: "chat.conversation", id },
      bindingRole: "chat_space",
    });
  const room = await call("chat.conversation.create", { kind: "space", name: "Team updates", people: [] });
  const message = await call("chat.message.send", { conversation: room.id, text: "Please check the agenda" });
  await bind(room.id);
  await page.goto("/#/projects/p/" + project.id);
  const chat = page.getByRole("region", { name: "Project chat" });
  await expect(chat.getByText("Please check the agenda")).toBeVisible();
  const reply = chat.getByRole("textbox", { name: "Message Team updates" });
  await reply.fill("Agenda checked");
  await expectSingleFocusRing(reply);
  await chat.getByRole("button", { name: "Send message" }).click();
  await expect(chat.getByText("Agenda checked")).toBeVisible();
  await call("chat.message.remove", { conversation: room.id, message: message.id });
  await page.reload();
  await expect(chat.getByText("Agenda checked")).toBeVisible();
  await expect(chat.getByText("Please check the agenda")).toHaveCount(0);
  // Only spaces and groups carry a room projection. A direct conversation
  // must also remain private when a legacy source needs an individual read.
  await page.route("**/capabilities/projects.project.get", async (route) => {
    const response = await route.fetch();
    const project = await response.json();
    for (const binding of project.bindings) delete binding.space;
    await route.fulfill({ response, json: project });
  });
  await page.route("**/capabilities/chat.conversation.get", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), kind: "direct" } });
  });
  const timeline: string[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/chat.message.list")) timeline.push(request.url());
  });
  await page.reload();
  await expect(page.getByRole("button", { name: "Link chat", exact: true })).toBeVisible();
  await expect(page.getByText("Agenda checked")).toHaveCount(0);
  expect(timeline).toEqual([]);
});

test("the overview counts a calendar event only once and keeps project actions in view on a phone", async ({
  page,
  request,
}) => {
  const project = await tool(request, "projects_project_create", { title: "Partner schedule review" });
  // The overview shows only three upcoming events. Keep earlier runs off this calendar.
  const calendar = await tool(request, "calendar_calendar_create", { name: "Partner reviews", timeZone: "UTC" });
  const title = "Confirm next steps " + Date.now();
  const now = Date.now();
  const event = await tool(request, "calendar_event_create", {
    calendar: calendar.id,
    title,
    time: { kind: "instant", start: instant(now + 60000), end: instant(now + 3600000) },
  });
  expect(event.calendar).toBe(calendar.id);
  for (const [type, id] of [
    ["calendar.event", event.id],
    ["calendar.calendar", event.calendar],
  ]) {
    await tool(request, "projects_project_bind", {
      projectId: project.id,
      resource: { workspace: project.workspaceId, type, id },
      bindingRole: "supporting",
    });
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/projects/p/" + project.id);
  await expect(page.locator(".po-appointment .po-line").filter({ hasText: title })).toHaveCount(1);
  await expect(page.locator(".po-event-graph")).toHaveAttribute("href", /section=graph&focus=/);
  await page.getByRole("button", { name: "Project actions" }).click();
  await expect(page.getByTestId("goal-archive-btn")).toBeInViewport({ ratio: 1 });
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "More", exact: true })).toBeInViewport();
  await page.getByRole("button", { name: "Progress", exact: true }).click();
  await expect(page.locator(".pt-entry").filter({ hasText: title })).toHaveCount(1);
  await page.locator(".pt-sources button").first().click();
  await expect(page.getByRole("button", { name: /Unlink/ })).toHaveCount(2);
  const projectRoute = page.url();
  await page.locator(".pt-source button").filter({ hasText: title }).click();
  await expect(page.locator(".cal-details-title")).toContainText(title);
  await expect(page).toHaveURL(projectRoute);
  await expect(page.locator(".pt-source a")).toHaveAttribute("target", "_blank");
});

test("a scheduled project reminder runs in the worker without a model or an open project", async ({
  page,
  request,
}) => {
  const project = await tool(request, "projects_project_create", { title: "Renewal review" });
  const projectId = project.id;
  expect(projectId).toBeTruthy();
  const watch = await tool(request, "projects_project_watch_create", {
    projectId,
    kind: "date",
    target: { triggerAt: new Date(Date.now() + 500).toISOString() },
    conditionSummary: "Check the reply",
  });
  expect(watch.status).toBe("watching");
  await expect
    .poll(
      async () => {
        const result = await tool(request, "projects_project_watch_list", { projectId, status: "triggered" });
        return result.watches?.map((row: { id: string }) => row.id);
      },
      { timeout: 20000 },
    )
    .toEqual([watch.id]);
  await page.goto("/#/projects/p/" + projectId);
  await expect(page.getByTestId("goal-watch-triggered")).toContainText("Check the reply");
});

test("a progress report uses a template, protects retained files and leaves the project open", async ({
  page,
  request,
}) => {
  const { book } = await madeSheet(request);
  const project = await tool(request, "projects_project_create", { title: "Launch readiness" });
  await tool(request, "projects_project_bind", {
    projectId: project.id,
    resource: { workspace: project.workspaceId, type: "drive.file", id: book.id },
    bindingRole: "supporting",
  });
  await page.goto("/#/projects/p/" + project.id);
  const location = page.url();
  await expect(page.getByRole("button", { name: "Unlink", exact: true })).toBeVisible();
  await projectAction(page, "Create report");
  const report = page.getByTestId("goal-report-modal");
  await expect(report).toContainText("Where do things stand?");
  await expect(report.getByTestId("goal-report-prompt-input")).toHaveCount(0);
  await report.getByTestId("goal-generate-slide-btn").click();
  await expect(report.getByTestId("goal-generate-slide-btn")).toHaveAttribute("aria-pressed", "true");
  await expect(report.getByTestId("goal-generate-smartdoc-btn")).toHaveAttribute("aria-pressed", "false");
  await expect(report).toContainText("prevents permanent project deletion");
  const create = report.getByTestId("goal-report-create");
  await expectReadableHover(create);
  await page.route("**/capabilities/projects.project.report.generate", (route) => route.abort(), { times: 1 });
  await create.click();
  await expect(report.getByRole("alert")).toBeVisible();
  await expect(report.getByTestId("goal-generate-slide-btn")).toHaveAttribute("aria-pressed", "true");
  // Returning from the generated file rechecks access while the report list may still be loading.
  const release = Promise.withResolvers<void>();
  await page.route(
    "**/capabilities/projects.project.report.list",
    async (route) => {
      await release.promise;
      await route.continue();
    },
    { times: 1 },
  );
  try {
    const loading = page.waitForRequest("**/capabilities/projects.project.report.list");
    await clickOnceWhilePending(create, "projects.project.report.generate");
    await expect(report.getByRole("link")).toHaveAttribute("target", "_blank");
    await loading;
    const checked = page.waitForResponse("**/capabilities/projects.project.get");
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await checked;
  } finally {
    release.resolve();
  }
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("goal-report-card-slide")).toBeVisible();
  await expect(page).toHaveURL(location);
  await expect(page.locator(".prj-materials")).toContainText("prevent permanent project deletion");
  await expect(page.getByRole("button", { name: "Unlink", exact: true })).toHaveCount(0);
});

test("a project keeps its chosen sheet, shows one action for the latest revision and can be reopened and found", async ({
  page,
  request,
}) => {
  test.slow();
  const { book, read } = await madeSheet(request);
  expect(await read("A1")).toBe("Item");

  const title = `Annual renewal ${Date.now()}`;
  const updated = `${title} reviewed`;
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const heading = page.getByRole("heading", { level: 1 });
  const projectName = page.getByLabel("Project name", { exact: true });

  await openProduct(page, "Projects");
  await button("New project").click();
  await projectName.fill(title);
  await page.getByLabel("Description", { exact: true }).fill("Confirm the renewal budget.");
  await button("Create").click();
  await expect(heading.filter({ hasText: title })).toBeVisible();

  await button("Add file").click();
  const picker = page.getByRole("dialog", { name: "Choose a file" });
  await picker.getByRole("option", { name: /Budget/ }).click();
  await picker.getByRole("button", { name: "Next", exact: true }).click();
  await button("Add to project").click();
  const view = page.getByRole("link", { name: "View file", exact: true });
  await expect(view).toHaveCount(1);
  await expect(view).toBeVisible();
  expect(await view.getAttribute("href")).toContain(book.id);

  await button("Add reminder").click();
  await page.getByPlaceholder("What needs follow-up?").fill("Review the quote");
  await expect(button("Save reminder")).toBeDisabled();
  await page.getByLabel("Reminder time").fill("2040-10-01T09:30");
  await button("Save reminder").click();
  const reminder = page.getByTestId("goal-watch-watching").filter({ hasText: "Review the quote" });
  await expect(reminder).toContainText("Date check");

  await projectAction(page, "Edit project");
  await expect(button("Save")).toBeDisabled();
  await projectName.fill(updated);
  await page.keyboard.press("Escape");
  await button("Keep editing").click();
  await expect(projectName).toHaveValue(updated);
  await button("Save").click();
  await expect(heading.filter({ hasText: updated })).toBeVisible();
  await projectAction(page, "Archive");
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("goal-dashboard-state")).toHaveText("Active");
  await projectAction(page, "Archive");
  await page.getByTestId("goal-archive-confirm").click();
  await expectArchived(page);
  await projectAction(page, "Reopen");
  await expect(page.getByTestId("goal-dashboard-state")).toHaveText("Active");
  await button("Back to projects")
    .or(page.getByRole("link", { name: "Back to projects", exact: true }))
    .click();

  const search = page
    .getByLabel("Search projects", { exact: true })
    .or(page.getByPlaceholder("Search projects", { exact: true }));
  const result = page.getByRole("link", { name: new RegExp(updated) });
  await expect(result).toBeVisible();
  await search.fill("No matching renewal");
  await expect(result).toHaveCount(0);
  await search.fill(updated);
  await result.click();
  await expect(heading.filter({ hasText: updated })).toBeVisible();
  await expect(view).toHaveCount(1);
  expect(await view.getAttribute("href")).toContain(book.id);

  const original = await view.getAttribute("href");
  await tool(request, "office_sheet_write", { id: book.id, cell: "A1", rows: [["Revised terms"]] });
  await page.reload();
  await expect(reminder).toContainText("Date check");
  const linked = page.getByRole("link", { name: "View linked version", exact: true });
  await expect(linked).toHaveAttribute("href", original!);
  await expect(page.getByRole("link", { name: "View latest", exact: true })).toBeVisible();
  await expect(view).toHaveCount(0);
  const resume = Promise.withResolvers<void>();
  await page.route("**/MaterialPreview-*.js", async (route) => {
    await resume.promise;
    await route.continue();
  });
  const opening = page.locator(".ow-loading-dialog").getByRole("progressbar", { name: "Loading…" });
  try {
    await button("Compare versions").click();
    await expect(opening).toBeVisible();
  } finally {
    resume.resolve();
  }
  const comparison = page.getByRole("dialog", { name: "Compare versions" });
  await expect(comparison.getByTestId("readonly-workbook-view")).toHaveCount(2, { timeout: 30000 });
  await expect(opening).toHaveCount(0);
  await comparison.getByRole("button", { name: /^A1\b/ }).click();
  await expect(comparison.getByTestId("base-workbook-diff-fx-text")).toHaveText("Item");
  await expect(comparison.getByTestId("target-workbook-diff-fx-text")).toHaveText("Revised terms");
  await comparison.getByRole("button", { name: "Close", exact: true }).click();
  await button("Unlink").click();
  await expect(linked).toHaveCount(0);
  await button("Add file").click();
  await picker.getByRole("option", { name: /Budget/ }).click();
  await picker.getByRole("button", { name: "Next", exact: true }).click();
  const versions = page.getByRole("combobox", { name: "File version" });
  await versions.selectOption({ label: "Revision 1" }, { timeout: 10000 });
  await button("Add to project").click();
  await expect(linked).toHaveAttribute("href", original!);
  await projectAction(page, "Archive");
  await page.getByTestId("goal-archive-confirm").click();
  await expectArchived(page);
  await projectAction(page, "Delete project");
  await page.getByRole("dialog", { name: "Delete project" }).getByRole("button", { name: "Delete project" }).click();
  await expect(button("New project")).toBeVisible();
  expect(await read("A1")).toBe("Revised terms");
});

test("a project can reuse a previous checklist and follow tasks without mandatory approval or an agent", async ({
  page,
}) => {
  test.slow();
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const name = page.getByLabel("Project name", { exact: true });
  const previous = "Previous renewal " + Date.now();
  await openProduct(page, "Projects");
  await button("New project").click();
  await name.fill(previous);
  // What was written is not lost by one click beside it.
  await button("Cancel").click();
  await expect(page.getByText("Discard unsaved changes?")).toBeVisible();
  await button("Keep editing").click();
  await expect(name).toHaveValue(previous);
  await button("Create").click();
  await projectAction(page, "Archive");
  await page.getByTestId("goal-archive-confirm").click();
  await expectArchived(page);
  await button("Back to projects").click();
  await button("New project").click();
  await page.getByText("Use a past project as a reference").click();
  await page.locator(".prj-dialog").getByRole("searchbox").fill(previous);
  await page.mouse.click(8, 8);
  await expect(name).toHaveCount(0);
  await button("New project").click();
  await page.getByText("Use a past project as a reference").click();
  await button(previous).click();
  await page.mouse.click(8, 8);
  await expect(page.getByText("Checklist based on " + previous)).toBeVisible();
  await name.fill("Renewal this year");
  const participant = page.locator(".prj-dialog .psect-plan .pc-chip").first();
  await participant.locator(".pc-trigger").focus();
  await expect(participant.locator(".pc-popup")).toBeInViewport();
  await page.keyboard.press("Escape");
  await expect(name).toHaveValue("Renewal this year");
  await button("Create").click();
  const more = button("More");
  await expect(more).toBeVisible();
  const overview = await button("Overview").boundingBox();
  const overflow = await more.boundingBox();
  expect(overflow?.height).toEqual(overview?.height);
  if (page.viewportSize()!.width > 860) expect(overflow?.y).toEqual(overview?.y);
  await expect(button("Past projects")).toHaveCount(0);
  await more.click();
  await button("Past projects").click();
  await expect(page.getByText("Checklist based on " + previous)).toBeVisible();
  await button("Communication").click();
  await expect(button("Link meeting")).toBeVisible();
  if (!(await button("Members & access").count())) await page.locator(".prj-overflow").click();
  await button("Members & access").click();
  await expect(page.getByTestId("goal-dashboard-title")).toHaveText("Renewal this year");
  await button("Progress").click();
  await expect(page.locator(".pw-view")).toHaveText("List");
  await chooseLayout(page, "Calendar");
  await page.locator(".pt-add button").click();
  await button("Link schedule").click();
  await expect(button("Select events")).toHaveAttribute("aria-pressed", "true");
  await button("Entire calendar").click();
  await expect(page.getByText(/current and future events/)).toBeVisible();
  await page.keyboard.press("Escape");
  await button("Next week").click();
  await button("Today").click();
  await chooseLayout(page, "Gantt");
  await expect(page.locator(".pw-view")).toHaveText("Gantt");
  await page.locator(".pt-add button").click();
  await button("Create task").click();
  await page.getByLabel("Task name").fill("Confirm budget");
  await page.getByRole("dialog").getByRole("button", { name: "Create task" }).click();
  await chooseLayout(page, "List");
  await expect(page.getByRole("link", { name: /Confirm budget/ }).first()).toBeVisible();
  await page.reload();
  await expect(page.getByRole("link", { name: /Confirm budget/ }).first()).toBeVisible();
  await button("Overview").click();
  const distribution = page.getByRole("region", { name: "Task status" });
  await expect(distribution.getByRole("button", { name: /1\s*Pending/ })).toBeVisible();
  await expect(distribution.getByRole("button", { name: /0\s*Done/ })).toBeDisabled();
  await expect(page.getByRole("link", { name: /Confirm budget/ })).toBeVisible();
  await more.click();
  await button("Related projects").click();
  await expect(button("Add dependency")).toBeVisible();
  await page.locator(".prj-overflow").click();
  await button("Approvals").click();
  await expect(page.getByRole("region", { name: "Project approvals", exact: true })).toBeVisible();
  await page.locator(".prj-overflow").click();
  await button("Automation").click();
  await expect(button("Link workflow")).toBeVisible();
  await button("Automation").click();
  await button("Retrospective").click();
  await expect(button("Draft review document")).toBeVisible();
  await projectAction(page, "Archive");
  await page.getByTestId("goal-archive-confirm").click();
  await expectArchived(page);
});

test("shared drives stay separate and a project can create a team calendar, group and chat space", async ({ page }) => {
  test.slow();
  await page.goto("/#/shared-drives");
  await expect(page.getByRole("heading", { name: "Shared drives" }).first()).toBeVisible();
  await openProduct(page, "Projects");
  const title = "Renewal committee " + Date.now();
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("New project").click();
  await page.getByLabel("Project name", { exact: true }).fill(title);
  await expect(page.getByText(/A project calendar is included/)).toBeVisible();
  await page.getByRole("checkbox", { name: /Create a group with/ }).check();
  await expect(page.getByRole("checkbox", { name: /Create a Chat space/ })).toBeChecked();
  await expect(page.getByRole("checkbox", { name: /Enable group email/ })).not.toBeChecked();
  await button("Create").click();
  await expect(page.getByTestId("goal-dashboard-title")).toHaveText(title, { timeout: 20000 });
  if (!(await button("Members & access").count())) await page.locator(".prj-overflow").click();
  await button("Members & access").click();
  const stakeholder = page.locator(".prj-team .pc-chip").first();
  await expect(stakeholder.locator(".pp-avatar").first()).toBeVisible();
  await stakeholder.locator(".pc-trigger").hover();
  await expect(stakeholder.locator(".pc-popup")).toBeInViewport();
  await page.mouse.move(2, 2);
  await expect(stakeholder.locator(".pc-popup")).toBeHidden();
  await expect(page.locator('main a[href^="#/groups/"]').filter({ hasText: title })).toHaveCount(1);
  await expect(page.locator('main a[href^="#/chat/"]').filter({ hasText: title })).toHaveCount(1);
  await button("Progress").click();
  await chooseLayout(page, "Calendar");
  const projectCalendar = page.locator(".cal-embedded .cal-nav a");
  await expect(projectCalendar).toHaveAttribute("href", /projectCalendar=project%3A/);
  const offset = await projectCalendar.evaluate((link) => {
    const text = document.createRange();
    text.selectNodeContents(link);
    const label = text.getBoundingClientRect();
    const control = link.getBoundingClientRect();
    return Math.abs(label.y + label.height / 2 - control.y - control.height / 2);
  });
  expect(offset).toBeLessThanOrEqual(1);
  const projectRoute = page.url();
  const opened = page.context().waitForEvent("page");
  await projectCalendar.click();
  const fullCalendar = await opened;
  await expect(fullCalendar.locator(".cal-project-filter")).toContainText(title);
  // On a phone the project has a line of its own: nothing of the bar lies on something else.
  await fullCalendar.setViewportSize({ width: 390, height: 760 });
  const parts = fullCalendar.locator(".cal-nav > *:visible, .cal-project-scope > *");
  await expect
    .poll(() =>
      parts.evaluateAll((all) => {
        const boxes = all.filter((one) => !one.matches(".cal-project-scope")).map((one) => one.getBoundingClientRect());
        return boxes.some((a, at) =>
          boxes
            .slice(at + 1)
            .some((b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1),
        );
      }),
    )
    .toBe(false);
  await fullCalendar.close();
  await expect(page).toHaveURL(projectRoute);
  await expect(page.locator(".cal-embedded")).toBeVisible();
  await expect(page.getByTestId("goal-dashboard-title")).toHaveText(title);
  await projectAction(page, "Archive");
  await page.getByTestId("goal-archive-confirm").click();
  await expectArchived(page);
  await page.getByTestId("goal-share-btn").click();
  await page.getByTestId("goal-share-tab-members").click();
  await page.getByTestId("goal-share-add-btn").click();
  await expect(page.getByTestId("goal-share-grant-members")).toHaveCount(0);
  await page.getByTestId("goal-share-confirm-btn").click();
  await expect(page.getByTestId("goal-share-grant-members")).toBeVisible();
});
