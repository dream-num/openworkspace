// Draw the sync badges that sit over the workspace mark in the system tray. The symbol is cut out of
// each disk so it also reads in a single color in the macOS menu bar. Run node scripts/desktop-tray.mjs.
import { mkdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";

const to = fileURLToPath(new URL("../apps/desktop/computer/tray/", import.meta.url));
const symbols = join(
  dirname(createRequire(import.meta.url).resolve("@material-symbols/svg-400/package.json")),
  "outlined",
);
mkdirSync(to, { recursive: true });
const signs = [
  ["even", "check", "#137333"],
  ["works", "sync", "#1967d2"],
  ["paused", "pause", "#5f6368"],
  ["troubled", "priority_high", "#b3261e"],
];
const browser = await chromium.launch({ channel: "chrome" });
const page = await browser.newPage({ viewport: { width: 16, height: 16 } });
for (const [name, icon, color] of signs) {
  const symbol = readFileSync(join(symbols, `${icon}-fill.svg`), "utf8");
  await page.setContent(`<style>
    body { margin: 0; background: transparent; }
    body > svg { display: block; width: 16px; height: 16px; }
    path { stroke: black; stroke-width: 48; stroke-linejoin: round; }
  </style>
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
    <mask id="symbol">
      <rect width="48" height="48" fill="white"/>
      <g transform="translate(3 3) scale(.875)">${symbol}</g>
    </mask>
    <circle cx="24" cy="24" r="24" fill="${color}" mask="url(#symbol)"/>
  </svg>`);
  await page.screenshot({ path: join(to, `${name}-color.png`), omitBackground: true });
}
await browser.close();
console.log(`The badges are drawn in ${to}`);
