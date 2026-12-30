// Draws the numbers that stand over the desktop client's button on the taskbar of Windows, which takes a picture of 16
// by 16 points and no words: 1 to 9, and 9+ for more. Twice that size, for a screen of 200%. macOS and Linux write the
// number themselves. Run `node scripts/desktop-badges.mjs` after changing how they look. It draws with the installed
// Chrome.
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";

const to = fileURLToPath(new URL("../apps/desktop/computer/badges/", import.meta.url));
mkdirSync(to, { recursive: true });
const browser = await chromium.launch({ channel: "chrome" });
const page = await browser.newPage({ viewport: { width: 32, height: 32 } });
for (const [name, words] of [...Array.from({ length: 9 }, (_, at) => [`${at + 1}`, `${at + 1}`]), ["more", "9+"]]) {
  await page.setContent(`<style>
    body { margin: 0; background: transparent; }
    div { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 50%; background: #c5221f; color: #fff;
      font: 700 ${words.length > 1 ? 19 : 24}px/1 "Segoe UI", Arial, sans-serif; letter-spacing: ${words.length > 1 ? "-1px" : "0"}; }
  </style><div>${words}</div>`);
  await page.screenshot({ path: `${to}${name}.png`, omitBackground: true });
}
await browser.close();
console.log(`The numbers are drawn in ${to}`);
