import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import type { TrackSource } from "@open-workspace/core/call";
import { meetingComposer } from "./composition.ts";
import { recorderObjects } from "./objects.ts";

const ffmpeg = process.env.WORKSPACE_FFMPEG ?? "ffmpeg";
const ffprobe = process.env.WORKSPACE_FFPROBE ?? "ffprobe";
const sender = process.env.WORKSPACE_TEST_CAMERA_FFMPEG ?? ffmpeg;
const encoders = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8" }).stdout ?? "";

for (const format of ["mp4", "webm"] as const)
  test(
    `the ${format} mix keeps VP8, H.264 and late audio on the meeting clock in both layouts (RTC-042)`,
    {
      skip:
        (!encoders.includes("libopenh264") || sender === ffmpeg) &&
        "Requires the managed recorder and an independent camera sender",
    },
    async (t) => {
      const folder = await mkdtemp(join(tmpdir(), "meeting-mix-"));
      t.after(() => rm(folder, { recursive: true, force: true }));
      const inspect = recorderObjects(ffprobe);
      const compose = meetingComposer(ffmpeg, inspect, t.signal);
      async function track(source: TrackSource, name: string, startMs: number, filter: string) {
        const kind = source === "microphone" ? "audio" : "video";
        const codec = kind === "audio" ? "libopus" : name.endsWith(".mkv") ? "libx264" : "libvpx";
        const sent = spawnSync(
          sender,
          ["-v", "error", "-f", "lavfi", "-i", filter, "-threads", "1", "-c", codec, name],
          { cwd: folder },
        );
        assert.equal(sent.status, 0, sent.stderr.toString());
        const output = await inspect(
          folder,
          name,
          kind === "audio" ? "audio/ogg" : codec === "libx264" ? "video/x-matroska" : "video/webm",
        );
        return {
          source,
          trackId: name,
          kind: kind as "audio" | "video",
          output,
          segments: [{ index: 0, state: "valid" as const, startMs, endMs: startMs + output.durationMs }],
        };
      }
      const screen = await track("screen", "slides.webm", 0, "color=blue:s=320x180:d=1");
      const camera = await track("camera", "camera.mkv", 400, "color=red:s=320x180:d=0.5");
      const guest = await track("camera", "guest.webm", 0, "color=green:s=320x180:d=1");
      const mic = await track("microphone", "voice.ogg", 250, "sine=duration=0.5");
      const other = await track("microphone", "guest.ogg", 500, "sine=frequency=880:duration=0.5");
      assert.equal((await inspect(folder, camera.output.name, camera.output.mediaType, true)).playable, false);
      const inputs = [mic, screen, guest, camera, other];
      const video = await compose(folder, inputs, 1000, "screen_hd", format);
      assert.equal(video?.name, "meeting." + format);
      assert.equal(video?.mediaType, "video/" + format);
      const probe = spawnSync(
        ffprobe,
        ["-v", "error", "-show_entries", "stream=codec_name,width,height", "-of", "json", video!.name],
        { cwd: folder, encoding: "utf8" },
      );
      assert.deepEqual(JSON.parse(probe.stdout).streams, [
        { codec_name: format === "webm" ? "vp8" : "h264", width: 1920, height: 1080 },
        { codec_name: "opus" },
      ]);
      const pixel = (time: number, x: number, y: number) => {
        const result = spawnSync(
          sender,
          [
            "-v",
            "error",
            "-ss",
            String(time),
            "-i",
            video!.name,
            "-frames:v",
            "1",
            "-vf",
            `crop=8:8:${x}:${y},scale=1:1`,
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
          ],
          { cwd: folder },
        );
        assert.equal(result.status, 0, result.stderr.toString());
        return [...result.stdout];
      };
      assert.ok(pixel(0.2, 640, 480)[2] > 180);
      assert.ok(pixel(0.2, 1720, 270)[1] > 80);
      assert.ok(pixel(0.2, 1720, 810)[0] < 30);
      assert.ok(pixel(0.7, 1720, 810)[0] > 180);
      const silent = await compose(folder, [format === "mp4" ? screen : camera], 1000, "standard", format);
      assert.equal(silent?.name, "meeting." + format);
      assert.equal(silent?.playable, true);
      assert.equal(await compose(folder, [mic], 1000, "standard", format), undefined);
      const mix = await compose(folder, [mic, other], 1000, "standard", format);
      assert.equal(mix?.name, "meeting.ogg");
      const pcm = spawnSync(sender, ["-v", "error", "-i", mix!.name, "-ar", "8000", "-ac", "1", "-f", "s16le", "-"], {
        cwd: folder,
      });
      assert.equal(pcm.status, 0);
      assert.ok(pcm.stdout.subarray(0, 2400).every((byte) => byte === 0));
      assert.ok(pcm.stdout.subarray(6000, 7200).some((byte) => byte > 10));
      const gallery = await compose(
        folder,
        [mic, guest, camera],
        1000,
        "standard",
        format === "mp4" ? undefined : format,
      );
      assert.equal(gallery?.name, "meeting." + format);
      assert.ok(gallery?.playable);
      assert.ok(pixel(0.7, 320, 360)[1] > 80);
      assert.ok(pixel(0.7, 960, 360)[0] > 180);
      assert.equal(
        await compose(folder, [mic, { ...camera, segments: [{ ...camera.segments[0], state: "interrupted" }] }], 1000),
        undefined,
      );
      assert.equal((await inspect(folder, camera.output.name, camera.output.mediaType)).sha256, camera.output.sha256);
    },
  );
