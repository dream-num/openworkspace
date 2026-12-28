import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { api, call, closeAccounts, prepareAccounts, visit, workIn } from "./support/accounts";

/*
 * BP84-Lite Chrome E2E — Policies in Force Lite:
 *   1. "My policies" department scoping (Sales member sees Travel + Sales Discount, NOT Engineering On-Call)
 *      + "Updated" pill when Travel v2 takes effect after opening v1.
 *   2. Date-aware policy check ("Check policy as of date") switching 2026-03-20 (v1, $200/night)
 *      vs 2026-04-20 (v2, $250/night) with zero AI model configured (P.3).
 */

let accounts: Page[];
test.beforeAll(async ({ browser }) => {
  accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
});
test.afterAll(async () => {
  await closeAccounts(accounts ?? []);
});

test("BP84-Lite E2E: My policies department scoping and effective date", async () => {
  const [admin, sales] = accounts;
  const stamp = Date.now();
  await admin.setViewportSize({ width: 1440, height: 900 });
  await sales.setViewportSize({ width: 1440, height: 900 });
  await workIn(admin, "default");
  await workIn(sales, "default");

  const salesSession = (await (await sales.request.get(api("session"))).json()) as {
    modelsConfigured?: boolean;
    principal: { user: { id: string } };
  };
  const salesUserId = salesSession.principal.user.id;
  expect(salesSession.modelsConfigured).toBe(false);

  // BP93: Enable the `policies` Feature Suite (default OFF) for this test and restore in finally.
  await call(admin, "admin.featureSuites.set", { suiteId: "policies", enabled: true });

  let salesDeptId: string | undefined;
  let engDeptId: string | undefined;
  try {
    // Set up Sales and Engineering departments; assign Bob -> Sales.
    const salesDept = await call<{ id: string }>(admin, "organization.department.create", {
      name: `BP84 Sales ${stamp}`,
    });
    salesDeptId = salesDept.id;
    const engDept = await call<{ id: string }>(admin, "organization.department.create", {
      name: `BP84 Engineering ${stamp}`,
    });
    engDeptId = engDept.id;
    await call(admin, "organization.member.departments.set", {
      userId: salesUserId,
      primaryDepartmentId: salesDept.id,
    });

    const travelSlug = `travel-policy-${stamp}`;
    const salesSlug = `sales-discount-${stamp}`;
    const engSlug = `eng-on-call-${stamp}`;

    // Create & lock Travel Policy v1 (effective 2026-01-01, $200/night)
    const travelV1Draft = await call<{ id: string }>(admin, "projects.policy.createDraft", {
      slug: travelSlug,
      title: "Travel Policy",
      category: "finance",
      summary: "Travel and hotel reimbursement rules.",
      rulesText: "Hotel limit is $200/night for business trips.",
      policyLimits: { hotel_per_night: "$200/night" },
    });
    await call(admin, "projects.policy.approveAndLock", {
      policyId: travelV1Draft.id,
      effectiveFrom: "2026-01-01",
    });
    // Bob opens Travel Policy v1 before v2 takes effect
    await call(sales, "projects.policy.markOpened", { policyId: travelV1Draft.id });

    // Create & lock Travel Policy v2 (effective 2026-04-01, $250/night)
    const travelV2Draft = await call<{ id: string }>(admin, "projects.policy.createDraft", {
      slug: travelSlug,
      title: "Travel Policy",
      category: "finance",
      supersedesPolicyId: travelV1Draft.id,
      summary: "Updated travel lodging cap effective April 1.",
      rulesText: "Hotel limit is $250/night for business trips.",
      policyLimits: { hotel_per_night: "$250/night" },
    });
    await call(admin, "projects.policy.approveAndLock", {
      policyId: travelV2Draft.id,
      effectiveFrom: "2026-04-01",
    });

    // Create & lock Sales Discount Policy v1 (Sales dept only)
    const salesDraft = await call<{ id: string }>(admin, "projects.policy.createDraft", {
      slug: salesSlug,
      title: "Sales Discount Policy",
      category: "sales",
      summary: "Standard sales discount thresholds.",
      rulesText: "Standard sales discount cap is 15%. Exceptions above 15% require VP approval.",
      policyLimits: { max_discount: "15%" },
      departmentIds: [salesDept.id],
    });
    await call(admin, "projects.policy.approveAndLock", {
      policyId: salesDraft.id,
      effectiveFrom: "2026-01-01",
    });

    // Create & lock Engineering On-Call Policy v1 (Engineering dept only — must NOT appear for Bob!)
    const engDraft = await call<{ id: string }>(admin, "projects.policy.createDraft", {
      slug: engSlug,
      title: "Engineering On-Call Policy",
      category: "engineering",
      summary: "Pager rotation SLA.",
      rulesText: "Acknowledge P0 pages within 15 minutes.",
      departmentIds: [engDept.id],
    });
    await call(admin, "projects.policy.approveAndLock", {
      policyId: engDraft.id,
      effectiveFrom: "2026-01-01",
    });

    // ---------------------------------------------------------------------------
    // 1. Open Projects -> "My policies" as Sales member (Bob)
    // ---------------------------------------------------------------------------
    await visit(sales, "#/projects");
    await sales.getByRole("link", { name: "My policies" }).click();
    await expect(sales.getByTestId("projects-my-policies-section")).toBeVisible();

    // Travel Policy (org-wide, v2, Updated pill!) & Sales Discount Policy visible; Engineering On-Call NOT visible!
    await expect(sales.getByTestId(`policy-card-${travelSlug}`)).toBeVisible();
    await expect(sales.getByTestId(`policy-version-${travelSlug}`)).toHaveText("v2");
    await expect(sales.getByTestId(`policy-updated-${travelSlug}`)).toBeVisible();
    await expect(sales.getByTestId(`policy-card-${salesSlug}`)).toBeVisible();
    await expect(sales.getByTestId(`policy-card-${engSlug}`)).toHaveCount(0);

    // Clicking Travel Policy v2 clears the "Updated" pill
    await sales.getByTestId(`policy-card-${travelSlug}`).click();
    await expect(sales.getByTestId("policy-detail-rules")).toContainText("$250/night");
    await expect(sales.getByTestId(`policy-updated-${travelSlug}`)).toHaveCount(0);

    // ---------------------------------------------------------------------------
    // 2. Date-aware check: 2026-03-20 (v1, $200/night) vs 2026-04-20 (v2, $250/night)
    // ---------------------------------------------------------------------------
    await sales.getByTestId("policy-as-of-date-input").fill("2026-03-20");
    await sales.getByTestId("policy-question-input").fill("What is the hotel limit?");
    await sales.getByTestId("policy-check-submit").click();

    await expect(sales.getByTestId(`policy-version-${travelSlug}`)).toHaveText("v1");
    await expect(sales.getByTestId("policy-date-answer")).toContainText("$200/night");
    await expect(sales.getByTestId("policy-date-answer")).toContainText("version 1");

    await sales.getByTestId("policy-as-of-date-input").fill("2026-04-20");
    await sales.getByTestId("policy-check-submit").click();

    await expect(sales.getByTestId(`policy-version-${travelSlug}`)).toHaveText("v2");
    await expect(sales.getByTestId("policy-date-answer")).toContainText("$250/night");
    await expect(sales.getByTestId("policy-date-answer")).toContainText("version 2");
  } finally {
    await call(admin, "organization.member.departments.set", {
      userId: salesUserId,
      primaryDepartmentId: null,
      secondaryDepartmentIds: [],
    }).catch(() => undefined);
    if (salesDeptId) {
      await call(admin, "organization.department.archive", { id: salesDeptId }).catch(() => undefined);
    }
    if (engDeptId) {
      await call(admin, "organization.department.archive", { id: engDeptId }).catch(() => undefined);
    }
    await call(admin, "admin.featureSuites.set", { suiteId: "policies", enabled: false }).catch(() => undefined);
  }
});
