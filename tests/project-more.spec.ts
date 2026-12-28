import { expect, test } from "@playwright/test";
import { call, prepareAccounts, sessionUserId, visit } from "./support/accounts";
import { expectReadableHover } from "./support/contrast";
import { clickOnceWhilePending } from "./support/pending-action";
import { finishProjects } from "./support/projects";

test("inspect dependencies and workflows locally, confirm changes and only copy disabled drafts", async ({
  browser,
}) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const active: string[] = [];
  const [, page, reader] = accounts;
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  const tab = async (name: string) => {
    await page.locator(".prj-overflow").click();
    await page.locator(".prj-menu").getByRole("button", { name, exact: true }).click();
  };
  const link = async (action: string, title: string) => {
    await button(action).click();
    const picker = page.locator(".pl-picker");
    const option = picker.locator(".pl-option > button").filter({ hasText: title });
    await option.click();
    await expect(option).toHaveAttribute("aria-pressed", "true");
    await picker.locator("input").fill(title);
    await expect(button("Confirm link")).toBeDisabled();
    await option.click();
    await expectReadableHover(button("Confirm link"));
    await clickOnceWhilePending(button("Confirm link"), "projects.project.bind");
    await expect(picker).toBeHidden();
  };
  try {
    const stamp = Date.now();
    const flow = await call<{ id: string; draftRevision: number; name: string }>(page, "automation.flow.create", {
      name: "Check materials " + stamp,
      definition: {
        document: { dsl: "1.0.0", namespace: "default", version: "1.0.0", name: "check-materials" },
        do: [{ check: { set: { ready: true } } }],
      },
    });
    await call(page, "automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    await call(page, "automation.flow.run", { id: flow.id, mode: "live" });
    const past = await call<{ id: string; title: string }>(page, "projects.project.create", {
      title: "Previous launch " + stamp,
      bindings: [
        { resource: { type: "automation.flow", workspace: "default", id: flow.id }, bindingRole: "supporting" },
      ],
    });
    active.push(past.id);
    await call(page, "projects.project.archive", { projectId: past.id, note: "Complete" });
    active.pop();
    const dependency = await call<{ id: string; title: string }>(page, "projects.project.create", {
      title: "Delivery " + stamp,
      summary: "Publish a release candidate",
    });
    active.push(dependency.id);
    const goal = await call<{ id: string }>(page, "projects.project.create", {
      title: "Release " + stamp,
      participants: [{ userId: await sessionUserId(reader), role: "observer" }],
    });
    active.push(goal.id);
    const bindings = async () =>
      (
        await call<{ bindings: { resource: { type: string; id: string } }[] }>(page, "projects.project.get", {
          projectId: goal.id,
        })
      ).bindings;
    const root = "#/projects/p/" + goal.id + "?section=";
    await visit(page, root + "related");
    await button("Add dependency").click();
    const candidate = page.locator(".pl-option").filter({ hasText: dependency.title });
    await candidate.locator(".pc-trigger").focus();
    await expect(candidate.locator(".pc-popup")).toBeInViewport();
    await page.keyboard.press("Escape");
    await expect(button("Confirm link")).toBeDisabled();
    await candidate.locator("button").first().click();
    await page.keyboard.press("Escape");
    expect((await bindings()).some((row) => row.resource.id === dependency.id)).toBe(false);
    await link("Add dependency", dependency.title);
    const first = page.locator(".pl-entry").first();
    const original = page.url();
    await first.locator(".pl-time").click();
    await expect(first.locator(".pl-name")).toHaveAttribute("aria-expanded", "false");
    await first.locator(".pl-name").click();
    await expect(first).toContainText("Publish a release candidate");
    await expect(first.locator("a.pl-external")).toHaveAttribute("target", "_blank");
    await first.locator(".pl-unlink").click();
    await expect(button("Keep linked")).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(first.locator(".pl-expanded")).toBeVisible();
    await expect(page).toHaveURL(original);
    await first.locator(".pl-unlink").click();
    await button("Confirm unlink").click();
    await expect(first).toHaveCount(0);
    expect((await call<{ title: string }>(page, "projects.project.get", { projectId: dependency.id })).title).toBe(
      dependency.title,
    );
    await tab("Past projects");
    await link("Choose past project", past.title);
    const copy = page.locator(".psect-plan .psect-row button");
    await copy.click();
    await button("Cancel").click();
    const workflows = async () => (await bindings()).filter((row) => row.resource.type === "automation.flow");
    expect(await workflows()).toHaveLength(0);
    await copy.click();
    await page.getByLabel("Draft name").fill("Release checklist");
    await page.locator(".pl-confirm .psect-primary").click();
    await expect(page.locator(".pl-notice")).toContainText("Release checklist");
    const drafts = await workflows();
    expect(drafts).toHaveLength(1);
    expect((await call<{ enabled: boolean }>(page, "automation.flow.get", { id: drafts[0].resource.id })).enabled).toBe(
      false,
    );
    await tab("Automation");
    await link("Link workflow", flow.name);
    const live = page.locator(".pl-entry").filter({ hasText: flow.name });
    await live.locator(".pl-name").click();
    await expect(live.locator(".pl-facts a")).toHaveAttribute("href", /^#\/flows\/r\//);
    await expect(live.locator(".pl-facts a")).toHaveAttribute("target", "_blank");
    await live.locator(".pl-unlink").click();
    await button("Confirm unlink").click();
    await expect(live).toHaveCount(0);
    expect((await call<{ enabled: boolean }>(page, "automation.flow.get", { id: flow.id })).enabled).toBe(true);
    await visit(reader, root + "automation");
    await expect(reader.locator("[data-section=automation]")).toBeVisible();
    await expect(reader.locator(".pl-unlink,.psect-header .psect-primary")).toHaveCount(0);
  } finally {
    await finishProjects(accounts, page, active);
  }
});

test("a retrospective retains notes across tabs and a failed draft, and opens the report separately", async ({
  browser,
}) => {
  test.slow();
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const active: string[] = [];
  const [, page] = accounts;
  try {
    const project = await call<{ id: string }>(page, "projects.project.create", { title: "Review " + Date.now() });
    active.push(project.id);
    const note = "Allow one more day to review the subtitles.";
    await visit(page, "#/projects/p/" + project.id + "?section=review");
    const notes = page.locator(".pl-compose textarea");
    await expect(page.getByText("What did we learn?")).toBeVisible();
    await notes.fill(note);
    await page.locator(".prj-tabs").getByRole("button", { name: "Progress" }).click();
    await page.locator(".prj-overflow").click();
    await page.getByRole("button", { name: "Retrospective", exact: true }).click();
    await expect(notes).toHaveValue(note);
    const generate = page.getByRole("button", { name: "Draft review document" });
    await page.route("**/capabilities/projects.project.report.generate", (route) => route.abort(), { times: 1 });
    await generate.click();
    await expect(page.locator(".psect [role=alert]")).toBeVisible();
    await expect(notes).toHaveValue(note);
    await clickOnceWhilePending(generate, "projects.project.report.generate", async () => {
      await expect(notes).toBeDisabled();
      await expect(notes).toHaveValue(note);
    });
    await expect(page.locator(".pl-notice")).toBeVisible({ timeout: 15_000 });
    await expect(page.locator(".pl-notice")).toContainText("template");
    await expect(notes).toHaveValue("");
    const report = page.locator(".pl-report a");
    await expect(report).toHaveCount(1);
    await expect(report).toHaveAttribute("target", "_blank");
    await expect(page.locator(".pl-notice a")).toHaveAttribute("href", (await report.getAttribute("href"))!);
    await page.setViewportSize({ width: 390, height: 844 });
    const panel = page.locator(".prj-body");
    expect(await panel.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    await page.getByRole("button", { name: "Review and share" }).click();
    await expect(page.locator(".psect-draft-link")).toHaveAttribute("target", "_blank");
    await page.keyboard.press("Escape");
    await expect(report).toBeVisible();
    await expect(page.locator(".sh-dialog")).toHaveCount(0);
  } finally {
    await finishProjects(accounts, page, active);
  }
});
