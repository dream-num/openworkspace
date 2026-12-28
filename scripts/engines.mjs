import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readManifest, workspacePackages } from "./workspace.mjs";

export const root = fileURLToPath(new URL("..", import.meta.url));
export const platforms = [
  "linux-x64-gnu",
  "linux-arm64-gnu",
  "linux-x64-musl",
  "darwin-arm64",
  "darwin-x64",
  "win32-x64-msvc",
];

function serviceEngineDirs(base = root) {
  const dir = join(base, "services");
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(dir, entry.name, "package.json")))
    .map((entry) => "services/" + entry.name)
    .sort();
}

export function engines(base = root) {
  const dirs = [...workspacePackages(base).filter((dir) => dir.startsWith("engines/")), ...serviceEngineDirs(base)];
  return dirs.flatMap((dir) => {
    const { version, openWorkspace } = readManifest(base, dir);
    const engine = openWorkspace?.engine;
    if (!engine) return [];
    if (engine.kind === "napi") {
      if (!engine.crate || !engine.npmPrefix) throw new Error("Invalid engine manifest in " + dir);
      return [{ ...engine, dir, name: basename(dir), version, workspace: engine.workspace ?? "engines" }];
    }
    if (engine.kind === "binary") {
      if (!engine.crate || !engine.binary || !engine.npmPrefix) throw new Error("Invalid engine manifest in " + dir);
      return [{ ...engine, dir, name: basename(dir), version, workspace: engine.workspace ?? dir }];
    }
    throw new Error("Invalid engine manifest in " + dir);
  });
}

export function engineWorkspaces(base = root) {
  const seen = new Set();
  for (const engine of engines(base)) seen.add(engine.workspace ?? "engines");
  if (existsSync(join(base, "engines/Cargo.toml"))) seen.add("engines");
  return [...seen];
}

export function hostPlatform() {
  const abi =
    process.platform === "linux"
      ? process.report.getReport().header.glibcVersionRuntime
        ? "-gnu"
        : "-musl"
      : process.platform === "win32"
        ? "-msvc"
        : "";
  return process.platform + "-" + process.arch + abi;
}

export function engineFilename(engine, platform = hostPlatform()) {
  if (engine.kind === "binary") {
    return engine.binary + (platform.startsWith("win32-") ? ".exe" : "");
  }
  return engine.name + ".node";
}

// A change to Rust code or packaging can leave Cargo.lock untouched. Pin the same inputs on
// every host, including Windows checkouts with CRLF.
export function engineRelease(base = root) {
  const files = [
    "scripts/build-engines.mjs",
    "scripts/engines.mjs",
    "scripts/engine-licenses.mjs",
    "scripts/licenses.mjs",
    "LICENSE",
  ];
  function collect(dir) {
    for (const entry of readdirSync(join(base, dir), { withFileTypes: true })) {
      const name = entry.name;
      const path = dir + "/" + name;
      if (entry.isDirectory()) {
        if (!["node_modules", "target", "dist", ".git"].includes(name)) collect(path);
      } else if (entry.isFile() && /^(?:.*\.(?:rs|toml)|Cargo\.lock|package\.json)$/.test(name)) {
        files.push(path);
      }
    }
  }
  for (const dir of engineWorkspaces(base)) collect(dir);
  const digest = createHash("sha256");
  for (const file of files.sort()) {
    digest
      .update(file)
      .update("\0")
      .update(readFileSync(join(base, file), "utf8").replaceAll("\r\n", "\n"))
      .update("\0");
  }
  return "engines-" + digest.digest("hex").slice(0, 20);
}

export function asset(engine, platform, base = root) {
  const workspace = engine.workspace ?? "engines";
  const lock = readFileSync(join(base, workspace, "Cargo.lock"), "utf8").replaceAll("\r\n", "\n");
  const version = createHash("sha256").update(lock).digest("hex").slice(0, 16);
  if (engine.kind === "binary") {
    return engine.binary + "-" + platform + "-" + version + (platform.startsWith("win32-") ? ".exe" : "");
  }
  return engine.name + "-" + platform + "-" + version + ".node";
}
