import { expect, test, type Locator } from "@playwright/test";
import { contrast } from "../interfaces/tools/tokens.mjs";
import { expectSingleFocusRing } from "./support/workspace";

// Resolve the actual painted pair, including color-mix() and inherited sidebar tokens.
async function colors(control: Locator) {
  return control.evaluate(element => {
    const canvas = document.createElement("canvas").getContext("2d")!;
    const sample = (color: string) => {
      canvas.clearRect(0, 0, 1, 1);
      canvas.fillStyle = color;
      canvas.fillRect(0, 0, 1, 1);
      const [r, g, b, a] = canvas.getImageData(0, 0, 1, 1).data;
      return { components: [r / 255, g / 255, b / 255], alpha: a / 255 };
    };
    const style = getComputedStyle(element);
    return { ink: sample(style.color), fill: sample(style.backgroundColor) };
  });
}

for (const pack of ["google", "slack"]) {
  test(`${pack} retains filled actions and selected controls on hover in both themes`, async ({ page }) => {
    for (const { route, name, selected, icon } of [
      { route: "projects", name: "New project" },
      { route: "contacts", name: "My contacts", selected: true },
      { route: "copilot", name: "New conversation" },
      { route: "admin/p/organization.users", name: /^All users \(/, selected: true },
      { route: "slide", name: "Create new presentation", icon: true },
    ]) {
      await page.setViewportSize({ width: icon ? 390 : 1440, height: 844 });
      await page.goto(`/?pack=${pack}#/${route}`);
      const control = page.getByRole("button", { name, exact: true });
      await expect(control).toBeVisible();
      await page.addStyleTag({ content: "button { transition: none !important }" });
      for (const theme of ["light", "dark"]) {
        await page.mouse.move(0, 0);
        await page.evaluate(value => { document.documentElement.dataset.theme = value; }, theme);
        const initial = await colors(control);
        await control.hover();
        const hovered = await colors(control);
        for (const { ink, fill } of [initial, hovered]) {
          expect(fill.alpha, `${route} ${theme}`).toBe(1);
          expect(contrast(ink, fill), `${route} ${theme}`).toBeGreaterThanOrEqual(icon ? 3 : 4.5);
        }
        if (selected) expect(hovered).toEqual(initial);
      }
    }
  });

  test(`${pack} shows a single focus indicator around composite searches`, async ({ page }) => {
    await page.goto(`/?pack=${pack}#/chat`);
    const chat = page.getByRole("searchbox", { name: "Search in chat" });
    await expectSingleFocusRing(chat);
    if (pack === "slack") {
      await chat.focus();
      await expect(chat.locator("..")).toHaveCSS("outline-color", await chat.evaluate(el => getComputedStyle(el).color));
    }
    await page.goto(`/?pack=${pack}#/help`);
    await expectSingleFocusRing(page.getByRole("searchbox", { name: /Search concepts/ }));
    await page.goto(`/?pack=${pack}#/admin/p/office.document-management`);
    await expectSingleFocusRing(page.getByRole("searchbox", { name: "Search templates" }));
    await page.goto(`/?pack=${pack}#/admin/knowledge`);
    await page.getByRole("button", { name: "Add entity type" }).click();
    await expectSingleFocusRing(page.getByRole("searchbox", { name: "Find a term" }));
  });
}
