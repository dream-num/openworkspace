import assert from "node:assert/strict";
import { mkdtemp, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { PassThrough } from "node:stream";
import { test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compose } from "../apps/api/src/server.ts";
import { removeTestDirectory } from "../platform/database/src/testing/directory.ts";
import { startTestPostgres } from "../platform/database/src/testing/postgres.ts";
import { readConfig } from "../platform/server-core/src/config.ts";
import { choose, installedFeatures, without } from "./features.mjs";
import { moduleLists } from "./modules.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const features = ["chat", "meet", "rtc", "recording", "transcription", "minutes"];

test("removing a prerequisite drops its dependent features and keeps text chat (RAT-36)", () => {
  const { features: definitions, selected } = installedFeatures(root, { WORKSPACE_FEATURES: "chat,meet,minutes" });
  assert.deepEqual(
    features.filter((id) => selected.has(id)),
    features,
  );
  assert.deepEqual(
    features.filter((id) => without(definitions, selected, "recording").has(id)),
    ["chat", "meet", "rtc"],
  );
  assert.deepEqual(
    features.filter((id) => without(definitions, selected, "rtc").has(id)),
    ["chat"],
  );
});

test("the installer tells the person choosing Meet or Recording that it needs Calls (RAT-36)", async () => {
  const { features: definitions, selected } = installedFeatures(root, { WORKSPACE_FEATURES: "chat" });
  const stdin = new PassThrough();
  stdin.setRawMode = () => {};
  let screen = "";
  const selection = choose(
    definitions,
    selected,
    {
      stdin,
      stdout: {
        columns: 160,
        write: (text) => {
          screen += text;
        },
      },
    },
    "en-US",
  );
  stdin.end("\r");
  assert.deepEqual(await selection, selected);
  assert.match(screen, /Meet \([^)]*needs Calls|会议 \([^)]*需要 通话/);
  assert.match(screen, /Recording \([^)]*needs Calls|录制 \([^)]*需要 通话/);
});

for (const engine of ["sqlite", "postgres"])
  test(`${engine}: install-time selections compose and publish only their features (RAT-36)`, async (context) => {
    const pg = engine === "postgres" ? await startTestPostgres() : undefined;
    try {
      for (const [choice, expected] of [
        ["chat", ["chat"]],
        ["meet", ["meet", "rtc"]],
        ["rtc", ["rtc"]],
        ["recording", ["rtc", "recording"]],
      ])
        await context.test(choice, async () => {
          const directory = await mkdtemp(join(tmpdir(), "rtc-install-"));
          try {
            const { selected } = installedFeatures(root, { WORKSPACE_FEATURES: choice });
            const { written, problems } = moduleLists(root, selected);
            assert.deepEqual(problems, []);
            assert.deepEqual(
              features.filter((id) => selected.has(id)),
              expected,
            );
            const clientList = written.find((row) => row.file === "apps/web/src/apps/modules.ts").text;
            for (const product of ["meet", "chat"]) {
              assert.equal(clientList.includes(`/modules/${product}/client/`), expected.includes(product));
            }
            // Import the actual generated entry, without modifying the installation shared with other tests.
            await symlink(join(root, "apps/api/node_modules"), join(directory, "node_modules"), "junction");
            const entry = join(directory, "modules.mts");
            const registry = written.find((row) => row.file === "apps/api/src/modules.ts");
            const location = dirname(join(root, registry.file));
            const isolated = registry.text.replace(
              /from "(\.[^"]+)"/g,
              (_match, relative) => `from "${pathToFileURL(resolve(location, relative)).href}"`,
            );
            await writeFile(entry, isolated);
            const { installed } = await import(pathToFileURL(entry).href);
            const config = readConfig({
              WORKSPACE_DATA: directory,
              WORKSPACE_WORKER: "off",
              ...(pg ? { WORKSPACE_DATABASE: "postgres", WORKSPACE_DATABASE_URL: await pg.database() } : {}),
            });
            const missing = expected.includes("rtc") ? "transcription" : "rtc";
            await assert.rejects(
              compose({ ...config, modules: [missing] }, installed),
              new RegExp(`names ${missing}, which this server does not have`),
            );
            const server = await compose(config, installed);
            try {
              const post = (id, payload) =>
                server.app.inject({ method: "POST", url: `/workspace-api/capabilities/${id}`, payload });
              assert.deepEqual((await server.app.inject("/workspace-api/health/ready")).json(), { ready: true });
              const rows = (await post("workspace.module.list", {})).json();
              assert.deepEqual(
                features.filter((id) => rows.some((row) => row.id === id)),
                expected,
              );
              const catalog = (await server.app.inject("/workspace-api/capabilities")).json();
              const settings = (await post("admin.setting.list", { scope: "deployment" })).json();
              for (const absent of features.filter((id) => !expected.includes(id))) {
                assert.ok(!catalog.some((row) => row.id.startsWith(`${absent}.`)), absent);
                assert.ok(!settings.some((row) => row.key.startsWith(`${absent}.`)), absent);
              }
              if (expected.includes("rtc")) {
                assert.equal(settings.find((row) => row.key === "rtc.mediaUrl").type, "url");
                assert.equal(settings.find((row) => row.key === "rtc.turnSecret").type, "secret");
              }
              if (expected.includes("recording")) {
                assert.equal(settings.find((row) => row.key === "recording.allowed").effective.value, false);
                const change = (key, value) => post("admin.setting.change", { key, value, expectedVersion: 0 });
                const format = { key: "recording.outputFormat", deployment: true, expectedVersion: 0, value: "webm" };
                assert.equal(settings.find((row) => row.key === format.key).effective.value, "mp4");
                assert.equal((await change(format.key, "webm")).statusCode, 403);
                assert.equal((await post("admin.setting.change", { ...format, value: "avi" })).statusCode, 400);
                assert.equal((await post("admin.setting.change", format)).json().effective.value, "webm");
                const saved = (await post("admin.setting.list", { scope: "organization" }))
                  .json()
                  .find((row) => row.key === format.key);
                assert.equal(saved.effective.value, "webm");
                assert.equal(saved.own.version, 1);
                assert.equal((await change("recording.allowed", true)).statusCode, 403);
                const deployment = { deployment: true, key: "recording.allowed", value: true, expectedVersion: 0 };
                assert.equal((await post("admin.setting.preview", deployment)).json().value, true);
                const allowed = await post("admin.setting.change", deployment);
                assert.equal(allowed.statusCode, 200, allowed.body);
                assert.equal(allowed.json().effective.source, "installation");
                const read = async () =>
                  (await post("admin.setting.list", { scope: "organization" }))
                    .json()
                    .find((row) => row.key === deployment.key);
                assert.equal((await read()).effective.value, true);
                assert.equal((await read()).deployment.own.version, 1);
                assert.equal((await change("recording.allowed", false)).json().effective.value, false);
                assert.equal((await read()).deployment.allowed, true);
                assert.equal((await post("admin.setting.change", deployment)).statusCode, 409);
                assert.equal((await change("workspace.mcpAdministration", true)).statusCode, 200);
                const reset = await server.app.inject({
                  method: "POST",
                  url: "/workspace-api/mcp?toolsets=all",
                  headers: { host: `localhost:${config.port}`, accept: "application/json, text/event-stream" },
                  payload: {
                    jsonrpc: "2.0",
                    id: 1,
                    method: "tools/call",
                    params: {
                      name: "admin_setting_change",
                      arguments: { key: deployment.key, deployment: true, expectedVersion: 1 },
                    },
                  },
                });
                assert.equal(reset.statusCode, 200, reset.body);
                assert.ok(!reset.json().result?.isError && !reset.json().error, reset.body);
                assert.equal((await read()).deployment.allowed, false);
                assert.equal((await change("recording.retentionDays", 0)).statusCode, 400);
                assert.equal((await change("recording.retentionDays", 14)).json().effective.value, 14);
              }
            } finally {
              await server.close();
            }
          } finally {
            removeTestDirectory(directory);
          }
        });
    } finally {
      await pg?.stop();
    }
  });
