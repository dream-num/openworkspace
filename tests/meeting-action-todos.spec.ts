import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { configureMinutes } from "../apps/api/src/minutes.testing.ts";
import { openWorkspaceDatabase } from "../platform/database/src/open.ts";
import { CORE, freshServer, makeAdministrator } from "./support/first-run.ts";
import { startModelStub } from "./support/model-stub.mjs";
import { weeklyReportActions } from "./support/weekly-report-actions.ts";

test("LAT-01: Bob receives the weekly report once, opens the spoken commitment and finishes the same task in Calendar", async ({
  page,
  browser,
}, info) => {
  test.setTimeout(Math.max(info.timeout, 90000));
  const server = await freshServer(
    CORE +
      ",files,drive,office,exchange,rtc,meet,recording,transcription,minutes,models,todos,calendar,automation,notifications",
    "embedded",
  );
  const stub = await startModelStub();
  const db = await openWorkspaceDatabase(server.databaseUrl ? "postgres" : "sqlite", {
    directory: server.data,
    url: server.databaseUrl,
  });
  const bob = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const session = async (who: Page) =>
    (await (await who.request.get(server.origin + "/workspace-api/session")).json()).principal;
  const call = async (id: string, data: object, who = page) => {
    const response = await who.request.post(server.origin + "/workspace-api/capabilities/" + id, {
      data,
      headers: { origin: server.origin },
    });
    expect(response.ok(), id + ": " + (await response.text())).toBeTruthy();
    return { status: response.status(), body: await response.json() };
  };
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: /A model that works|Your workspace is ready/ })).toBeVisible({
      timeout: 30000,
    });
    await expect.poll(async () => (await session(page))?.user?.name).toBe("Ada Lovelace");
    const organizer = (await session(page)).user.id;
    const invite = await call("organization.invitation.create", {
      email: "bob@example.test",
      role: "member",
      link: true,
    });
    await bob.goto(invite.body.link);
    await bob.getByLabel("Your name").fill("Bob");
    const password = bob.getByRole("button", { name: "Use a password instead" });
    if (await password.isVisible()) await password.click();
    await bob.getByLabel("Create a password").fill("orchard river pebble silver");
    await bob.getByLabel("Confirm", { exact: true }).fill("orchard river pebble silver");
    await bob.getByRole("button", { name: "Create account" }).click();
    await expect.poll(async () => (await session(bob))?.workspace?.id).toBe("default");
    await configureMinutes(call, stub);
    const { templates } = (await call("automation.template.list", {})).body;
    const { definition } = templates.find((entry: { id: string }) => entry.id === "meeting-action-tasks");
    const flow = (await call("automation.flow.create", { definition })).body;
    const revision = { id: flow.id, revision: flow.draftRevision };
    await call("automation.flow.verify", revision);
    await call("automation.flow.turnon", revision);
    const { meeting } = (
      await call("meet.meeting.create", {
        title: "Weekly report review",
        invitees: [(await session(bob)).user.id],
        access: "trusted",
      })
    ).body;
    const joining = { code: meeting.code, clientKind: "page" };
    const occurrence = { meeting: meeting.id, call: (await call("meet.session.join", joining)).body.join.call.id };
    await call("meet.session.join", joining, bob);
    await call("rtc.call.end", { call: occurrence.call });
    const { recording } = await weeklyReportActions(db, server.blobs, organizer, "default", stub.port, [], occurrence);
    const { transcript } = (await call("transcription.transcript.create", { recording })).body;
    await expect
      .poll(async () => (await call("transcription.transcript.get", { transcript })).body.state)
      .toBe("ready");
    await bob.goto(server.origin + "/#/calendar/tasks");
    const { summary } = (await call("minutes.summary.generate", { transcript })).body;
    const pending = bob.getByRole("region", { name: "1 task to confirm" });
    await expect(pending.getByRole("button", { name: "Deliver the weekly report" })).toBeVisible({ timeout: 30000 });
    await info.attach("bob-pending-report", { body: await pending.screenshot(), contentType: "image/png" });
    await call("minutes.summary.generate", { transcript });
    // Meeting and Calendar share a single viewer request. Approval leaves the evidence private.
    const draft = (await call("minutes.summary.get", { summary })).body;
    const { file } = (await call("office.minutes.create", { summary, expectedRevision: draft.revision })).body;
    const day = "2026-12-02";
    const event = (
      await call(
        "calendar.event.create",
        {
          title: "Weekly report review",
          time: { kind: "instant", start: day + "T11:00:00Z", end: day + "T12:00:00Z" },
          attachments: [{ type: "meet.meeting", id: meeting.id }],
        },
        bob,
      )
    ).body;
    const details = server.origin + "/#/calendar/day/" + day + "?event=" + encodeURIComponent(event.id);
    await bob.goto(details);
    await bob.getByRole("button", { name: "Meeting minutes · Ask for access" }).click();
    const follow = bob.getByRole("link", { name: "Meeting minutes · See your request" });
    await expect(follow).toBeVisible();
    const href = await follow.getAttribute("href");
    await bob.goto(server.origin + "/#/meet/" + meeting.code);
    await expect(follow).toHaveAttribute("href", href!);
    await call("workspace.request.decide", { id: decodeURIComponent(href!.split("/").at(-1)!), decision: "approve" });
    const document = bob.getByRole("link", { name: "Meeting minutes", exact: true });
    await expect(document).toHaveAttribute("href", "#/file/" + encodeURIComponent(file));
    await bob.goto(details);
    await expect(document).toHaveAttribute("href", "#/file/" + encodeURIComponent(file));
    await document.click();
    await expect(bob.locator("canvas:visible").first()).toBeVisible({ timeout: 20_000 });
    await bob.goto(server.origin + "/#/calendar/tasks");
    await page.goto(server.origin + "/#/meet/minutes/" + encodeURIComponent(summary) + "/0");
    await page
      .getByRole("region", { name: "Meeting minutes" })
      .getByRole("button", { name: "Share", exact: true })
      .click();
    await page.getByRole("menuitem", { name: "Share minutes, transcript and recording" }).click();
    await page.getByRole("combobox", { name: "Choose an employee" }).fill("Bob");
    await page.getByRole("option", { name: /Bob/ }).click();
    await page.getByRole("button", { name: "Share with Bob", exact: true }).click();
    await expect(page.getByRole("status").filter({ hasText: "Meeting evidence shared with Bob." })).toBeVisible();
    await page
      .getByRole("dialog", { name: "Share minutes, transcript and recording" })
      .getByRole("button", { name: "Close", exact: true })
      .click();
    await pending.getByRole("button", { name: "Deliver the weekly report" }).click();
    const panel = bob.getByRole("dialog", { name: "Task", exact: true });
    await panel.getByRole("link", { name: "Open where it came from" }).click();
    const minutes = bob.getByRole("region", { name: "Meeting minutes" });
    const original = minutes.getByRole("listitem").filter({ hasText: "Bob will deliver the weekly report by Friday." });
    await expect(original).toBeFocused();
    await expect(original.getByText("Awaiting confirmation", { exact: true })).toBeVisible();
    await original.getByRole("button", { name: "0:01", exact: true }).click();
    await expect(bob.getByLabel("Play the recording")).toHaveAttribute("src", /microphone\.ogg$/);
    await info.attach("cited-meeting-action", { body: await original.screenshot(), contentType: "image/png" });
    await original.getByRole("link", { name: "Open task" }).click();
    await panel.getByRole("textbox", { name: "Tasks", exact: true }).fill("Prepare weekly report");
    await panel.getByRole("button", { name: "Confirm", exact: true }).click();
    await expect(bob.getByRole("status").filter({ hasText: "Task confirmed" })).toBeVisible();
    await bob.goto(server.origin + "/#/calendar/week/2026-12-03");
    const due = bob.getByRole("button", { name: /^Due: Prepare weekly report,/ });
    await expect(due).toBeVisible();
    await due.click();
    await panel.getByLabel("Start date of task").fill("2026-12-03");
    await panel.getByLabel("Task start time").fill("14:00");
    await panel.getByLabel("Task end time").fill("15:00");
    await panel.getByRole("button", { name: "Save", exact: true }).click();
    await expect(due).toBeVisible();
    await expect(bob.getByRole("button", { name: /^Prepare weekly report, planned / })).toBeVisible();
    await bob.getByRole("button", { name: "Mark completed: Prepare weekly report", exact: true }).click();
    await expect(bob.getByRole("status").filter({ hasText: "Task completed" })).toBeVisible();
    const sharedDraft = page.getByRole("region", { name: "Meeting minutes" });
    await expect(sharedDraft.getByText("Completed", { exact: true })).toBeVisible();
    await bob
      .getByRole("group", { name: "Calendar and Tasks" })
      .getByRole("link", { name: "Tasks", exact: true })
      .click();
    await bob
      .getByRole("complementary", { name: "Tasks" })
      .getByRole("button", { name: "Completed", exact: true })
      .click();
    await expect(
      bob
        .getByRole("region", { name: "Completed" })
        .getByRole("button", { name: "Prepare weekly report", exact: true }),
    ).toBeVisible();
  } catch (error) {
    await bob
      .locator("body")
      .ariaSnapshot({ timeout: 2000 })
      .then((body) => info.attach("employee-page", { body, contentType: "text/plain" }))
      .catch(() => {});
    throw error;
  } finally {
    await bob.close();
    await db.close();
    await stub.close();
    await server.stop();
  }
});
