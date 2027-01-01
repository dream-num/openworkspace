import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, posix } from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import type { Plugin, ViteDevServer, PreviewServer } from "vite";
import { desktopLanguages, desktopParts, desktopTexts } from "./scripts/desktop-texts.ts";

// The workspace server (pnpm serve) converts Office and PDF files. Development and preview reach it under the
// page's own origin, so the exchange clients need no cross-origin setup.
const server = process.env.WORKSPACE_SERVER ?? "http://127.0.0.1:3010";
// The links to files (/d/<id>) and to published Sites (/s/<name>), and the files apps read to claim them, are the server's too. The live channel is a
// WebSocket that keeps the page's host, which the server compares with the page's origin.
const proxy = {
  "/universer-api": { target: server, ws: true },
  "/workspace-api/live": { target: server, ws: true },
  "/workspace-api/models/voice": { target: server, ws: true },
  "/workspace-api/rtc/signaling": { target: server, ws: true },
  "/workspace-api": server,
  "/d/": server,
  "/s/": server,
  "^/company$": server,
  "/.well-known/": server,
};

// Static hosting serves each embedded directory index. Vite's SPA fallback would send the default
// workspace home for an extensionless address without its trailing slash.
function serveEmbeddedEntries(server: ViteDevServer | PreviewServer) {
  server.middlewares.use((request, _response, next) => {
    if (request.url && (request.method === "GET" || request.method === "HEAD")) {
      request.url = request.url.replace(/^\/embed\/(picker|editor)(?=\?|$)/, "/embed/$1/index.html");
    }
    next();
  });
}

/**
 * Emits the build's hashed per-pack CSS manifest into `<!--ow-pack-manifest-->` so the synchronous inline `<head>`
 * bootstrap can start fetching the active pack's stylesheet in parallel before main JS parses (U8, zero waterfall).
 */
function interfacePackManifestPlugin(): Plugin {
  return {
    name: "workspace-interface-pack-manifest",
    enforce: "post",
    generateBundle(_options, bundle) {
      const packs: Record<string, { css: string[]; themeColor?: { light: string; dark: string } }> = {};
      const order: { id: string; order: number }[] = [];
      for (const output of Object.values(bundle)) {
        if (output.type !== "chunk" || !output.facadeModuleId) continue;
        const match = /[/\\]interfaces[/\\]([a-z0-9-]+)[/\\]bundle\.ts$/.exec(output.facadeModuleId);
        if (!match) continue;
        const dir = match[1];
        const pkgPath = join(process.cwd(), "interfaces", dir, "package.json");
        const meta = existsSync(pkgPath)
          ? JSON.parse(readFileSync(pkgPath, "utf8")).openWorkspace?.interface
          : undefined;
        const id = meta?.id ?? dir;
        const css = [...(output.viteMetadata?.importedCss ?? [])];
        packs[id] = { css, ...(meta?.themeColor ? { themeColor: meta.themeColor } : {}) };
        order.push({ id, order: meta?.order ?? 100 });
      }
      order.sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
      const defaultPack = order[0]?.id;
      if (!defaultPack) return;
      for (const [fileName, output] of Object.entries(bundle)) {
        if (output.type !== "asset" || !fileName.endsWith(".html") || typeof output.source !== "string") continue;
        const depth = fileName.split("/").length - 1;
        const prefix = depth === 0 ? "./" : "../".repeat(depth);
        const localized = Object.fromEntries(
          Object.entries(packs).map(([id, entry]) => [
            id,
            { ...entry, css: entry.css.map((href) => `${prefix}${posix.normalize(href)}`) },
          ]),
        );
        const script = `<script>window.__OW_PACKS__=${JSON.stringify({ defaultPack, packs: localized })};</script>`;
        output.source = output.source.replace("<!--ow-pack-manifest-->", script);
      }
    },
  };
}

/**
 * Lists where the build put the pictures of the templates, whose names carry their content's hash: `sheet/target`,
 * `site/folio`. A client that is no page asks for `/starter-covers.json` and has them from here, instead of bringing
 * its own copies along.
 */
function starterCoversPlugin(): Plugin {
  const folders = { "modules/office/client/covers": "", "modules/sites/client/covers": "site/" };
  const known = (path: string) => {
    const file = path.replaceAll("\\", "/");
    const [folder, kind] = Object.entries(folders).find(([folder]) => file.includes(`${folder}/`)) ?? [];
    return folder && file.endsWith(".webp")
      ? kind + file.slice(file.indexOf(`${folder}/`) + folder.length + 1, -".webp".length)
      : undefined;
  };
  return {
    name: "workspace-starter-covers",
    configureServer(server) {
      server.middlewares.use("/starter-covers.json", (_request, response) => {
        const files = Object.keys(folders).flatMap((folder) =>
          readdirSync(folder, { recursive: true, encoding: "utf8" }).map(
            (file) => `${folder}/${file.replaceAll("\\", "/")}`,
          ),
        );
        response.setHeader("Content-Type", "application/json");
        response.end(
          JSON.stringify(Object.fromEntries(files.flatMap((file) => (known(file) ? [[known(file), `/${file}`]] : [])))),
        );
      });
    },
    generateBundle(_options, bundle) {
      const list: Record<string, string> = {};
      for (const output of Object.values(bundle)) {
        const name = output.type === "asset" ? output.originalFileNames.map(known).find(Boolean) : undefined;
        if (name) list[name] = `/${output.fileName}`;
      }
      this.emitFile({ type: "asset", fileName: "starter-covers.json", source: JSON.stringify(list) });
    },
  };
}

/**
 * Writes the desktop client's texts for each language that it does not bring along, `/desktop-texts/ja-JP.json`, and the
 * names in flows apart, `/desktop-texts/ja-JP.names.json`. They are the page's own translations and those of
 * `apps/desktop/texts` (`scripts/desktop-texts.ts`).
 */
function desktopTextsPlugin(): Plugin {
  return {
    name: "workspace-desktop-texts",
    configureServer(server) {
      server.middlewares.use("/desktop-texts", (request, response, next) => {
        const [, tag, part = ""] = /^\/([a-zA-Z-]+)(?:\.([a-z]+))?\.json$/.exec(request.url ?? "") ?? [];
        const file = desktopParts.find((one) => one === part);
        if (!tag || !desktopLanguages.includes(tag) || file === undefined) return next();
        response.setHeader("Content-Type", "application/json");
        response.end(JSON.stringify(desktopTexts().pack(tag, file)));
      });
    },
    generateBundle() {
      const texts = desktopTexts();
      for (const tag of desktopLanguages)
        for (const part of desktopParts)
          this.emitFile({
            type: "asset",
            fileName: `desktop-texts/${[tag, part].filter(Boolean).join(".")}.json`,
            source: JSON.stringify(texts.pack(tag, part)),
          });
    },
  };
}

/**
 * A failed import can stay in the browser's module map for the life of the page. Keep Rollup's
 * original chunk URL on first load. Only a subsequent request for a failed catalog needs a new
 * URL. The caller still controls when to retry, so a settings form can keep its unsaved fields.
 */
function retryCatalogImports(): Plugin {
  return {
    name: "workspace-retry-catalogs",
    apply: "build",
    renderDynamicImport({ targetModuleId }) {
      if (!targetModuleId) return null;
      const id = targetModuleId.replaceAll("\\", "/");
      const catalog = !id.includes("/node_modules/") && /\/(?:messages(?:\.zh-CN)?|[a-z]{2}-[A-Z]{2})\.ts$/.test(id);
      const editor = /\/@univerjs(?:-pro)?\/[^/]+\/lib\/(?:es\/)?locales?\/[a-z]{2}-[A-Z]{2}\.js$/.test(id);
      if (!catalog && !editor) return null;
      return { left: "__owImportCatalog(", right: ")" };
    },
    renderChunk(code) {
      if (!code.includes("__owImportCatalog(")) return null;
      return {
        code:
          `const catalogRetries = new Map();
function __owImportCatalog(url) {
  const attempt = catalogRetries.get(url) ?? 0;
  return import(attempt ? url + "?retry=" + attempt : url).catch(error => {
    catalogRetries.set(url, attempt + 1);
    throw error;
  });
}
` + code,
        map: null,
      };
    },
  };
}

// The shell requests the installed apps' top-level catalogs together. Group just those
// imports by language so their requests do not queue ahead of the active page and session.
function appCatalog(id: string) {
  const file = id.replaceAll("\\", "/");
  const match = /\/modules\/[^/]+\/client\/(messages(?:\.zh-CN)?|locales\/([a-z]{2}-[A-Z]{2}))\.ts$/.exec(file);
  if (match) return match[2] ?? match[1];
}

export default defineConfig({
  base: "./",
  build: {
    // Avoid compressing thousands of editor chunks just for the log. scripts/budget.mjs measures the entry separately.
    reportCompressedSize: false,
    rollupOptions: {
      input: ["index.html", "embed/picker/index.html", "embed/editor/index.html"],
      output: { manualChunks: appCatalog, onlyExplicitManualChunks: true },
    },
  },
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "workspace-embedded-pages",
      configureServer: serveEmbeddedEntries,
      configurePreviewServer: serveEmbeddedEntries,
    },
    interfacePackManifestPlugin(),
    starterCoversPlugin(),
    desktopTextsPlugin(),
    retryCatalogImports(),
  ],
  server: { proxy },
  preview: { proxy },
  // Editor workers import shared chunks, which the default IIFE worker format cannot express in a build.
  worker: { format: "es" },
});
