// Builds a separately downloadable component of Desktop. The private static archive
// is a build input only. A release contains just the linked helper, never the library.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { gzipSync, brotliCompressSync, brotliDecompressSync } from "node:zlib";
import type { Manifest } from "vite";
import { writeSigned } from "./release-signing.ts";

const version = "1.7.0";
const source = "apps/desktop/preview";
const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const [action, destination, input] = process.argv.slice(2);
const folder = resolve(destination);
mkdirSync(folder, { recursive: true });

function helper() {
  const os = process.platform === "darwin" ? "macos" : process.platform === "win32" ? "windows" : "linux";
  const arch = process.arch === "arm64" ? "aarch64" : "x86_64";
  const target = os + "-" + arch;
  const windows = os === "windows";
  const name = `univer-exchange-import-v${version}-${target}.${windows ? "zip" : "tar.xz"}`;
  const work = mkdtempSync(join(tmpdir(), "ows-import-"));
  try {
    const archive = input ? resolve(input) : join(work, name);
    if (!input)
      execFileSync("curl", [
        "--fail",
        "--location",
        "--retry",
        "3",
        "--output",
        archive,
        `https://github.com/dream-num/univer-exchange-import/releases/download/v${version}/${name}`,
      ]);
    const expected = readFileSync(join(source, "SHA256SUMS"), "utf8").split(/\r?\n/);
    if (!expected.includes(hash(readFileSync(archive)) + "  " + name)) throw new Error("Wrong importer archive");
    // Git for Windows also ships GNU tar, which does not extract ZIP files.
    const tar = windows && process.env.SystemRoot ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
    execFileSync(tar, ["-xf", archive, "-C", work]);
    const exe = join(work, windows ? "preview.exe" : "preview");
    const links = windows
      ? ["-Ctarget-feature=+crt-static", "-lws2_32", "-luserenv", "-lbcrypt", "-lntdll"]
      : ["-lbz2", "-llzma", ...(os === "linux" ? ["-ldl", "-lm", "-lpthread"] : [])];
    execFileSync(
      "rustc",
      [
        "--edition=2024",
        "-Copt-level=s",
        "-Cstrip=symbols",
        "-L",
        work,
        ...links,
        resolve(source, "import.rs"),
        "-o",
        exe,
      ],
      { cwd: "apps/desktop", stdio: "inherit", env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: "13.0" } },
    );
    if (os === "macos" && process.env.OWS_CODESIGN_IDENTITY)
      execFileSync("codesign", [
        "--force",
        "--timestamp",
        "--options",
        "runtime",
        "--sign",
        process.env.OWS_CODESIGN_IDENTITY,
        exe,
      ]);
    const frame = execFileSync(exe, ["xlsx"], {
      input: readFileSync("tests/fixtures/sales-chart.xlsx"),
      timeout: 60_000,
      windowsHide: true,
      env: {},
    });
    if (frame.toString("ascii", 0, 4) !== "UWIR" || frame.readUInt32LE(4) !== 1 || frame.readUInt32LE(8) !== 0)
      throw new Error("Could not import the sample workbook");
    writeFileSync(join(folder, "import-" + target + ".br"), brotliCompressSync(readFileSync(exe)));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

// Vite can still emit assets discovered while it was transforming a module whose
// caller was later removed. Walk only the dependencies of the read-only entry.
function resources(directory: string) {
  const chunks: Manifest = JSON.parse(readFileSync(join(directory, ".vite/manifest.json"), "utf8"));
  const files = new Set(["index.html"]);
  function include(key: string) {
    const chunk = chunks[key];
    if (files.has(chunk.file)) return;
    files.add(chunk.file);
    for (const file of [...(chunk.css ?? []), ...(chunk.assets ?? [])]) files.add(file);
    for (const imported of [...(chunk.imports ?? []), ...(chunk.dynamicImports ?? [])]) include(imported);
  }
  include("index.html");
  return [...files].toSorted();
}

// A sequence of length-delimited paths and individually gzipped responses. The
// loopback server can stream a single asset without inflating the rest of Univer.
function viewer(directory: string) {
  const entries = new Map<string, Buffer[]>();
  for (const path of resources(directory)) {
    const name = Buffer.from(path);
    const bytes = gzipSync(readFileSync(join(directory, path)), { level: 9 });
    const header = Buffer.alloc(6);
    header.writeUInt16LE(name.length);
    header.writeUInt32LE(bytes.length, 2);
    // English and Simplified Chinese are built into the desktop. Additional SDK catalogs
    // have their own content hashes so changing the UI language only fetches that catalog.
    const tag = /^assets\/([a-z]{2}-[A-Z]{2})-.+\.js$/.exec(name.toString())?.[1];
    // The two Traditional Chinese locales import each other's resources, including lazy
    // fallback catalogs. They share a download, while the active language stays distinct.
    const locale = tag === "zh-HK" ? "zh-TW" : tag;
    const key = locale && locale !== "en-US" && locale !== "zh-CN" ? locale : "common";
    const group = entries.get(key) ?? [];
    group.push(header, name, bytes);
    entries.set(key, group);
  }
  const common = entries.get("common");
  if (!common) throw new Error("Missing viewer entry");
  entries.delete("common");
  const languages = Object.fromEntries([...entries].map(([locale, parts]) => [locale, pack(parts)]));
  if (languages["zh-TW"]) languages["zh-HK"] = languages["zh-TW"];
  return { viewer: pack(common), languages };
}
function pack(parts: Buffer[]) {
  const bytes = Buffer.concat(parts);
  const name = "viewer-" + hash(bytes) + ".pack";
  writeFileSync(join(folder, name), bytes);
  return { name, size: bytes.length, sha256: hash(bytes) };
}

function manifest(single: boolean) {
  const sdk = JSON.parse(readFileSync("package.json", "utf8")).dependencies["@univerjs/core"];
  if (sdk !== version) throw new Error("Update the converter and viewer together");
  const files = readdirSync(folder);
  const packages = files.flatMap((name) => {
    const match = /^import-(macos|windows|linux)-(x86_64|aarch64)\.br$/.exec(name);
    if (!match) return [];
    const bytes = readFileSync(join(folder, name));
    const executable = brotliDecompressSync(bytes);
    return [
      {
        system: match[1],
        arch: match[2],
        name,
        size: bytes.length,
        sha256: hash(bytes),
        executableSize: executable.length,
        executableSha256: hash(executable),
      },
    ];
  });
  if (!packages.length || (!single && packages.length !== 6)) throw new Error("Missing desktop converters");
  const text =
    JSON.stringify(
      {
        product: "open-workspace-preview",
        protocol: 1,
        version,
        editorVersion: sdk,
        ...viewer(resolve(input)),
        packages,
      },
      null,
      2,
    ) + "\n";
  if (!writeSigned(folder, "converter.json", "converter.json.sig", text))
    throw new Error("A signed preview release is required");
}

if (action === "helper") helper();
else if (action === "manifest" || action === "test-manifest") manifest(action === "test-manifest");
else throw new Error("Expected helper or manifest");
