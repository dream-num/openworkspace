import { readFile } from "node:fs/promises";
import { test, expect } from "@playwright/test";
import { configureMinutes } from "../apps/api/src/minutes.testing.ts";
import { finishedRecording } from "../apps/api/src/transcription.testing.ts";
import { openWorkspaceDatabase } from "../platform/database/src/open.ts";
import { CORE, freshServer, makeAdministrator } from "./support/first-run.ts";
import { startModelStub } from "./support/model-stub.mjs";

test("a meeting organizer requests minutes, plays their original evidence and reopens the saved draft", async ({
  page,
}, info) => {
  test.setTimeout(Math.max(info.timeout, 90_000));
  const server = await freshServer(
    CORE + ",files,drive,office,exchange,rtc,meet,recording,transcription,minutes,models",
    "embedded",
  );
  const stub = await startModelStub();
  const db = await openWorkspaceDatabase(server.databaseUrl ? "postgres" : "sqlite", {
    directory: server.data,
    url: server.databaseUrl,
  });
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect
      .poll(async () =>
        Boolean(
          (await (await page.request.get(server.origin + "/workspace-api/session")).json()).principal?.workspace?.id,
        ),
      )
      .toBe(true);
    const { principal } = await (await page.request.get(server.origin + "/workspace-api/session")).json();
    const { id } = await finishedRecording(db, server.blobs, principal.user.id, principal.workspace.id);
    const capture = await db.recordings.get(principal.workspace.id, id);
    expect(capture).toBeTruthy();
    await db.recordings.atomically((store) =>
      store.put(
        {
          ...capture!,
          revision: capture!.revision + 1,
          startedAt: Date.parse("2026-03-08T07:30:00Z"),
          originTimeZone: "America/Los_Angeles",
        },
        capture!.revision,
      ),
    );
    await configureMinutes(async (name, data) => {
      const result = await page.request.post(server.origin + "/workspace-api/capabilities/" + name, {
        data,
        headers: { origin: server.origin },
      });
      return { body: await result.json(), status: result.status() };
    }, stub);
    const fixture = `http://127.0.0.1:${stub.port}/stub/`;
    const speech = "Bring the report tomorrow.",
      commitment = "I will send the revised budget.";
    expect(
      (
        await page.request.post(fixture + "script", {
          data: {
            model: "whisper-1",
            responses: [
              {
                transcript: {
                  text: speech + " " + commitment,
                  language: "en",
                  duration: 0.12,
                  segments: [
                    { type: "transcript.text.segment", id: "a", start: 0.01, end: 0.08, speaker: "A", text: speech },
                    { type: "transcript.text.segment", id: "b", start: 0.08, end: 0.1, speaker: "B", text: commitment },
                    {
                      type: "transcript.text.segment",
                      id: "c",
                      start: 0.1,
                      end: 0.12,
                      speaker: "unknown",
                      text: "",
                      marks: ["inaudible"],
                    },
                  ],
                },
              },
            ],
          },
        })
      ).ok(),
    ).toBeTruthy();
    const overview = "The report is due tomorrow. A volunteer will bring it to the meeting.";
    const notes = {
      items: [
        { kind: "overview", text: overview, segments: ["mic-1:0"], due: null },
        ...Array.from({ length: 32 }, (_, index) => ({
          kind: "topic",
          text: `Report section ${index + 1}`,
          segments: ["mic-1:0"],
          due: null,
        })),
        {
          kind: "action",
          text: "Bring the report",
          segments: ["mic-1:0"],
          due: { phrase: "tomorrow", segmentId: "mic-1:0" },
        },
      ],
    };
    expect(
      (
        await page.request.post(fixture + "script", {
          data: { model: "gpt-4.1", responses: [{ text: JSON.stringify(notes) }] },
        })
      ).ok(),
    ).toBeTruthy();
    const generations = async () =>
      ((await (await page.request.get(fixture + "requests")).json()) as { path: string }[]).filter(
        (entry) => entry.path === "/v1/chat/completions",
      ).length;
    await page.goto("about:blank");
    await page.goto(server.origin + "/#/file/" + id);
    await page.getByRole("button", { name: "Generate transcript" }).click();
    const notesTab = page.getByRole("tab", { name: "Meeting minutes" });
    const transcriptTab = page.getByRole("tab", { name: "Transcript" });
    await notesTab.click();
    const panel = page.getByRole("region", { name: "Meeting minutes" });
    const generate = panel.getByRole("button", { name: "Generate meeting minutes" });
    await expect(generate).toBeVisible();
    expect(await generations()).toBe(0);
    await generate.click();
    await expect(panel.getByText("Meeting minutes ready")).toBeVisible();
    await expect(panel.getByText("Bring the report", { exact: true })).toBeVisible();
    await expect(panel.getByText(overview, { exact: true })).toBeVisible();
    const discussion = panel.locator("summary").filter({ hasText: "Discussion (32)" });
    await expect(panel.getByText("Report section 32", { exact: true })).toBeHidden();
    const shortcuts = panel.getByRole("navigation");
    await shortcuts.getByRole("button", { name: "Action items (1)" }).click();
    await expect(panel.getByRole("heading", { name: "Action items" })).toBeFocused();
    await shortcuts.getByRole("button", { name: "Discussion (32)" }).click();
    await expect(discussion).toBeFocused();
    const reader = page.getByRole("tabpanel", { name: "Meeting minutes" });
    const player = page.getByLabel("Play the recording");
    const position = (await player.boundingBox())!.y;
    await panel.getByText("Report section 32", { exact: true }).scrollIntoViewIfNeeded();
    const scroll = await reader.evaluate((element) => element.scrollTop);
    expect(scroll).toBeGreaterThan(0);
    expect((await player.boundingBox())!.y).toBeCloseTo(position);
    await transcriptTab.click();
    const search = page.getByRole("searchbox");
    await search.fill("report");
    await notesTab.click();
    await expect.poll(() => reader.evaluate((element) => element.scrollTop)).toBe(scroll);
    await discussion.click();
    await panel.locator(".mr-overview").getByRole("button", { name: "0:01", exact: true }).click();
    await expect
      .poll(() => page.getByLabel("Play the recording").evaluate((element: HTMLMediaElement) => element.currentTime))
      .toBeGreaterThanOrEqual(0.009);
    const uncited = panel
      .locator("details")
      .filter({ has: page.getByText("Uncited transcript passages (1)", { exact: true }) });
    await expect(uncited).toBeVisible();
    await expect(panel.getByText(commitment, { exact: true })).toBeHidden();
    await uncited.locator("summary").focus();
    await page.keyboard.press("Enter");
    await expect(uncited.getByRole("listitem")).toHaveCount(1);
    await expect(uncited.getByText(commitment, { exact: true })).toHaveAttribute("lang", "en");
    await expect(uncited.getByText("Confirmed speaker")).toHaveCount(0);
    const seek = page.evaluate(
      () =>
        new Promise<number>((resolve) =>
          document.addEventListener("seeking", (event) => resolve((event.target as HTMLMediaElement).currentTime), {
            once: true,
            capture: true,
          }),
        ),
    );
    await uncited.getByRole("button", { name: "0:01", exact: true }).click();
    expect(await seek).toBeCloseTo(0.08, 2);
    await expect(page.getByLabel("Play the recording")).toHaveAttribute(
      "src",
      new RegExp(id + "/objects/microphone\\.ogg$"),
    );
    await test.info().attach("uncited-meeting-passage", { body: await panel.screenshot(), contentType: "image/png" });
    await page.reload();
    await expect(panel.getByText("Bring the report", { exact: true })).toBeVisible();
    await expect(panel.getByText(commitment, { exact: true })).toBeHidden();
    expect(await generations()).toBe(1);
    await expect(panel.getByText("Owner to be confirmed.")).toBeVisible();
    await expect(panel.getByText("Due date to be confirmed.")).toBeHidden();
    await expect(panel.getByText(/Deadline in the transcript: .*tomorrow/)).toBeVisible();
    await expect(panel.getByText("2026-03-08")).toBeVisible();
    await panel.getByRole("button", { name: "Choose an owner" }).click();
    await panel.getByRole("button", { name: "Use suggested date" }).click();
    await expect(panel.getByLabel("Due date", { exact: true })).toHaveValue("2026-03-08");
    await panel.getByRole("combobox", { name: "Choose an owner" }).fill(principal.user.name);
    await panel.getByRole("option").filter({ hasText: principal.user.name }).click();
    const revision = "Reviewed at the meeting: [link](https://example.invalid) <img>.";
    await panel.getByLabel("Point text").fill(revision);
    await transcriptTab.click();
    await search.fill("report");
    await notesTab.click();
    await expect(panel.getByLabel("Point text")).toHaveValue(revision);
    await transcriptTab.click();
    await expect(search).toHaveValue("report");
    await notesTab.click();
    await panel.getByRole("button", { name: "Save changes" }).click();
    await expect(panel.getByText(revision, { exact: true })).toBeVisible();
    await expect(panel.getByText("Edited", { exact: true })).toBeVisible();
    const delivered = page.waitForEvent("download");
    await panel.getByRole("button", { name: "More options" }).click();
    await page.getByRole("menuitem", { name: "Download Markdown" }).click();
    const download = await delivered;
    expect(download.suggestedFilename()).toBe("meeting-minutes.md");
    const path = await download.path();
    expect(path).toBeTruthy();
    const markdown = await readFile(path!, "utf8");
    expect(markdown).toContain("Reviewed at the meeting");
    expect(markdown).toContain("## Next steps");
    expect(markdown).toContain("Confirmed owner:");
    expect(markdown).toContain("Confirmed due date:");
    expect(markdown).not.toContain("[link](https:");
    expect(markdown).not.toContain("<img>");
    expect(markdown).toContain("0:01.010–0:01.080");
    await page.reload();
    await expect(panel.getByText(revision, { exact: true })).toBeVisible();
    expect(await generations()).toBe(1);
    const bounds = (await panel.boundingBox())!;
    const mediaBox = (await player.boundingBox())!;
    expect(bounds.x).toBeGreaterThanOrEqual(mediaBox.x + mediaBox.width);
    expect(bounds.width).toBeGreaterThan(350);
    const image = test.info().outputPath("meeting-minutes-desktop.png");
    await page.screenshot({ path: image });
    await test.info().attach("meeting-minutes-desktop", { path: image, contentType: "image/png" });
    const original = page.url();
    await panel.getByRole("button", { name: "Edit in Docs" }).click();
    await page.waitForURL((url) => url.href !== original && url.hash.startsWith("#/file/"), { timeout: 30_000 });
    const openDoc = panel.getByRole("link", { name: "Open minutes document" });
    const link = new URL(page.url()).hash;
    expect(link).toMatch(/^#\/file\/[a-f0-9-]+$/);
    const file = link.split("/").at(-1)!;
    expect((await db.files.catalog(principal.workspace.id, [file])).find((entry) => entry.id === file)?.kind).toBe(
      "smartdoc",
    );
    const opened = await page.request.post(server.origin + "/workspace-api/capabilities/office.doc.read", {
      data: { id: file },
      headers: { origin: server.origin },
    });
    expect(opened.ok()).toBeTruthy();
    const text = await opened.json();
    expect(text).toContain("## Next steps");
    expect(text).toContain(revision);
    await expect(page).toHaveTitle(/Meeting minutes/);
    await expect(page.locator("canvas:visible").first()).toBeVisible({ timeout: 60_000 });
    const smartDoc = test.info().outputPath("private-minutes-smart-doc.png");
    await page.screenshot({ path: smartDoc });
    await test.info().attach("private-minutes-smart-doc", { path: smartDoc, contentType: "image/png" });
    await page.goBack();
    await expect(openDoc).toHaveAttribute("href", link);
    const share = page.getByRole("button", { name: "Share", exact: true });
    await expect(panel.getByRole("button", { name: "Share", exact: true })).toHaveCount(0);
    await expect(share).toBeVisible();
    const location = await share.boundingBox();
    await page.getByRole("tab", { name: "Chat and files", exact: true }).click();
    await expect(share).toBeVisible();
    expect(await share.boundingBox()).toEqual(location);
    await transcriptTab.click();
    await expect(share).toBeVisible();
    expect(await share.boundingBox()).toEqual(location);
    await share.click();
    const sharing = page.getByRole("dialog", { name: "Share meeting content" });
    const scope = sharing.getByRole("combobox", { name: "Viewing access" });
    await expect(scope).toHaveValue("replay");
    await scope.selectOption("minutes");
    await expect(scope).toHaveValue("minutes");
    await page.keyboard.press("Escape");
    await expect(sharing).toHaveCount(0);
    await notesTab.click();
    await openDoc.click();
    await expect(page).toHaveURL(server.origin + "/" + link);
    await page.goBack();
    await expect(openDoc).toHaveAttribute("href", link);
    expect(await generations()).toBe(1);
    await transcriptTab.click();
    const transcript = page.getByRole("region", { name: "Transcript" });
    await transcript
      .getByRole("listitem")
      .filter({ hasText: speech })
      .getByRole("button", { name: "Correct passage" })
      .click();
    await transcript.getByLabel("Passage text").fill("Bring the attendance report.");
    await transcript.getByRole("combobox", { name: "Choose speaker" }).fill(principal.user.name);
    await transcript.getByRole("option").filter({ hasText: principal.user.name }).click();
    await transcript.getByRole("button", { name: "Save changes" }).click();
    await expect(transcript.getByText("Bring the attendance report.", { exact: true })).toBeVisible();
    await expect(transcript.getByText("Confirmed speaker")).toContainText(principal.user.name);
    await expect(transcript.getByText(/room-mic/)).toHaveCount(0);
    await notesTab.click();
    await expect(generate).toBeVisible();
    expect(await generations()).toBe(1);
    await transcriptTab.click();
    await transcript.getByRole("button", { name: "Previous revision" }).click();
    await expect(transcript.getByText(speech, { exact: true })).toBeVisible();
    await expect(transcript.getByText("Original transcript")).toBeVisible();
    await expect(transcript.getByRole("button", { name: "Correct passage" })).toHaveCount(0);
    await notesTab.click();
    await expect(panel.getByText(revision, { exact: true })).toBeVisible();
    await expect(openDoc).toHaveAttribute("href", link!);
    await transcriptTab.click();
    await transcript.getByRole("button", { name: "Next revision" }).click();
    await expect(transcript.getByText("Bring the attendance report.")).toBeVisible();
    await notesTab.click();
    await expect(generate).toBeVisible();
    expect(
      (
        await page.request.post(fixture + "script", {
          data: {
            model: "gpt-4.1",
            responses: [
              {
                text: JSON.stringify({
                  items: [
                    {
                      kind: "topic",
                      text: "What changed in attendance\n\nBring the attendance report.",
                      segments: ["mic-1:0"],
                      due: null,
                    },
                    { kind: "action", text: "Send the revised budget", segments: ["mic-1:1"], due: null },
                  ],
                }),
              },
            ],
          },
        })
      ).ok(),
    ).toBeTruthy();
    await generate.click();
    await expect(panel.locator("summary").filter({ hasText: "Discussion (1)" })).toHaveCount(0);
    await expect(panel.getByRole("heading", { name: "What changed in attendance" })).toBeVisible();
    await expect(panel.getByText("Bring the attendance report.", { exact: true })).toBeVisible();
    await expect(panel.getByText("Send the revised budget", { exact: true })).toBeVisible();
    await expect(panel.getByText(/^Uncited transcript passages/)).toHaveCount(0);
    await expect(openDoc).toHaveCount(0);
    expect(await generations()).toBe(2);
    await transcriptTab.click();
    await transcript.getByRole("button", { name: "Previous revision" }).click();
    await notesTab.click();
    await expect(panel.getByText(revision, { exact: true })).toBeVisible();
    await expect(openDoc).toHaveAttribute("href", link!);
    await expect(uncited).toBeVisible();
    await expect(panel.getByText("Send the revised budget", { exact: true })).toHaveCount(0);
    await panel.locator(".mr-minutes-list").getByRole("button", { name: "0:01", exact: true }).click();
    await expect
      .poll(() => page.getByLabel("Play the recording").evaluate((e: HTMLMediaElement) => e.currentTime))
      .toBeGreaterThanOrEqual(0.009);
    await test
      .info()
      .attach("proofread-original-and-cited-minutes", { body: await page.screenshot(), contentType: "image/png" });
    await transcriptTab.click();
    await transcript.getByRole("button", { name: "Next revision" }).click();
    await transcript
      .getByRole("listitem")
      .filter({ hasText: commitment })
      .getByRole("button", { name: "Correct passage" })
      .click();
    await transcript.getByRole("combobox", { name: "Choose speaker" }).fill(principal.user.name);
    await transcript.getByRole("option").filter({ hasText: principal.user.name }).click();
    await transcript.getByRole("button", { name: "Save changes" }).click();
    const attributed = transcript.getByRole("listitem").filter({ hasText: commitment });
    await expect(attributed.getByText("Confirmed speaker")).toContainText(principal.user.name);
    expect(
      (
        await page.request.post(fixture + "script", {
          data: {
            model: "gpt-4.1",
            responses: [
              {
                text: JSON.stringify({
                  items: [
                    {
                      kind: "topic",
                      text: "Attendance report",
                      segments: ["mic-1:0"],
                      due: null,
                    },
                  ],
                }),
              },
            ],
          },
        })
      ).ok(),
    ).toBeTruthy();
    await notesTab.click();
    await generate.click();
    await uncited.locator("summary").click();
    await expect(uncited.getByText(commitment, { exact: true })).toBeVisible();
    await expect(uncited.getByText("Confirmed speaker")).toContainText(principal.user.name);
    await expect(uncited.getByText(/room-mic/)).toHaveCount(0);
    expect(await generations()).toBe(3);
    await test.info().attach("confirmed-uncited-speaker", { body: await panel.screenshot(), contentType: "image/png" });
  } finally {
    await db.close();
    await stub.close();
    await server.stop();
  }
});
