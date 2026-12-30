import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import type { TestContext } from "node:test";
import {
  DESKTOP_DOWNLOADS,
  DESKTOP_MANIFEST,
  DESKTOP_REPORT_LENGTH,
  DESKTOP_SIGNATURE,
  desktopRoutes,
} from "@open-workspace/core/desktop";
import type { DesktopManifest } from "@open-workspace/core/desktop";
import { desktopRelease } from "@open-workspace/server-core/desktop-release";
import fastify from "fastify";
import { accountsServerOn } from "./testing.ts";

/*
 * The desktop client a workspace gives out, and the report of one that ended (DT9), over HTTP. The scenarios are in
 * apps/desktop/DESIGN.md.
 *
 * DAT-26, the server's half: the release as it was signed, its packages from here or from where they are published.
 * DAT-28, the server's half: a report the person sends reaches those who run the workspace, and the audit does not hold it.
 */

const name = "open-workspace-0.2.0-macos-aarch64.dmg";
const described: DesktopManifest = {
  product: "open-workspace-desktop",
  version: "0.2.0",
  packages: [{ name, system: "macos", arch: "aarch64", kind: "dmg", size: 7, sha256: "a".repeat(64) }],
};

async function folder(context: TestContext, files: Record<string, string>) {
  const path = await mkdtemp(join(tmpdir(), "workspace-desktop-release-"));
  context.after(() => rm(path, { recursive: true, force: true }));
  for (const [file, text] of Object.entries(files)) await writeFile(join(path, file), text);
  return path;
}

test("DAT-26: a workspace gives out the release as it was signed, and its packages", async (context) => {
  // The text is given as it lies there, since the signature is over its bytes.
  const manifest = JSON.stringify(described, null, 3) + "\n";
  const files = await folder(context, {
    [DESKTOP_MANIFEST]: manifest,
    [DESKTOP_SIGNATURE]: "c2lnbmVk\n",
    [name]: "package",
    "secret.txt": "not for anyone",
  });
  const { call } = await accountsServerOn(context, "sqlite", { WORKSPACE_DESKTOP_PACKAGES: files });

  const release = await call("GET", desktopRoutes.release);
  assert.deepEqual([release.status, release.body], [200, { manifest, signature: "c2lnbmVk" }]);
  const optional = await call("GET", desktopRoutes.availableRelease);
  assert.deepEqual([optional.status, optional.body], [200, release.body]);
  const taken = await call("GET", `${desktopRoutes.packages}/${name}`);
  assert.deepEqual(
    [taken.status, taken.headers["content-length"], taken.headers["content-disposition"]],
    [200, "7", `attachment; filename="${name}"`],
  );

  // Only what the manifest names is given out, whatever else lies there.
  for (const other of ["secret.txt", DESKTOP_MANIFEST, "..%2Fsecret.txt", "%2Fetc%2Fpasswd"]) {
    assert.equal((await call("GET", `${desktopRoutes.packages}/${other}`)).status, 404, other);
  }
});

test("DAT-26: a package that is not here is had where the project publishes it", async (context) => {
  const files = await folder(context, { [DESKTOP_MANIFEST]: JSON.stringify(described) });
  const { call } = await accountsServerOn(context, "sqlite", { WORKSPACE_DESKTOP_PACKAGES: files });
  const release = await call("GET", desktopRoutes.release);
  assert.equal("signature" in release.body, false);
  const elsewhere = await call("GET", `${desktopRoutes.packages}/${name}`);
  assert.deepEqual([elsewhere.status, elsewhere.headers.location], [302, `${DESKTOP_DOWNLOADS}/v0.2.0/${name}`]);
});

test("DAT-26: the Windows installer is saved under the workspace's address, and is the same file", async (context) => {
  const exe = "open-workspace-0.2.0-windows-x86_64.exe";
  const packages: DesktopManifest["packages"] = [
    described.packages[0],
    { name: exe, system: "windows", arch: "x86_64", kind: "exe", size: 9, sha256: "b".repeat(64) },
  ];
  const manifest = JSON.stringify({ ...described, packages });
  const files = await folder(context, { [DESKTOP_MANIFEST]: manifest, [name]: "package", [exe]: "installer" });
  const { call } = await accountsServerOn(context, "sqlite", {
    WORKSPACE_DESKTOP_PACKAGES: files,
    WORKSPACE_URL: "https://office.example.com",
  });
  const taken = async (file: string, headers = {}) => {
    const answer = await call("GET", `${desktopRoutes.packages}/${file}`, undefined, headers);
    return [answer.status, answer.headers["content-length"], answer.body, answer.headers["content-disposition"]];
  };
  const installer = [200, "9", "installer", 'attachment; filename="Open-Workspace-office.example.com-setup.exe"'];
  assert.deepEqual(await taken(exe), installer);
  // Whoever asks cannot have another workspace written into it.
  assert.deepEqual(await taken(exe, { host: "elsewhere.example" }), installer);
  assert.equal((await call("GET", desktopRoutes.release)).body.manifest, manifest);
  assert.deepEqual(await taken(name), [200, "7", "package", `attachment; filename="${name}"`]);

  // An address that no file can be named after leaves the package its own name.
  const bare = fastify();
  context.after(() => bare.close());
  desktopRelease(files, "http://[::1]:4999").serve(bare);
  const numbered = await bare.inject(`${desktopRoutes.packages}/${exe}`);
  assert.equal(numbered.headers["content-disposition"], `attachment; filename="${exe}"`);
});

test("DAT-26: a workspace without a release, or with one that is none, gives out nothing", async (context) => {
  const wrong = { ...described, packages: [{ ...described.packages[0], name: "../client.dmg" }] };
  for (const text of [
    undefined,
    "no json",
    JSON.stringify(wrong),
    JSON.stringify({ ...described, product: "another" }),
  ]) {
    const files = await folder(context, text === undefined ? {} : { [DESKTOP_MANIFEST]: text });
    const { call } = await accountsServerOn(context, "sqlite", { WORKSPACE_DESKTOP_PACKAGES: files });
    assert.equal((await call("GET", desktopRoutes.release)).status, 404, text);
    assert.equal((await call("GET", desktopRoutes.availableRelease)).status, 204, text);
    assert.equal((await call("GET", `${desktopRoutes.packages}/${name}`)).status, 404, text);
  }
});

for (const engine of ["sqlite", "postgres"] as const) {
  test(`DAT-28 on ${engine === "sqlite" ? "SQLite" : "PostgreSQL"}: a report reaches those who run the workspace, and the audit does not hold it`, async (context) => {
    const { capability, person } = await accountsServerOn(context, engine);
    const grace = await person("grace", "member"),
      ada = await person("ada", "member"),
      hedy = await person("hedy", "admin");
    const report = "index out of bounds\n  0: ows_ui::parts::row";
    const sent = await capability("identity.desktop.report", { system: "linux", version: "0.1.0", report }, grace);
    assert.deepEqual([sent.status, sent.body], [200, { sent: true }]);
    const told = async (who: typeof hedy) =>
      (await capability("workspace.event.list", { types: ["identity.desktop.ended"], limit: 10 }, who)).body.events as {
        data: object;
      }[];
    assert.deepEqual(
      (await told(hedy)).map((event) => event.data),
      [{ user: "grace", system: "linux", version: "0.1.0", report }],
    );
    assert.deepEqual(await told(ada), [], "it is not another member's to read");
    const audited = JSON.stringify(
      (await capability("admin.audit.list", { capability: "identity.desktop.report" }, hedy)).body,
    );
    assert.match(audited, /identity\.desktop\.report/);
    assert.doesNotMatch(audited, /index out of bounds/);
    const long = await capability(
      "identity.desktop.report",
      { system: "linux", version: "0.1.0", report: "x".repeat(DESKTOP_REPORT_LENGTH + 1) },
      grace,
    );
    assert.equal(long.status, 400);
  });
}

test("Local Office components require a signed inventory and never redirect outside the workspace", async (context) => {
  const sha256 = "b".repeat(64);
  const viewer = { name: `viewer-${sha256}.pack`, size: 6, sha256 };
  const helper = { name: "import-linux-x86_64.br", size: 4, sha256 };
  const manifest =
    JSON.stringify({ product: "open-workspace-preview", viewer, packages: [helper], languages: {} }, null, 2) + "\n";
  const files = await folder(context, {
    "converter.json": manifest,
    [viewer.name]: "viewer",
    [helper.name]: "code",
    ignored: "private",
  });
  const app = fastify();
  context.after(() => app.close());
  desktopRelease(files, "http://localhost").serve(app);
  const url = desktopRoutes.converter;
  assert.equal((await app.inject(url)).statusCode, 404);
  await writeFile(join(files, "converter.json.sig"), "signed\n");
  assert.deepEqual((await app.inject(url)).json(), { manifest, signature: "signed" });
  for (const asset of [viewer, helper]) {
    const response = await app.inject(url + "/" + asset.name);
    assert.equal(response.statusCode, 200);
    assert.equal(response.headers["content-length"], String(asset.size));
    assert.equal(response.headers["content-encoding"], undefined);
    assert.match(String(response.headers["cache-control"]), /no-transform/);
  }
  await writeFile(join(files, helper.name), "truncated");
  for (const missing of [helper.name, "import-macos-aarch64.br", "ignored", "converter.json.sig"]) {
    const response = await app.inject(url + "/" + missing);
    assert.equal(response.statusCode, 404);
    assert.equal(response.headers.location, undefined);
  }
});
