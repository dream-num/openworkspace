// Only trusted main jobs get a write token. Keep the release private until the full set is verified.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { codecNotice, recorderRelease, recorderSources } from "../apps/cli/src/recorder-build.ts";
import { asset, engineRelease, engines, platforms } from "./engines.mjs";

type Component = "recorder" | "engines";
type Command = (args: string[]) => string;
const gh: Command = (args) => execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
const digest = (file: string) => createHash("sha256").update(readFileSync(file)).digest("hex");

export function releasePlan(component: Component) {
  const files = new Map<string, string>();
  if (component === "recorder") {
    for (const platform of platforms.filter((name) => !name.endsWith("-musl"))) {
      const name = recorderRelease + "-" + platform + ".tar.gz";
      files.set(name, name);
    }
    for (const source of recorderSources) files.set(source.file, source.file);
    files.set("recorder-build.ts", "recorder-build.ts");
    return {
      tag: recorderRelease,
      files,
      notes:
        "Standalone LGPL FFmpeg and ffprobe with Opus and libvpx. " +
        codecNotice +
        " Downloaded separately on the host. Each bundle includes the notices. Exact sources and build recipe attached. " +
        "Rebuild with Node 24 using node scripts/build-recorder-tools.ts from this tag.",
    };
  }
  for (const engine of engines()) {
    for (const platform of platforms) {
      const name = asset(engine, platform);
      files.set(name, name);
    }
    for (const name of ["LICENSE", "THIRD-PARTY-NOTICES.txt"]) {
      files.set(engine.name + "-" + name, engine.name + "-linux-x64-gnu/" + name);
    }
  }
  return {
    tag: engineRelease(),
    files,
    notes:
      "Native Open Workspace engines for the matching checkout. Run pnpm engines:fetch to verify and install the binaries. Includes licenses and third-party notices.",
  };
}

export function prepareRelease(component: Component, input: string, output: string) {
  const plan = releasePlan(component);
  mkdirSync(output, { recursive: true });
  const hashes = new Map<string, string>();
  for (const [name, source] of plan.files) {
    const file = join(output, name);
    copyFileSync(join(input, source), file);
    const sha = digest(file);
    if (component === "recorder") {
      const expected = recorderSources.find((entry) => entry.file === name)?.sha256;
      if (expected && expected !== sha) throw new Error("Incorrect recorder source digest for " + name);
    }
    hashes.set(name, sha);
  }
  const sums = "SHA256SUMS";
  writeFileSync(join(output, sums), [...hashes].map(([name, sha]) => sha + "  " + name + "\n").join(""));
  hashes.set(sums, digest(join(output, sums)));
  return { ...plan, hashes, output };
}

export function publishRelease(plan: ReturnType<typeof prepareRelease>, sha: string, run: Command = gh) {
  const { tag, notes, hashes, output } = plan;
  const view = () => JSON.parse(run(["release", "view", tag, "--json", "isDraft,targetCommitish,databaseId,author"]));
  let release;
  try {
    release = view();
  } catch {
    run([
      "release",
      "create",
      tag,
      "--target",
      sha,
      "--draft",
      "--prerelease",
      "--latest=false",
      "--title",
      tag,
      "--notes",
      notes,
    ]);
    release = view();
  }
  if (!release.isDraft) {
    console.log("Keeping existing release " + tag);
    return;
  }
  if (release.targetCommitish !== sha || release.author?.login !== "github-actions[bot]") {
    throw new Error("Refusing to modify a different draft release.");
  }
  // A retry can replace files in this run's unfinished draft, never in a public release.
  run(["release", "upload", tag, "--clobber", ...[...hashes.keys()].map((name) => join(output, name))]);
  const assets = JSON.parse(
    run(["api", "repos/{owner}/{repo}/releases/" + release.databaseId + "/assets?per_page=100"]),
  );
  if (
    assets.length !== hashes.size ||
    assets.some(
      (item: { name: string; digest: string }) =>
        !hashes.has(item.name) || item.digest !== "sha256:" + hashes.get(item.name),
    )
  ) {
    throw new Error("Unexpected release contents or digest. Leaving " + tag + " in draft.");
  }
  run(["release", "edit", tag, "--draft=false", "--prerelease", "--latest=false"]);
}

if (import.meta.main) {
  const component = process.argv[2];
  if (component !== "recorder" && component !== "engines") throw new Error("Choose recorder or engines.");
  const plan = prepareRelease(component, process.argv[3], process.argv[4]);
  if (process.argv.includes("--publish")) {
    const { GITHUB_EVENT_NAME, GITHUB_REF, GITHUB_SHA, GITHUB_REPOSITORY } = process.env;
    if (
      GITHUB_REPOSITORY !== "dream-num/openworkspace" ||
      GITHUB_REF !== "refs/heads/main" ||
      !GITHUB_SHA ||
      (GITHUB_EVENT_NAME !== "push" && GITHUB_EVENT_NAME !== "workflow_dispatch")
    )
      throw new Error("Publication requires a trusted main build.");
    publishRelease(plan, GITHUB_SHA);
  }
}
