import { expect, test } from "@playwright/test";
import type { Browser, Locator } from "@playwright/test";

// A square SVG can still contain a wide fit-to-screen symbol. Measure the painted corners too.
export async function fullscreenIcon(button: Locator) {
  const svg = button.locator("svg");
  await expect(svg).toBeVisible();
  const icon = await svg.evaluate((node) => {
    const box = node.getBoundingClientRect();
    const path = node.querySelector("path")!;
    const shape = path.getBoundingClientRect();
    return {
      width: box.width,
      height: box.height,
      drawnWidth: shape.width,
      drawnHeight: shape.height,
      path: path.getAttribute("d"),
    };
  });
  expect(icon.width).toBe(icon.height);
  expect(icon.drawnWidth).toBeGreaterThan(0);
  expect(icon.drawnWidth).toBeCloseTo(icon.drawnHeight, 1);
  return icon.path;
}

/**
 * Whether this browser lets any page fill the screen. A Chrome without a window may say that it can, and refuse, as
 * version 159 does on macOS. CI has to check it, so there nothing is asked.
 */
export async function fillsTheScreen(browser: Browser): Promise<boolean> {
  if (process.env.CI) return true;
  const page = await browser.newPage();
  try {
    await page.setContent(
      `<button onclick="this.requestFullscreen().then(() => { document.title = 'granted'; }, () => { document.title = 'refused'; })">Fill</button>`,
    );
    await page.getByRole("button").click();
    await expect(page).toHaveTitle(/granted|refused/);
    const granted = (await page.title()) === "granted";
    if (!granted)
      test
        .info()
        .annotations.push({ type: "not checked", description: "This browser refuses full screen to every page" });
    return granted;
  } finally {
    await page.close();
  }
}
