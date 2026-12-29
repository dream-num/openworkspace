import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { api, call, closeAccounts, prepareAccounts, visit, workIn } from "./support/accounts";

let accounts: Page[];
test.beforeAll(async ({ browser }) => {
  accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
});
test.afterAll(async () => {
  await closeAccounts(accounts ?? []);
});

test("BP84-Lite E2E: legacy sources retain department scoping and effective dates", async () => {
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

    await visit(sales, "#/projects");
    await expect(sales.getByRole("link", { name: "My policies" })).toHaveCount(0);
    const mine = await call<{ policies: { slug: string; updatedSinceLastOpened: boolean }[] }>(
      sales,
      "projects.policy.mine",
      { asOf: "2026-04-20" },
    );
    expect(mine.policies.map((policy) => policy.slug)).toEqual(expect.arrayContaining([salesSlug, travelSlug]));
    expect(mine.policies.map((policy) => policy.slug)).not.toContain(engSlug);
    expect(mine.policies.find((policy) => policy.slug === travelSlug)?.updatedSinceLastOpened).toBe(true);
    await visit(sales, "#/projects/policies?policy=" + travelV2Draft.id);
    const source = sales.getByRole("dialog", { name: "Travel Policy" });
    await expect(source).toContainText("$250/night");
    await expect(source).toContainText("Apr 1, 2026");
    await source.press("Escape");
    await expect(sales).toHaveURL(/#\/shared-drives$/);
    await visit(sales, "#/projects/policies?policy=" + engDraft.id);
    await expect(sales).toHaveURL(/#\/shared-drives$/);
    await visit(sales, "#/projects/policies");
    await expect(sales).toHaveURL(/#\/shared-drives$/);

    for (const [asOf, limit, version] of [
      ["2026-03-20", "$200/night", 1],
      ["2026-04-20", "$250/night", 2],
    ] as const) {
      const result = await call<{ answer: string; citations: { versionNumber: number }[] }>(
        sales,
        "projects.policy.answerForDate",
        { slug: travelSlug, asOf, question: "What is the hotel limit?" },
      );
      expect(result.answer).toContain(limit);
      expect(result.citations[0].versionNumber).toBe(version);
    }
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
