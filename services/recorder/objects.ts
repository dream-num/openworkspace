import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { join } from "node:path";
import type { RecorderObject } from "@open-workspace/core/recorder-service";

export function recorderObjects(ffprobe: string) {
  // Keep display geometry local to composition, outside the recording manifest.
  const aspects = new WeakMap<RecorderObject, number>();
  async function probe(
    path: string,
    mediaType: string,
    requireAudio: boolean,
  ): Promise<{ playable: boolean; durationMs: number; aspect?: number }> {
    return new Promise((resolve) => {
      const child = spawn(
        ffprobe,
        [
          "-v",
          "error",
          "-protocol_whitelist",
          "file",
          ...(mediaType === "audio/ogg" ? ["-f", "ogg"] : []),
          "-show_entries",
          "format=duration:stream=codec_type,width,height",
          "-of",
          "json",
          path,
        ],
        { stdio: ["ignore", "pipe", "ignore"] },
      );
      const parts: Buffer[] = [];
      child.stdout.on("data", (chunk: Buffer) => parts.push(chunk));
      child.once("error", () => resolve({ playable: false, durationMs: 0 }));
      child.once("close", (code) => {
        try {
          const found = JSON.parse(Buffer.concat(parts).toString()) as {
            format?: { duration?: string };
            streams?: { codec_type: string; width?: number; height?: number }[];
          };
          const durationMs = Math.round(Number(found.format?.duration ?? 0) * 1000);
          const kinds = found.streams?.map((stream) => stream.codec_type) ?? [];
          const expected = mediaType.startsWith("video/") ? "video" : "audio";
          const playable =
            code === 0 && durationMs > 0 && kinds.includes(expected) && (!requireAudio || kinds.includes("audio"));
          const picture = found.streams?.find((stream) => stream.codec_type === "video");
          const aspect = picture?.width && picture.height ? picture.width / picture.height : undefined;
          resolve({ playable, durationMs, aspect });
        } catch {
          resolve({ playable: false, durationMs: 0 });
        }
      });
    });
  }
  async function objectOf(
    folder: string,
    name: string,
    mediaType: string,
    requireAudio = false,
  ): Promise<RecorderObject> {
    const path = join(folder, name);
    const { playable, durationMs, aspect } = await probe(path, mediaType, requireAudio);
    const hash = createHash("sha256");
    let size = 0;
    for await (const chunk of createReadStream(path)) {
      hash.update(chunk as Buffer);
      size += (chunk as Buffer).length;
    }
    const object = { name, mediaType, size, sha256: hash.digest("hex"), durationMs, playable };
    if (aspect && aspect > 0 && Number.isFinite(aspect)) aspects.set(object, aspect);
    return object;
  }
  return Object.assign(objectOf, { videoAspect: (object: RecorderObject) => aspects.get(object) });
}
