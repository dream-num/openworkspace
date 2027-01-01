import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { randomBytes, randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createInterface } from "node:readline";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { finishedRecording } from "../apps/api/src/transcription.testing.ts";
import { openWorkspaceDatabase } from "../platform/database/src/open.ts";
import { api, call, closeAccounts, prepareAccounts, remove, visit, workIn } from "./support/accounts";
import { CORE, freshServer, makeAdministrator, skipStarterPack } from "./support/first-run.ts";
import { menu, saved } from "./support/workspace";

/*
 * BP91 — Project context from everyday communication (DEC-BP-116, DEC-AT-109).
 *
 * Chrome E2E verification strictly with ZERO AI models configured (`modelsConfigured === false`):
 *   1. Add one chat message, email paragraph and Office comment to a project without a formal decision.
 *   2. Verify the saved text and source location without including surrounding messages or file disclosures.
 *   3. Check that Office menus, transcript segments and minutes offer no decision actions.
 */

const NATIVE_MAIL_SECRET = "bp91-use-as-evidence-mail-secret";
const ALICE = "alice@openworkspace.test";

let nativeMailStandIn: { address: string; child: ChildProcess } | undefined;
test.afterAll(() => {
  nativeMailStandIn?.child.kill();
});

async function startNativeMailStandIn(): Promise<string> {
  if (nativeMailStandIn) return nativeMailStandIn.address;
  const child = spawn(process.execPath, ["tests/support/native-mail-server.mjs"], {
    env: { ...process.env, PORT: "0", NATIVE_MAIL_SEED: "1", NATIVE_MAIL_SECRET },
    stdio: ["ignore", "pipe", "inherit"],
  });
  const line = await new Promise<string>((resolve) => createInterface({ input: child.stdout! }).once("line", resolve));
  nativeMailStandIn = { address: /(http:\/\/\S+)/.exec(line)![1], child };
  return nativeMailStandIn.address;
}

async function setOrgSetting(page: Page, key: string, value: unknown) {
  const settings = await call<{ key: string; own?: { version: number } }[]>(page, "admin.setting.list", {
    scope: "organization",
  });
  await call(page, "admin.setting.change", {
    key,
    value,
    expectedVersion: settings.find((entry) => entry.key === key)?.own?.version ?? 0,
  });
}

test("BP91: add selected communications without creating decision evidence", async ({ browser }) => {
  test.setTimeout(240_000);
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [hedy, ada] = accounts;
  const createdFiles: string[] = [];
  let projectId: string | undefined;

  try {
    await ada.setViewportSize({ width: 1440, height: 900 });
    await workIn(hedy, "default");
    await workIn(ada, "default");

    // DEC-AT-109: verify ZERO models are configured on this workspace.
    const adaSession = (await (await ada.request.get(api("session"))).json()) as {
      modelsConfigured?: boolean;
      principal: { user: { id: string; name: string }; workspace: { id: string } };
    };
    expect(adaSession.modelsConfigured).toBe(false);
    const adaId = adaSession.principal.user.id;
    const stamp = Date.now();

    // -------------------------------------------------------------------------
    // 1. Preserve one chat message in an independent project.
    // -------------------------------------------------------------------------
    const project = await call<ProjectRecord>(ada, "projects.project.create", { title: `Release review ${stamp}` });
    projectId = project.id;
    expect(project).not.toHaveProperty("primaryDecisionId");
    const readProject = () => call<ProjectRecord>(ada, "projects.project.get", { projectId: project.id });
    const addToProject = ada.getByRole("dialog", { name: "Add to project", exact: true });
    const saveCommunication = async (kind: string, text: string) => {
      await expect(addToProject).toBeVisible();
      await expect(addToProject.getByText(kind, { exact: true })).toBeVisible();
      await expect(addToProject.locator("blockquote")).toHaveText(text);
      await expect(addToProject).toContainText("access to the original");
      await addToProject.getByRole("combobox").selectOption(project.id);
      await addToProject.getByRole("button", { name: "Add to project", exact: true }).click();
      await expect(addToProject.getByRole("status")).toContainText(project.title, { timeout: 30_000 });
      await expect(addToProject.getByRole("link", { name: "Open project" })).toHaveAttribute(
        "href",
        `#/projects/p/${project.id}?section=communication`,
      );
    };
    const closeCommunication = async () => {
      await addToProject.getByRole("button", { name: "Close", exact: true }).click();
      await expect(addToProject).toHaveCount(0);
    };
    const chatQuote = `ChatEvidence-${stamp}: Finance supports 12% only if the customer prepays for the full year.`;
    const room = await call<{ id: string }>(ada, "chat.conversation.create", {
      kind: "space",
      name: `BP91 Deal Desk ${stamp}`,
      people: [adaId],
    });
    const chatMsg = await call<{ id: string }>(ada, "chat.message.send", {
      conversation: room.id,
      text: chatQuote,
    });

    await visit(ada, `#/chat/c/${room.id}`);
    const msgLocator = ada.getByRole("log", { name: "Messages" }).locator(`[id="message-${chatMsg.id}"]`);
    await expect(msgLocator).toBeVisible();
    await msgLocator.locator("[data-message-content]").hover();
    await msgLocator.getByRole("button", { name: "More options" }).click();
    await msgLocator.getByTestId("chat-use-as-evidence").click();

    await saveCommunication("Chat message", chatQuote);
    await closeCommunication();
    const afterChat = await readProject();
    expect(afterChat.bindings).toHaveLength(1);
    const [chat] = afterChat.bindings;
    expect(chat.retained).toBe(true);
    expect(chat.communication?.resource.id).toBe(chatMsg.id);
    expect(chat.communication?.anchor).toEqual({ kind: "message", conversation: room.id, quote: { exact: chatQuote } });

    // 2. Only the selected email paragraph is saved. The mailbox and surrounding text remain private.
    const mailUrl = await startNativeMailStandIn();
    await setOrgSetting(hedy, "mail.native.mode", "test");
    await setOrgSetting(hedy, "mail.native.url", mailUrl);
    await setOrgSetting(hedy, "mail.native.secret", NATIVE_MAIL_SECRET);
    await call(hedy, "mail.admin.binding.set", { user: adaId, address: ALICE, bound: true });

    const mailPara1 = "Hello team, following up on our renewal worksheet.";
    const mailPara2 = `MailEvidence-${stamp}: Legal confirms the 12% cap applies to Q2 enterprise orders only.`;
    const mailPara3 = "Please archive this thread once the decision is logged.";
    const mailSubject = `BP91 Legal Signoff ${stamp}`;
    await call(ada, "mail.message.send", {
      mailbox: ALICE,
      to: [ALICE],
      subject: mailSubject,
      text: `${mailPara1}\n\n${mailPara2}\n\n${mailPara3}`,
    });

    await visit(ada, "#/mail");
    await ada
      .getByRole("list", { name: "Messages" })
      .getByRole("link", { name: new RegExp(mailSubject) })
      .first()
      .click();
    await expect(ada.getByRole("heading", { name: mailSubject, level: 2 })).toBeVisible();

    await ada.getByRole("button", { name: "Add to project…", exact: true }).click();
    await ada.getByTestId("mail-use-as-evidence-paragraph-1").click();

    await saveCommunication("Email paragraph", mailPara2);
    await closeCommunication();
    const afterMail = await readProject();
    const mail = afterMail.bindings.find((item) => item.communication?.anchor.kind === "mailPart")?.communication;
    if (!mail || mail.anchor.kind !== "mailPart") throw new Error("Expected an email passage.");
    expect(mail.resource.type).toBe("mail.message");
    expect(mail.revision).toBeTruthy();
    expect(mail.anchor.mailboxId).toBe(ALICE);
    expect(mail.anchor.mimePart).toBe("text/plain");
    expect(mail.anchor.startOffset).toBeGreaterThan(0);
    expect(mail.anchor.quote).toEqual({ exact: mailPara2 });
    expect(JSON.stringify(afterMail)).not.toContain(mailPara1);
    expect(JSON.stringify(afterMail)).not.toContain(mailPara3);
    const mailResolved = await call<{ status: string }>(ada, "mail.anchor.resolve", {
      mailbox: mail.anchor.mailboxId,
      message: mail.anchor.messageId,
      mimePart: mail.anchor.mimePart,
      startOffset: mail.anchor.startOffset,
      quote: mail.anchor.quote,
      resource: mail.resource,
      revision: mail.revision,
    });
    expect(mailResolved.status).toBe("exact");

    // -------------------------------------------------------------------------
    // 3. Office Sheet cell + Sheet comment + Doc paragraph
    // -------------------------------------------------------------------------
    const cellText = `SheetEvidence-${stamp}: Gross margin stays at 74% under 12% discount`;
    const sheet = await call<{ id: string }>(ada, "office.document.create", {
      kind: "sheet",
      name: `BP91 Margin Model ${stamp}`,
      rows: [[cellText, 74]],
    });
    createdFiles.push(sheet.id);

    await visit(ada, `#/file/${sheet.id}`);
    await saved(ada, 60_000);

    const verifyTools = async () => {
      const menubar = ada.locator(".editor-shell").getByRole("menubar");
      if (await menubar.count()) {
        await menu(ada, "Tools");
      } else {
        await ada.locator(".editor-shell button.editor-more, .editor-shell button.editor-float-menu").first().click();
      }
      await expect(ada.getByRole("menu").filter({ visible: true }).last()).toBeVisible();
      await expect(ada.getByRole("menuitem", { name: /as evidence/i })).toHaveCount(0);
      await ada.keyboard.press("Escape");
    };
    await verifyTools();

    // 3b. Add a single Office comment to the project from the comment menu.
    const commentText = `CommentEvidence-${stamp}: Double-checked COGS assumption with VP Finance.`;
    const grid = ada.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
    await grid.click({ position: { x: 76, y: 35 }, timeout: 15_000 });
    await menu(ada, "Insert", "Comment");
    await ada.keyboard.type(commentText);
    await ada.getByRole("button", { name: "Comment", exact: true }).click({ timeout: 15_000 });
    await saved(ada, 20_000);
    // The entry is in the comment's More menu. Open the thread in the comment panel when it is not open already.
    const thread = ada.locator('[id^="PANEL-"], [id^="CELL-"]').filter({ hasText: commentText, visible: true }).first();
    if (!(await thread.isVisible({ timeout: 3_000 }).catch(() => false))) await menu(ada, "View", "Comments");
    await thread.getByText(commentText, { exact: true }).click({ timeout: 15_000 });
    await thread.getByRole("button", { name: "More options" }).first().click({ timeout: 15_000 });
    const commentBtn = ada.getByTestId("office-comment-use-as-evidence").filter({ visible: true });
    await commentBtn.click({ timeout: 15_000 });

    await saveCommunication("Office comment", commentText);
    const afterComment = await readProject();
    expect(afterComment.bindings).toHaveLength(3);
    const comment = afterComment.bindings.find((item) => item.communication?.anchor.kind === "comment")?.communication;
    if (!comment || comment.anchor.kind !== "comment") throw new Error("Expected a file comment.");
    expect(comment.resource.id).toBe(sheet.id);
    expect(comment.revision).toBeTruthy();
    expect(comment.anchor.quote).toEqual({ exact: commentText });
    await addToProject.getByRole("link", { name: "Open project" }).click();
    const communication = ada.locator(".psect");
    await expect(communication.getByRole("heading", { name: "Communication" })).toBeVisible();
    await expect(communication.getByRole("heading", { name: /Quoted passages/ })).toBeVisible();
    await expect(communication.getByRole("heading", { name: /Linked channels/ })).toBeVisible();
    for (const text of [chatQuote, mailPara2, commentText]) await expect(communication).toContainText(text);
    await expect(communication).not.toContainText(mailPara1);
    await expect(communication).not.toContainText(mailPara3);
    expect(await readProject()).not.toHaveProperty("decisionIds");

    const backToProject = async () => {
      await visit(ada, `#/projects/p/${project.id}?section=communication`);
      await expect(communication).toContainText(chatQuote, { timeout: 30_000 });
    };
    const excerpt = (text: string) => communication.getByRole("listitem").filter({ hasText: text });
    const original = (text: string) => excerpt(text).getByRole("link", { name: /View original/ });
    const addedBy = excerpt(chatQuote).locator(".pc-chip");
    await addedBy.locator(".pc-trigger").focus();
    await expect(addedBy.getByRole("dialog")).toBeInViewport();
    await ada.keyboard.press("Escape");
    for (const text of [chatQuote, mailPara2, commentText]) {
      await expect(excerpt(text).locator("blockquote")).toHaveText(text);
      await expect(original(text)).not.toHaveAttribute("href", /quote=/);
    }
    const projectRoute = ada.url();
    await excerpt(chatQuote).locator("blockquote").click();
    await expect(ada).toHaveURL(projectRoute);
    const viewport = ada.viewportSize()!;
    await ada.setViewportSize({ width: 390, height: 844 });
    const brief = communication.getByRole("button", { name: "Discussion briefing", exact: true });
    await expect(brief).toHaveAttribute("aria-expanded", "false");
    await expect(communication.locator(".pb-grid")).toBeHidden();
    await expect(original(commentText)).toBeInViewport();
    const channels = communication.getByRole("button", { name: "Linked channels" });
    await channels.click();
    await expect(communication.getByRole("button", { name: "Link chat" })).toBeVisible();
    await channels.click();
    await brief.click();
    await expect(communication.locator(".pb-grid")).toBeVisible();
    await expect(communication.locator(".pb-grid")).toContainText(chatQuote);
    await brief.click();
    await ada.setViewportSize(viewport);
    await expect(brief).toHaveAttribute("aria-expanded", "false");
    await expect(communication.locator(".pb-grid")).toBeHidden();
    await brief.press("Enter");
    await expect(communication.locator(".pb-grid")).toBeVisible();
    await expect(communication.locator(".pb-grid")).toContainText(chatQuote);
    await original(chatQuote).click();
    await expect(msgLocator).toBeInViewport();
    await backToProject();
    await original(mailPara2).click();
    await expect(ada.locator('mark[data-anchor-highlight="true"]')).toHaveText(mailPara2);
    await backToProject();
    await original(commentText).click();
    await expect(thread).toBeInViewport({ timeout: 30_000 });
    await backToProject();
    await excerpt(mailPara2).getByRole("button", { name: "Actions for Email paragraph" }).click();
    await expect(ada.getByRole("button", { name: /Unlink.*Email paragraph/ })).toBeVisible();
    await ada.keyboard.press("Escape");
    await expect(original(mailPara2)).toBeVisible();

    // Tools in ordinary files never solicit governance evidence.
    const docParagraph = `DocEvidence-${stamp}: Multi-year enterprise discounts above 10% require CFO countersignature.`;
    const doc = await call<{ id: string }>(ada, "office.document.create", {
      kind: "doc",
      name: `BP91 Policy Memo ${stamp}`,
      text: docParagraph,
    });
    createdFiles.push(doc.id);

    await visit(ada, `#/file/${doc.id}`);
    await saved(ada, 60_000);
    await verifyTools();
    const baseRecordText = `BaseEvidence-${stamp}: Acme Enterprise Q2 Renewal`;
    const baseFile = await call<{ id: string }>(ada, "office.document.create", {
      kind: "base",
      name: `BP91 Accounts ${stamp}`,
    });
    createdFiles.push(baseFile.id);
    await call(ada, "office.base.write", {
      id: baseFile.id,
      records: [{ values: { Name: baseRecordText } }],
    });

    await visit(ada, `#/file/${baseFile.id}`);
    await saved(ada, 60_000);
    await verifyTools();
  } finally {
    if (projectId)
      await call(ada, "projects.project.archive", { projectId, note: "Communication verified" }).catch(() => undefined);
    if (createdFiles.length) await remove(ada, ...createdFiles).catch(() => undefined);
    for (const binding of (
      await call<{ bindings?: { user: string; address: string }[] }>(hedy, "mail.admin.overview.get").catch(() => ({
        bindings: [],
      }))
    ).bindings ?? []) {
      await call(hedy, "mail.admin.binding.set", { ...binding, bound: false }).catch(() => undefined);
    }
    await setOrgSetting(hedy, "mail.native.mode", "off").catch(() => undefined);
    await closeAccounts(accounts);
  }
});

test("DEC-AT-109 (BP91): Meet transcript segments and minutes stay free of decision actions", async ({ page }) => {
  test.setTimeout(180_000);
  const server = await freshServer(
    `${CORE},files,drive,office,exchange,rtc,meet,recording,transcription,minutes,models,projects`,
    "off",
    {
      WORKSPACE_RECORDING_URL: "http://127.0.0.1:1/",
      WORKSPACE_RECORDING_SECRET: randomBytes(32).toString("hex"),
    },
  );
  const db = await openWorkspaceDatabase(server.databaseUrl ? "postgres" : "sqlite", {
    directory: server.data,
    url: server.databaseUrl,
  });

  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(server.link);
    await makeAdministrator(page);
    if (
      await page
        .getByRole("heading", { name: "Workspace starter pack" })
        .isVisible({ timeout: 5_000 })
        .catch(() => false)
    ) {
      await skipStarterPack(page);
    }
    await expect
      .poll(async () =>
        Boolean(
          (await (await page.request.get(`${server.origin}/workspace-api/session`)).json()).principal?.workspace?.id,
        ),
      )
      .toBe(true);

    const session = (await (await page.request.get(`${server.origin}/workspace-api/session`)).json()) as {
      modelsConfigured?: boolean;
      principal: { user: { id: string; name: string }; workspace: { id: string } };
    };
    // DEC-AT-109: ZERO AI models configured!
    expect(session.modelsConfigured).toBe(false);

    const workspaceId = session.principal.workspace.id;
    const userId = session.principal.user.id;

    const invoke = async <T>(id: string, data: object = {}): Promise<T> => {
      const res = await page.request.post(`${server.origin}/workspace-api/capabilities/${id}`, {
        data,
        headers: { origin: server.origin },
      });
      expect(res.ok(), `${id}: ${await res.text()}`).toBe(true);
      return (await res.json()) as T;
    };

    const stamp = Date.now();
    // Meeting collection is available only to a contributor on an active project.
    await invoke("projects.project.create", { title: `Quarterly pricing review ${stamp}` });
    // Seed a finished recording, a ready transcript, and ready minutes directly into the database (ZERO models needed).
    const audio = await readFile(new URL("./support/silent-microphone.ogg", import.meta.url));
    const callId = `bp91-call-${stamp}`;
    const { id: recordingId } = await finishedRecording(db, server.blobs, userId, workspaceId, {
      audio,
      durationMs: 120,
      occurrence: { meeting: `bp91-meeting-${stamp}`, call: callId },
    });

    const transcriptId = randomUUID();
    const segmentQuote = `TranscriptEvidence-${stamp}: We can hold 12% only if the customer pays annually up front.`;
    const uncitedQuote = `UncitedEvidence-${stamp}: Finance will send the updated invoice template Monday.`;
    await db.transcripts.add({
      id: transcriptId,
      workspace: workspaceId,
      owner: userId,
      call: callId,
      task: transcriptId,
      recordingRef: { workspace: workspaceId, type: "recording.recording", id: recordingId },
      sourceRevision: 3,
      state: "ready",
      language: "en",
      revision: 1,
      originalRevision: 1,
      latestRevision: 1,
      completedTracks: ["mic-1"],
      segments: [
        {
          segmentId: "mic-1:0",
          sourceTrack: "mic-1",
          startMs: 1010,
          endMs: 1060,
          speaker: { endpointId: "room-mic", confirmedUserId: userId },
          text: segmentQuote,
          language: "en",
        },
        {
          segmentId: "mic-1:1",
          sourceTrack: "mic-1",
          startMs: 1060,
          endMs: 1110,
          speaker: { endpointId: "room-mic" },
          text: uncitedQuote,
          language: "en",
        },
      ],
    });

    const summaryId = randomUUID();
    const minutesQuote = `MinutesEvidence-${stamp}: Cap enterprise renewal discount at 12% with annual prepayment.`;
    await db.minutes.add({
      id: summaryId,
      workspace: workspaceId,
      owner: userId,
      call: callId,
      task: summaryId,
      transcriptRef: { workspace: workspaceId, type: "transcription.transcript", id: transcriptId },
      sourceRevision: 1,
      state: "ready",
      revision: 1,
      structuredResult: [
        {
          kind: "decision",
          text: minutesQuote,
          evidence: [
            {
              transcriptRevision: 1,
              segmentId: "mic-1:0",
              startMs: 1010,
              endMs: 1060,
            },
          ],
        },
      ],
    });

    await page.goto("about:blank");
    await page.goto(`${server.origin}/#/file/${recordingId}`);

    async function expectNoDecisionActions() {
      await expect(page.locator('[data-testid*="use-as-evidence"]')).toHaveCount(0);
      await expect(page.locator('[data-testid^="minutes-propose-item-"]')).toHaveCount(0);
      await expect(page.getByTestId("decision-stance-bar")).toHaveCount(0);
    }
    await expect(page.getByRole("region", { name: "Meeting minutes" }).getByText(minutesQuote)).toBeVisible({
      timeout: 30_000,
    });
    await expectNoDecisionActions();
    await page.getByRole("tab", { name: "Transcript", exact: true }).click();
    await expect(page.locator('[data-segment-id="mic-1:0"]')).toBeVisible({ timeout: 30_000 });
    await expectNoDecisionActions();
  } finally {
    await db.close();
    await server.stop();
  }
});
