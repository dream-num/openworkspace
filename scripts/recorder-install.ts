// Keep the checkout's native tools separate from both the main dependency graph and the system PATH.
import { resolve } from "node:path";
import { createInterface } from "node:readline/promises";
import { fileURLToPath } from "node:url";
import { chooseRecorder, installRecorderTools, recorderHome, recorderMode } from "../apps/cli/src/recorder-tools.ts";
import { readDeploymentFile } from "../platform/server-core/src/config/loader.ts";
import { installedFeatures, terminal } from "./features.mjs";
import { readEnvFile } from "./start.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));
const env = { ...readEnvFile(resolve(root, ".env.local")), ...process.env };
const home = recorderHome(resolve(root, env.WORKSPACE_DATA?.trim() || ".data"));
const optional = process.argv.includes("--optional");
if (installedFeatures(root, env).selected.has("recording") && !(optional && (env.CI || env.npm_config_offline === "true"))) {
  try {
    const mode = await chooseRecorder({
      home, env, mode: recorderMode(env, readDeploymentFile(env.WORKSPACE_CONFIG_FILE)),
      explicit: !optional, retry: "pnpm recorder:install",
      async ask(question) {
        const tty = terminal();
        if (!tty) return undefined;
        const reader = createInterface({ input: tty.stdin, output: tty.stdout });
        try { return await reader.question(question); }
        finally { reader.close(); tty.close(); }
      },
    });
    const timeout = AbortSignal.timeout(60_000);
    const automatic: typeof fetch = (url, init) => fetch(url, { ...init,
      signal: init?.signal ? AbortSignal.any([timeout, init.signal]) : timeout });
    await installRecorderTools(home, mode, optional ? automatic : fetch, console.log, !optional && process.argv.includes("--build"));
  } catch (error) {
    if (!optional) throw error;
    console.warn("The meeting recorder is unavailable on this server. Run pnpm recorder:install to retry.", (error as Error).message.split("\n")[0]);
  }
}
