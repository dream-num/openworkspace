import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { request } from "node:http";
import { createServer } from "node:net";
import { networkInterfaces, tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as wait } from "node:timers/promises";
/*
 * What the desktop client does with the archive of a workspace for a person's own computer, on the system it is for:
 * unpacks it, starts it with and without the sample company, uses it and ends it (apps/server/DESIGN.md, "On one's own
 * computer"). It needs nothing but Node.js and the archive that local-package.ts made:
 *
 *   node scripts/test-local-package.ts <archive>
 */
import { desktopRoutes } from "../platform/core/src/desktop.ts";
import type { LocalSign } from "../platform/core/src/desktop.ts";
import { LIVE_PROTOCOL, LIVE_ROUTE } from "../platform/core/src/live.ts";

const archive = process.argv[2] ?? "";
assert.ok(existsSync(archive), "Name an archive that local-package.ts made.");
const windows = process.platform === "win32";
const HOST = "127.0.0.1";
const work = mkdtempSync(join(process.env.RUNNER_TEMP ?? tmpdir(), "ows-local-"));
/** As a person's folder may be named, with a space and letters of another script. */
const program = join(work, "Eigener Rechner \u7535\u8111 \u{1f4c1}");
const home = join(work, "home");
// Windows known-folder lookup checks the profile tree even when the environment variables are set.
const roaming = windows ? join(home, "AppData", "Roaming") : home;
const local = windows ? join(home, "AppData", "Local") : home;
for (const folder of [program, roaming, local]) mkdirSync(folder, { recursive: true });

const everyFile = (folder: string) =>
  (readdirSync(folder, { recursive: true }) as string[])
    .toSorted()
    .map((name) => `${name} ${statSync(join(folder, name)).mtimeMs}`);

async function listen(port: number) {
  const server = createServer().listen(port, HOST);
  await once(server, "listening");
  return server;
}
/** The first port from the one the client begins with that nothing listens on. */
async function freePort(port = 3480): Promise<number> {
  try {
    const server = await listen(port);
    server.close();
    await once(server, "close");
    return port;
  } catch {
    return freePort(port + 1);
  }
}

const person = ["--language", "zh-CN", "--time-zone", "Asia/Shanghai"];
const started: ChildProcess[] = [];
/** Starts the workspace as the client does. Its signs are read one after the other. */
function start(data: string, port: number, ...more: string[]) {
  const began = performance.now();
  const child = spawn(
    join(program, "runtime", windows ? "node.exe" : "node"),
    [join(program, "start.mjs"), "--data", join(work, data), "--port", String(port), ...person, ...more],
    {
      cwd: program,
      stdio: ["pipe", "pipe", "ignore"],
      env: {
        ...process.env,
        HOME: home,
        USERPROFILE: home,
        APPDATA: roaming,
        LOCALAPPDATA: local,
        TMPDIR: home,
        TEMP: home,
      },
    },
  );
  started.push(child);
  // Closing the input of a process that has already ended says so here.
  child.stdin.on("error", () => undefined);
  const ended = new Promise<number | null>((done) => child.once("exit", done));
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  async function next(): Promise<LocalSign | undefined> {
    const { value, done } = await lines.next();
    return done ? undefined : JSON.parse(value);
  }
  return {
    child,
    ended,
    next,
    /** Every sign until it is ready or has failed. */
    async signs() {
      const said: LocalSign[] = [];
      for (let sign = await next(); sign; sign = await next()) {
        said.push(sign);
        if (!("step" in sign)) break;
      }
      return { said, last: said.at(-1), seconds: ((performance.now() - began) / 1000).toFixed(1) };
    },
    /** Closes the input, which is how the client ends it, and waits as long as the client does. */
    async end() {
      child.stdin.end();
      assert.equal(await Promise.race([ended, wait(10_000, "nothing", { ref: false })]), 0, "it ends by itself");
    },
  };
}

/** The processes that run from the unpacked archive. */
function running() {
  const said = windows
    ? execFileSync(
        "powershell",
        ["-NoProfile", "-Command", "Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }"],
        { encoding: "utf8" },
      )
    : execFileSync("ps", ["-Ao", "command"], { encoding: "utf8" });
  // Some systems write the letters of another script as numbers here.
  return said.split("\n").filter((line) => line.includes(basename(work)));
}

/** Asks the workspace with whatever headers, which `fetch` would not send. */
function ask(port: number, path: string, headers: Record<string, string> = {}, body?: string) {
  return new Promise<{ status: number; headers: Record<string, unknown>; text: string }>((done, fail) => {
    const asked = request({ host: HOST, port, path, method: body === undefined ? "GET" : "POST", headers });
    asked.on("response", (answer) => {
      let text = "";
      answer.setEncoding("utf8").on("data", (part) => (text += part));
      answer.on("end", () => done({ status: answer.statusCode!, headers: answer.headers, text }));
    });
    asked.on("upgrade", (answer, socket) => {
      socket.destroy();
      done({ status: answer.statusCode!, headers: answer.headers, text: "" });
    });
    asked.on("error", fail).end(body);
  });
}
const calls = (port: number) =>
  async function call(id: string, input: object = {}) {
    const headers = { "content-type": "application/json", origin: `http://${HOST}:${port}` };
    const { status, text } = await ask(port, `/workspace-api/capabilities/${id}`, headers, JSON.stringify(input));
    assert.equal(status, 200, `${id}: ${text.slice(0, 500)}`);
    return JSON.parse(text);
  };

/** Whether a page of `origin` is given the channel that tells of changes. It is told why where it is not. */
async function live(port: number, origin: string) {
  const options = { protocols: [LIVE_PROTOCOL], headers: { origin } };
  // The type is the browser's, which has no headers.
  const socket = new WebSocket(`ws://${HOST}:${port}${LIVE_ROUTE}`, options as unknown as string[]);
  const closed = new Promise<boolean>((done) => socket.addEventListener("close", () => done(false)));
  await new Promise((done) => socket.addEventListener("open", done));
  const open = await Promise.race([closed, wait(500, true)]);
  socket.close();
  return open;
}

/** What only the person at this computer may do is refused to every other page. */
async function keepsToItself(port: number) {
  const own = `${HOST}:${port}`;
  const list = "/workspace-api/capabilities/chat.conversation.list";
  const json = { "content-type": "application/json" };
  const socket = {
    connection: "Upgrade",
    upgrade: "websocket",
    "sec-websocket-version": "13",
    "sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==",
  };
  for (const host of [own, `localhost:${port}`]) {
    assert.equal((await ask(port, "/", { host })).status, 200, host);
    assert.equal((await ask(port, list, { ...json, host, origin: `http://${host}` }, "{}")).status, 200, host);
  }
  assert.equal(await live(port, `http://${own}`), true);
  for (const host of [`pages.example:${port}`, "pages.example"])
    for (const [path, headers, body] of [
      ["/", {}],
      ["/workspace-api/files", {}],
      ["/universer-api/", {}],
      [list, { ...json, origin: `http://${host}` }, "{}"],
      [LIVE_ROUTE, { ...socket, origin: `http://${host}` }],
    ] as [string, Record<string, string>, string?][])
      assert.equal((await ask(port, path, { ...headers, host }, body)).status, 421, `${path} at ${host}`);
  for (const origin of ["https://pages.example", "http://localhost:1", "null"]) {
    // A form sends these without asking first.
    for (const type of ["application/json", "text/plain", "application/x-www-form-urlencoded"])
      assert.equal((await ask(port, list, { "content-type": type, origin }, "{}")).status, 403, `${type} ${origin}`);
    assert.equal(await live(port, origin), false, origin);
    assert.equal((await ask(port, "/universer-api/comb/connect", { ...socket, origin })).status, 403, origin);
    const read = await ask(port, "/workspace-api/files", { origin });
    assert.ok(!Object.keys(read.headers).some((name) => name.startsWith("access-control-")), origin);
  }
  for (const { address } of Object.values(networkInterfaces()).flatMap((found) =>
    found!.filter(({ family, internal }) => family === "IPv4" && !internal),
  ))
    await assert.rejects(
      new Promise((done, fail) => request({ host: address, port, timeout: 2000 }, done).on("error", fail).end()),
      `nothing answers at the computer's address in its network`,
    );
}

async function exported(port: number, id: string, format: string) {
  const call = calls(port);
  let task = await call("office.document.export", { id, format });
  for (let tries = 0; !["done", "failed", "cancelled"].includes(task.state); tries += 1) {
    assert.ok(tries < 240, `the export to ${format} ends`);
    await wait(250);
    task = await call("workspace.task.get", { id: task.id });
  }
  assert.equal(task.state, "done", JSON.stringify(task.error));
  return (await ask(port, `/workspace-api/files/${task.output.id}/content`)).text;
}

/** Makes what people make most, and returns what a later start finds again. */
async function used(port: number) {
  const call = calls(port);
  const sheet = await call("office.document.create", {
    kind: "sheet",
    name: "Umsatz",
    rows: [
      ["Nord", 2],
      ["S\u00fcd", 3],
      ["Summe", "=SUM(B1:B2)"],
    ],
  });
  assert.equal((await call("office.sheet.read", { id: sheet.id })).values[2][1], 5, "a formula is worked out");
  const doc = await call("office.document.create", { kind: "doc", name: "Notiz" });
  for (const [id, format] of [
    [sheet.id, "xlsx"],
    [doc.id, "docx"],
  ])
    assert.ok((await exported(port, id, format)).startsWith("PK"), format);
  const [conversation] = await call("chat.conversation.list");
  const { id: message } = await call("chat.message.send", { conversation: conversation.id, text: "Guten Morgen" });
  return async (later: number) => {
    const files: { id: string }[] = await calls(later)("drive.file.list", { ids: [sheet.id, doc.id] });
    assert.equal(files.length, 2, "the files are still there");
    const { text } = await ask(
      later,
      "/workspace-api/capabilities/chat.message.list",
      { "content-type": "application/json" },
      JSON.stringify({ conversation: conversation.id }),
    );
    assert.ok(text.includes(message), "the message is still there");
  };
}

try {
  // The way the client unpacks it, with what the system has.
  const tar = windows ? join(process.env.SystemRoot!, "System32/tar.exe") : "tar";
  const began = performance.now();
  execFileSync(tar, ["-xzf", "-"], { cwd: program, input: readFileSync(resolve(archive)) });
  const unpacked = everyFile(program);
  console.log(
    `Unpacked: ${unpacked.length} files and folders in ${((performance.now() - began) / 1000).toFixed(1)} s.`,
  );
  const { version } = JSON.parse(readFileSync(join(program, "package.json"), "utf8"));
  let port = await freePort();
  const ready = () => ({ ready: { address: `http://${HOST}:${port}`, version } });

  const taken = await listen(port);
  const refused = start("data", port);
  const answer = (await refused.signs()).last;
  assert.ok(answer && "failed" in answer && answer.failed === "port", JSON.stringify(answer));
  assert.equal(await refused.ended, 1);
  taken.close();
  await once(taken, "close");
  console.log("A port that something listens on is reported.");

  const stopped = start("data", port, "--sample");
  for (let sign = await stopped.next(); JSON.stringify(sign) !== '{"step":"sample"}'; sign = await stopped.next())
    assert.ok(sign && "step" in sign, JSON.stringify(sign));
  await stopped.end();
  const first = start("data", port, "--sample");
  const { said, seconds } = await first.signs();
  assert.deepEqual(said, [{ step: "starting" }, { step: "sample" }, ready()]);
  console.log(`Ready with the sample company after ${seconds} s, and after a start that was stopped before.`);

  if (!windows) assert.equal(statSync(join(work, "data")).mode & 0o077, 0, "no other user of the computer reads it");
  const page = await ask(port, "/");
  assert.match(page.text, /<div id="root">/);
  const info = JSON.parse((await ask(port, desktopRoutes.info)).text);
  assert.deepEqual([info.version, info.signIn], [version, false]);
  const call = calls(port);
  const people = await call("organization.member.list");
  const conversations = await call("chat.conversation.list");
  assert.ok(conversations.length >= 5, "the sample company talks");
  assert.match(JSON.stringify(conversations), /[\u4e00-\u9fff]/, "in the person's language");
  const days = await call("calendar.event.list", { from: "2020-01-01T00:00:00Z", to: "2020-01-02T00:00:00Z" });
  assert.equal(days.timeZone, "Asia/Shanghai");
  await keepsToItself(port);
  console.log("It answers the person at this computer, and no other page.");
  const kept = await used(port);
  console.log("A document, a sheet, a message and two exports are made.");

  const second = start("data", await freePort(port + 1));
  const { last } = await second.signs();
  assert.ok(last && "failed" in last && last.failed === "data", JSON.stringify(last));
  assert.equal((await ask(port, "/readyz")).status, 200, "the first one goes on");
  assert.equal(await second.ended, 1);
  // The one that made the documents waits half a minute for the next, and then goes by itself.
  const alone = running().filter((line) => !line.includes("computation-child.js"));
  assert.equal(alone.length, 1, `it is one process: ${alone.join("\n")}`);
  await first.end();
  assert.deepEqual(running(), [], "nothing stays behind");
  console.log("The folder is one start's, and closing the input ends everything.");

  port = await freePort(port + 1);
  const again = start("data", port, "--sample");
  const signs = await again.signs();
  assert.deepEqual(signs.said, [{ step: "starting" }, ready()], "the sample is put in once");
  assert.deepEqual(await calls(port)("organization.member.list"), people, "with everyone in it once");
  await kept(port);
  if (windows) await again.end();
  else {
    again.child.kill("SIGTERM");
    assert.equal(await again.ended, 0);
  }
  console.log(`Ready again after ${signs.seconds} s, at another port, with everything in it.`);

  const plain = start("empty", port);
  assert.deepEqual((await plain.signs()).said, [{ step: "starting" }, ready()]);
  assert.deepEqual(await calls(port)("chat.conversation.list"), []);
  await plain.end();
  console.log("Without the sample it is empty.");

  const managed = start("managed", port, "--accounts");
  const firstSign = (await managed.signs()).last;
  assert.ok(firstSign && "ready" in firstSign && firstSign.ready.accounts && firstSign.ready.setup);
  const token = firstSign.ready.setup;
  const begin = () =>
    ask(
      port,
      "/workspace-api/setup/begin",
      { "content-type": "application/json", origin: `http://${HOST}:${port}` },
      JSON.stringify({ token }),
    );
  assert.equal((await begin()).status, 200);
  assert.equal((await begin()).status, 404);
  await managed.end();
  for (const path of ["server.log", "local.json"]) {
    assert.ok(!readFileSync(join(work, "managed", path), "utf8").includes(token));
  }
  const resumed = start("managed", port);
  const resumedSign = (await resumed.signs()).last;
  assert.ok(resumedSign && "ready" in resumedSign && resumedSign.ready.accounts && resumedSign.ready.setup);
  assert.ok(resumedSign.ready.setup !== token);
  await resumed.end();
  console.log("An interrupted administrator setup resumes with a fresh one-use link.");

  const database = new DatabaseSync(join(work, "empty/workspace/workspace.sqlite"));
  database.exec("INSERT INTO schema_migrations (id, name, applied_at) VALUES (999999, 'later', 0)");
  database.close();
  const about = join(work, "data/local.json");
  writeFileSync(about, JSON.stringify({ ...JSON.parse(readFileSync(about, "utf8")), version: "999.0.0" }));
  for (const data of ["empty", "data"]) {
    const older = start(data, port);
    const sign = (await older.signs()).last;
    assert.ok(sign && "failed" in sign && sign.failed === "data", JSON.stringify(sign));
    assert.equal(await older.ended, 1);
  }
  console.log("What a newer version wrote is left alone.");

  assert.deepEqual(everyFile(program), unpacked, "it writes nothing beside itself");
  const elsewhere = (readdirSync(home, { recursive: true }) as string[]).filter(
    // Univer counts there how many files a computer has converted, for its license.
    (name) => statSync(join(home, name)).isFile() && !name.includes("univer-exchange-license"),
  );
  assert.deepEqual(elsewhere, [], "nor in the person's own folders");
  assert.deepEqual(running(), []);
} finally {
  // Only a check that failed leaves one behind.
  for (const child of started) if (child.exitCode === null) child.kill("SIGKILL");
  rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
