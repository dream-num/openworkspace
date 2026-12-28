import { spawn } from "node:child_process";
import { rm } from "node:fs/promises";
import { constants, setPriority } from "node:os";
import { join } from "node:path";
import type { TrackSource } from "@open-workspace/core/call";
import type { RecordingQuality } from "@open-workspace/core/call-artifacts";
import { meetingMixes } from "@open-workspace/core/recorder-service";
import type { RecordingOutputFormat, RecorderObject, RecorderTrackResult } from "@open-workspace/core/recorder-service";
import type { recorderObjects } from "./objects.ts";

type Input = RecorderTrackResult & { source?: TrackSource };
type Tile = { left: number; top: number; width: number; height: number };
const even = (n: number) => Math.floor(n / 2) * 2;

function grid(area: Tile, count: number) {
  // A narrow camera strip needs fewer columns than the full landscape canvas.
  const columns = Math.max(1, Math.ceil(Math.sqrt((((count * area.width) / area.height) * 9) / 16)));
  const rows = Math.ceil(count / columns);
  const width = even(area.width / columns),
    height = even(area.height / rows);
  return Array.from({ length: count }, (_, i) => ({
    left: area.left + (i % columns) * width,
    top: area.top + Math.floor(i / columns) * height,
    width,
    height,
  }));
}

function layout(screens: number, cameras: number, quality: RecordingQuality) {
  const width = quality === "standard" ? 1280 : 1920;
  const height = (width * 9) / 16;
  const frame = { left: 0, top: 0, width, height };
  if (!screens || !cameras) return { frame, tiles: grid(frame, screens + cameras) };
  const strip = even(width / (quality === "screen_hd" ? 5 : 4));
  const left = width - strip;
  return {
    frame,
    tiles: [...grid({ ...frame, width: left }, screens), ...grid({ ...frame, left, width: strip }, cameras)],
  };
}

/** The input names are private, locally generated track outputs. Only numeric offsets enter the filter graph. */
function mix(inputs: Input[], duration: number, quality: RecordingQuality, format: RecordingOutputFormat) {
  const screens = inputs.filter((item) => item.source === "screen");
  const cameras = inputs.filter((item) => item.source === "camera");
  const video = [...screens, ...cameras];
  const audio = inputs.filter((item) => item.kind === "audio");
  const args = ["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-filter_complex_threads", "1"];
  for (const input of [...video, ...audio]) {
    args.push("-protocol_whitelist", "file", "-threads", "1", "-i", input.output!.name);
  }
  const graph: string[] = [];
  const output: string[] = [];
  if (video.length) {
    const { frame, tiles } = layout(screens.length, cameras.length, quality);
    graph.push(`color=black:s=${frame.width}x${frame.height}:r=30:d=${duration}[base0]`);
    video.forEach((input, i) => {
      const { width, height, left, top } = tiles[i];
      const start = input.segments[0].startMs / 1000;
      graph.push(
        `[${i}:v]scale=${width}:${height}:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,` +
          `pad=${width}:${height}:(ow-iw)/2:(oh-ih)/2,setpts=PTS-STARTPTS+${start}/TB[tile${i}]`,
      );
      // eof_action=pass prevents a departed participant's last frame from staying in the meeting.
      graph.push(`[base${i}][tile${i}]overlay=${left}:${top}:eof_action=pass:repeatlast=0[base${i + 1}]`);
    });
    output.push(
      "-map",
      `[base${video.length}]`,
      "-c:v",
      format === "webm" ? "libvpx" : "libopenh264",
      "-threads:v",
      "1",
      "-pix_fmt",
      "yuv420p",
      "-b:v",
      quality === "standard" ? "2500k" : "5000k",
      "-g",
      "60",
    );
    if (format === "webm") output.push("-deadline", "good", "-cpu-used", "4");
    else output.push("-movflags", "+faststart");
  }
  if (audio.length) {
    const labels = audio.map((input, i) => {
      const start = input.segments[0].startMs / 1000;
      graph.push(`[${video.length + i}:a]asetpts=PTS-STARTPTS+${start}/TB,aresample=48000:async=1:first_pts=0[a${i}]`);
      return `[a${i}]`;
    });
    graph.push(
      labels.join("") +
        `amix=inputs=${audio.length}:duration=longest:normalize=0,alimiter=level=0:latency=1,apad,atrim=duration=${duration}[sound]`,
    );
    output.push("-map", "[sound]", "-c:a", "libopus", "-threads:a", "1", "-b:a", "96k");
  }
  const { name, mediaType } = video.length ? meetingMixes[format] : meetingMixes.ogg;
  args.push("-filter_complex", graph.join(";"), ...output, "-t", String(duration), name);
  return { args, name, mediaType, audio: !!audio.length };
}

async function render(ffmpeg: string, cwd: string, args: string[], signal: AbortSignal) {
  signal.throwIfAborted();
  const child = spawn(ffmpeg, args, { cwd, stdio: "ignore", windowsHide: true });
  if (child.pid) {
    try {
      setPriority(child.pid, constants.priority.PRIORITY_LOW);
    } catch {
      /* A restricted host may forbid changing priority. */
    }
  }
  const stop = () => {
    child.kill("SIGKILL");
  };
  return new Promise<boolean>((resolve) => {
    signal.addEventListener("abort", stop, { once: true });
    child.once("error", () => undefined);
    child.once("close", (code) => {
      signal.removeEventListener("abort", stop);
      resolve(code === 0);
    });
  });
}

/** Serialize background work across the recorder. Never render while an input is being captured into this session. */
export function meetingComposer(ffmpeg: string, inspect: ReturnType<typeof recorderObjects>, signal: AbortSignal) {
  let tail = Promise.resolve();
  return function compose(
    folder: string,
    inputs: Input[],
    stoppedMs: number,
    quality: RecordingQuality = "standard",
    format: RecordingOutputFormat = "mp4",
  ): Promise<RecorderObject | undefined> {
    // A joined file with a cut no longer has a single offset. Keep original tracks and their documented gaps.
    if (
      !inputs.length ||
      (inputs.length === 1 && inputs[0].kind === "audio") ||
      !Number.isSafeInteger(stoppedMs) ||
      stoppedMs <= 0 ||
      inputs.some(
        (input) =>
          !input.source ||
          !input.output?.playable ||
          !input.segments.length ||
          input.segments.some(
            (segment, i) =>
              segment.state !== "valid" ||
              !Number.isSafeInteger(segment.startMs) ||
              segment.startMs < 0 ||
              segment.startMs >= stoppedMs ||
              (i && segment.startMs !== input.segments[i - 1].endMs),
          ),
      )
    ) {
      return Promise.resolve(undefined);
    }
    const plan = mix(inputs, stoppedMs / 1000, quality, format);
    if (inputs.some((input) => input.output?.name === plan.name)) return Promise.resolve(undefined);
    const work = tail.then(async () => {
      try {
        if (await render(ffmpeg, folder, plan.args, signal)) {
          const result = await inspect(folder, plan.name, plan.mediaType, plan.audio);
          if (result.playable && Math.abs(result.durationMs - stoppedMs) <= 120) return result;
        }
        throw new Error("Invalid meeting mix.");
      } catch (error) {
        await rm(join(folder, plan.name), { force: true });
        throw error;
      }
    });
    tail = work.then(
      () => undefined,
      () => undefined,
    );
    return work;
  };
}
