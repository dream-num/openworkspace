// Draws the desktop client's sign among the system's own, from Google Material Symbols: chat or a cloud, and what the sync
// folder does. In the menu bar of macOS it is a template, which the system colors by what lies behind it, so only its
// shape counts. Beside the clock of Windows and in the panel of a Linux desktop it stands on light and on dark, in
// colors that are seen on both; Linux takes it as bare points (`.argb`: opacity, red, green and blue of each, row
// by row). Twice the size it is shown in. Run `node scripts/desktop-tray.mjs` after changing how
// they look. It draws with the installed Chrome.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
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
  ["chat", "chat", "#2f7ff0"],
  ["even", "cloud_done", "#2f7ff0"],
  ["works", "cloud_sync", "#2f7ff0"],
  ["paused", "cloud_off", "#8a9099"],
  ["troubled", "cloud_alert", "#e08a00"],
];
const browser = await chromium.launch({ channel: "chrome" });
const page = await browser.newPage();
for (const [name, icon, color] of signs) {
  for (const [kind, size, fill, file] of [
    ["template", 36, "#000", icon],
    ["color", 32, color, `${icon}-fill`],
  ]) {
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(`<style>
      body { margin: 0; background: transparent; }
      svg { display: block; width: ${size}px; height: ${size}px; fill: ${fill}; }
    </style>${readFileSync(join(symbols, `${file}.svg`), "utf8")}`);
    const picture = await page.screenshot({ path: `${to}${name}-${kind}.png`, omitBackground: true });
    if (kind === "template") continue;
    const points = await page.evaluate(
      async ([source, side]) => {
        const image = new Image();
        image.src = source;
        await image.decode();
        const canvas = new OffscreenCanvas(side, side).getContext("2d");
        canvas.drawImage(image, 0, 0);
        return [...canvas.getImageData(0, 0, side, side).data];
      },
      [`data:image/png;base64,${picture.toString("base64")}`, size],
    );
    writeFileSync(`${to}${name}.argb`, Buffer.from(points.map((_, at) => points[at % 4 ? at - 1 : at + 3])));
  }
}
await browser.close();
console.log(`The signs are drawn in ${to}`);
