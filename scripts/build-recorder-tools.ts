// Produce one native archive per runner. Retain the exact source archives and build recipe alongside the binaries.
import { execFileSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { buildRecorderTools, recorderRelease } from "../apps/cli/src/recorder-build.ts";
import { recorderAsset, toolsAt, verifyRecorderTools } from "../apps/cli/src/recorder-tools.ts";

const output = resolve(process.argv[2] || ".data/recorder-release");
const bundle = await mkdtemp(join(tmpdir(), "recorder-bundle-"));
try {
  await mkdir(output, { recursive: true });
  const sources = process.argv.includes("--sources") ? output : undefined;
  await buildRecorderTools(bundle, fetch, sources);
  const tools = toolsAt(bundle);
  await verifyRecorderTools(tools);
  for (const [format, encoder, codec] of [
    ["mp4", "libopenh264", "h264"],
    ["webm", "libvpx", "vp8"],
  ]) {
    const sample = join(bundle, "sample." + format);
    execFileSync(tools.WORKSPACE_FFMPEG, [
      "-v",
      "error",
      "-filter_complex",
      "color=s=320x180:d=1[v];sine=duration=1[a]",
      "-map",
      "[v]",
      "-map",
      "[a]",
      "-c:v",
      encoder,
      "-c:a",
      "libopus",
      sample,
    ]);
    const streams = execFileSync(
      tools.WORKSPACE_FFPROBE,
      ["-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0", sample],
      { encoding: "utf8" },
    );
    if (streams.trim().split(/\s+/).join(",") !== codec + ",opus")
      throw new Error("The recorder tools could not encode and probe the " + format + " sample.");
  }
  const binaries = Object.values(toolsAt(".")).map((path) => path.replaceAll("\\", "/"));
  const source =
    process.platform === "win32" ? execFileSync("cygpath", ["-u", bundle], { encoding: "utf8" }).trim() : bundle;
  execFileSync(
    "tar",
    [
      "-czf",
      recorderAsset,
      "-C",
      source,
      ...binaries,
      "NOTICE.txt",
      "FFmpeg.txt",
      "Opus.txt",
      "OpenH264.txt",
      "libvpx.txt",
      "libvpx-patents.txt",
    ],
    { cwd: output },
  );
  const packed = execFileSync("tar", ["-tzf", recorderAsset], { cwd: output, encoding: "utf8" }).split(/\r?\n/);
  if (packed.some((path) => /\.(?:dll|dylib|so)(?:\.|$)/i.test(path)))
    throw new Error("A shared codec must never be included in the tools archive.");
  if (sources) {
    await copyFile("apps/cli/src/recorder-build.ts", join(output, "recorder-build.ts"));
    console.log("Recorder tools and corresponding sources for " + recorderRelease);
  }
} finally {
  await rm(bundle, { recursive: true, force: true });
}
