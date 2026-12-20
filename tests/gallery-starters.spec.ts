import { expect, test } from "@playwright/test";

test("product homes keep a single starter row until the gallery is expanded", async ({ page }) => {
  test.slow();
  for (const product of ["doc", "sheet", "smartdoc", "slide", "board", "pdf", "base", "sites"]) {
    await page.goto(`/#/${product}`);
    const toggle = page.getByRole("button", { name: "Template gallery" });
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    const filter = page.getByRole("group", { name: "Template category", exact: true });
    await expect(filter).toHaveCount(0);
    const starters = page.getByRole("tabpanel").locator(".ph-template");
    // The blank file is separate from the twenty built-ins in each product.
    await expect(starters).toHaveCount(21);
    const lines = () => starters.evaluateAll(items => new Set(items.map(item => item.getBoundingClientRect().top)).size);
    for (const width of [1440, 1000]) {
      await page.setViewportSize({ width, height: 860 });
      await expect.poll(lines).toBe(1);
    }
    await toggle.click();
    await expect.poll(lines).toBeGreaterThan(1);
    const reset = filter.getByRole("button", { name: "All categories", exact: true });
    await expect(reset).toHaveAttribute("aria-pressed", "true");
    const selectedFill = await reset.evaluate(button => getComputedStyle(button).backgroundColor);
    await reset.hover();
    await expect(reset).toHaveCSS("background-color", selectedFill);
    const categories = filter.getByRole("button");
    const labels = await categories.allTextContents();
    expect(labels.length, product).toBeGreaterThan(1);
    expect(await categories.evaluateAll(items => new Set(items.map(item => item.getBoundingClientRect().top)).size)).toBe(1);
    const titles = page.locator(".ph-template-choice .ph-template-caption strong");
    const all = await titles.allTextContents();
    const grouped: string[] = [];
    for (const category of labels.slice(1)) {
      const chip = filter.getByRole("button", { name: category, exact: true });
      await chip.click();
      await expect(chip).toHaveAttribute("aria-pressed", "true");
      await expect(filter.getByRole("button", { pressed: true })).toHaveCount(1);
      const visible = await titles.allTextContents();
      expect(visible.length, product + " " + category).toBeGreaterThan(0);
      grouped.push(...visible);
    }
    expect(grouped.sort(), product).toEqual(all.sort());
    await reset.press("Space");
    await expect(reset).toHaveAttribute("aria-pressed", "true");
    await expect(reset).toBeFocused();
    await expect(starters).toHaveCount(21);
  }
});
