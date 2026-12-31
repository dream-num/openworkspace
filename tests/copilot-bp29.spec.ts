import { createServer } from "node:http";
import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "@playwright/test";
import { turnOnWithDefaults } from "./support/features";
import { freshServer, makeAdministrator, WITH_AI } from "./support/first-run";
import { STUB_KEY, startModelStub } from "./support/model-stub.mjs";

/*
 * BP29 Copilot and workspace connectors end-to-end tests (COP-BP-AT-01 to COP-BP-AT-09).
 *
 * Covers the full browser UX for:
 * - Connected workspace apps & private organizational AI posture
 * - Workspace connectors (generic CRM fake server, 100% local uploaded code folder, fake GitHub API)
 * - Reusable specialist assistants (Gems) builder & runner
 * - Grounded research reports with Drive Doc export
 * - Daily spoken summaries (playable audio + graceful text-only degradation)
 * - Standard image generation & editing (plus disabled-with-reason state)
 * - Deck creation from Copilot with editable outline preview & apply
 */

async function startLocalFakes() {
  const crmServer: Server = createServer((req, res) => {
    res.writeHead(200, { "Content-Type": "application/json" });
    res.end(
      JSON.stringify({
        contacts: [{ id: "ct-1", name: "Dana Patel", email: "dana@acme.example", accountName: "Acme Corp" }],
        accounts: [{ id: "ac-1", name: "Acme Corp", domain: "acme.example", stage: "Expansion" }],
        opportunities: [{ id: "op-1", name: "Acme Q4 Renewal", stage: "Negotiation", amount: 120000, currency: "USD" }],
        activities: [],
      }),
    );
  });
  const ghServer: Server = createServer((req, res) => {
    const parsed = new URL(req.url ?? "/", "http://127.0.0.1");
    res.writeHead(200, { "Content-Type": "application/json" });
    if (parsed.pathname === "/repos/acme/platform") {
      res.end(JSON.stringify({ full_name: "acme/platform", default_branch: "main" }));
      return;
    }
    res.end(
      JSON.stringify({
        total_count: 1,
        items: [{ path: "src/billing.ts", snippet: "export const renewalRate = 18;" }],
      }),
    );
  });
  await new Promise<void>((resolve) => crmServer.listen(0, "127.0.0.1", resolve));
  await new Promise<void>((resolve) => ghServer.listen(0, "127.0.0.1", resolve));
  return {
    crmUrl: `http://127.0.0.1:${(crmServer.address() as AddressInfo).port}`,
    ghUrl: `http://127.0.0.1:${(ghServer.address() as AddressInfo).port}`,
    async close() {
      crmServer.closeAllConnections();
      ghServer.closeAllConnections();
      await new Promise<void>((resolve) => crmServer.close(() => resolve()));
      await new Promise<void>((resolve) => ghServer.close(() => resolve()));
    },
  };
}

test("BP29: Workspace connectors (generic CRM, uploaded code folder, GitHub) and connected apps private AI overview", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const site = await freshServer(`${WITH_AI},automation`, "embedded", { WORKSPACE_TESTING: "1" });
  const model = await startModelStub();
  const fakes = await startLocalFakes();
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(site.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: "A model that works" })).toBeVisible();

    const call = async (id: string, input: object = {}) => {
      const response = await page.request.post(site.origin + "/workspace-api/capabilities/" + id, { data: input });
      expect(response.status(), id + ": " + (response.ok() ? "" : await response.text())).toBe(200);
      return response.json();
    };
    const conn = await call("models.connection.create", {
      preset: "openai-compatible",
      name: "Private Stand-in",
      address: model.url,
      key: STUB_KEY,
      private: true,
    });
    await call("models.connection.test", { id: conn.id });
    await call("models.default.set", { kind: "chat", model: { connection: conn.id, model: "gpt-4.1" } });
    await turnOnWithDefaults(call, ["copilot.assistant"]);

    // 1. Create generic CRM, local uploaded code folder, and GitHub connectors on the unified X6/X8 catalog (ADR 0080).
    const crm = await call("automation.admin.connector.create", {
      kind: "http",
      category: "crm",
      name: "Acme CRM",
      address: fakes.crmUrl,
      crm: { protocol: "rest", baseUrl: fakes.crmUrl, vendorLabel: "AcmeCRM" },
      audience: { everyone: true },
    });
    expect((await call("automation.connector.check", { connector: crm.id })).reads).toBe(1);

    const folder = await call("automation.connector.add", {
      kind: "code",
      category: "code",
      name: "Billing Folder",
      code: { sourceType: "upload" },
    });
    const uploaded = await call("automation.connector.code.upload", {
      connectorId: folder.id,
      files: [{ path: "src/quotes.ts", content: "export function quoteTotal(n: number) { return n * 18; }" }],
    });
    expect(uploaded.fileCount).toBe(1);
    expect((await call("automation.connector.check", { connector: folder.id })).reads).toBe(1);

    const gh = await call("automation.admin.connector.create", {
      kind: "http",
      category: "code",
      name: "Platform GitHub",
      address: fakes.ghUrl,
      code: { sourceType: "github", baseUrl: fakes.ghUrl, repository: "acme/platform", branch: "main" },
      audience: { everyone: true },
    });
    expect((await call("automation.connector.check", { connector: gh.id })).reads).toBe(1);

    await page.goto(site.origin + "/#/copilot");
    const composer = page.locator(".cp-composer");
    const add = composer.getByRole("button", { name: "Add to prompt" });
    await add.click();
    await composer.getByRole("menuitem", { name: "Connectors" }).click();
    for (const name of [/Acme CRM/, /Billing Folder/, /Platform GitHub/]) {
      await expect(composer.getByRole("menuitemcheckbox", { name })).toBeVisible();
    }
    const acme = composer.getByRole("menuitemcheckbox", { name: /Acme CRM/ });
    const menu = composer.getByRole("menu");
    const gap = async () => {
      const bounds = (await menu.boundingBox())!;
      return (await composer.boundingBox())!.y - bounds.y - bounds.height;
    };
    const before = (await acme.boundingBox())!;
    expect(await gap()).toBe(8);
    await acme.click();
    await expect(acme).toBeChecked();
    expect((await acme.boundingBox())!.y).toBeLessThan(before.y);
    expect(await gap()).toBe(8);
    const billing = composer.getByRole("menuitemcheckbox", { name: /Billing Folder/ });
    await billing.click();
    await expect(billing).toBeChecked();
    await expect(composer.getByRole("menuitemcheckbox", { checked: true })).toHaveCount(2);
    await expect(composer.locator(".cp-selected-source")).toHaveCount(2);
    expect(await gap()).toBe(8);
    await billing.click();
    await composer.getByRole("textbox").click();
    await expect(composer.getByRole("button", { name: /Remove Acme CRM/ })).toBeVisible();
    await expect(composer.getByRole("textbox")).toBeFocused();
    await add.click();
    await composer.getByRole("menuitem", { name: "Connectors" }).click();
    await expect(acme).toBeChecked();
    await acme.click();
    await expect(composer.locator(".cp-selected-source")).toHaveCount(0);
    await add.click();
    await expect(composer.locator(".cp-selected-source")).toHaveCount(0);

    await page.locator(".cp-preferences").click();
    const settings = page.locator(".ac-shell");
    await settings.getByRole("link", { name: "Workspace apps" }).click();
    const appsCard = settings.getByRole("region", { name: "Connected apps", exact: true });
    await expect(appsCard).toBeVisible();
    await appsCard.getByRole("button", { name: "This organization only" }).click();
    await expect(appsCard).toContainText("Drive");
    await expect(appsCard.getByText(/that you have permission to use/)).toBeVisible();
    await page.keyboard.press("Escape");

    await expect(settings.locator('.ac-nav-link[href="#/connections"]')).toHaveAttribute("href", "#/connections");
    await page.goBack();
    // A previously bookmarked overview now opens the same settings pane.
    await page.goto(site.origin + "/#/copilot/connectors");
    await expect(settings.getByRole("link", { name: "Workspace apps" })).toHaveAttribute("aria-current", "page");
    await expect(settings.getByRole("link", { name: /Organization connectors/ })).toHaveCount(0);
    await page.goto(site.origin + "/#/admin/p/automation.connectors");
    await expect(page.getByRole("heading", { name: "Outside services and agents", level: 1 })).toBeVisible();
    await expect(page.getByRole("main")).toContainText("Acme CRM");
    await expect(page.getByRole("main")).toContainText("Platform GitHub");
  } finally {
    await fakes.close();
    try {
      await model.close();
    } finally {
      await site.stop();
    }
  }
});

test("BP29: Reusable specialist assistants (Gems), research reports with Drive export, daily spoken summaries, image studio and deck creation", async ({
  page,
}) => {
  test.setTimeout(150_000);
  const site = await freshServer(WITH_AI, "embedded");
  const model = await startModelStub();
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(site.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: "A model that works" })).toBeVisible();

    const call = async (id: string, input: object = {}) => {
      const response = await page.request.post(site.origin + "/workspace-api/capabilities/" + id, { data: input });
      expect(response.status(), id + ": " + (response.ok() ? "" : await response.text())).toBe(200);
      return response.json();
    };
    const conn = await call("models.connection.create", {
      preset: "openai-compatible",
      name: "Workspace AI",
      address: model.url,
      key: STUB_KEY,
    });
    await call("models.connection.test", { id: conn.id });
    await call("models.default.set", { kind: "chat", model: { connection: conn.id, model: "gpt-4.1" } });
    await call("models.default.set", { kind: "speech", model: { connection: conn.id, model: "tts-1" } });
    await call("models.default.set", { kind: "image", model: { connection: conn.id, model: "gpt-image-1" } });
    await turnOnWithDefaults(call, [
      "copilot.assistant",
      "copilot.answersAloud",
      "copilot.images",
      "office.generation",
    ]);

    // Seed a Drive document so Gems and Research reports cite a real workspace file.
    const doc = await call("office.document.create", {
      kind: "doc",
      name: "Q4 Launch Plan",
      text: "# Q4 Launch Plan\nTarget launch date is December 18 with full 300-seat readiness.",
    });

    await page.goto(site.origin + "/#/copilot");

    // 1. Gems: create & run specialist assistant
    await page.goto(site.origin + "/#/copilot/gems");
    const gemsPanel = page.getByRole("region", { name: "Specialist assistants (Gems)" });
    await expect(page.getByRole("button", { name: "Back to chat" })).toBeVisible();
    await gemsPanel.getByRole("button", { name: "New Gem" }).click();
    await gemsPanel.getByLabel("Name").fill("Launch Specialist");
    await gemsPanel.getByLabel("Description").fill("Tracks Q4 launch dates");
    await gemsPanel.getByLabel("Instructions").fill("Answer concisely with citations.");
    await gemsPanel.getByLabel("Attached Drive file IDs (comma-separated)").fill(doc.id);
    await gemsPanel.getByRole("button", { name: "Save Gem" }).click();
    await expect(gemsPanel.getByRole("heading", { name: "Launch Specialist" })).toBeVisible();
    await gemsPanel.getByLabel("Ask this Gem").fill("When is the target launch date?");
    await gemsPanel.getByRole("button", { name: "Run Gem" }).click();
    await expect(gemsPanel.getByRole("article", { name: "Specialist answer" })).toBeVisible();
    await expect(gemsPanel.getByRole("article", { name: "Specialist answer" })).toContainText("Q4 Launch Plan");

    // 2. Research reports: run & export to Drive Doc
    await page.goto(site.origin + "/#/copilot/research");
    const researchPanel = page.getByRole("region", { name: "Research reports" });
    await researchPanel.getByLabel("Research topic or question").fill("Summarize Q4 launch readiness");
    await researchPanel.getByLabel("Export finished report to a Drive Doc").check();
    await researchPanel.getByRole("button", { name: "Produce research report" }).click();
    await expect(researchPanel.getByRole("link", { name: "Open exported Doc" })).toBeVisible();

    // 3. Daily spoken summaries: audio player when speech is enabled
    await page.goto(site.origin + "/#/copilot/briefing");
    const briefingPanel = page.getByRole("region", { name: "Daily spoken summary" });
    await briefingPanel.getByRole("button", { name: "Generate daily briefing" }).click();
    await expect(briefingPanel).toContainText("Spoken audio ready");
    await expect(briefingPanel.locator("audio")).toBeVisible();

    // 4. Image studio: generate and edit PNG image
    await page.goto(site.origin + "/#/copilot/images");
    const imagePanel = page.getByRole("region", { name: "Image studio" });
    await imagePanel.getByLabel("Image prompt").fill("Clean isometric workspace diagram");
    await imagePanel.getByRole("button", { name: "Generate image" }).click();
    await expect(imagePanel.getByRole("article", { name: "Generated image" })).toBeVisible();
    await expect(imagePanel.locator("img.cp-bp-image")).toBeVisible();
    await imagePanel.getByLabel("Edit instructions").fill("Make the palette warmer");
    await imagePanel.getByRole("button", { name: "Apply edit" }).click();
    await expect(imagePanel.getByRole("heading", { name: "Edited image" })).toBeVisible();

    // 5. Decks: preview editable outline & create presentation in Drive
    await page.request.post(`http://127.0.0.1:${model.port}/stub/script`, {
      data: {
        model: "gpt-4.1",
        responses: [
          {
            text: JSON.stringify({
              title: "Q4 Board Deck",
              slides: [
                { title: "Launch Readiness", points: ["Target date December 18", "300-seat readiness"] },
                { title: "Milestones", points: ["Final QA complete"] },
              ],
            }),
          },
          {
            text: JSON.stringify({
              slides: [
                { body: ["Target date December 18", "300-seat readiness"], notes: "Present launch readiness status." },
                { body: ["Final QA complete"], notes: "Summarize remaining milestones." },
              ],
            }),
          },
        ],
      },
    });
    await page.goto(site.origin + "/#/copilot/decks");
    const deckPanel = page.getByRole("region", { name: "Create a presentation" });
    await deckPanel.getByLabel("Presentation name (optional)").fill("Q4 Board Deck");
    await deckPanel.getByLabel("What should the deck cover?").fill("Q4 launch plan and milestones");
    await deckPanel.getByRole("button", { name: "Plan outline" }).click();
    await expect(
      deckPanel.getByLabel("Presentation outline").or(deckPanel.locator("[aria-label='Presentation outline']")),
    ).toBeVisible();
    await deckPanel.getByRole("button", { name: "Create presentation" }).click();
    await expect(deckPanel.getByRole("link", { name: "Open presentation" })).toBeVisible();
  } finally {
    try {
      await model.close();
    } finally {
      await site.stop();
    }
  }
});
