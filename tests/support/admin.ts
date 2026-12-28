import { expect } from "@playwright/test";
import type { Locator, Page } from "@playwright/test";

/** The picker is anchored in the setting row and rendered in a portal outside the form. */
export async function openSettingChoices(row: Locator) {
  await row.locator(".ad-choice-trigger").click();
  const panel = row.page().locator(".ad-choice-panel");
  await expect(panel).toBeVisible();
  return panel;
}

/**
 * Picks from a list of people or groups. The accounts server keeps the members and groups earlier files added, and a
 * list of more than 20 is a search field instead of a select. It is also a short select until it has loaded.
 */
async function choose(field: Locator, query: string, label: string) {
  const page = field.page();
  const offered = field.getByRole("option", { name: label, exact: true });
  const search = field.and(page.locator("input"));
  await expect(offered.or(search).first()).toBeAttached();
  await expect(field).toBeEnabled();
  if (!(await search.count())) {
    await field.selectOption({ label });
    return;
  }
  await field.fill(query);
  const option = page.getByRole("listbox").getByRole("option").filter({ hasText: query });
  await expect(option).toHaveCount(1);
  await option.click();
  await expect(field).toHaveValue(label);
}

export const chooseAdminMember = (field: Locator, email: string, name: string) =>
  choose(field, email, `${name} (${email})`);

/** The group's name must not be part of another group's. */
export const chooseAdminGroup = (field: Locator, name: string) => choose(field, name, name);

/** Finds someone in Directory > Users, which shows 20 people at a time. */
export async function filterUsers(page: Page, query: string) {
  await page.getByRole("searchbox", { name: "Filter users by name or email" }).fill(query);
}

/** Conversation IDs determine the order, so a newly created space can be on any page. */
export async function loadAdminConversation(page: Page, target: Locator) {
  const more = page.getByRole("button", { name: "Load more conversations" });
  await expect
    .poll(
      async () => {
        if (await target.count()) return true;
        if ((await more.isVisible()) && (await more.isEnabled())) await more.click();
        return false;
      },
      { timeout: 30_000, intervals: [100, 250, 500] },
    )
    .toBe(true);
}

/** Follow the visible path, leaving a section already open on a direct visit alone. */
export async function expandAdmin(page: Page, ...path: string[]) {
  const nav = page.getByRole("navigation", { name: "Admin", exact: true });
  for (const name of path) {
    const summary = nav.getByText(name, { exact: true });
    if (!(await summary.evaluate((element) => element.closest("details")?.open))) await summary.click();
  }
  return nav;
}

export async function openAdminPage(page: Page, ...path: string[]) {
  const nav = await expandAdmin(page, ...path.slice(0, -1));
  await nav.getByRole("link", { name: path.at(-1), exact: true }).click();
}
