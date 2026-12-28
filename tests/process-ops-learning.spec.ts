import { expect, test } from "@playwright/test";
import {
  closeAccounts,
  call as accountsCall,
  prepareAccounts,
  visit,
  workTogetherInNewOrganization,
} from "./support/accounts";
import { openAdminPage } from "./support/admin";
import { SERVER, startEmpty } from "./support/workspace";

/*
 * BP59: Part M (Process Operations / LLMOps) + Part L (Learning Loop & Specialist Models) + Part R.4 UI.
 *
 * Verifies in real Chrome:
 * 1. Admin › Apps › AI models › Learning: Part S.1 suppression ("Fewer than 10 people"), Part L.6 regional duty
 *    confirmation checkbox gate (EU works council + Japan APPI), L.4 specialist readiness cards, fast-loop proposals
 *    scan, and recent releases navigation.
 * 2. Admin › Apps › AI models › Releases: propose AI configuration release, preview sandbox replay budget (zero real
 *    side effects), execute sandbox replay, and register an Apache-2.0 trained specialist model asset (L.7).
 * 3. Account Menu › "What of my work was used for learning" (`#/my-learning`): personal capture switches, self-service
 *    opt-out save, own summary, and personal pattern scan.
 * 4. Admin › Reporting › Processes (with >= 10 members via prepareAccounts): full 6 M.2 outcome measures, visual SVG
 *    Process Map highlighting the slowest bottleneck step (`data-slowest="true"`) and AI task step (`data-has-ai="true"`),
 *    plus strict Part S.1 suppression ("Fewer than 10 people") when filtering by a small department!
 */

test("Admin manages Learning Loop dashboard, AI Releases sandbox replay, trained assets, and employee opens personal learning page", async ({
  page,
  request,
}, info) => {
  await startEmpty({ request });
  const api = async (id: string, input: object) => {
    const res = await request.post(`${SERVER}/workspace-api/capabilities/${id}`, { data: input });
    expect(res.status(), `${id} failed: ${await res.text()}`).toBe(200);
    return res.json();
  };

  // Seed a stub configured model connection so model-dependent Learning & Releases tabs are visible (BP70 / Part P.3).
  const stubConn = (await api("models.connection.create", {
    preset: "self-hosted",
    name: "ProcessOps E2E Stub",
    address: "http://127.0.0.1:1/v1",
    models: ["stub-chat"],
    private: true,
  })) as { id: string };

  try {
    // BP93: Enable `ai.operations` (default OFF) before exercising Learning, Releases & My Learning UI.
    await api("admin.featureSuites.set", { suiteId: "ai.operations", enabled: true });
    // Reset personal opt-out and org learning policy so assertions start cleanly.
    await api("models.learning.optout.set", { structureOptOut: false, contentOptOut: false });
    await api("models.learning.policy.set", {
      scopeType: "organization",
      app: "*",
      structureCapture: true,
      contentCapture: false,
    });

    await page.setViewportSize({ width: 1440, height: 900 });

    // 1. Admin › Apps › AI models › Learning (R.4 + L.4 + L.6 + S.1)

    // Use a fixed, anonymous cohort for layout. The API tests check real role scopes and suppression.
    const report = "**/workspace-api/capabilities/models.learning.stats";
    await page.route(report, (route) => {
      if (!route.request().postDataJSON()?.assetUsageOnly) return route.fallback();
      return route.fulfill({
        json: {
          reportScope: "organization",
          suppressed: false,
          minimumGroupSize: 10,
          headcount: 50,
          assetUsage: {
            weekly: {
              drafts: 14,
              idleDrafts: 4,
              enabled: 31,
              measurable: 30,
              started: 27,
              reused: 22,
              mature: 19,
              sustained: 16,
              observed: 128,
              used: 97,
            },
            approval: {
              drafts: 5,
              enabled: 21,
              measurable: 20,
              started: 18,
              reused: 14,
              mature: 11,
              sustained: 9,
              observed: 86,
              used: 75,
            },
            edits: { compared: 36, reduced: 24, increased: 3 },
          },
        },
      });
    });
    await page.goto("/#/admin/p/models.ai/learning");
    const learningRoot = page.getByRole("region", { name: "Learning data" });
    await expect(learningRoot).toBeVisible();

    const usage = learningRoot.getByRole("region", { name: "Flow and skill usage" });
    await expect(usage.getByRole("columnheader", { name: "First run" })).toBeVisible();
    await expect(usage.getByRole("progressbar", { name: "Run at least once 27/30" })).toHaveAttribute("value", "27");
    await expect(usage.getByRole("progressbar", { name: "Reused over 4 weeks 16/19" })).toHaveAttribute("max", "19");
    await expect(usage).toContainText("Idle drafts 4");
    await expect(usage).toContainText("Of 36 skills, 24 needed fewer edits and 3 needed more.");
    await info.attach("admin-usage", { body: await usage.screenshot(), contentType: "image/png" });
    await page.unroute(report);

    // Single-user local workspace (< 10 members): overview shows Part S.1 "Fewer than 10 people" suppression!
    const overviewCard = learningRoot.getByRole("region", { name: "Learning loop overview" });
    await expect(overviewCard).toContainText(/Fewer than 10 people/i);

    // L.6 Regional legal duties confirmation gate: ticking content capture disables Save until EU/APPI box is checked!
    const policyCard = learningRoot.getByRole("region", { name: "Capture policies" });
    await policyCard.getByLabel("Opt in to content capture for this scope and app (respects employee opt-out)").check();
    const savePolicyBtn = policyCard.getByRole("button", { name: "Save capture policy" });
    await expect(savePolicyBtn).toBeDisabled();
    await policyCard
      .getByLabel("Confirm EU employee-representative consultation and Japan APPI employee notice duties")
      .check();
    await expect(savePolicyBtn).toBeEnabled();
    await savePolicyBtn.click();
    await expect(learningRoot.getByRole("status")).toContainText("Capture policy saved.");
    await expect(policyCard).toContainText("EU/APPI");

    // L.4 Specialist training readiness cards render with "Keep using fast loop" advice for low-volume orgs
    const readinessCard = learningRoot.getByRole("region", { name: "Specialist training readiness by task" });
    await expect(readinessCard).toBeVisible();
    await expect(readinessCard).toContainText("Keep using fast loop");

    // L.2 Fast-loop org proposal scan button works cleanly
    const proposalsCard = learningRoot.getByRole("region", { name: "Fast-loop skill and flow proposals" });
    await proposalsCard.getByRole("button", { name: "Scan for proposals" }).click();
    await expect(learningRoot.getByRole("status")).toContainText(/Scanned confirmed work/i);

    // 2. Navigate via "Open Releases" to Admin › Apps › AI models › Releases (M.3/M.4/M.5/L.7)
    await learningRoot.getByRole("link", { name: "Open Releases" }).click();
    const releasesRoot = page.getByRole("region", { name: "Releases", exact: true });
    await expect(releasesRoot).toBeVisible();

    // Propose a new AI configuration release
    const proposeForm = releasesRoot.getByRole("region", { name: "Propose new release" });
    const releaseTitle = `Expense Prompt Release ${Date.now()}`;
    await proposeForm.getByLabel("Release name").fill(releaseTitle);
    await proposeForm.getByLabel("Description").fill("Verify sandbox replay gate in E2E");
    await proposeForm.getByRole("button", { name: "Propose release" }).click();
    await expect(releasesRoot.getByRole("status")).toContainText(/Proposed release v/i);

    const releaseRow = releasesRoot.locator("tbody tr", { hasText: releaseTitle }).first();
    await expect(releaseRow).toBeVisible();

    // Preview replay budget before starting (M.4)
    await releaseRow.getByRole("button", { name: "Preview replay budget" }).click();
    await expect(releasesRoot.getByRole("status")).toContainText(/Estimated replay budget:.*Zero real side effects/i);

    // Run isolated sandbox replay -> passes with stubbed side effects and 0 executed!
    await releaseRow.getByRole("button", { name: "Run sandbox replay" }).click();
    await expect(releasesRoot.getByRole("status")).toContainText(/Sandbox replay passed.*0 executed/i);
    await expect(releaseRow).toHaveAttribute("data-release-status", "replay_passed");
    await expect(releaseRow).toContainText("Replay passed");

    // L.7 Register, evaluate, and promote an Apache-2.0 trained specialist model asset (Finding #11)
    const assetsCard = releasesRoot.getByRole("region", { name: "Trained specialist model assets" });
    const assetTitle = `Northstar Expense LoRA ${Date.now()}`;
    await assetsCard.getByLabel("Asset name").fill(assetTitle);
    await assetsCard.getByLabel("Base model").fill("Qwen2.5-7B-Instruct");
    await assetsCard.getByLabel("Base license (e.g. Apache-2.0, MIT)").fill("Apache-2.0");
    await assetsCard.getByLabel("Sensitivity label ID").fill("confidential");
    await assetsCard.getByLabel("Encrypted storage reference").fill("kms://vault/northstar/expense-lora.enc");
    await assetsCard.getByRole("button", { name: "Register trained asset" }).click();
    await expect(releasesRoot.getByRole("status")).toContainText("Trained specialist model asset registered.");
    const assetRow = assetsCard.locator("tbody tr", { hasText: assetTitle }).first();
    await expect(assetRow).toBeVisible();
    await assetRow.getByRole("button", { name: "Mark evaluated" }).click();
    await expect(assetRow).toContainText("Evaluated");
    await expect(assetRow.getByRole("button", { name: "Promote" })).toBeVisible();

    // M.5 small-org process measures note is displayed on Rollouts card (Finding #12)
    await expect(releasesRoot.getByRole("region", { name: "Department rollout & A/B experiment" })).toContainText(
      /small organizations/i,
    );

    // 3. Personal view: Account Menu -> "What of my work was used for learning" (`#/my-learning`, L.6)
    await page.goto("/#/my-learning");
    const minePage = page.getByRole("main", { name: "What of my work was used for learning" });
    await expect(minePage).toBeVisible();
    await expect(minePage.getByRole("region", { name: "Digital assets" })).toHaveCount(0);

    await expect(minePage.getByRole("region", { name: "Proposals from your work" })).toHaveCount(0);
    await expect(minePage.getByText("Flow and skill usage")).toHaveCount(0);
    await expect(minePage.getByRole("button", { name: "Check for repeated patterns" })).toHaveCount(0);
    const switchesCard = minePage.getByRole("region", { name: "Capture switches that apply to you" });
    await expect(switchesCard).toBeVisible();
    await expect(switchesCard.locator('[data-applicable-policies="true"]')).toBeVisible();
    await expect(switchesCard.locator('[data-content-apps="true"]')).toContainText("*");
    await expect(minePage.getByRole("region", { name: "Erase my learning data" })).toBeVisible();
    await expect(minePage.getByRole("region", { name: "Your own capture summary" })).toBeVisible();

    // Save personal opt-out choice & reset
    const optOutCard = minePage.getByRole("region", { name: "Your privacy opt-out choices" });
    await optOutCard.getByLabel("Opt out of content capture").check();
    await optOutCard.getByRole("button", { name: "Save preferences" }).click();
    await expect(minePage.getByRole("status")).toContainText("Your learning privacy preferences were saved.");

    await optOutCard.getByLabel("Opt out of content capture").uncheck();
    await optOutCard.getByRole("button", { name: "Save preferences" }).click();
    await expect(minePage.getByRole("status")).toContainText("Your learning privacy preferences were saved.");

    // Model a quiet inbox delivery. Decisions and private reads use real capabilities.
    const noticeList = "**/workspace-api/capabilities/notifications.attention.list";
    const noticeDetail = "**/workspace-api/capabilities/notifications.attention.get";
    const notices = [
      ["flow", "Make shift handover a weekly flow?", "weekly-example"],
      ["skill", "Save a method from your recent work", "method"],
      ["memory", "Remember a preference for next time?", "pref"],
      ["assets", "Review a change to a source you use", "sources"],
      ["knowledge", "Review the sources of new terms", "terms"],
    ].map(([category, title, id]) => {
      const flow = category === "flow";
      const app = flow ? "models" : "copilot";
      const level = flow ? "P2" : "P3";
      return {
        id,
        app,
        title,
        workspaceId: "default",
        userId: "local",
        category: flow ? "proposal" : "message",
        resource: { type: flow ? "models.learning" : "copilot.learning." + category, id },
        kind: flow ? "models.learning.proposal" : "copilot.learning",
        level,
        baseLevel: level,
        state: "new",
        decision: flow,
        at: Date.now(),
        evidence: [],
        secondLevelLinks: [],
        escalatedCount: 0,
        updatedAt: Date.now(),
        popupSuppressed: true,
        canUndo: false,
        requiresDetailReview: false,
        link: "/#/notifications?source=" + app,
        actions: flow
          ? ["Save draft", "Enable weekly", "Decline"].map((label, i) => ({
              id: ["accept", "enable", "decline"][i],
              label,
              primary: i === 0,
              style: i === 0 ? "primary" : "outlined",
              capability: "models.learning.proposals.decide",
            }))
          : [],
      };
    });
    await page.route(noticeList, (route) => route.fulfill({ json: { items: notices, unread: notices.length } }));
    await page.route(noticeDetail, (route) =>
      route.fulfill({ json: { item: notices.find((n) => n.id === route.request().postDataJSON().id), history: [] } }),
    );
    await page.route("**/workspace-api/capabilities/notifications.attention.open", (route) =>
      route.fulfill({ json: {} }),
    );
    const proposals = page.locator(".at-drawer");
    const openNotice = async (index: number) => {
      if (await proposals.isVisible()) await page.keyboard.press("Escape");
      await page.locator(".nt-title").filter({ hasText: notices[index].title }).click();
      await expect(proposals).toBeVisible();
    };
    const example = "Balance review " + Date.now().toString(36);
    for (let count = 0; count < 3; count++) {
      await api("models.learning.capture.record", {
        kind: "trajectory",
        app: "todos",
        capabilityIds: ["todos.item.list", "todos.list.list"],
        objectTypes: [example],
        outcome: "accepted",
      });
    }

    await api("models.learning.proposals.scan", { targetScope: "personal" });
    await page.goto("/#/notifications");
    await openNotice(1);
    const method = proposals.getByRole("listitem").filter({ hasText: example });
    await method.locator("summary").press("Enter");
    await expect(method.getByText(/Private read-only skill, off until enabled/)).toBeVisible();
    const estimate = method.getByText("For 3 unedited tasks, that could save 3 requests.");
    await expect(estimate).toBeHidden();
    await method.locator(".md-evidence summary").click();
    await expect(estimate).toBeVisible();
    await expect(method).toContainText("Saving this skill creates no flow or schedule.");
    await expect(method).toContainText("One request can combine 2 actions.");
    await method.getByRole("button", { name: "Accept", exact: true }).click();

    await expect(proposals.locator("[data-accepted-proposal]")).toBeVisible();
    await page.keyboard.press("Escape");
    await page.goto("/#/my-learning");
    const saved = minePage.getByRole("region", { name: "Submit a method for review" });
    const submitted = saved.getByRole("listitem").filter({ hasText: example });
    await expect(submitted.getByTitle("todos.item.list → todos.list.list")).toBeVisible();
    await submitted.getByRole("button", { name: "Submit to organization" }).click();
    await expect(minePage.getByText("Submitted for independent review.")).toBeVisible();

    const policy = await api("office.document.create", {
      kind: "doc",
      name: "Reserve " + example,
      text: "First policy",
    });
    const limit = await api("office.document.create", {
      kind: "doc",
      name: "Limits " + example,
      text: "First threshold",
    });
    const skillName = "Posting " + example;
    const skill = await api("copilot.skill.create", {
      name: skillName,
      description: "Review posting evidence",
      instructions: "Verify approval before posting.",
    });
    for (const file of [policy, limit]) {
      await api("copilot.assets.review", {
        target: { kind: "skill", id: skill.id },
        source: { kind: "knowledge", id: file.id },
        version: (await api("copilot.assets.list", {})).version,
      });
    }
    const selected = proposals.getByRole("listitem").filter({ hasText: skillName });
    await api("office.doc.write", { id: policy.id, text: "Second policy", mode: "replace" });
    await api("office.doc.write", { id: limit.id, text: "Updated threshold", mode: "replace" });

    await page.goto("/#/notifications");
    await openNotice(3);
    await selected.locator("summary").press("Space");
    await expect(selected.getByRole("link", { name: "Reserve " + example })).toHaveAttribute(
      "href",
      "#/file/" + policy.id,
    );
    const confirm = selected.getByRole("button", { name: "Confirm version" });
    await expect(confirm).toHaveCount(2);
    await expect(selected.getByRole("link", { name: "Limits " + example })).toHaveAttribute(
      "href",
      "#/file/" + limit.id,
    );
    await confirm.first().click();
    await expect(confirm).toHaveCount(0);
    await selected.locator("summary").press("Enter");
    await expect(confirm).toHaveCount(1);
    await confirm.click();
    await expect(selected).toHaveCount(0);
    await api("drive.file.trash", { id: policy.id });
    await page.reload();
    await openNotice(3);
    await selected.locator("summary").press("Enter");
    await expect(selected).toContainText("Unavailable");
    await expect(selected).not.toContainText("Reserve " + example);
    await expect(selected.getByRole("button", { name: "Confirm version" })).toHaveCount(0);

    // The API tests exercise real multi-day captures. Here the browser
    // receives one review at a fixed point in that history.
    const catalog = "**/workspace-api/capabilities/copilot.assets.list";
    const advice = "Quarterly review " + example;
    const topics = "**/workspace-api/capabilities/knowledge.ontology.suggestions";
    const privateNotices = "**/workspace-api/capabilities/copilot.agent.conversation.get";
    await page.route(topics, (route) =>
      route.fulfill({
        json: {
          suggestions: [
            { label: "Dispatch credit", count: 5 },
            { label: "Return windows", count: 3 },
          ],
        },
      }),
    );
    await page.route(privateNotices, (route) =>
      route.fulfill({ json: { notices: [{ id: "pref", preference: "I prefer tables for dispatch reports." }] } }),
    );
    const mine = "**/workspace-api/capabilities/models.learning.mine";
    await page.route(mine, async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      body.pendingProposals.push({
        id: "weekly-example",
        title: "Shift handover",
        kind: "flow",
        evidenceCount: 4,
        draftPayload: {
          weekday: "Monday",
          timeZone: "UTC",
          suggestedLocalTime: "14:30",
          canEnable: true,
          schedulePreview: { actionsPerRun: 2, observedWeeks: 4, localTime: { editableBeforeAcceptance: true } },
        },
      });
      await route.fulfill({ response, json: body });
    });
    await page.route(catalog, async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      body.items.push({
        kind: "flow",
        id: "schedule-example",
        name: "Inbox review",
        mine: true,
        state: "current",
        revision: "1",
        blocked: false,
        dependencies: [],
        value: { action: "schedule", completed: 0, corrected: 0, failed: 0 },
      });
      body.items.push({
        kind: "skill",
        id: "review-example",
        name: advice,
        mine: true,
        state: "current",
        revision: "2",
        blocked: false,
        dependencies: [],
        value: {
          action: "update",
          completed: 3,
          corrected: 3,
          negativeFeedback: 2,
          failed: 0,
          fewerRequests: 4,
          deliveries: 6,
          edited: 5,
          businessEdits: 1,
          formatEdits: 2,
          requiredSignatures: 1,
          unclassifiedEdits: 1,
        },
      });
      await route.fulfill({ response, json: body });
    });

    await openNotice(4);
    const topicsRow = proposals.locator(".md-line").filter({ hasText: "Dispatch credit" });
    await expect(topicsRow).toHaveCount(1);
    await expect(topicsRow).toContainText("Return windows");
    await topicsRow.locator("summary").click();
    await expect(proposals.getByRole("link", { name: "Review knowledge sources" })).toHaveCount(1);

    await openNotice(2);
    await expect(proposals.getByRole("button", { name: "Save to memory" })).toBeVisible();
    await expect(proposals.getByText("I prefer tables for dispatch reports.")).toHaveCount(1);

    await openNotice(3);
    const review = proposals.getByRole("listitem").filter({ hasText: advice });
    await expect(review).toContainText("Update recommended");
    await review.locator("summary").press("Enter");
    await expect(review.getByRole("button", { name: "Keep using" })).toBeVisible();
    await expect(review.getByRole("button", { name: "Retire" })).toHaveCount(0);

    await expect(proposals).not.toContainText("Business corrections");
    await openNotice(0);
    const handover = proposals.getByRole("listitem").filter({ hasText: "Shift handover" });
    await expect(proposals).toHaveAttribute("data-suggestion", "true");
    await expect(handover).toContainText("First run if enabled");
    await expect(handover).toContainText("Every Monday at 14:30 (UTC)");
    await handover.locator("summary").press("Enter");
    await expect(handover.getByText(/First run if enabled/)).toBeVisible();
    await expect(proposals.getByText(/Every Monday at 14:30/)).toHaveCount(1);
    await expect(proposals.getByRole("button", { name: "Enable weekly" })).toBeEnabled();
    await expect(proposals.getByRole("button", { name: "Save draft", exact: true })).toBeEnabled();
    await expect(proposals).not.toContainText("Reused over 4 weeks");
    await expect(proposals.getByRole("button", { name: "Hand over" })).toHaveCount(0);
    await info.attach("notification-flow", { body: await proposals.screenshot(), contentType: "image/png" });
    await page.keyboard.press("Escape");
    await page.unroute(noticeDetail);
    await page.unroute(noticeList);
    await page.unroute(privateNotices);
    await page.unroute(topics);
    await page.unroute(mine);
    await page.unroute(catalog);

    // Clean up org policy back to contentCapture: false
    await api("models.learning.policy.set", {
      scopeType: "organization",
      app: "*",
      structureCapture: true,
      contentCapture: false,
    });
  } finally {
    await request
      .post(`${SERVER}/workspace-api/capabilities/admin.featureSuites.set`, {
        data: { suiteId: "ai.operations", enabled: false },
      })
      .catch(() => undefined);
    await request
      .post(`${SERVER}/workspace-api/capabilities/models.connection.remove`, { data: { id: stubConn.id } })
      .catch(() => undefined);
  }
});

test("Admin inspects Process Map bottlenecks, AI task participation, 6 measures, and S.1 department suppression", async ({
  browser,
}) => {
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [hedy, grace] = pages;
  const importedUserIds: string[] = [];
  let smallDeptId: string | undefined;
  let stubConnId: string | undefined;
  try {
    // The report counts everyone in the organization, including accounts created by earlier tests.
    await workTogetherInNewOrganization(hedy, grace, `Process reporting ${Date.now()}`);
    await accountsCall(hedy, "admin.featureSuites.set", { suiteId: "ai.operations", enabled: true });
    const stubConn = await accountsCall<{ id: string }>(hedy, "models.connection.create", {
      preset: "self-hosted",
      name: "ProcessOps Accounts Stub",
      address: "http://127.0.0.1:1/v1",
      models: ["stub-chat"],
      private: true,
    });
    stubConnId = stubConn.id;
    const stamp = Date.now().toString(36);
    const existing = await accountsCall<{ userId: string; state: string; role: string }[]>(
      hedy,
      "organization.member.list",
      {},
    );
    const activeNonGuest = existing.filter((m) => m.state === "active" && m.role !== "guest").length;
    if (activeNonGuest < 12) {
      const needed = 12 - activeNonGuest;
      const csvLines = ["email,name,role"];
      for (let i = 1; i <= needed; i++) {
        csvLines.push(`proc-ops-${stamp}-${i}@example.com,Process Member ${i},member`);
      }
      const imported = await accountsCall<{ rows: { userId?: string; action: string }[] }>(
        hedy,
        "organization.member.import.csv",
        {
          csv: csvLines.join("\n"),
          dryRun: false,
        },
      );
      for (const row of imported.rows) {
        if (row.userId && row.action === "create") importedUserIds.push(row.userId);
      }
    }

    // Create a small department (1 member -> < 10) to verify Part S.1 suppression on department filter!
    const smallDept = await accountsCall<{ id: string }>(hedy, "organization.department.create", {
      name: `Boutique Legal ${stamp}`,
    });
    smallDeptId = smallDept.id;
    if (importedUserIds[0]) {
      await accountsCall(hedy, "organization.member.departments.set", {
        userId: importedUserIds[0],
        primaryDepartmentId: smallDept.id,
      });
    }

    // Register a process with a clear slowest bottleneck step (`legal_review`) and AI task step (`ai_routing`)
    const procSlug = `contract-review-${stamp}`;
    const procRes = await accountsCall<{ process: { id: string } }>(hedy, "models.process.register", {
      slug: procSlug,
      name: `Contract Review ${stamp}`,
      steps: [
        { id: "intake", name: "Sales Intake", app: "forms", transitionsTo: ["ai_routing"] },
        {
          id: "ai_routing",
          name: "AI Clause Routing",
          app: "copilot",
          aiTaskId: `routing-${stamp}`,
          transitionsTo: ["legal_review"],
        },
        { id: "legal_review", name: "Legal Counsel Review", app: "approvals", transitionsTo: ["sign"] },
        { id: "sign", name: "Signature", app: "approvals", transitionsTo: [] },
      ],
    });
    const nowMs = Date.now();
    await accountsCall(hedy, "models.process.instance.record", {
      processId: procRes.process.id,
      correlationId: `cr-e2e-${stamp}-1`,
      startedAt: nowMs - 16_000_000,
      completedAt: nowMs - 500_000,
      reworkCount: 0,
      modelCostUsd: 0.025,
      satisfactionScore: 4.6,
      outcome: "completed",
      stepDurationsMs: { intake: 180_000, ai_routing: 45_000, legal_review: 12_000_000, sign: 240_000 },
    });

    await hedy.setViewportSize({ width: 1440, height: 900 });
    await visit(hedy, "#/admin");
    await openAdminPage(hedy, "Reporting", "Processes");
    const procPage = hedy.getByRole("region", { name: "Processes", exact: true });
    await expect(procPage).toBeVisible();

    // Inspect the registered process map & 6 M.2 measures
    const procRow = procPage.locator("tbody tr", { hasText: `Contract Review ${stamp}` }).first();
    await expect(procRow).toBeVisible();
    await procRow.getByRole("button", { name: "Inspect map & measures" }).click();

    const mapRegion = procPage.getByRole("region", { name: "Process map" });
    await expect(mapRegion).toBeVisible();
    await expect(mapRegion.getByText(/12 people/i)).toBeVisible();
    await expect(mapRegion.getByRole("region", { name: "Outcome measures" })).toBeVisible();
    await expect(mapRegion.locator("svg.md-process-svg")).toBeVisible();

    // Slowest bottleneck step (`legal_review`) and AI task step (`ai_routing`) must be highlighted!
    await expect(mapRegion.locator('[data-step-id="legal_review"][data-slowest="true"]')).toContainText("Slowest step");
    await expect(mapRegion.locator('[data-step-id="ai_routing"][data-has-ai="true"]')).toContainText("AI task");

    // All 5 M.2 SLO fields are exposed and save cleanly!
    const sloForm = mapRegion.getByRole("form", { name: "Process SLOs" });
    await sloForm.getByLabel("First-pass yield").fill("0.9");
    await sloForm.getByLabel("Max cycle time (hours)").fill("24");
    await sloForm.getByLabel("Overdue share").fill("0.05");
    await sloForm.getByLabel("Max cost / case (USD)").fill("0.25");
    await sloForm.getByLabel("Satisfaction").fill("4.2");
    await sloForm.getByRole("button", { name: "Save SLO" }).click();
    await expect(procPage.getByRole("status")).toContainText("Process SLO targets saved.");

    // M.6 Redacted Trace Viewer drawer opens for models.trace.read holders with NO per-person filter!
    await procPage.getByRole("button", { name: "View redacted traces" }).click();
    const traceDrawer = procPage.getByRole("region", { name: "Redacted model call traces" });
    await expect(traceDrawer).toBeVisible();
    await expect(traceDrawer).toContainText(/per-person filtering is disabled/i);
    await traceDrawer.getByRole("button", { name: "Close" }).click();
    await expect(traceDrawer).toBeHidden();

    // Filter by the small department (< 10 members) -> strictly suppressed ("Fewer than 10 people")
    // Exact numeric headcount MUST NOT be shown on suppressed UI rows!
    await mapRegion.getByLabel("Filter by department").selectOption(smallDept.id);
    const suppressedProcessBox = mapRegion.locator('[data-suppressed="true"]');
    await expect(suppressedProcessBox).toContainText(`Boutique Legal ${stamp}`);
    await expect(suppressedProcessBox).toContainText(/Fewer than 10 people/i);
    await expect(suppressedProcessBox).not.toContainText(/1 people/i);
    await expect(mapRegion.locator("svg.md-process-svg")).toHaveCount(0);

    // Also verify Admin › Apps › AI models › Learning shows unsuppressed org KPIs (>= 12 members),
    // includes the `Discard rate` column in the per-department table, AND hides exact numeric headcount
    // on the suppressed "Boutique Legal" row!
    await visit(hedy, "#/admin/p/models.ai/learning");
    const learningOverview = hedy.getByRole("region", { name: "Learning loop overview" });
    await expect(learningOverview).toBeVisible();
    await expect(learningOverview).toContainText("Confirm rate");
    await expect(learningOverview.locator("table thead")).toContainText("Discard rate");
    const smallDeptRow = learningOverview.locator("tbody tr", { hasText: `Boutique Legal ${stamp}` });
    await expect(smallDeptRow).toContainText(/Fewer than 10 people/i);
    await expect(smallDeptRow).not.toContainText(/1 people/i);

    // Verify self-service erasure on `#/my-learning` in this isolated `prepareAccounts` workspace!
    await visit(hedy, "#/my-learning");
    const hedyMine = hedy.getByRole("main", { name: "What of my work was used for learning" });
    const erasureCard = hedyMine.getByRole("region", { name: "Erase my learning data" });
    await erasureCard.getByLabel("Reason (optional)").fill("Verify self-service erasure in E2E");
    await erasureCard.getByRole("button", { name: "Request erasure" }).click();
    const confirm = hedy.getByRole("dialog", { name: "Erase learning data?" });
    await confirm.getByRole("button", { name: "Cancel" }).click();
    await expect(erasureCard.getByLabel("Reason (optional)")).toHaveValue("Verify self-service erasure in E2E");
    await erasureCard.getByRole("button", { name: "Request erasure" }).click();
    await confirm.getByRole("button", { name: "Erase data" }).click();
    await expect(hedyMine.getByRole("status").first()).toContainText(/Erasure recorded:/i);
    await expect(hedyMine).toContainText(/Erasure active/i);
  } finally {
    for (const userId of importedUserIds) {
      await accountsCall(hedy, "organization.member.remove", { userId }).catch(() => undefined);
    }
    if (smallDeptId) {
      await accountsCall(hedy, "organization.department.archive", { id: smallDeptId }).catch(() => undefined);
    }
    if (stubConnId) {
      await accountsCall(hedy, "models.connection.remove", { id: stubConnId }).catch(() => undefined);
    }
    await accountsCall(hedy, "admin.featureSuites.set", { suiteId: "ai.operations", enabled: false }).catch(
      () => undefined,
    );
    await closeAccounts(pages);
  }
});
