import { fork } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { ErrorBody } from "@open-workspace/core/errors";
import { token } from "@open-workspace/server-core/module";
import type { ServerContext } from "@open-workspace/server-core/module";
import { checkOfficeCapacity, officeBusy } from "./capacity.ts";
import type { officeFormatFor } from "./office-format.ts";
import type { HeadlessLicense } from "./tools/headless.ts";
import type { initialContent } from "./tools/initial-content.ts";

// The npm server compiler follows literal imports and rewrites .ts to .js. Fork this
// module's own URL so both the source checkout and the published runtime use that graph.
if (import.meta.main && process.send) await import("./computation-child.ts");

type Creation = Parameters<typeof initialContent>;
type Content = Awaited<ReturnType<typeof initialContent>>;
type Credentials = { license?: string; licenseKey?: string };
export type CoverInput =
  | { type: "pdf"; snapshot: object }
  | {
      type: "sheet" | "slide" | "doc";
      bytes: Buffer;
      name: string;
      format: NonNullable<ReturnType<typeof officeFormatFor>>;
    };
export type OfficeJob =
  | { kind: "cover"; input: CoverInput; credentials?: Credentials }
  | { kind: "create"; file: Creation[1]; input: Creation[2]; license: string };
export type OfficeResult = { content: Content } | { bytes: Buffer } | { error: ErrorBody };
export interface OfficeReply {
  answer: OfficeResult;
  peakBytes: number;
}
export type PrepareDocument = (file: Creation[1], input: Creation[2], signal?: AbortSignal) => Promise<Content>;
export type ConvertCover = (input: CoverInput, signal?: AbortSignal) => Promise<Buffer>;

// Expose the conversion, never the Exchange server credentials.
export const COVER_CONVERSION = token<ConvertCover>("office.cover-conversion", "convert a source for a cover");

const MiB = 1024 * 1024;
const unavailable = () =>
  new WorkspaceError("unavailable", "The Office computation stopped before returning a result.");

function startChild() {
  // Do not inherit API keys, store credentials, inspector arguments or test runner flags.
  const env: NodeJS.ProcessEnv = {};
  for (const key of [
    "PATH",
    "SystemRoot",
    "TEMP",
    "TMP",
    "TMPDIR",
    "LANG",
    "TZ",
    "UNIVER_NODE_SDK_RUNTIME_DIR_OVERRIDE",
  ]) {
    if (process.env[key] !== undefined) env[key] = process.env[key];
  }
  return fork(new URL(import.meta.url), [], {
    env,
    execArgv: ["--experimental-strip-types", "--max-old-space-size=1280"],
    serialization: "advanced",
    windowsHide: true,
    stdio: ["ignore", "ignore", "ignore", "ipc"],
  });
}

interface Pending {
  job: OfficeJob;
  admitted: number;
  finish(value: OfficeResult): void;
  fail(error: unknown): void;
}

/** One reusable computation slot per server. A child can neither publish nor choose the target of an edit. */
export function createOfficeExecutor(
  options: {
    start?: () => ChildProcess;
    available?: () => number;
    timeoutMs?: number;
    idleMs?: number;
    maxJobs?: number;
  } = {},
) {
  const available = options.available ?? process.availableMemory;
  const waiting: Pending[] = [];
  let active: Pending | undefined;
  let child: ChildProcess | undefined;
  let stopping = false;
  let closed = false;
  let uses = 0;
  let peakBytes = 0;
  let starts = 0;
  let interrupted = 0;
  let expired = 0;
  let throttled = 0;
  let longestWait = 0;
  let foreground = 0;
  let idle: NodeJS.Timeout | undefined;
  let monitor: NodeJS.Timeout | undefined;
  let exit: Promise<void> | undefined;

  function retire() {
    clearTimeout(idle);
    if (child && !stopping) {
      stopping = true;
      child.kill("SIGKILL");
    }
  }

  function launch() {
    const current = (options.start ?? startChild)();
    child = current;
    starts++;
    uses = 0;
    exit = new Promise<void>((resolve) => {
      current.once("close", () => {
        child = undefined;
        stopping = false;
        active?.fail(unavailable());
        resolve();
        drain();
      });
    });
    current.on("error", () => {
      retire();
      active?.fail(unavailable());
    });
    current.on("message", ({ answer, peakBytes: peak }: OfficeReply) => {
      if (stopping || !active) return;
      peakBytes = Math.max(peakBytes, peak);
      // Repeated SDK cold starts dominate the tail for small sheets and CSVs. Reuse a
      // small process longer, but release memory promptly after a heavy conversion.
      const limit = options.maxJobs ?? (peak < 512 * MiB ? 128 : 32);
      if (++uses >= limit || peak >= 1024 * MiB) retire();
      active.finish(answer);
    });
    return current;
  }

  function drain() {
    if (closed || stopping || active) return;
    if (!waiting.length) {
      if (child) idle = setTimeout(retire, options.idleMs ?? 30_000).unref();
      return;
    }
    clearTimeout(idle);
    // Leave room for interactive creation during an upload burst. After three creations,
    // give a waiting conversion a turn so a busy editor cannot starve the background queue.
    const preferred = foreground >= 3 ? "cover" : "create";
    const index = waiting.findIndex((entry) => entry.job.kind === preferred);
    const [next] = waiting.splice(Math.max(0, index), 1);
    foreground = next.job.kind === "create" ? foreground + 1 : 0;
    active = next;
    longestWait = Math.max(longestWait, Date.now() - next.admitted);
    // Leave room for foreground requests, including the collaboration and task lease heartbeats.
    try {
      checkOfficeCapacity(next.job.kind, available);
      const runner = child ?? launch();
      monitor = setInterval(() => {
        try {
          checkOfficeCapacity("editor", available);
        } catch (error) {
          retire();
          next.fail(error);
        }
      }, 250);
      runner.send(next.job, (error) => {
        if (error && active === next) {
          retire();
          next.fail(unavailable());
        }
      });
    } catch (error) {
      retire();
      next.fail(error instanceof WorkspaceError ? error : unavailable());
    }
  }

  function run(job: OfficeJob, signal?: AbortSignal) {
    return new Promise<OfficeResult>((resolve, reject) => {
      signal?.throwIfAborted();
      if (closed) return reject(unavailable());
      if (waiting.length >= (job.kind === "cover" ? 3 : 4)) {
        throttled++;
        return reject(officeBusy());
      }
      const cancel = () => {
        const running = active === entry;
        if (running) retire();
        if (signal?.aborted) entry.fail(signal.reason);
        else {
          expired++;
          // A queue deadline says nothing about the file or renderer. Let background work
          // wait for capacity without tripping the renderer's outage circuit breaker.
          entry.fail(running ? unavailable() : officeBusy());
        }
      };
      const timer = setTimeout(cancel, options.timeoutMs ?? (job.kind === "cover" ? 25_000 : 100_000));
      const release = () => {
        clearTimeout(timer);
        signal?.removeEventListener("abort", cancel);
        if (active === entry) {
          clearInterval(monitor);
          active = undefined;
          drain();
        } else {
          const index = waiting.indexOf(entry);
          if (index >= 0) waiting.splice(index, 1);
        }
      };
      const entry: Pending = {
        job,
        admitted: Date.now(),
        finish(answer) {
          release();
          if ("error" in answer) {
            const { code, message } = answer.error;
            reject(new WorkspaceError(code, message, answer.error));
          } else resolve(answer);
        },
        fail(error) {
          interrupted++;
          if (error instanceof WorkspaceError && error.code === "rate_limited") throttled++;
          release();
          reject(error);
        },
      };
      signal?.addEventListener("abort", cancel, { once: true });
      waiting.push(entry);
      drain();
    });
  }

  return {
    measures: () => ({
      computation_active: active ? 1 : 0,
      computation_waiting: waiting.length,
      computation_starts: starts,
      computation_interrupted: interrupted,
      computation_expired: expired,
      computation_throttled: throttled,
      computation_longest_wait_ms: longestWait,
      computation_peak_bytes: peakBytes,
    }),
    prepare(license: HeadlessLicense): PrepareDocument {
      return async (file, input, signal) => {
        const result = await run(
          { kind: "create", file, input, license: typeof license === "function" ? license() : license },
          signal,
        );
        if (!("content" in result)) throw unavailable();
        return result.content;
      };
    },
    converter(credentials: () => Credentials | undefined): ConvertCover {
      return async (input, signal) => {
        const result = await run({ kind: "cover", input, credentials: credentials() }, signal);
        if (!("bytes" in result)) throw unavailable();
        return result.bytes;
      };
    },
    async close() {
      closed = true;
      retire();
      active?.fail(unavailable());
      for (const entry of waiting.splice(0)) entry.fail(unavailable());
      await exit;
    },
  };
}

const executors = new WeakMap<ServerContext["app"], ReturnType<typeof createOfficeExecutor>>();
export function officeExecutor(app: ServerContext["app"]) {
  let executor = executors.get(app);
  if (!executor) {
    executor = createOfficeExecutor();
    executors.set(app, executor);
    app.addHook("onClose", executor.close);
  }
  return executor;
}
