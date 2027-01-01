import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { cp, copyFile, readFile, readdir, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
// The installed CLI is transpiled. Its builder records the checkout's exact tag before that transformation.
function releaseTag(): string {
  if (import.meta.url.endsWith(".js")) {
    return JSON.parse(readFileSync(new URL("../../../package.json", import.meta.url), "utf8")).recorderRelease;
  }
  const digest = createHash("sha256");
  for (const file of ["./recorder-build.ts", "../../../scripts/build-recorder-tools.ts"]) {
    digest.update(readFileSync(new URL(file, import.meta.url), "utf8").replaceAll("\r\n", "\n")).update("\0");
  }
  return "recorder-ffmpeg-9.1-" + digest.digest("hex").slice(0, 20);
}
export const recorderRelease = releaseTag();
export const recorderSources = [
  {
    name: "ffmpeg-9.1",
    file: "ffmpeg-9.1.tar.xz",
    url: "https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz",
    sha256: "1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433",
  },
  {
    name: "opus-1.6.1",
    file: "opus-1.6.1.tar.gz",
    url: "https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz",
    sha256: "6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1",
  },
  {
    name: "libvpx-1.17.0",
    file: "libvpx-1.17.0.tar.gz",
    url: "https://codeload.github.com/webmproject/libvpx/tar.gz/refs/tags/v1.17.0",
    sha256: "1020f184046187baa2985dbde38e0691f49c44088bca7a1842b0236c6081dc0a",
  },
  {
    name: "openh264-2.7.0",
    file: "openh264-2.7.0.tar.gz",
    url: "https://codeload.github.com/cisco/openh264/tar.gz/refs/tags/v2.7.0",
    sha256: "5178775c8b440073e70920e97d195efff721c0e56d0a78cc82c919e95d54924d",
  },
] as const;

export async function downloadVerified(fetcher: typeof fetch, url: string, sha256: string, path: string) {
  const response = await fetcher(url, { signal: AbortSignal.timeout(600_000) });
  if (!response.ok || !response.body) throw new Error(`Recorder download failed (HTTP ${response.status}).`);
  const hash = createHash("sha256");
  async function* chunks(body: NonNullable<Response["body"]>) {
    for await (const chunk of body) {
      hash.update(chunk);
      yield chunk;
    }
  }
  await writeFile(path, chunks(response.body), { flag: "wx" });
  if (hash.digest("hex") !== sha256) throw new Error("Recorder download failed SHA-256 verification.");
}

export const codecNotice = "OpenH264 Video Codec provided by Cisco Systems, Inc.";

// Digests of the unmodified modules published alongside the Cisco 2.7.0 release.
const modules: Record<string, [string, string, string]> = {
  "darwin-arm64": [
    "libopenh264-2.7.0-mac-arm64.dylib",
    "libopenh264.8.dylib",
    "2e1ae3cd10c08328ca03a1f304fd2a1a2a7e5658c6d5a8582101a963f7995ef0",
  ],
  "darwin-x64": [
    "libopenh264-2.7.0-mac-x64.dylib",
    "libopenh264.8.dylib",
    "31d38bcbe9348e9b44ca38dd08fa1e2af79ffce6521276449ef05e3cd39136f4",
  ],
  "linux-arm64": [
    "libopenh264-2.7.0-linux-arm64.8.so",
    "libopenh264.so.8",
    "9ac664b0154fd0868491c2a904397b8a05779874c0603b8b1f16ad15de1ffd82",
  ],
  "linux-x64": [
    "libopenh264-2.7.0-linux64.8.so",
    "libopenh264.so.8",
    "1522f873a482923c5ec018a4415e1866898197528828c50f90fd300c94620df3",
  ],
  "win32-x64": [
    "openh264-2.7.0-win64.dll",
    "openh264-2.7.0-win64.dll",
    "0ef5e7f3b38753b15c13afa0418d4d7805fa228e6adfd3e425bbf758cff1c288",
  ],
};
function codec() {
  const info = modules[process.platform + "-" + process.arch];
  if (!info) throw new Error("No Cisco OpenH264 module for this host. Configure an external recorder.");
  return info;
}

export async function verifyCodec(dir: string) {
  const [, name, digest] = codec();
  const bytes = await readFile(join(dir, "bin", name));
  if (createHash("sha256").update(bytes).digest("hex") !== digest)
    throw new Error("Cisco OpenH264 failed SHA-256 verification.");
}

/** The host downloads this separately. It must never travel inside a recorder archive. */
export async function installCodec(dir: string, fetcher: typeof fetch) {
  const [file, name] = codec();
  const response = await fetcher("https://ciscobinary.openh264.org/" + file + ".bz2", {
    redirect: "error",
    signal: AbortSignal.timeout(120_000),
  });
  if (!response.ok || !response.body) throw new Error("Cisco OpenH264 download failed (HTTP " + response.status + ").");
  const archive = join(dir, file + ".bz2");
  await mkdir(join(dir, "bin"), { recursive: true });
  async function* bounded(body: NonNullable<Response["body"]>) {
    let size = 0;
    for await (const chunk of body) {
      size += chunk.length;
      if (size > 2 * 1024 * 1024) throw new Error("Cisco module archive exceeds its size limit.");
      yield chunk;
    }
  }
  await writeFile(archive, bounded(response.body), { flag: "wx" });
  const options = { encoding: "buffer" as const, maxBuffer: 3 * 1024 * 1024, timeout: 30_000, windowsHide: true };
  const unpacked = await run("bzip2", ["-dc", archive], options).catch((error) => {
    if (process.platform !== "win32" || error.code !== "ENOENT") throw error;
    return run("7z", ["e", "-so", archive], options);
  });
  await writeFile(join(dir, "bin", name), unpacked.stdout, { flag: "wx" });
  await rm(archive);
  await verifyCodec(dir);
  await downloadVerified(
    fetcher,
    "https://www.openh264.org/BINARY_LICENSE.txt",
    "bd9f363c5ea11ef723d0304cddacb5273c43c0e1194097c7a045d05273635418",
    join(dir, "OpenH264-BINARY-LICENSE.txt"),
  );
}

/** Link only against the published ABI. No Cisco implementation is compiled or copied into FFmpeg. */
async function linkCodec(work: string, prefix: string, output: string, headers: string) {
  const [, name] = codec();
  const lib = join(work, "prefix/lib");
  await cp(join(work, headers, "codec/api/wels"), join(work, "prefix/include/wels"), { recursive: true });
  if (process.platform === "win32") {
    // Pass the versioned DLL name as an argument. The .def parser treats the dots as syntax.
    const symbols = [
      "WelsGetCodecVersion",
      "WelsGetCodecVersionEx",
      "WelsCreateDecoder",
      "WelsDestroyDecoder",
      "WelsCreateSVCEncoder",
      "WelsDestroySVCEncoder",
    ];
    await writeFile(join(lib, "openh264.def"), ["EXPORTS", ...symbols, ""].join("\n"));
    await run("dlltool", ["-m", "i386:x86-64", "-D", name, "-d", "openh264.def", "-l", "libopenh264.a"], { cwd: lib });
    const { stdout } = await run("nm", ["-g", "libopenh264.a"], { cwd: lib });
    if (!symbols.every((symbol) => stdout.includes(" T " + symbol)))
      throw new Error("Incomplete OpenH264 import library.");
  } else {
    await copyFile(
      join(output, "bin", name),
      join(lib, process.platform === "darwin" ? "libopenh264.dylib" : "libopenh264.so"),
    );
  }
  await writeFile(
    join(lib, "pkgconfig/openh264.pc"),
    [
      "Name: openh264",
      "Description: Cisco OpenH264",
      "Version: 2.7.0",
      "Cflags: -I" + prefix + "/include",
      "Libs: -L" + prefix + "/lib -lopenh264",
      "",
    ].join("\n"),
  );
}

/** The release builder and the source checkout use exactly the same inputs and configure flags. */
export async function buildRecorderTools(output: string, fetcher: typeof fetch, sources?: string) {
  const work = await mkdtemp(join(tmpdir(), "ows-ffmpeg-"));
  const windows = process.platform === "win32";
  const ext = windows ? ".exe" : "";
  try {
    const bin = join(output, "bin");
    await mkdir(bin, { recursive: true });
    await installCodec(output, fetcher);
    const env = {
      ...Object.fromEntries(
        Object.entries(process.env).filter(([key]) =>
          /^(PATH|HOME|SYSTEMROOT|WINDIR|TEMP|TMP|TMPDIR|LANG|MSYSTEM|SDKROOT|MACOSX_DEPLOYMENT_TARGET)$/i.test(key),
        ),
      ),
      PKG_CONFIG_PATH: "",
      PKG_CONFIG_LIBDIR: join(work, "prefix/lib/pkgconfig").replaceAll("\\", "/"),
      ...(windows ? { LDFLAGS: "-static-libgcc" } : {}),
    };
    const prefix = windows ? (await run("cygpath", ["-u", join(work, "prefix")])).stdout.trim() : join(work, "prefix");
    const build = async (source: string, args: string[], target: string) => {
      const cwd = join(work, source);
      const options = { cwd, env, maxBuffer: 8 * 1024 * 1024 };
      try {
        await run("sh", ["./configure", "--prefix=" + prefix, ...args], options);
      } catch (error) {
        const log = await readFile(join(cwd, "ffbuild/config.log"), "utf8").catch(() => "");
        if (log) console.error(log.split("\n").slice(-28).join("\n"));
        throw error;
      }
      await run("make", [process.env.GITHUB_ACTIONS ? "-j4" : "-j2", target], options);
    };
    for (const source of recorderSources) {
      const archive = join(work, source.file);
      await downloadVerified(fetcher, source.url, source.sha256, archive);
      if (sources) await copyFile(archive, join(sources, source.file));
      await run("tar", ["-xf", source.file], { cwd: work });
    }
    const [ffmpeg, opus, vpx, openh264] = recorderSources.map((source) => source.name);
    await build(opus, ["--disable-shared", "--disable-extra-programs", "--disable-doc"], "install");
    await build(
      vpx,
      [
        "--target=generic-gnu",
        "--disable-examples",
        "--disable-tools",
        "--disable-docs",
        "--disable-unit-tests",
        "--disable-vp9",
      ],
      "install",
    );
    await linkCodec(work, prefix, output, openh264);
    if (windows) {
      // The MSYS shell uses /tmp, but native pkgconf and GCC require drive-qualified paths.
      const native = join(work, "prefix").replaceAll("\\", "/");
      for (const file of await readdir(env.PKG_CONFIG_LIBDIR)) {
        if (!file.endsWith(".pc")) continue;
        const path = join(env.PKG_CONFIG_LIBDIR, file);
        await writeFile(path, (await readFile(path, "utf8")).replaceAll(prefix, native));
      }
    }
    await build(
      ffmpeg,
      [
        "--disable-autodetect",
        ...(windows ? ["--extra-cflags=-I" + prefix + "/include", "--extra-ldflags=-L" + prefix + "/lib -static"] : []),
        ...(process.platform === "darwin" ? ["--extra-ldflags=-Wl,-headerpad_max_install_names"] : []),
        "--disable-gpl",
        "--disable-nonfree",
        "--disable-debug",
        "--disable-x86asm",
        "--disable-doc",
        "--disable-ffplay",
        "--disable-everything",
        "--pkg-config-flags=--static",
        "--enable-libopus",
        "--enable-libvpx",
        "--enable-libopenh264",
        "--enable-decoder=libopenh264,libvpx_vp8,vp8,vp9,opus,libopus,flac,pcm_s24le,pcm_s16le,pcm_f64le,pcm_u8",
        "--enable-encoder=libopenh264,libvpx_vp8,libopus,flac,pcm_s24le",
        "--enable-parser=opus,vp8,vp9,h264,flac",
        "--enable-protocol=file,pipe,udp,rtp,srtp,crypto",
        "--enable-demuxer=mov,concat,sdp,rtp,ogg,matroska,flac,pcm_s24le",
        "--enable-muxer=mp4,segment,webm,matroska,ogg,flac,pcm_s24le,rtp",
        "--enable-indev=lavfi",
        "--enable-filter=aresample,anullsrc,anoisesrc,sine,asetpts,adelay,amix,apad,atrim,aformat,alimiter,scale,setsar,pad,overlay,format,color,setpts,trim,fps,geq,alphamerge",
        "--enable-bsf=extract_extradata,h264_mp4toannexb",
      ],
      "install",
    );
    for (const name of ["ffmpeg", "ffprobe"]) {
      const path = join(bin, name + ext);
      await copyFile(join(work, "prefix/bin", name + ext), path);
      if (process.platform === "darwin") {
        await run("install_name_tool", [
          "-change",
          "/usr/local/lib/libopenh264.8.dylib",
          "@loader_path/libopenh264.8.dylib",
          path,
        ]);
        await run("codesign", ["--force", "-s", "-", path]);
      } else if (process.platform === "linux") {
        await run("patchelf", ["--set-rpath", "$ORIGIN", path]);
      }
    }
    const notices = [
      [ffmpeg, "COPYING.LGPLv2.1", "FFmpeg"],
      [opus, "COPYING", "Opus"],
      [vpx, "LICENSE", "libvpx"],
      [vpx, "PATENTS", "libvpx-patents"],
      [openh264, "LICENSE", "OpenH264"],
    ];
    for (const [dir, file, name] of notices) {
      await copyFile(join(work, dir, file), join(output, name + ".txt"));
    }
    await writeFile(
      join(output, "NOTICE.txt"),
      `FFmpeg 9.1 (LGPL-2.1-or-later), Opus 1.6.1, libvpx 1.17.0 and OpenH264 2.7.0 headers.\n${codecNotice} Downloaded separately at installation. See OpenH264-BINARY-LICENSE.txt.\nSources and build instructions: https://github.com/dream-num/openworkspace/releases/tag/${recorderRelease}\n` +
        recorderSources.map((s) => s.url).join("\n") +
        "\n",
    );
  } finally {
    await rm(work, { recursive: true, force: true });
  }
}
