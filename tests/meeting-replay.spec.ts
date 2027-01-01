import { createHash, randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import type { TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { expect, test } from "@playwright/test";
import { finishedRecording } from "../apps/api/src/transcription.testing.ts";
import { openWorkspaceDatabase } from "../platform/database/src/open.ts";
import { CORE, freshServer, makeAdministrator } from "./support/first-run.ts";

test("the recording and transcript follow each other through video, microphone and a cut in the presentation", async ({
  page,
}, info) => {
  await page.setViewportSize({ width: 1280, height: 1000 });
  const server = await freshServer(CORE + ",files,drive,rtc,meet,recording,transcription,models");
  const db = await openWorkspaceDatabase(server.databaseUrl ? "postgres" : "sqlite", {
    directory: server.data,
    url: server.databaseUrl,
  });
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await expect.poll(() => db.accounts.hasAdministratorSignIn()).toBe(true);
    await expect
      .poll(async () =>
        Boolean(
          (await (await page.request.get(server.origin + "/workspace-api/session")).json()).principal?.workspace?.id,
        ),
      )
      .toBe(true);
    const { principal } = await (await page.request.get(server.origin + "/workspace-api/session")).json();
    const workspace: string = principal.workspace.id,
      owner: string = principal.user.id;
    const audio = await readFile(new URL("./support/weekly-report-meeting.ogg", import.meta.url));
    // Eight seconds of still presentation in a seekable VP8 WebM, like the objects delivered by the native recorder.
    const video = await readFile(new URL("./support/meeting-replay-screen.webm", import.meta.url));
    const { id } = await finishedRecording(db, server.blobs, owner, workspace, { audio, durationMs: 8210 });
    const saved = (await db.recordings.get(workspace, id))!;
    const key = randomUUID(),
      digest = createHash("sha256").update(video).digest("hex");
    const writer = await server.blobs.area("recording").begin(key);
    await writer.write([video], { final: true });
    await writer.commit({ size: video.length, sha256: digest });
    const part = (index: number, startMs: number, endMs: number, object?: string) => ({
      index,
      startMs,
      endMs,
      state: "valid" as const,
      object,
    });
    const mic = { ...saved.tracks[0], offsetMs: 11000, endMs: 19210, segments: [part(0, 11000, 19210)] };
    const early = {
      ...mic,
      id: "mic-earlier",
      endpoint: "presenter",
      object: "intro.ogg",
      offsetMs: 1200,
      endMs: 9410,
      segments: [part(0, 1200, 9410, "intro.ogg")],
    };
    const guest = {
      ...mic,
      id: "guest-mic",
      endpoint: "guest",
      object: "guest.ogg",
      offsetMs: 12000,
      endMs: 20210,
      segments: [part(0, 12000, 20210, "guest.ogg")],
    };
    const screen = {
      ...mic,
      id: "screen",
      source: "screen" as const,
      kind: "video" as const,
      object: "slides.webm",
      offsetMs: 2000,
      endMs: 16000,
      segments: [part(0, 2000, 6000), part(1, 12000, 16000)],
      gaps: [{ startMs: 6000, endMs: 12000 }],
    };
    const camera = {
      ...screen,
      id: "camera",
      source: "camera" as const,
      object: "camera.webm",
      offsetMs: 11500,
      endMs: 19500,
      segments: [part(0, 11500, 19500)],
      gaps: [],
    };
    const recording = {
      ...saved,
      revision: saved.revision + 1,
      mode: "tracks" as const,
      title: "Release schedule review",
      durationMs: 20210,
      tracks: [screen, camera, mic, early, guest],
      objects: [screen, camera].map((track) => ({
        key,
        track: track.id,
        name: track.object,
        mediaType: "video/webm",
        size: video.length,
        durationMs: 8000,
        sha256: digest,
      })),
    };
    expect(
      await db.recordings.atomically((store) =>
        store.put(
          {
            ...recording,
            objects: [
              ...recording.objects,
              saved.objects[0],
              ...[early, guest].map((track) => ({ ...saved.objects[0], track: track.id, name: track.object })),
            ],
          },
          saved.revision,
        ),
      ),
    ).toBe(true);
    const p = (
      track: typeof mic | typeof guest,
      startMs: number,
      endMs: number,
      text: string,
      sourceSegment?: number,
    ): TranscriptSegment => ({
      segmentId: track.id + ":" + startMs,
      startMs,
      endMs,
      text,
      sourceTrack: track.id,
      sourceSegment,
      speaker: { endpointId: track.endpoint },
      language: "en",
    });
    const first = p(early, 2600, 3600, "The design review is ready.", 0),
      gap = p(early, 8000, 8650, "We need a reviewer for the draft.", 0);
    const date = p(mic, 12200, 13500, "Keep the revised launch date."),
      reply = p(guest, 12350, 12800, "I can send the update.", 0);
    const later = Array.from({ length: 8 }, (_, i) =>
      p(mic, 15800 + i * 410, 16100 + i * 410, "Review item " + (i + 1) + "."),
    );
    expect(
      await db.transcripts.add({
        workspace,
        owner,
        id: "review-transcript",
        task: "review-transcript",
        call: recording.call,
        recordingRef: { workspace, type: "recording.recording", id },
        sourceRevision: recording.revision,
        state: "ready",
        language: "en",
        revision: 1,
        originalRevision: 1,
        completedTracks: [mic.id, early.id, guest.id],
        segments: [first, gap, date, reply, ...later],
      }),
    ).toBe(true);

    await page.goto("about:blank");
    await page.goto(server.origin + "/#/file/" + id);
    const panel = page.getByRole("region", { name: "Transcript" });
    await expect(panel.getByText(date.text, { exact: true })).toBeVisible();
    await expect(page.getByRole("combobox", { name: "Recording track" })).toHaveCount(0);
    await expect(panel.getByRole("button", { name: "Listen to original microphone" })).toHaveCount(0);
    const media = page.getByRole("button", { name: "Play the recording" });
    const range = page.getByRole("slider", { name: /Meeting time/ });
    const row = (text: string) => panel.getByRole("listitem").filter({ hasText: text });
    async function seek(ms: number) {
      await range.evaluate((el: HTMLInputElement, value) => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(el, String(value));
        el.dispatchEvent(new Event("input", { bubbles: true }));
      }, ms);
      await expect(range).toHaveValue(String(ms));
    }
    await seek(12550);
    await expect(row(date.text)).toHaveAttribute("data-current", "true");
    await expect(row(reply.text)).toHaveAttribute("data-current", "true");
    await expect(panel.getByText("2 simultaneous passages")).toBeVisible();
    await expect(page.locator(".mr-scenes video:visible")).toHaveCount(2);
    await expect(page.locator(".mr-people")).toHaveCount(0);
    await row(date.text).getByRole("button", { name: date.text }).click();
    await expect(media).toHaveAttribute("aria-pressed", "true");
    await expect
      .poll(() =>
        page
          .locator(".mr-scenes audio")
          .evaluateAll((elements: HTMLMediaElement[]) => elements.filter((e) => !e.paused && e.readyState >= 2).length),
      )
      .toBe(2);
    await page.screenshot({ path: info.outputPath("presentation-and-transcript.png") });
    await media.click();
    await seek(8000);
    await expect(page.locator(".mr-scenes video:visible")).toHaveCount(0);
    await expect(page.locator(".mr-person[data-active] .mr-person-name")).toHaveText(early.user.name);
    await expect(row(gap.text)).toHaveAttribute("aria-current", "time");
    await seek(10100);
    await expect(panel.getByText("No transcript passage at the playhead")).toBeVisible();
    await row(gap.text).getByRole("button", { name: gap.text }).click();
    await expect.poll(() => range.evaluate((el: HTMLInputElement) => el.valueAsNumber)).toBeLessThan(9000);
    await expect
      .poll(() =>
        page
          .locator(".mr-scenes audio")
          .evaluateAll((elements: HTMLMediaElement[]) => elements.some((e) => !e.paused && e.currentTime >= 6.79)),
      )
      .toBe(true);
    await media.click();
    const follow = panel.getByRole("checkbox", { name: "Follow playback" }),
      list = panel.getByRole("list");
    await list.hover();
    await page.mouse.wheel(0, 600);
    await expect(follow).not.toBeChecked();
    await seek(18000);
    const top = await list.evaluate((el) => el.scrollTop);
    await seek(12900);
    await expect(row(date.text)).toHaveAttribute("aria-current", "time");
    expect(await list.evaluate((el) => el.scrollTop)).toBe(top);
    await panel.getByRole("button", { name: "Back to current speaker" }).click();
    await expect(follow).toBeChecked();
    await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBeLessThan(top);
  } finally {
    await db.close();
    await server.stop();
  }
});
