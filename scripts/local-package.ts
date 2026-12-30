import { execFileSync } from "node:child_process";
/*
 * The archive the desktop client runs a whole workspace from, on a person's own computer (platform/core/src/desktop.ts,
 * `LocalManifest`; apps/server/DESIGN.md, "On one's own computer"). It is made on the system it is for, from the page
 * and the server package: `pnpm build` and `pnpm --filter openworkspace.io build` come first.
 *
 *   node scripts/local-package.ts [--version 1.2.3] [--out <folder>] [--node <folder>]   makes it for this computer
 *   node scripts/local-package.ts manifest <folder> [--version 1.2.3]                    describes and signs them
 *
 * `--node` names an unpacked release of Node.js. Without it the official one is fetched and checked. The signature is
 * release-signing.ts's.
 */
import { createHash } from "node:crypto";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire, isBuiltin } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { gunzipSync, gzipSync } from "node:zlib";
import { LOCAL_MANIFEST, LOCAL_SIGNATURE } from "../platform/core/src/desktop.ts";
import type { DesktopArch, DesktopSystem, LocalManifest, LocalPackage } from "../platform/core/src/desktop.ts";
import { writeSigned } from "./release-signing.ts";
import { readManifest, workspacePackages } from "./workspace.mjs";

/** The release of Node.js that the archive brings. */
const NODE = "24.20.0";
/**
 * What the server finds by its name while it runs, so that a bundle cannot hold it: native code, and WebAssembly that is
 * read as a file. Of each, the part for this system.
 */
const FOUND_BY_NAME = [
  "libsql",
  "sqlite-vec",
  "@univerjs-pro/engine-formula-rust-binding",
  "@univerjs-pro/exchange-node-binding",
  "@univerjs-pro/exchange-pdf-node-binding",
  "@resvg/resvg-wasm",
];

const root = fileURLToPath(new URL("..", import.meta.url));
const server = join(root, "apps/server/dist");
const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { version: { type: "string" }, out: { type: "string" }, node: { type: "string" } },
});
const version = (
  values.version ?? (JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version as string)
).replace(/^v/, "");
const [command = "build", described] = positionals;
const unix = (path: string) => path.split(sep).join("/");

/** Path in the archive, and what is there. */
type Files = Map<string, Buffer>;

/** How a file of the server says that it starts itself once more, and what that second program is. */
const STARTS_ITSELF = "fork(new URL(import.meta.url)";
const SECOND_PROGRAM = /if \(import\.meta\.main && process\.send\)\s*await import\("(\.\/[^"]+\.js)"\);/;

/** What is used of esbuild, which comes with Vite. */
interface Bundler {
  onResolve(
    where: { filter: RegExp },
    resolve: (asked: { path: string; importer: string; kind: string; pluginData?: unknown }) => unknown,
  ): void;
  onLoad(where: { filter: RegExp }, load: (file: { path: string }) => unknown): void;
  resolve(path: string, options: object): Promise<unknown>;
}

/** Every file below a folder, by its path from there. Follows no link: whoever adds one is told. */
function filesOf(folder: string): string[] {
  return (readdirSync(folder, { recursive: true }) as string[]).filter((name) => {
    const found = lstatSync(join(folder, name));
    if (found.isSymbolicLink()) throw new Error(`${join(folder, name)} is a link.`);
    return found.isFile();
  });
}

async function nodeRelease(work: string) {
  if (values.node) return resolve(values.node);
  const windows = process.platform === "win32";
  const name = `node-v${NODE}-${windows ? "win" : process.platform}-${process.arch}`;
  const from = `https://nodejs.org/dist/v${NODE}/`;
  const file = name + (windows ? ".zip" : ".tar.gz");
  const [sums, archive] = await Promise.all(
    ["SHASUMS256.txt", file].map(async (path) => {
      const answer = await fetch(from + path);
      if (!answer.ok) throw new Error(`${from}${path} answers ${answer.status}.`);
      return Buffer.from(await answer.arrayBuffer());
    }),
  );
  const sum = createHash("sha256").update(archive).digest("hex");
  if (!sums.toString().split("\n").includes(`${sum}  ${file}`)) throw new Error(`${file} is not the one released.`);
  writeFileSync(join(work, file), archive);
  // Windows' own tar reads a zip. The one before it in the path of a workflow's shell does not.
  execFileSync(windows ? join(process.env.SystemRoot!, "System32/tar.exe") : "tar", ["-xf", file], { cwd: work });
  return join(work, name);
}

function placeOf(from: string, name: string) {
  const paths = createRequire(join(from, "package.json")).resolve.paths(name) ?? [];
  const place = paths.map((folder) => join(folder, name)).find((folder) => existsSync(join(folder, "package.json")));
  return place && realpathSync(place);
}
/** Whose dependency a package of the server is, in the version the server package names. */
function askerOf(name: string): string {
  const { dependencies } = readManifest(server, ".") as { dependencies: Record<string, string> };
  const parts = [root, ...(workspacePackages(root) as string[]).map((part) => join(root, part))];
  // Univer's own packages bring some of theirs.
  const univer = ["headless-univer", "doc-markdown-facade"].map((part) => placeOf(root, `@univer-cli/${part}`)!);
  const asker = [...parts, ...univer].find((folder) => {
    const place = placeOf(folder, name);
    return place && (!dependencies[name] || readManifest(place, ".").version === dependencies[name]);
  });
  if (!asker) throw new Error(`${name} ${dependencies[name] ?? ""} is not installed.`);
  return asker;
}

/** The packages of `FOUND_BY_NAME`, without what only a programmer reads. */
function named(files: Files) {
  for (const name of FOUND_BY_NAME) {
    const place = placeOf(askerOf(name), name)!;
    const { optionalDependencies = {} } = readManifest(place, ".");
    const forSystem = Object.keys(optionalDependencies)
      .filter((part) => !part.endsWith("-musl"))
      .flatMap((part) => placeOf(place, part) ?? []);
    if (Object.keys(optionalDependencies).length && !forSystem.length)
      throw new Error(`${name} has nothing for ${process.platform} on ${process.arch}.`);
    for (const folder of [place, ...forSystem])
      for (const file of filesOf(folder))
        if (!/\.(?:[cm]?ts|map|md)$/.test(file))
          files.set(`node_modules/${readManifest(folder, ".").name}/${unix(file)}`, readFileSync(join(folder, file)));
  }
}

/** The server and everything it uses, in files that Node.js reads as they are. */
async function bundle(files: Files) {
  const runtime = join(server, "runtime");
  const code = new Map(
    filesOf(runtime)
      .filter((name) => name.endsWith(".js"))
      .map((name) => [join(runtime, name), readFileSync(join(runtime, name), "utf8")]),
  );
  // In a bundle a file has no place of its own to be started from: what it starts is the second program itself.
  const programs: string[] = [];
  for (const [path, text] of code) {
    if (!text.includes(STARTS_ITSELF)) continue;
    const program = SECOND_PROGRAM.exec(text)?.[1];
    if (!program) throw new Error(`${relative(runtime, path)} starts itself, and does not say what it is then.`);
    programs.push(join(dirname(path), program));
    code.set(
      path,
      text.replace(SECOND_PROGRAM, "").replaceAll(STARTS_ITSELF, `fork(new URL("${program}", import.meta.url)`),
    );
  }
  // What the server's own code reads beside itself keeps its place below `app`.
  for (const name of filesOf(runtime))
    if (!/\.js$|\.gitattributes$/.test(name)) files.set(`app/${unix(name)}`, readFileSync(join(runtime, name)));
  // A worker is a program of its own, and stays where the code that starts it names it.
  const workers = [...code].flatMap(([path, text]) =>
    [...text.matchAll(/new Worker\(new URL\("(\.\/[^"]+\.js)"/g)].map(([, name]) => join(dirname(path), name)),
  );
  workers.push(...programs);
  const esbuild = createRequire(import.meta.resolve("vite"))("esbuild");
  const { outputFiles } = await esbuild.build({
    absWorkingDir: server,
    entryPoints: [join(server, "bin/local.mjs"), ...workers].map((path) => ({
      in: path,
      out: workers.includes(path) ? relative(runtime, path).replace(/\.js$/, "") : "local",
    })),
    outdir: join(server, "app"),
    chunkNames: "[hash]",
    write: false,
    bundle: true,
    splitting: true,
    format: "esm",
    platform: "node",
    target: "node24",
    // What Node.js itself would choose.
    conditions: [],
    mainFields: ["main"],
    minifyWhitespace: true,
    minifySyntax: true,
    keepNames: true,
    legalComments: "none",
    logLevel: "error",
    // CommonJS among it expects these.
    banner: {
      js: 'import{createRequire as requireOf}from"node:module";const require=requireOf(import.meta.url),__filename=import.meta.filename,__dirname=import.meta.dirname;',
    },
    plugins: [
      {
        name: "places",
        setup(on: Bundler) {
          // The server package is made to be installed. Here its packages are where the repository has them.
          on.onResolve({ filter: /^[^./]/ }, ({ path, importer, kind, pluginData }) => {
            if (pluginData || path.startsWith("node:") || !importer.startsWith(server)) return undefined;
            const name = /^(?:@[^/]+\/)?[^/]+/.exec(path)![0];
            if (isBuiltin(name) || placeOf(dirname(importer), name)?.startsWith(server)) return undefined;
            return on.resolve(path, { kind, resolveDir: askerOf(name), importer, pluginData: true });
          });
          on.onLoad({ filter: /\.js$/ }, ({ path }) => {
            const text = code.get(path);
            if (!text?.includes("import.meta")) return undefined;
            // The code is in `app` itself, whatever folder it is from. What it reads is still in that folder.
            const place = unix(relative(runtime, path));
            const contents = text
              .replaceAll("import.meta.url", `new URL("./${place}", import.meta.url).href`)
              .replaceAll("import.meta.dirname", `import.meta.dirname + "/${dirname(place)}"`)
              // It only asks whether the package is there, and it is in the bundle.
              .replaceAll('import.meta.resolve("@univer-cli/headless-univer")', '""');
            return { contents, loader: "js" };
          });
        },
      },
    ],
  });
  for (const { path, contents } of outputFiles as { path: string; contents: Uint8Array }[])
    files.set(`app/${unix(relative(join(server, "app"), path))}`, Buffer.from(contents));
}

/**
 * A tar archive that is the same for the same files: their order, times, owners and permissions say nothing of the
 * computer it was made on. It holds files alone, by their paths from its root.
 */
function pack(files: Files) {
  const blocks: Buffer[] = [];
  for (const [path, contents] of [...files].toSorted(([a], [b]) => (a < b ? -1 : 1))) {
    const header = Buffer.alloc(512);
    const cut = path.length > 100 ? path.indexOf("/", path.length - 101) : 0;
    if (cut < 0 || cut > 155 || /[^ -~]|\\|^\/|(?:^|\/)\.\.?\//.test(path))
      throw new Error(`${path} cannot be packed.`);
    header.write(cut ? path.slice(cut + 1) : path, 0);
    header.write(cut ? path.slice(0, cut) : "", 345);
    header.write(`${path.startsWith("runtime/") ? "0000755" : "0000644"}\0${"0000000\0".repeat(2)}`, 100);
    header.write(`${contents.length.toString(8).padStart(11, "0")}\0${"0".repeat(11)}\0${" ".repeat(8)}0`, 124);
    header.write("ustar\x0000", 257);
    const sum = header.reduce((total, byte) => total + byte, 0);
    header.write(`${sum.toString(8).padStart(6, "0")}\0 `, 148);
    blocks.push(header, contents, Buffer.alloc(-contents.length & 511));
  }
  return gzipSync(Buffer.concat([...blocks, Buffer.alloc(1024)]), { level: 9 });
}

/** What the files of such an archive take on a disk that gives them blocks of 4 KB. */
function unpackedSize(archive: Buffer) {
  const tar = gunzipSync(archive);
  let taken = 0;
  for (let at = 0; tar[at];) {
    const size = parseInt(tar.toString("latin1", at + 124, at + 135), 8);
    taken += Math.ceil(size / 4096) * 4096;
    at += 512 + Math.ceil(size / 512) * 512;
  }
  return taken;
}

async function build() {
  if (!existsSync(join(server, "web/index.html")))
    throw new Error("Run `pnpm build` and `pnpm --filter openworkspace.io build` first.");
  const system = { darwin: "macos", win32: "windows", linux: "linux" }[process.platform as string];
  // Neither Univer nor SQLite's driver has native code for Windows on ARM, which runs what is made for x64.
  const archs: DesktopArch[] =
    system === "windows" ? ["x86_64", "aarch64"] : [process.arch === "arm64" ? "aarch64" : "x86_64"];
  const out = resolve(values.out ?? join(root, ".data/local"));
  const files: Files = new Map();
  const work = mkdtempSync(join(tmpdir(), "ows-local-"));
  let notices: Buffer;
  try {
    const node = await nodeRelease(work);
    const program = process.platform === "win32" ? "node.exe" : "node";
    files.set(`runtime/${program}`, readFileSync(join(node, process.platform === "win32" ? "" : "bin", program)));
    files.set("NODE-LICENSE", readFileSync(join(node, "LICENSE")));
    // The page has these of the system it was built on. The native code here is this one's.
    execFileSync(process.execPath, [join(root, "scripts/licenses.mjs"), "--notices", join(work, "notices")]);
    notices = readFileSync(join(work, "notices"));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  await bundle(files);
  named(files);
  for (const name of filesOf(join(server, "web")))
    files.set(`web/${unix(name)}`, readFileSync(join(server, "web", name)));
  files.set("web/third-party-licenses.txt", notices);
  for (const name of ["LICENSE", "NOTICE"]) files.set(name, readFileSync(join(server, name)));
  const about = { name: "open-workspace-local", version, type: "module", license: "Apache-2.0", private: true };
  files.set("package.json", Buffer.from(`${JSON.stringify(about)}\n`));
  files.set("app/package.json", Buffer.from(`${JSON.stringify({ type: "module", version })}\n`));
  files.set(
    "start.mjs",
    Buffer.from('import { startLocal } from "./app/local.js";\n\nawait startLocal(import.meta.dirname);\n'),
  );
  mkdirSync(out, { recursive: true });
  const archive = pack(files);
  const unpacked = [...files.values()].reduce((total, { length }) => total + length, 0);
  for (const arch of archs) {
    const name = `open-workspace-local-${version}-${system}-${arch}.tar.gz`;
    writeFileSync(join(out, name), archive);
    console.log(`${join(out, name)}: ${mb(archive.length)}, ${files.size} files of ${mb(unpacked)}`);
  }
}
const mb = (bytes: number) => `${(bytes / 1e6).toFixed(1)} MB`;

function manifest(folder: string | undefined) {
  if (!folder) throw new Error("Name the folder that holds the archives.");
  const packages: LocalPackage[] = [];
  for (const name of readdirSync(folder).toSorted()) {
    const parts = /^open-workspace-local-(.+)-(macos|windows|linux)-(aarch64|x86_64)\.tar\.gz$/.exec(name);
    if (parts?.[1] !== version) continue;
    const bytes = readFileSync(join(folder, name));
    packages.push({
      name,
      system: parts[2] as DesktopSystem,
      arch: parts[3] as DesktopArch,
      size: bytes.length,
      unpacked: unpackedSize(bytes),
      sha256: createHash("sha256").update(bytes).digest("hex"),
    });
  }
  if (!packages.length) throw new Error(`There is no archive of version ${version} in ${folder}.`);
  const text: LocalManifest = { product: "open-workspace-local", version, packages };
  const signed = writeSigned(folder, LOCAL_MANIFEST, LOCAL_SIGNATURE, `${JSON.stringify(text, null, 2)}\n`);
  console.log(
    `${packages.length} archives are described${signed ? " and signed." : ". No OWS_RELEASE_SIGNING_KEY: no client takes them."}`,
  );
}

if (command === "manifest") manifest(described);
else if (command === "build") await build();
else throw new Error(`There is no command ${command}.`);
