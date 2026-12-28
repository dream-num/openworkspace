import { expect, test } from "@playwright/test";
import { accountRoutes } from "../platform/core/src/accounts.ts";
import { addDays, createTimeService } from "../platform/intl/src/time.ts";
import { turnOnWithDefaults } from "./support/features";
import { firstDayInbox } from "./support/first-day-inbox";
import { CORE, freshServer, makeAdministrator } from "./support/first-run";
import { STUB_KEY, startModelStub } from "./support/model-stub.mjs";

test("the personal agent follows up on project progress without meetings and links tomorrow's task (WA2, WAT-03)", async ({
  page,
  browser,
}) => {
  test.setTimeout(220_000);
  page.setDefaultTimeout(25_000);
  const server = await freshServer(
    `${CORE},files,drive,office,exchange,covers,features,calendar,todos,projects,models,copilot,chat,notifications,forms,automation,sites,approvals,mail`,
    "embedded",
  );
  const model = await startModelStub();
  let mail: Awaited<ReturnType<typeof firstDayInbox>> | undefined;
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect(page.getByLabel("Provider")).toBeVisible();
    const call = async (id: string, input: object = {}) => {
      const answer = await page.request.post(`${server.origin}/workspace-api/capabilities/${id}`, { data: input });
      expect(answer.status(), `${id}: ${await answer.text()}`).toBe(200);
      return answer.json();
    };
    mail = await firstDayInbox();
    for (const [key, value] of [
      ["mail.native.mode", "test"],
      ["mail.native.url", mail.url],
      ["mail.native.secret", mail.secret],
    ]) {
      await call("admin.setting.change", { key, value, expectedVersion: 0 });
    }
    const members: string[] = [];
    for (const name of ["Grace", "Linus"]) {
      const invite = await call("organization.invitation.create", {
        email: name.toLowerCase() + "@example.com",
        role: "member",
        link: true,
      });
      const token = invite.link.split("/join/").at(-1);
      const person = await browser.newContext();
      try {
        const created = await person.request.post(server.origin + accountRoutes.create, {
          headers: { origin: server.origin },
          data: { token, name, password: "copper lantern orchard river" },
        });
        expect(created.ok()).toBe(true);
        const session = await person.request.get(server.origin + "/workspace-api/session");
        members.push((await session.json()).principal.user.id);
      } finally {
        await person.close();
      }
    }
    const connection = await call("models.connection.create", {
      preset: "openai-compatible",
      name: "Test model",
      address: model.url,
      key: STUB_KEY,
    });
    await call("models.connection.test", { id: connection.id });
    for (const [kind, name] of [
      ["chat", "gpt-4.1"],
      ["fast", "gpt-4.1-mini"],
    ])
      await call("models.default.set", { kind, model: { connection: connection.id, model: name } });
    await turnOnWithDefaults(call, ["copilot.assistant", "copilot.agentWork"]);
    await call("copilot.agent.get");
    const workZone = new Date().getUTCHours() === 23 ? "Asia/Tokyo" : "UTC";
    await call("calendar.workinghours.save", {
      expectedVersion: 0,
      rules: {
        timeZone: workZone,
        workingDays: [1, 2, 3, 4, 5, 6, 7],
        hours: [{ start: "00:00", end: "23:59" }],
        holidays: [],
        exceptions: [],
      },
    });
    const { timeZone } = await call("todos.item.list");
    const title = "Prepare the weekly report";
    const task = await call("todos.item.create", { title, due: addDays(createTimeService().today(timeZone), 1) });
    const project = await call("projects.project.create", { title: "Supplier onboarding" });
    const projectId = project.id;
    const other = await call("projects.project.create", { title: "Warehouse move" });
    const inventory = await call("todos.item.create", {
      list: other.scheduleId,
      title: "Verify stock",
      due: "2020-01-02",
    });
    const late = await call("todos.item.create", {
      list: project.scheduleId,
      title: "Confirm quantities",
      due: "2020-01-01",
    });
    const shifted = await call("todos.item.create", { list: project.scheduleId, title: "Check pricing" });
    const original = await call("office.document.create", {
      kind: "doc",
      name: "Status report",
      text: "First version",
    });
    const id = original.id;
    await call("projects.project.bind", {
      projectId,
      resource: { workspace: project.workspaceId, type: "drive.file", id },
      bindingRole: "primary_artifact",
    });
    const template = await call("approvals.template.create", {
      slug: "purchases",
      name: "Purchases",
      description: "Equipment approval",
      formSchema: { fields: [{ id: "amount", label: "Amount", type: "number", required: true }] },
      chainSpec: {
        nodes: [
          { id: "s1", kind: "step", label: "Owner", mode: "any_one", target: { kind: "users", userIds: [members[0]] } },
        ],
      },
    });
    await call("approvals.template.publish", { id: template.id });
    const { version } = await call("projects.project.get", { projectId });
    await call("projects.project.update", {
      projectId,
      expectedVersion: version,
      plan: {
        baselines: [{ taskId: shifted.id, start: "2020-01-01", end: "2020-01-02" }],
        dependencies: [{ before: late.id, after: shifted.id }],
        milestones: [
          {
            id: "gate",
            title: "Acceptance",
            date: addDays(createTimeService().today(timeZone), 2),
            taskIds: [shifted.id],
            done: false,
          },
        ],
      },
    });
    await page.goto(server.origin + "/#/chat/agent");
    const settings = page.locator("details").filter({ has: page.getByText("Chat highlights", { exact: true }) });
    await settings.locator("summary").click();
    await expect(settings.getByLabel("Direct messages")).not.toBeChecked();
    await settings.getByLabel("Messages that mention me").check();
    await settings.getByLabel("Group messages every").selectOption("15");
    await settings.getByRole("button", { name: "Save highlights" }).click();
    await expect
      .poll(async () => (await call("copilot.agent.conversation.get", { includeNotices: false })).highlightPreferences)
      .toEqual({ sources: ["mention"], minutes: 15, version: 1 });
    await Promise.all([call("copilot.agent.wake"), call("copilot.agent.wake")]);
    const reminder = page.getByRole("link", { name: title, exact: true });
    await expect(reminder).toHaveCount(1, { timeout: 30_000 });
    await expect(reminder).toHaveAttribute("href", "#/calendar/tasks/item/" + task.id);
    const personal = page.locator(".cp-notice-card").filter({ has: reminder });
    await personal.getByRole("button", { name: "More actions" }).click();
    await page.getByRole("menuitem", { name: "Arrange a meeting" }).click();
    const meeting = page.getByRole("dialog", { name: "Arrange a meeting" });
    await meeting.getByLabel("Title").fill("Personal review");
    await meeting.getByRole("button", { name: "Review in Calendar" }).click();
    await expect(
      page.getByRole("dialog", { name: "New event" }).locator('input[value="Personal review"]'),
    ).toBeVisible();
    await page.getByRole("dialog", { name: "New event" }).getByRole("button", { name: "Close", exact: true }).click();
    const notice = page.getByRole("article").filter({ hasText: "Your projects need attention" });
    await expect(notice).toHaveCount(1, { timeout: 30_000 });
    await expect(notice).toContainText("Overdue task · Confirm quantities");
    await expect(notice).toContainText("Behind schedule");
    await expect(notice).toContainText("Check pricing");
    await expect(notice).toContainText("Upcoming milestone · Acceptance");
    await expect(notice.getByRole("link", { name: project.title })).toHaveAttribute(
      "href",
      "#/projects/p/" + projectId + "?section=progress",
    );
    await notice.locator(".cp-project-risk summary").first().click();
    await expect(notice.getByText("Check the unfinished prerequisite first.", { exact: false })).toBeVisible();
    await expect(notice.locator("li").getByRole("link", { name: "Confirm quantities", exact: true })).toHaveAttribute(
      "href",
      "#/calendar/tasks/item/" + late.id,
    );
    await expect(notice.locator("li").getByRole("link", { name: "Check pricing", exact: true })).toHaveAttribute(
      "href",
      "#/calendar/tasks/item/" + shifted.id,
    );
    const supplier = notice.locator(".cp-project-risk").filter({ hasText: project.title });
    const more = supplier.getByRole("button", { name: "More actions" });
    async function pick(step: string) {
      await more.click();
      await page.getByRole("menuitem", { name: step, exact: true }).click();
      return page.getByRole("dialog", { name: step, exact: true });
    }
    const todo = await pick("Create a follow-up task");
    await expect(todo.getByLabel("Editable draft")).toHaveValue(/Confirm quantities/);
    await todo.getByLabel("Title").fill("Ask for an equipment update");
    await todo.getByRole("button", { name: "Create my task" }).click();
    const result = page.getByRole("dialog", { name: project.title });
    const open = result.getByRole("link", { name: "Open result" });
    await expect(open).toBeVisible();
    const createdTask = (await open.getAttribute("href"))!.split("/").at(-1);
    expect(await call("todos.item.get", { item: createdTask })).toMatchObject({
      title: "Ask for an equipment update",
      state: "open",
    });
    await page.keyboard.press("Escape");
    const report = await pick("Write a progress report");
    await report.getByLabel("Title").fill("Supplier progress");
    await report.getByRole("button", { name: "Save Smart Doc" }).click();
    await expect(result.getByRole("link", { name: "Open Supplier progress in Drive" })).toBeVisible({
      timeout: 30_000,
    });
    await page.keyboard.press("Escape");
    const edit = await pick("Update an existing file");
    await edit.getByRole("combobox").selectOption(id);
    await edit.getByLabel("Editable draft").fill("Revised procurement timeline");
    const submit = edit.getByRole("button", { name: "Submit draft for review" });
    await submit.click();
    await expect(edit.getByRole("alert")).toContainText("The original is unchanged");
    expect(await call("office.doc.read", { id })).not.toContain("Revised");
    await call("admin.setting.change", { key: "features.worktree.enabled", value: true, expectedVersion: 0 });
    const wrong = await page.request.post(server.origin + "/workspace-api/capabilities/office.doc.write", {
      data: { id, mode: "append", text: "Wrong branch", expectedWorktree: "missing" },
    });
    expect(wrong.ok()).toBe(false);
    await submit.click();
    await expect(result.getByRole("link", { name: "Review changes before merging" })).toHaveAttribute(
      "href",
      "#/copilot/approvals",
      { timeout: 30_000 },
    );
    await page.keyboard.press("Escape");
    const [change] = await call("office.worktree.list", { id });
    expect(change.state).toBe("submitted");
    expect(change.pendingChangeId).toBeTruthy();
    const worktree = change.id;
    const preview = await call("office.worktree.preview", { id, worktree, content: true });
    expect(JSON.stringify(preview.content)).toContain("Revised procurement timeline");
    expect(await call("office.doc.read", { id })).not.toMatch(/Revised|Wrong branch/);
    await call("office.worktree.merge", { id, worktree, expectedRevision: preview.revision });
    expect(await call("office.doc.read", { id })).toContain("Revised procurement timeline");
    const contract = await pick("Prepare a contract outline");
    await expect(contract.getByLabel("Editable draft")).toHaveValue(/to confirm/);
    await contract.getByRole("button", { name: "Cancel" }).click();
    const chat = await pick("Draft a chat message");
    await expect(chat.getByRole("button", { name: "Open chat with draft" })).toBeDisabled();
    for (const name of ["Grace", "Linus"]) {
      await chat.getByPlaceholder("Choose a workspace member").fill(name);
      await page.getByRole("option", { name, exact: false }).first().click();
    }
    await chat.getByRole("button", { name: "Open chat with draft" }).click();
    await expect(open).toHaveAttribute("href", /^#\/chat\/c\//);
    const room = (await open.getAttribute("href"))!.split("/").at(-1);
    expect((await call("chat.message.list", { conversation: room })).messages).toMatchObject([
      { notice: { kind: "created" }, text: "" },
    ]);
    await page.keyboard.press("Escape");
    const email = await pick("Draft an email");
    await expect(email.getByLabel("To", { exact: true })).toHaveValue("");
    const mailbox = "alice@openworkspace.test";
    const address = "bob@openworkspace.test";
    await email.getByRole("combobox", { name: "From", exact: true }).selectOption(mailbox);
    await email.getByLabel("To", { exact: true }).fill(address);
    await email.getByLabel("Title").fill("Supply update");
    const drafts = async (folder: string) => (await call("mail.message.search", { mailbox, folder })).messages;
    const sent = await drafts("sent");
    await email.getByRole("button", { name: "Save email draft" }).click();
    await expect(open).toHaveAttribute("href", /\/drafts$/);
    expect(await drafts("sent")).toEqual(sent);
    const [saved] = await drafts("drafts");
    expect((await call("mail.draft.get", { mailbox, draft: saved.id })).draft).toMatchObject({
      subject: "Supply update",
      to: [address],
    });
    await page.keyboard.press("Escape");
    const appointment = await pick("Arrange a meeting");
    await appointment.getByLabel("Title").fill("Procurement checkpoint");
    await appointment.getByRole("button", { name: "Review in Calendar" }).click();
    await expect(
      page.getByRole("dialog", { name: "New event" }).locator('input[value="Procurement checkpoint"]'),
    ).toBeVisible();
    await page.getByRole("dialog", { name: "New event" }).getByRole("button", { name: "Close", exact: true }).click();
    const approval = await pick("Start an approval");
    await approval.getByRole("button", { name: "Review approval form" }).click();
    const chosen = page.getByRole("combobox", { name: "Approval template" });
    await expect(chosen).toHaveValue(template.id);
    await expect(chosen).toBeDisabled();
    await page.getByLabel("Amount", { exact: false }).fill("1500");
    await page.getByRole("button", { name: "Submit request", exact: true }).click();
    await expect(open).toHaveAttribute("href", /^#\/approvals\//);
    await page.keyboard.press("Escape");
    for (const [action, save, prefix] of [
      ["Collect updates with a form", "Save form", "#/forms/"],
      ["Build a dashboard", "Save site draft", "#/sites/"],
      ["Start a follow-up project", "Create project", "#/projects/p/"],
      ["Draft a recurring workflow", "Save inactive workflow", "#/flows/f/"],
    ]) {
      const dialog = await pick(action);
      await dialog.getByRole("button", { name: save, exact: true }).click();
      await expect(open).toBeVisible({ timeout: 20_000 });
      expect((await open.getAttribute("href"))?.startsWith(prefix)).toBe(true);
      await page.keyboard.press("Escape");
    }
    const materials = notice.locator(".cp-materials");
    await expect(materials).toContainText("Drafts ready for review");
    for (const [label, kind] of [
      ["Project follow-up tracker", "sheet"],
      ["Project review briefing", "slide"],
    ]) {
      const preview = materials.getByRole("button").filter({ hasText: label });
      await preview.click();
      const draft = page.getByRole("dialog", { name: label });
      await expect(draft).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(draft).toBeHidden();
      await preview.click();
      await expect(draft).toContainText("Confirm quantities");
      await expect(draft).toContainText("Verify stock");
      await draft.getByRole("button", { name: "Save to My Drive" }).click();
      const link = materials.getByRole("link", { name: "Open " + label + " in Drive" });
      await expect(link).toBeVisible({ timeout: 30_000 });
      const id = (await link.getAttribute("href"))!.split("/").at(-1);
      const saved = await call("office." + kind + ".read", { id });
      expect(JSON.stringify(saved)).toContain("Confirm quantities");
      expect(JSON.stringify(saved)).toContain("Verify stock");
      await call("projects.project.bind", {
        projectId,
        resource: { workspace: project.workspaceId, type: "drive.file", id },
        bindingRole: "supporting",
      });
      const linked = await call("projects.project.get", { projectId });
      const source = (await call("copilot.agent.conversation.get")).notices.find(
        (row: { projects?: unknown[] }) => row.projects?.length,
      );
      const staged = await call("copilot.agent.project.stage", {
        file: id,
        expectedVersion: linked.version,
        projectId,
        notice: source.id,
        format: kind,
        text: "Purchasing update",
      });
      const reference = { id, worktree: staged.worktree };
      const updated = await call("office.worktree.preview", { ...reference, content: true });
      expect(JSON.stringify(updated.content)).toContain("Purchasing update");
      await call("office.worktree.discard", reference);
      expect(await call("office." + kind + ".read", { id })).toEqual(saved);
      if (kind === "slide") expect(saved.slides.length).toBe(3);
      await expect(draft).toBeHidden();
    }
    const agenda = notice.locator(".cp-project-agenda");
    await expect(agenda).toContainText("Check the prerequisite before scheduling");
    const accept = agenda.getByRole("button", { name: "Add to calendar" });
    await expect(accept).toHaveCount(2);
    await expect(page.getByRole("region", { name: /Overdue task.*Confirm quantities/ })).toHaveCount(0);
    expect((await call("todos.item.get", { item: inventory.id })).planned).toBeUndefined();
    await accept.last().click();
    await expect.poll(async () => Boolean((await call("todos.item.get", { item: inventory.id })).planned)).toBe(true);
    await expect(accept).toHaveCount(1);
    await notice.getByRole("button", { name: "Prioritize across projects" }).click();
    const draft = page.locator('.cp-prompt-field[contenteditable="true"]');
    await expect(draft).toContainText(project.title);
    await expect(draft).toContainText(other.title);
    await expect(draft).toContainText("Follow the project order above");
    await call("todos.item.complete", { item: late.id });
    await expect(notice).not.toContainText("Confirm quantities");
    await expect(draft).toContainText("Follow the project order above");
    // Drive a new brief through the real fast-model port, then carry the edited report into the next draft.
    const summary = "Draft a progress report, then prepare an email";
    const handoff = await call("projects.project.create", { title: "Regional launch", summary });
    const check = await call("todos.item.create", { list: handoff.scheduleId, title: "Check the release date" });
    const current = await call("projects.project.get", { projectId: handoff.id });
    await call("projects.project.update", {
      projectId: handoff.id,
      expectedVersion: current.version,
      plan: {
        baselines: [{ taskId: check.id, start: "2020-01-01", end: "2020-01-02" }],
        dependencies: [],
        milestones: [],
      },
    });
    for (const name of ["gpt-4.1-mini", "gpt-4.1"]) {
      await page.request.post("http://127.0.0.1:" + model.port + "/stub/script", {
        data: {
          model: name,
          responses: [
            {
              promptIncludes: summary,
              text: JSON.stringify({
                p0: {
                  first: "report · Draft a progress report",
                  next: "mail · then prepare an email",
                  last: "none",
                },
              }),
            },
          ],
        },
      });
    }
    await call("copilot.agent.wake");
    const launch = page.locator(".cp-project-risk").filter({ hasText: handoff.title });
    await expect(launch).toContainText("Next, email draft", { timeout: 30_000 });
    await launch.getByRole("button", { name: "Review report" }).click();
    const approved = "Delivery is scheduled for the end of the week.";
    await report.getByLabel("Editable draft").fill(approved);
    await report.getByRole("button", { name: "Save Smart Doc" }).click();
    await expect(email.getByLabel("Editable draft")).toHaveValue(/Delivery is scheduled for the end of the week/, {
      timeout: 30_000,
    });
    await email.getByRole("button", { name: "Cancel" }).click();
    await expect(launch.getByRole("button", { name: "Review email draft" })).toBeVisible();
    expect(await drafts("sent")).toEqual(sent);
    await reminder.click();
    await expect(page.getByRole("dialog", { name: "Task", exact: true }).getByPlaceholder("Title")).toHaveValue(title);
  } finally {
    await server.stop();
    try {
      await mail?.stop();
    } finally {
      await model.close();
    }
  }
});

test("finish a guided review from Drive and resume at the saved step in the bell (WA2, WAT-03)", async ({ page }) => {
  test.setTimeout(180_000);
  const server = await freshServer(
    `${CORE},files,drive,office,exchange,covers,features,calendar,todos,projects,models,copilot,chat,notifications,mail`,
    "embedded",
  );
  const model = await startModelStub();
  const mail = await firstDayInbox();
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect(page.getByLabel("Provider")).toBeVisible();
    const call = async (id: string, input: object = {}) => {
      const response = await page.request.post(server.origin + "/workspace-api/capabilities/" + id, { data: input });
      expect(response.status(), id).toBe(200);
      return response.json();
    };
    for (const [key, value] of [
      ["mail.native.mode", "test"],
      ["mail.native.url", mail.url],
      ["mail.native.secret", mail.secret],
    ]) {
      await call("admin.setting.change", { key, value, expectedVersion: 0 });
    }
    const connection = await call("models.connection.create", {
      preset: "openai-compatible",
      name: "Test model",
      address: model.url,
      key: STUB_KEY,
    });
    await call("models.connection.test", { id: connection.id });
    const summary = "Draft a progress report, then prepare an email";
    for (const [kind, name] of [
      ["chat", "gpt-4.1"],
      ["fast", "gpt-4.1-mini"],
    ]) {
      await call("models.default.set", { kind, model: { connection: connection.id, model: name } });
      await page.request.post("http://127.0.0.1:" + model.port + "/stub/script", {
        data: {
          model: name,
          responses: [
            {
              promptIncludes: summary,
              text: JSON.stringify({
                p0: {
                  first: "report · Draft a progress report",
                  next: "mail · then prepare an email",
                  last: "none",
                },
              }),
            },
          ],
        },
      });
    }
    await turnOnWithDefaults(call, ["copilot.assistant", "copilot.agentWork"]);
    await call("copilot.agent.get");
    const timeZone = new Date().getUTCHours() === 23 ? "Asia/Tokyo" : "UTC";
    await call("calendar.workinghours.save", {
      expectedVersion: 0,
      rules: {
        timeZone,
        workingDays: [1, 2, 3, 4, 5, 6, 7],
        hours: [{ start: "00:00", end: "23:59" }],
        holidays: [],
        exceptions: [],
      },
    });
    const project = await call("projects.project.create", { title: "Harbor launch", summary });
    const taskTitle = "Check **inventory** <em>Friday</em>";
    const item = await call("todos.item.create", { list: project.scheduleId, title: taskTitle });
    const { version } = await call("projects.project.get", { projectId: project.id });
    await call("projects.project.update", {
      projectId: project.id,
      expectedVersion: version,
      plan: {
        baselines: [{ taskId: item.id, start: "2020-01-01", end: "2020-01-02" }],
        dependencies: [],
        milestones: [],
      },
    });
    const drive = server.origin + "/#/drive";
    await page.goto(drive);
    const navigations: string[] = [];
    page.on("framenavigated", (frame) => {
      if (frame === page.mainFrame()) navigations.push(frame.url());
    });
    await call("copilot.agent.wake");
    const card = page.getByTestId("attention-card");
    await expect(card.getByTestId("notice-review")).toHaveCount(1, { timeout: 35_000 });
    await expect(card).toContainText(project.title);
    await expect(card.locator(".cp-reminder-heading .ow-ui-badge")).toHaveText("Behind schedule");
    await expect(card.locator(".cp-reminder-subject")).toHaveText(taskTitle);
    await expect(card.locator(".cp-reminder-subject :is(strong, em, a)")).toHaveCount(0);
    await expect(card.locator("time")).toHaveAttribute("datetime", "2020-01-02");
    await expect(card.getByRole("button", { name: "More actions" })).toHaveCount(0);
    await card.getByTestId("attention-card-later").click();
    await card.getByRole("button", { name: "Do not disturb", exact: true }).click();
    const quiet = page.getByRole("dialog", { name: "Do not disturb", exact: true });
    await quiet.evaluate((element) => element.setAttribute("dir", "rtl"));
    await expect(quiet).toBeInViewport({ ratio: 0.99 });
    await quiet.evaluate((element) => element.removeAttribute("dir"));
    await quiet.getByRole("radio", { name: /^1 hour/ }).click();
    await quiet.getByRole("button", { name: "Turn on" }).click();
    await expect(quiet).toBeHidden();
    await expect(card).toHaveCount(0);
    expect((await call("notifications.attention.preferences.get")).pausedUntil).toBeGreaterThan(Date.now());
    const second = await page.context().newPage();
    try {
      await second.goto(drive);
      await second.locator(".nt-bell > .popover-trigger").first().click();
      await expect(second.getByRole("button", { name: "Do not disturb is on", exact: true })).toBeVisible();
      await expect(second.getByTestId("attention-card")).toHaveCount(0);
      await second.keyboard.press("Escape");
      await second.locator(".account > .popover-trigger").first().click();
      await second.locator(".ow-ui-quiet-menu button").click();
      await second.getByRole("button", { name: "Resume notifications" }).click();
      await expect(second.getByRole("dialog", { name: "Do not disturb", exact: true })).toBeHidden();
    } finally {
      await second.close();
    }
    await page.bringToFront();
    await expect(card).toContainText(project.title);
    await card.getByTestId("attention-card-later").click();
    await card.getByRole("button", { name: "1 hour", exact: true }).click();
    await expect(card).toHaveCount(0);
    const report = page.getByRole("dialog", { name: "Write a progress report" });
    const fromBell = async () => {
      await page.locator(".nt-bell > .popover-trigger").click();
      await page.locator(".nt-panel").getByRole("button", { name: "Review report" }).click();
      await expect(report).toBeVisible();
    };
    await fromBell();
    const closed = page.waitForResponse((response) => response.url().endsWith("/notifications.attention.collapse"));
    await report.getByRole("button", { name: "Cancel" }).click();
    const snoozed = await (await closed).json();
    expect(snoozed.state).toBe("snoozed");
    expect(snoozed.snoozeUntil).toBeGreaterThan(Date.now());
    await fromBell();
    const desktop = page.viewportSize();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(report).toBeVisible();
    await expect
      .poll(() =>
        report.evaluate((node) => {
          const bounds = node.getBoundingClientRect();
          return bounds.left >= 0 && bounds.right <= window.innerWidth && node.scrollWidth <= node.clientWidth;
        }),
      )
      .toBe(true);
    if (desktop) await page.setViewportSize(desktop);
    await report.getByLabel("Editable draft").fill("Inventory is available on Friday.");
    await report.getByRole("button", { name: "Save Smart Doc" }).click();
    const email = page.getByRole("dialog", { name: "Draft an email" });
    await expect(email.getByLabel("Editable draft")).toHaveValue(/available on Friday/, { timeout: 25_000 });
    await expect(email.getByRole("link", { name: /Harbor launch/ })).toHaveAttribute("href", /^#\/file\//);
    await email.getByRole("button", { name: "Cancel" }).click();
    await page.reload();
    await page.locator(".nt-bell > .popover-trigger").click();
    const panel = page.locator(".nt-panel");
    await expect(panel.getByRole("button", { name: "Review report" })).toHaveCount(0);
    const review = panel.getByRole("button", { name: "Review email draft" });
    await review.hover();
    await review.focus();
    await expect(panel.locator(".nt-item:has(.nt-review) .nt-actions")).toHaveCount(0);
    await panel.getByRole("button", { name: "Actions for this notification" }).click();
    await expect(page.getByRole("menuitem", { name: "Dismiss this entire notification" })).toBeVisible();
    await page.keyboard.press("Escape");
    await review.click();
    await expect(email.getByLabel("Editable draft")).toHaveValue(/available on Friday/);
    const mailbox = "alice@openworkspace.test";
    const messages = async (folder: string) => (await call("mail.message.search", { mailbox, folder })).messages;
    const before = await messages("sent");
    await email.getByRole("combobox", { name: "From", exact: true }).selectOption(mailbox);
    await email.getByLabel("To", { exact: true }).fill("bob@openworkspace.test");
    await email.getByRole("button", { name: "Save email draft" }).click();
    await expect(email).toBeHidden();
    expect((await messages("drafts"))[0].subject).toContain(project.title);
    expect(await messages("sent")).toEqual(before);
    await expect(page).toHaveURL(drive);
    expect(navigations.every((url) => url === drive)).toBe(true);
  } finally {
    await server.stop();
    try {
      await mail.stop();
    } finally {
      await model.close();
    }
  }
});
