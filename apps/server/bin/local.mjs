/*
 * The workspace of one person on their own computer, as the desktop client starts it (platform/core/src/desktop.ts,
 * `LocalManifest`; ../DESIGN.md, "On one's own computer"):
 *
 *   runtime/node start.mjs --data <folder> --port <number> --language <tag> --time-zone <zone> [--accounts | --sample]
 *
 * Whoever starts it holds its standard input and reads its standard output, where every line is one `LocalSign`. The
 * server is the one every other start runs, with settings of its own: this computer alone, and nothing
 * outside its folder.
 *
 *   <folder>/team         the regular accounts database and files, separate from legacy personal data in workspace/
 *   <folder>/local.json   which version wrote it, and whether it was ever ready
 *   <folder>/server.log   what the server says, and `server.log.1` before it
 *   <folder>/lock, tmp, cache
 */
import {
  chmodSync,
  closeSync,
  existsSync,
  fstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
  writeSync,
} from "node:fs";
import { enableCompileCache, flushCompileCache } from "node:module";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { format, parseArgs } from "node:util";
import { followHost, keepHost } from "./local-host.mjs";

const HOST = "127.0.0.1";
/** The case that shows most of the workspace: files, a team that talks, its calendar, tasks, projects and approvals. */
const SAMPLE = "simulated-company";
/** The client waits 10 seconds for the end before it ends the process itself. */
const DRAIN_SECONDS = 3;
const LAST_MS = 8_000;
const SQLITE_BUSY = 5;
/** The log and the one before it, at most. */
const LOG_BYTES = 4 * 1024 * 1024;

class Failed extends Error {
  constructor(why, detail) {
    super(detail);
    this.why = why;
  }
}

/** A log that never grows past two files of `most` bytes. */
export function boundedLog(path, most = LOG_BYTES) {
  let file = openSync(path, "a");
  let size = fstatSync(file).size;
  return {
    close() {
      closeSync(file);
    },
    write(chunk) {
      const bytes = typeof chunk === "string" ? Buffer.from(chunk) : chunk;
      try {
        if (size && size + bytes.length > most) {
          closeSync(file);
          renameSync(path, path + ".1");
          file = openSync(path, "a");
          size = 0;
        }
        writeSync(file, bytes);
        size += bytes.length;
      } catch {
        // A full disk stops the log, not the workspace.
      }
    },
  };
}

function partsOf(version) {
  const [numbers, ...beta] = version.replace(/\+.*$/u, "").split("-");
  return { numbers: numbers.split(".").map(Number), beta: beta.join("-") };
}
/** Whether version `a` came after `b`, with a beta before its release. */
export function isNewer(a, b) {
  const [left, right] = [partsOf(a), partsOf(b)];
  for (let i = 0; i < 3; i++) {
    const difference = (left.numbers[i] ?? 0) - (right.numbers[i] ?? 0);
    if (difference) return difference > 0;
  }
  if (!left.beta || !right.beta) return !left.beta && Boolean(right.beta);
  return left.beta.localeCompare(right.beta, "en", { numeric: true }) > 0;
}

/**
 * Holds the folder until this process ends, however it ends: the system gives the lock back. A client that fell over
 * comes back at once, while the workspace it had still ends, which takes that one up to eight seconds.
 */
export function holdFolder(data, waitMs = 12_000) {
  const lock = new DatabaseSync(join(data, "lock"));
  try {
    lock.exec("PRAGMA busy_timeout = " + waitMs);
    lock.exec("BEGIN EXCLUSIVE");
  } catch (error) {
    lock.close();
    throw error.errcode === SQLITE_BUSY ? new Failed("data", "Another start has this folder open.") : error;
  }
  return lock;
}

/** What an earlier start noted. Nothing where there was none, or where the file cannot be read. */
function noted(path) {
  try {
    const known = JSON.parse(readFileSync(path, "utf8"));
    return typeof known?.version === "string" ? known : undefined;
  } catch {
    return undefined;
  }
}
function note(path, value) {
  writeFileSync(path + ".new", JSON.stringify(value) + "\n");
  renameSync(path + ".new", path);
}

function portIsFree(port) {
  return new Promise((done, fail) => {
    const probe = createServer();
    probe.once("error", (error) =>
      fail(new Failed(["EADDRINUSE", "EACCES"].includes(error.code) ? "port" : "other", error.message)),
    );
    probe.listen(port, HOST, () => probe.close(() => done()));
  });
}

/** A database whose last steps this version does not know belongs to a newer one. */
function checkSchema(workspace, migrations) {
  const path = join(workspace, "workspace.sqlite");
  if (!existsSync(path)) return;
  const known = new Set(migrations.map(({ id }) => id));
  let applied;
  const database = new DatabaseSync(path);
  try {
    applied = database.prepare("SELECT id FROM schema_migrations").all();
  } catch (error) {
    throw new Failed("data", error.message);
  } finally {
    database.close();
  }
  if (applied.some(({ id }) => !known.has(id)))
    throw new Failed("data", "A newer version of Open Workspace wrote this folder.");
}

function options(args) {
  const { values } = parseArgs({
    args,
    options: {
      data: { type: "string" },
      port: { type: "string" },
      language: { type: "string", default: "en-US" },
      "time-zone": { type: "string", default: "UTC" },
      sample: { type: "boolean", default: false },
      accounts: { type: "boolean", default: false },
    },
  });
  const port = /^\d{1,5}$/u.test(values.port ?? "") ? Number(values.port) : 0;
  if (!values.data) throw new Failed("other", "Name the folder with --data.");
  if (values.accounts && values.sample) throw new Failed("other", "Choose a starter pack during setup.");
  if (port < 1 || port > 65535) throw new Failed("other", "Name a port from 1 to 65535 with --port.");
  return { ...values, data: resolve(values.data), port };
}

/** Never open an accounts database without accounts, even after reinstalling or losing local.json. */
export function localWorkspace(data, requested) {
  const team = join(data, "team");
  const personal = join(data, "workspace");
  if (existsSync(team) && existsSync(personal)) throw new Failed("data", "Two workspaces share this folder.");
  const accounts = existsSync(team) || (requested && !existsSync(personal));
  return { accounts, workspace: accounts ? team : personal };
}

/** Only the fragment travels on the private pipe. Never print the startup notes or persist the link. */
export async function localSetup(server, address) {
  const prefix = `Set up the workspace: ${address}/#/setup/`;
  const line = (await server.notes()).find((note) => note.startsWith("Set up the workspace: "));
  if (!line) return undefined;
  const token = line.slice(prefix.length);
  if (!line.startsWith(prefix) || !/^[\w-]{20,100}$/u.test(token)) throw new Failed("other", "Invalid setup link.");
  return token;
}

function say(sign) {
  try {
    writeSync(1, JSON.stringify(sign) + "\n");
  } catch {
    // Nobody reads any more. The closed input ends the process.
  }
}

/** `root` holds the page as `web` and the version in `package.json`. The process ends with the workspace. */
export async function startLocal(root, args = process.argv.slice(2)) {
  let server;
  let team;
  let host;
  let disconnect;
  let detached = false;
  let ready = false;
  let leaving = false;
  /** Nothing the person did is here before the workspace was ready for the first time, so there is nothing to close. */
  let nothingYet = false;
  async function leave(code = 0) {
    if (leaving) return;
    leaving = true;
    setTimeout(() => process.exit(1), LAST_MS).unref();
    disconnect?.();
    await team?.close().catch((error) => console.error(error));
    if (server && !nothingYet) await server.close().catch((error) => console.error(error));
    await host?.close().catch((error) => console.error(error));
    process.exit(code);
  }
  const refuse = (error) => {
    const why = error instanceof Failed ? error.why : "other";
    const detail = String(error instanceof Error ? error.message : error).split("\n")[0];
    if (!(error instanceof Failed)) console.error(error);
    if (!leaving && !ready) say({ failed: why, detail: detail.slice(0, 500) });
    void leave(1);
  };
  for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) process.on(signal, () => void leave());
  function idle() {
    if (!detached || host?.attached()) return;
    if (!ready || !team?.status().origin || host?.stopRequested()) void leave();
  }
  function detach() {
    if (detached) return;
    detached = true;
    idle();
    if (!leaving) setInterval(idle, 3000).unref();
  }
  for (const event of ["end", "close", "error"]) process.stdin.once(event, detach);
  process.stdin.resume();

  try {
    say({ step: "starting" });
    const { data, port, language, "time-zone": zone, sample, accounts: requested } = options(args);
    mkdirSync(data, { recursive: true });
    // Without accounts, whoever reads the folder reads everything.
    chmodSync(data, 0o700);
    const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
    const address = `http://${HOST}:${port}`;
    if (requested && existsSync(join(data, "team", "team-access.json"))) {
      const existing = await followHost(data, address, version);
      if (existing) {
        disconnect = () => {
          existing.destroy();
          // When sharing has just ended, wait for the host to drain before the client
          // can replace its program or remove its data.
          if (!existsSync(join(data, "team", "team-access.json"))) {
            try {
              holdFolder(data, LAST_MS).close();
            } catch {
              // Another client may still own the workspace. Its host marker blocks cleanup.
            }
          }
        };
        existing.once("close", () => void leave());
        say({ ready: { address, version, accounts: true } });
        return;
      }
    }
    const lock = holdFolder(data);
    // Held by name, so that it is not collected and given back.
    process.once("exit", () => lock.close());
    const log = boundedLog(join(data, "server.log"));
    // The output is for signs alone, and nobody reads the errors.
    for (const stream of [process.stdout, process.stderr])
      stream.write = (chunk, encoding, done) => {
        log.write(typeof chunk === "string" && typeof encoding === "string" ? Buffer.from(chunk, encoding) : chunk);
        (typeof encoding === "function" ? encoding : done)?.();
        return true;
      };
    process.on("uncaughtException", (error) => {
      log.write(`${new Date().toISOString()} ${format(error)}\n`);
      refuse(error);
    });
    await portIsFree(port);

    const about = join(data, "local.json");
    const { accounts, workspace } = localWorkspace(data, requested);
    let known = noted(about);
    if (known && isNewer(known.version, version))
      throw new Failed("data", `Version ${known.version} wrote this folder, and this is ${version}.`);
    // An earlier start that never got ready left something half made, the sample company perhaps.
    if (!accounts && known?.state === "new") rmSync(workspace, { recursive: true, force: true });
    if (!existsSync(workspace)) {
      known = { version, state: "new" };
      note(about, known);
    }
    nothingYet = known?.state === "new";
    const tmp = join(data, "tmp");
    rmSync(tmp, { recursive: true, force: true });
    mkdirSync(tmp);
    if (known?.version !== version) rmSync(join(data, "cache"), { recursive: true, force: true });
    enableCompileCache(join(data, "cache"));

    // Settings somebody has for another workspace of theirs are not this one's.
    for (const name of Object.keys(process.env))
      if (/^(?:WORKSPACE_|OPEN_WORKSPACE_|UNIVER_|VITE_|PG)/u.test(name)) delete process.env[name];
    const { availableLanguages } = await import("../runtime/modules/localization/server/settings.js");
    const { canonicalize, negotiate } = await import("../runtime/platform/intl/src/negotiate.js");
    const { isTimeZone } = await import("../runtime/platform/intl/src/context.js");
    const ui = negotiate([language], availableLanguages, "en-US").locale;
    const region = canonicalize(language);
    Object.assign(process.env, {
      HOST,
      PORT: String(port),
      TMPDIR: tmp,
      TEMP: tmp,
      TMP: tmp,
      WORKSPACE_AUTH: accounts ? "accounts" : "local",
      WORKSPACE_DATA: workspace,
      WORKSPACE_URL: address,
      WORKSPACE_TRUSTED_ORIGINS: `http://localhost:${port}`,
      WORKSPACE_WEB_ROOT: join(root, "web"),
      WORKSPACE_EXCHANGE_UNIT_RUNTIME: "in-process",
      WORKSPACE_SEARCH_ENGINE: "database",
      WORKSPACE_DRAIN_SECONDS: String(DRAIN_SECONDS),
      WORKSPACE_LOG_LEVEL: "warn",
      // What the workspace starts with. The person's own choice in it comes before.
      WORKSPACE_I18N_DEFAULT_UI_LOCALE: ui,
      WORKSPACE_I18N_DEFAULT_FORMAT_LOCALE: region && Intl.NumberFormat.supportedLocalesOf(region).length ? region : ui,
      WORKSPACE_TIME_DEFAULT_ZONE: isTimeZone(zone) ? zone : "UTC",
    });

    const { workspaceMigrations } = await import("../runtime/platform/database/src/schema/index.js");
    checkSchema(workspace, workspaceMigrations);
    const { readConfig } = await import("../runtime/platform/server-core/src/config.js");
    const { createLogger } = await import("../runtime/apps/api/src/logs.js");
    const { compose } = await import("../runtime/apps/api/src/server.js");
    const config = readConfig();
    const adapter = accounts ? await import("../runtime/apps/api/src/desktop-team.js") : undefined;
    server = await compose(config, undefined, undefined, {
      log: createLogger(config.log),
      desktopTeam:
        adapter &&
        ((settings, cancel) => {
          team = adapter.desktopTeam(settings, cancel);
          return team;
        }),
    });
    await server.app.listen({ port, host: HOST }).catch((error) => {
      throw error.code === "EADDRINUSE" ? new Failed("port", error.message) : error;
    });
    for (const path of ["/readyz", "/", "/workspace-api/desktop"]) {
      const answer = await fetch(address + path);
      await answer.arrayBuffer();
      if (!answer.ok) throw new Error(`The workspace answers ${path} with ${answer.status}.`);
    }

    if (!accounts && known?.state === "new" && sample) {
      say({ step: "sample" });
      const applied = await server.app.inject({
        method: "POST",
        url: "/workspace-api/capabilities/organization.starterpack.apply",
        headers: { host: `${HOST}:${port}` },
        payload: { packId: SAMPLE, withTeam: true, locale: ui, timeZone: process.env.WORKSPACE_TIME_DEFAULT_ZONE },
      });
      if (applied.statusCode !== 200) throw new Error(`The sample company could not be made: ${applied.body}`);
    }
    const access = accounts ? { accounts: true, setup: await localSetup(server, address) } : {};
    if (team) {
      host = await keepHost(data, { address, version }, idle);
      if (!access.setup) await team.restore();
    }
    if (leaving) return;
    note(about, { version, state: "ready" });
    nothingYet = false;
    ready = true;
    say({ ready: { address, version, ...access } });
    flushCompileCache();
  } catch (error) {
    refuse(error);
  }
}
