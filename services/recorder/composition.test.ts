import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import type { TrackSource } from "@open-workspace/core/call";
import type { RecorderTrackResult } from "@open-workspace/core/recorder-service";
import { meetingComposer } from "./composition.ts";
import { meetingLayout } from "./layout.ts";
import { recorderObjects } from "./objects.ts";

const ffmpeg = process.env.WORKSPACE_FFMPEG ?? "ffmpeg";
const ffprobe = process.env.WORKSPACE_FFPROBE ?? "ffprobe";
const sender = process.env.WORKSPACE_TEST_CAMERA_FFMPEG ?? ffmpeg;
const encoders = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8" }).stdout ?? "";

test(
  "a missing camera and a cut microphone keep the surviving audio on the presentation clock (RAT-20)",
  { skip: !encoders.includes("libvpx") && "Requires FFmpeg with VP8" },
  async (t) => {
    const folder = await mkdtemp(join(tmpdir(), "meeting-cut-"));
    t.after(() => rm(folder, { recursive: true, force: true }));
    const inspect = recorderObjects(ffprobe);
    const compose = meetingComposer(ffmpeg, inspect, t.signal);
    async function clip(name: string, filter: string, video = false) {
      const made = spawnSync(
        sender,
        ["-v", "error", "-f", "lavfi", "-i", filter, "-threads", "1", "-c", video ? "libvpx" : "libopus", name],
        { cwd: folder },
      );
      assert.equal(made.status, 0, made.stderr.toString());
      return inspect(folder, name, video ? "video/webm" : "audio/ogg");
    }
    const slides = await clip("slides.webm", "color=blue:s=320x180:d=1", true);
    const before = await clip("before.ogg", "sine=frequency=440:duration=0.25");
    const after = await clip("after.ogg", "sine=frequency=880:duration=0.25");
    const other = await clip("other.ogg", "sine=frequency=660:duration=0.1");
    type Input = RecorderTrackResult & { source: TrackSource };
    const voice: Input = {
      trackId: "voice",
      source: "microphone",
      kind: "audio",
      segments: [
        { index: 0, state: "interrupted", startMs: 0, endMs: before.durationMs, object: before },
        { index: 1, state: "invalid", startMs: before.durationMs, endMs: 700 },
        { index: 2, state: "valid", startMs: 700, endMs: 700 + after.durationMs, object: after },
      ],
    };
    const screen: Input = {
      trackId: "slides",
      source: "screen",
      kind: "video",
      output: slides,
      segments: [{ index: 0, state: "valid", startMs: 0, endMs: 1000 }],
    };
    const missing: Input = { trackId: "camera", source: "camera", kind: "video", segments: [] };
    const guest: Input = {
      trackId: "guest",
      source: "microphone",
      kind: "audio",
      output: other,
      segments: [{ index: 0, state: "valid", startMs: 300, endMs: 300 + other.durationMs }],
    };
    assert.equal(await compose(folder, [missing], 1000), undefined);
    for (const video of [false, true]) {
      const inputs = video ? [screen, voice, guest, missing] : [voice, guest];
      const result = await compose(folder, inputs, 1000, "standard", "webm");
      assert.equal(result?.name, video ? "meeting.webm" : "meeting.ogg");
      const pcm = spawnSync(
        sender,
        ["-v", "error", "-i", result!.name, "-ar", "8000", "-ac", "1", "-f", "s16le", "-"],
        {
          cwd: folder,
        },
      );
      assert.equal(pcm.status, 0);
      const sound = (ms: number) => pcm.stdout.subarray(ms * 16, (ms + 80) * 16).some((byte) => byte > 10);
      assert.equal(sound(80), true);
      assert.equal(sound(310), true);
      assert.equal(sound(450), false);
      assert.equal(sound(800), true);
    }
  },
);

test(
  "a camera resolution change preserves the gallery before and after a presentation",
  { skip: !encoders.includes("libvpx") && "Requires FFmpeg with VP8" },
  async (t) => {
    const folder = await mkdtemp(join(tmpdir(), "meeting-layout-"));
    t.after(() => rm(folder, { recursive: true, force: true }));
    const inspect = recorderObjects(ffprobe);
    const compose = meetingComposer(ffmpeg, inspect, t.signal);
    function render(...args: string[]) {
      const made = spawnSync(sender, ["-v", "error", ...args], { cwd: folder });
      assert.equal(made.status, 0, made.stderr.toString());
    }
    function color(name: string, value: string, width: number, duration: number) {
      render(
        "-f",
        "lavfi",
        "-i",
        `color=${value}:s=${width}x${(width * 9) / 16}:d=${duration}`,
        "-threads",
        "1",
        "-c:v",
        "libvpx",
        name,
      );
    }
    async function video(source: "camera" | "screen", name: string, startMs: number) {
      const output = await inspect(folder, name, "video/webm");
      return {
        trackId: name,
        kind: "video" as const,
        source,
        output,
        segments: [{ index: 0, state: "valid" as const, startMs, endMs: startMs + output.durationMs }],
      };
    }
    color("small.webm", "red", 160, 1.2);
    color("large.webm", "red", 320, 1.8);
    await writeFile(join(folder, "sizes.txt"), "file small.webm\nfile large.webm\n");
    render("-f", "concat", "-i", "sizes.txt", "-c", "copy", "red.webm");
    color("lime.webm", "lime", 320, 3);
    color("blue.webm", "blue", 320, 1);
    const a = await video("camera", "red.webm", 0);
    const b = await video("camera", "lime.webm", 0);
    const screen = await video("screen", "blue.webm", 1000);
    const result = await compose(folder, [a, screen, b], 3000, "standard", "webm");
    assert.equal(result?.name, "meeting.webm");
    const pixels = spawnSync(
      sender,
      ["-v", "error", "-i", result!.name, "-vf", "fps=1,scale=64:36", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"],
      { cwd: folder },
    );
    assert.equal(pixels.status, 0, pixels.stderr.toString());
    const colorAt = (second: number, x: number, y: number) => {
      const offset = ((second * 36 + y) * 64 + x) * 3;
      return [...pixels.stdout.subarray(offset, offset + 3)].map((channel) => channel > 180);
    };
    for (const second of [0, 2]) {
      assert.deepEqual(colorAt(second, 16, 18), [true, false, false]);
      assert.deepEqual(colorAt(second, 57, 32), [false, true, false]);
    }
    assert.deepEqual(colorAt(1, 16, 18), [false, false, true]);
    assert.deepEqual(colorAt(1, 56, 13), [true, false, false]);
    assert.deepEqual(colorAt(1, 56, 23), [false, true, false]);
  },
);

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
      assert.ok(pixel(0.2, 1720, 400)[1] > 80);
      assert.ok(pixel(0.2, 1720, 680)[0] < 30);
      assert.ok(pixel(0.7, 1720, 400)[1] > 80);
      assert.ok(pixel(0.7, 1720, 680)[0] > 180);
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
      assert.ok(pixel(0.7, 1140, 640)[0] > 180);
      assert.equal(
        await compose(folder, [mic, { ...camera, segments: [{ ...camera.segments[0], state: "interrupted" }] }], 1000),
        undefined,
      );
      assert.equal((await inspect(folder, camera.output.name, camera.output.mediaType)).sha256, camera.output.sha256);
    },
  );

test("presentation and camera rows have matching outer edges at both resolutions", () => {
  const slide = { trackId: "slide", source: "screen" as const, startMs: 3000, endMs: 6000 };
  const cameras = ["a", "b", "c"].map((trackId, i) => ({
    trackId,
    source: "camera" as const,
    startMs: i * 150,
    endMs: 9000 - i * 100,
  }));
  for (const quality of ["standard", "high", "screen_hd"] as const) {
    const { frame, placements } = meetingLayout([slide, ...cameras], quality);
    assert.equal(placements.length, 10);
    const [main, first, second, last] = placements.filter((v) => v.startMs === 3000);
    assert.equal(main.top, first.top);
    assert.equal(main.top + main.height, last.top + last.height);
    const gap = first.left - main.left - main.width;
    assert.equal(second.top - first.top - first.height, gap);
    assert.equal(last.top - second.top - second.height, gap);
    assert.equal(frame.width - last.left - last.width, main.left);
    const gallery = placements.filter((v) => v.startMs === 6000);
    assert.equal(gallery.length, 3);
    assert.equal(first.width, frame.width / 4);
    assert.equal(gallery[0].top, gallery[1].top);
    assert.equal(gallery[2].top, gallery[0].top + gallery[0].height + gap);
    assert.ok(Math.abs(gallery[2].left * 2 + gallery[2].width - frame.width) <= 2);
    assert.ok(gallery.every((v) => v.width > first.width));
    assert.equal(gallery.at(-1)!.endMs, 8800);
  }
});

test("two cameras use the desktop inset and a third moves the meeting to a centred second row", () => {
  const video = ["a", "b", "c"].map((trackId, i) => ({
    trackId,
    source: "camera" as const,
    startMs: i === 2 ? 2000 : 0,
    endMs: 4000,
  }));
  for (const quality of ["standard", "high"] as const) {
    const { frame, placements } = meetingLayout(video, quality);
    const scale = frame.width / 1280;
    const [main, inset, first, second, third] = placements;
    assert.equal(main.width, frame.width);
    assert.equal(inset.endMs, 2000);
    assert.ok(Math.abs(inset.width - 234 * scale) < 2);
    assert.equal(inset.height, 132 * scale);
    assert.equal(inset.left + inset.width, frame.width - 12 * scale);
    assert.equal(inset.top + inset.height, frame.height - 12 * scale);
    assert.equal(first.height, 356 * scale);
    assert.equal(second.left - first.left - first.width, 8 * scale);
    assert.equal(third.top, 364 * scale);
  }
});

test("laptop screens use their natural height and ultrawide screens move the cameras below", () => {
  const presentation = { trackId: "display", source: "screen" as const, startMs: 0, endMs: 3000 };
  const cameras = ["one", "two", "three"].map((trackId) => ({
    trackId,
    source: "camera" as const,
    startMs: 0,
    endMs: 3000,
  }));
  for (const aspect of [16 / 10, 4 / 3, 9 / 16, 21 / 9, 32 / 9]) {
    const { frame, placements } = meetingLayout([{ ...presentation, aspect }, ...cameras], "standard");
    const [main, first, , last] = placements;
    assert.ok(Math.abs(main.height - main.width / aspect) < 2);
    if (aspect >= 2.1) {
      assert.equal(main.width, frame.width);
      assert.equal(first.top, main.top + main.height + 8);
      assert.equal(last.top, first.top);
    } else {
      assert.equal(first.left, main.left + main.width + 8);
      assert.equal(first.top, main.top);
      assert.equal(last.top + last.height, main.top + main.height);
    }
  }
});

test("a long series of cuts keeps the filter graph bounded and original file intervals intact", () => {
  const slides = Array.from({ length: 40 }, (_, i) => ({
    trackId: "screen",
    source: "screen" as const,
    startMs: 1000 + i * 2000,
    endMs: 2000 + i * 2000,
  }));
  const video = [...slides, { trackId: "face", source: "camera" as const, startMs: 0, endMs: 81000 }];
  const { placements } = meetingLayout(video, "standard");
  assert.equal(placements.length, video.length);
  assert.ok(placements.every((v) => video[v.input].startMs === v.startMs && video[v.input].endMs === v.endMs));
});
