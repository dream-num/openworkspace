import { defineConfig } from "vite";

// Self-contained. No service worker, workspace bootstrap, session, or live channel.
export default defineConfig({
  mode: "local-preview",
  root: "apps/web/local-preview",
  base: "./",
  publicDir: "../../../public",
  build: {
    copyPublicDir: false,
    manifest: true,
    outDir: "../../../.data/local-office/viewer",
    emptyOutDir: true,
    target: "es2022",
    reportCompressedSize: false,
    chunkSizeWarningLimit: 30000,
  },
  define: { "process.env": "{}" },
  worker: { format: "es" },
});
