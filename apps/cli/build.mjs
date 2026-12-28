import { chmod, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { copyNpmDocuments, npmAppManifest } from "../../scripts/workspace.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "../..");
const manifest = npmAppManifest(root, "apps/cli");

const output = join(here, "dist");
const entry = "bin/ows.js";
await build({
  root: here,
  configFile: false,
  publicDir: false,
  define: { __OWS_REMOTE_ONLY__: "true" },
  build: {
    target: "node24",
    outDir: output,
    minify: false,
    lib: { entry: join(here, "src/main.ts"), formats: ["es"], fileName: () => entry },
    rollupOptions: { external: [/^node:/, "./host.ts", "./operations.ts"] },
  },
});
await chmod(join(output, entry), 0o755);
await copyNpmDocuments(root, here, output);
for (const command of Object.keys(manifest.bin)) manifest.bin[command] = "./" + entry;
await writeFile(join(output, "package.json"), JSON.stringify(manifest, null, 2) + "\n");
