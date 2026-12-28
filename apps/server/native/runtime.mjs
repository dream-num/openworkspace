import { execFileSync } from "node:child_process";
import { chmod, copyFile, mkdir, readFile, rm } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";

/** Install the application on the builder so a native system package starts without a registry or system Node. */
export async function stageRuntime(bundle, tarball, platform) {
  const [major, minor] = process.versions.node.split(".").map(Number);
  if (process.platform !== platform || !["arm64", "x64"].includes(process.arch) || major !== 24 || minor < 7) {
    throw new Error(
      "Use an official Node.js 24.x release (24.7.0 or later) for x64 or arm64 on the target operating system and architecture.",
    );
  }
  const windows = platform === "win32";
  const nodeRoot = windows ? dirname(process.execPath) : dirname(dirname(process.execPath));
  const executable = join(bundle, windows ? "bin/node.exe" : "bin/node");
  await mkdir(join(bundle, "bin"), { recursive: true });
  await copyFile(process.execPath, executable);
  if (!windows) await chmod(executable, 0o755);
  await copyFile(join(nodeRoot, "LICENSE"), join(bundle, "NODE-LICENSE"));
  execFileSync(
    process.execPath,
    [
      join(nodeRoot, windows ? "node_modules/npm/bin/npm-cli.js" : "lib/node_modules/npm/bin/npm-cli.js"),
      "install",
      "--prefix",
      bundle,
      "--omit=dev",
      "--ignore-scripts",
      "--no-audit",
      "--no-fund",
      "--package-lock=false",
      "--",
      resolve(tarball),
    ],
    { stdio: "inherit" },
  );
  // npm's temporary root manifest records the builder's path to the tarball.
  await rm(join(bundle, "package.json"), { force: true });
  await rm(join(bundle, "node_modules/.package-lock.json"), { force: true });
  const manifest = JSON.parse(await readFile(join(bundle, "node_modules/openworkspace.io/package.json"), "utf8"));
  const version = /^(\d+\.\d+\.\d+)(?:-beta\.[1-9]\d*)?$/u.exec(manifest.version);
  if (manifest.name !== "openworkspace.io" || !version) throw new Error("Expected a release of openworkspace.io.");
  // The installer uses a numeric product version and a separate revision. Keep the full npm version in the payload.
  return version[1];
}
