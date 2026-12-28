import { expect } from "@playwright/test";
import { test } from "./support/project-work";
import { startEmpty } from "./support/workspace";

test.beforeEach(startEmpty);

test("pinning changes only my tabs for this project and keeps the active page open", async ({
  page,
  projects,
}, info) => {
  const project = await projects.create("Aurora release");
  const other = await projects.create("Autumn showcase");
  const path = "/#/projects/p/" + project.id;
  const nav = page.locator(".prj-tabs");
  const strip = nav.locator(".prj-tab");
  const more = nav.locator(".prj-overflow");
  const menu = page.locator(".prj-tab-menu");
  const option = (name: string) => menu.getByRole("button", { name, exact: true });
  const core = ["Overview", "Progress", "Communication"];
  await page.goto(path);
  await expect(strip).toHaveText(core);
  await more.click();
  await expect(menu.getByRole("button", { name: /^Pin / })).toHaveCount(7);
  await expect(option("Pin Overview")).toHaveCount(0);
  await expect(option("Pin Approvals")).toBeEnabled();
  await option("Pin Approvals").press("Enter");
  await expect(strip).toHaveText([...core, "Approvals"]);
  await expect(option("Unpin Approvals")).toHaveAttribute("aria-pressed", "true");
  await expect(option("Unpin Approvals")).toBeFocused();
  await option("Pin Members & access").click();
  await expect(strip).toHaveText([...core, "Approvals", "Members & access"]);
  await expect(nav.locator("[aria-current]")).toHaveText("Overview");
  await page.screenshot({ path: info.outputPath("pin-menu.png"), animations: "disabled" });
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await nav.getByRole("button", { name: "Approvals" }).click();
  await expect(page).toHaveURL(path + "?section=approvals");
  await page.reload();
  await expect(strip).toHaveText([...core, "Approvals", "Members & access"]);
  await expect(nav.locator("[aria-current]")).toHaveText("Approvals");
  await page.screenshot({ path: info.outputPath("pin-tabs.png"), animations: "disabled" });

  await page.setViewportSize({ width: 390, height: 844 });
  await more.click();
  await option("Pin Automation").click();
  await expect(option("Unpin Automation")).toBeEnabled();
  await option("Automation").click();
  await expect(nav.locator("[aria-current]")).toHaveText("Automation");
  await expect(nav.locator("[aria-current]")).toBeInViewport({ ratio: 0.99 });
  await expect(more).toBeInViewport({ ratio: 0.99 });
  expect((await nav.boundingBox())!.height).toBeLessThanOrEqual(46);
  await more.click();
  await page.screenshot({ path: info.outputPath("pin-mobile.png"), animations: "disabled" });
  await option("Unpin Automation").click();
  await expect(strip).toHaveText([...core, "Approvals", "Members & access"]);
  await expect(more).toHaveText("Automation");
  await expect(page).toHaveURL(path + "?section=automation");
  await page.keyboard.press("Escape");
  await page.goto("/#/projects/p/" + other.id);
  await expect(nav).toHaveAccessibleName(other.title);
  await expect(more).toBeInViewport();
  await more.click();
  await expect(option("Pin Approvals")).toBeEnabled();
  await expect(strip).toHaveText(core);
  await option("Approvals").click();
  await expect(more).toHaveText("Approvals");
  await expect(nav.getByRole("button", { name: "Communication" })).toBeInViewport({ ratio: 0.99 });
  await page.goto(path);
  await expect(strip).toHaveText([...core, "Approvals", "Members & access"]);
});
