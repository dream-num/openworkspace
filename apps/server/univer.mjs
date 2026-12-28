import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, realpathSync } from "node:fs";
import { cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join, relative, sep } from "node:path";
import { parseLockfilePackages } from "../../scripts/sbom.mjs";
import { readManifest } from "../../scripts/workspace.mjs";

const sdk = /^@(univerjs|univerjs-pro|univer-cli)\//;
const factory = "@univer-cli/headless-univer";
const renderer = "@univer-cli/univer-render-runtime";

function installed(parent, name) {
  // Resolve from the importing package. pnpm can install different versions of a library side by side.
  const paths = createRequire(join(parent, "package.json")).resolve.paths(name);
  const path = paths.map((dir) => join(dir, name, "package.json")).find(existsSync);
  if (!path) throw new Error("Missing installed SDK dependency " + name);
  return dirname(realpathSync(path));
}

async function copyPackage(source, destination) {
  await cp(source, destination, {
    recursive: true,
    dereference: true,
    filter: (file) => !relative(source, file).split(sep).includes("node_modules"),
  });
}

// A builder has only its host binaries. Ship the optional targets published for this pin, checking
// each compressed archive against the committed lockfile before extracting any files.
async function bundleBindings(manifest, lock, modules) {
  const targets = {};
  for (const [name, version] of Object.entries(manifest.optionalDependencies)) {
    const pin = lock.get(name + "@" + version);
    if (!pin) continue;
    if (!name.startsWith("@univerjs-pro/") || !pin.platformSpecific || !pin.integrity) {
      throw new Error("Unexpected optional SDK dependency " + name);
    }
    const url =
      "https://insider-npm-registry.univer.work/" + name + "/-/" + name.split("/")[1] + "-" + version + ".tgz";
    const response = await fetch(url, { signal: AbortSignal.timeout(90_000) });
    if (!response.ok) throw new Error("Cannot fetch " + name + " (HTTP " + response.status + ")");
    const archive = Buffer.from(await response.arrayBuffer());
    if ("sha512-" + createHash("sha512").update(archive).digest("base64") !== pin.integrity) {
      throw new Error("SDK archive does not match pnpm-lock.yaml: " + name);
    }
    const destination = join(modules, name);
    await mkdir(destination, { recursive: true });
    execFileSync("tar", ["-xzf", "-", "--strip-components=1", "-C", destination], { input: archive });
    const binding = readManifest(destination, ".");
    if (binding.name !== name || binding.version !== version) throw new Error("Unexpected SDK archive " + name);
    targets[name] = version;
  }
  if (!Object.keys(targets).length) throw new Error("Missing locked platform bindings for " + manifest.name);
  manifest.optionalDependencies = targets;
}

export async function bundleUniver(root, temp, dependencies) {
  const workspace = await readFile(join(root, "pnpm-workspace.yaml"), "utf8");
  const lock = parseLockfilePackages(await readFile(join(root, "pnpm-lock.yaml"), "utf8"));
  const insiders = dependencies["@univerjs/core"]?.includes("-insiders.");
  const modules = join(temp, "node_modules");
  const sources = new Map();
  // These two SDKs request their native loaders by range. Keep the same resolution on npm as on pnpm.
  for (const parent of ["@univerjs-pro/engine-formula-rust", "@univerjs-pro/exchange-node"]) {
    if (!dependencies[parent]) continue;
    const name = parent + "-binding";
    const { version } = readManifest(installed(installed(root, parent), name), ".");
    if (!lock.has(name + "@" + version)) throw new Error("Missing SDK binding pin: " + name);
    dependencies[name] = version;
  }
  for (const name of Object.keys(dependencies)) {
    if (name === factory || name === "@univer-cli/doc-markdown-facade" || (insiders && sdk.test(name))) {
      sources.set(name, installed(root, name));
    }
  }

  // A standalone npm install has no workspace registry or overrides. Follow just the SDK packages
  // used by the server and keep public libraries at the root where npm can install them globally.
  for (const [name, source] of sources) {
    const manifest = readManifest(source, ".");
    if (manifest.name !== name || manifest.version !== dependencies[name] || !lock.has(name + "@" + manifest.version)) {
      throw new Error("The installed SDK version does not match the workspace pin: " + name);
    }
    const destination = join(modules, name);
    await copyPackage(source, destination);
    await cp(join(source, "package.json"), join(destination, "upstream-package.json"));
    if (name === factory) {
      // The factory imports the cover renderer only for types. It belongs in services/covers.
      const override = JSON.stringify(factory + "@" + manifest.version + ">" + renderer) + ': "-"';
      if (!workspace.split("\n").some((line) => line.trim() === override)) {
        throw new Error("The default installation must match the workspace's headless renderer policy.");
      }
      delete manifest.dependencies[renderer];
    }
    const nested = {};
    for (const dependency of Object.keys({ ...manifest.peerDependencies, ...manifest.dependencies })) {
      const location = installed(source, dependency);
      const child = readManifest(location, ".");
      if (insiders && sdk.test(dependency)) {
        if (dependency === renderer) throw new Error("Unexpected cover renderer dependency in " + name);
        sources.set(dependency, location);
      }
      // Drawing and licensing use incompatible versions of the same leaf library.
      if (dependencies[dependency] && dependencies[dependency] !== child.version) {
        if (sdk.test(dependency) || child.dependencies || child.peerDependencies || child.optionalDependencies) {
          throw new Error("Conflicting server dependency " + dependency + " in " + name);
        }
        await copyPackage(location, join(destination, "node_modules", dependency));
        nested[dependency] = child.version;
      } else {
        dependencies[dependency] = child.version;
      }
    }
    if (insiders && manifest.optionalDependencies) await bundleBindings(manifest, lock, modules);
    // npm otherwise marks even external dependencies of a bundled package as already installed.
    manifest.dependencies = Object.keys(nested).length ? nested : undefined;
    delete manifest.peerDependencies;
    delete manifest.peerDependenciesMeta;
    await writeFile(join(destination, "package.json"), JSON.stringify(manifest, null, 2) + "\n");
  }
  return [...sources.keys()];
}
