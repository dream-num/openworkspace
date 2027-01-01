import { execFile, spawn } from "node:child_process";
import { rm } from "node:fs/promises";
import { constants, setPriority } from "node:os";
import { join } from "node:path";
import type { TrackSource } from "@open-workspace/core/call";
import type { RecordingQuality } from "@open-workspace/core/call-artifacts";
import { meetingMixes } from "@open-workspace/core/recorder-service";
import type { RecordingOutputFormat, RecorderObject, RecorderTrackResult } from "@open-workspace/core/recorder-service";
import { meetingLayout } from "./layout.ts";
import type { recorderObjects } from "./objects.ts";

type Input = RecorderTrackResult & { source?: TrackSource };
type Clip = Pick<Input, "trackId" | "kind" | "source"> & {
  startMs: number;
  endMs: number;
  aspect?: number;
  output: RecorderObject;
};

/** Joining removes gaps. Place surviving files separately when a track was cut or could not be joined. */
function clipsOf(inputs: Input[], stoppedMs: number) {
  const clips: Clip[] = [];
  for (const input of inputs) {
    const { trackId, source, kind, segments, output } = input;
    if (!source || (output?.playable && !segments.length)) return;
    for (const part of segments) {
      if (part.state === "invalid" || (!part.object && part.state === "interrupted")) continue;
      if (
        !Number.isSafeInteger(part.startMs) ||
        !Number.isSafeInteger(part.endMs) ||
        part.startMs < 0 ||
        part.startMs >= stoppedMs ||
        part.endMs <= part.startMs
      )
        return;
    }
    const continuous = segments.every(
      (part, i) => part.state === "valid" && (!i || part.startMs === segments[i - 1].endMs),
    );
    if (output?.playable && segments.length && continuous) {
      clips.push({
        trackId,
        source,
        kind,
        startMs: segments[0].startMs,
        endMs: Math.min(stoppedMs, segments.at(-1)!.endMs, segments[0].startMs + output.durationMs),
        output,
      });
      continue;
    }
    for (const part of segments) {
      if (part.state === "invalid") continue;
      if (!part.object?.playable) {
        // A joined file with no individual timing evidence cannot be placed safely.
        if (output?.playable || part.state === "valid") return;
        continue;
      }
      clips.push({
        trackId,
        source,
        kind,
        startMs: part.startMs,
        endMs: Math.min(stoppedMs, part.endMs, part.startMs + part.object.durationMs),
        output: part.object,
      });
    }
  }
  return clips;
}

// Installed recorders from before the rounded camera tiles can still compose a replay.
function supportsCorners(ffmpeg: string, signal: AbortSignal) {
  return new Promise<boolean>((resolve) => {
    execFile(ffmpeg, ["-hide_banner", "-filters"], { signal, timeout: 5000, windowsHide: true }, (error, filters) => {
      resolve(!error && /\sgeq\s/.test(filters) && /\salphamerge\s/.test(filters));
    });
  });
}

/** The input names are private, locally generated track outputs. Only numeric offsets enter the filter graph. */
function mix(
  inputs: Clip[],
  duration: number,
  quality: RecordingQuality,
  format: RecordingOutputFormat,
  rounded: boolean,
) {
  const screens = inputs.filter((item) => item.source === "screen");
  const cameras = inputs.filter((item) => item.source === "camera");
  const video = [...screens, ...cameras];
  const audio = inputs.filter((item) => item.kind === "audio");
  const args = ["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-filter_complex_threads", "1"];
  for (const input of [...video, ...audio]) {
    // WebRTC switches resolutions during a call. Restarting the graph resets the
    // shared clock and loses buffered frames from the other cameras and microphones.
    if (input.kind === "video") args.push("-reinit_filter", "0");
    args.push("-protocol_whitelist", "file", "-threads", "1", "-i", input.output.name);
  }
  const graph: string[] = [];
  const output: string[] = [];
  if (video.length) {
    const { frame, placements } = meetingLayout(video, quality);
    const background = "0x17191e";
    graph.push(`color=${background}:s=${frame.width}x${frame.height}:r=30:d=${duration}[base0]`);
    placements.forEach(({ input, width, height, left, top, startMs, endMs }, i) => {
      const clip = video[input];
      const cover = clip.source === "camera" && width < frame.width;
      const from = (startMs - clip.startMs) / 1000;
      const to = (endMs - clip.startMs) / 1000;
      // Select the original file interval before scaling. A layout change must not
      // restart a camera, and a presentation must never lose its edges.
      const source =
        `[${input}:v]setpts=PTS-STARTPTS,trim=start=${from}:end=${to},` +
        `setpts=PTS+${clip.startMs / 1000}/TB,scale=${width}:${height}:` +
        `force_original_aspect_ratio=${cover ? "increase" : "decrease"}:force_divisible_by=2,setsar=1`;
      if (cover) {
        // The tile clips the camera to its centre, like object-fit: cover in the room.
        graph.push(`${source}[camera${i}]`);
        graph.push(
          `color=${background}:s=${width}x${height}:r=30:d=${(endMs - startMs) / 1000},` +
            `setpts=PTS+${startMs / 1000}/TB[slot${i}]`,
        );
        graph.push(`[slot${i}][camera${i}]overlay=(W-w)/2:(H-h)/2:eof_action=pass:repeatlast=0[tile${i}]`);
      } else {
        graph.push(`${source},pad=${width}:${height}:(ow-iw)/2:(oh-ih)/2:${background}[tile${i}]`);
      }
      let tile = `tile${i}`;
      if (rounded && cover) {
        // Generate one static alpha mask per placement. Only cameras may lose corner pixels.
        const r = Math.min(frame.width / 160, width / 2, height / 2);
        const dx = `max(${r}-.5-min(X,W-1-X),0)`;
        const dy = `max(${r}-.5-min(Y,H-1-Y),0)`;
        graph.push(
          `color=s=${width}x${height}:r=1:d=1,format=gray,geq=lum='255*lte(${dx}^2+${dy}^2,${r * r})'[mask${i}]`,
        );
        graph.push(`[tile${i}][mask${i}]alphamerge[rounded${i}]`);
        tile = `rounded${i}`;
      }
      graph.push(`[base${i}][${tile}]overlay=${left}:${top}:eof_action=pass:repeatlast=0[base${i + 1}]`);
    });
    output.push(
      "-map",
      `[base${placements.length}]`,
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
      const start = input.startMs / 1000;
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
  let corners: Promise<boolean> | undefined;
  return function compose(
    folder: string,
    inputs: Input[],
    stoppedMs: number,
    quality: RecordingQuality = "standard",
    format: RecordingOutputFormat = "mp4",
  ): Promise<RecorderObject | undefined> {
    if (!Number.isSafeInteger(stoppedMs) || stoppedMs <= 0) return Promise.resolve(undefined);
    const clips = clipsOf(inputs, stoppedMs);
    if (!clips?.length) return Promise.resolve(undefined);
    if (inputs.length === 1 && inputs[0].kind === "audio" && clips.length === 1 && clips[0].output === inputs[0].output)
      return Promise.resolve(undefined);
    for (const clip of clips) if (clip.source === "screen") clip.aspect = inspect.videoAspect(clip.output);
    const work = tail.then(async () => {
      const rounded =
        clips.some((clip) => clip.source === "camera") && (await (corners ??= supportsCorners(ffmpeg, signal)));
      let plan = mix(clips, stoppedMs / 1000, quality, format, rounded);
      // Windows limits the full command line to 32,767 characters. Leave room for
      // the executable and quoting before adding optional masks to a busy meeting.
      if (rounded && process.platform === "win32" && plan.args.join(" ").length > 30000)
        plan = mix(clips, stoppedMs / 1000, quality, format, false);
      if (clips.some((clip) => clip.output.name === plan.name)) return;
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
