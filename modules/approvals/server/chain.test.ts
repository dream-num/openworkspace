import assert from "node:assert/strict";
import { test } from "node:test";
import {
  approvalsEvents,
  approvalStarterTemplates,
  convertCurrencyAmount,
  defaultSpecialCases,
  evaluateCondition,
  validateAndComputeFormValues,
  type ApprovalChainSpec,
  type ApprovalFormSchema,
  type ApprovalSpecialCasesConfig,
  type DepartmentRouteOverride,
} from "@open-workspace/core/approvals";
import type { CalendarOooPort } from "@open-workspace/server-core/approvals";
import { createEvents } from "@open-workspace/server-core/events";
import { memoryOutbox } from "@open-workspace/server-core/events/repository";
import { productLocalization } from "@open-workspace/server-core/localization";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { OrganizationRolesPort } from "@open-workspace/server-core/org-roles";
import { createTasks } from "@open-workspace/server-core/tasks";
import { memoryTasks } from "@open-workspace/server-core/tasks/memory";
import { resolveApprovalChain, resolveEffectiveTemplateConfig, type EffectiveTemplateRules } from "./chain.ts";
import { memoryApprovals } from "./memory.ts";
import { createApprovalsService } from "./service.ts";

/*
 * Unit tests for BP55 Step 2 chain engine (Part B.3, B.3a):
 * - Server-side form total computation & validation
 * - Nested conditional branches + default branch
 * - All 4 chain termination rules (levels, until_title_or_role, until_department_level, until_approval_limit DoA)
 * - All 6 special cases (no self-approval, duplicate auto-pass, no approver found fallback/stop_with_reason,
 *   SLA defaults, away delegate + Calendar OOO, BP57B SoD conflicts)
 * - Per-department route overrides
 */

const WORKSPACE = "ws-chain";

function approvalEventsFixture() {
  const events = createEvents({ outbox: memoryOutbox(), tasks: createTasks({ repository: memoryTasks() }) });
  events.declare("approvals", Object.values(approvalsEvents));
  return events;
}

interface MockPerson {
  id: string;
  name: string;
  title?: string;
  managerId?: string | null;
  primaryDepartmentId?: string | null;
  deptChain?: string[];
  roles?: string[];
  limit?: { amount: number; currency: string };
}

function makeFixture(
  people: MockPerson[],
  options: {
    businessHeads?: string[];
    deptHeads?: Record<string, string[]>;
    roleHolders?: Record<string, { roleName: string; limit?: { amount: number; currency: string }; userIds: string[] }>;
    sodConflicts?: { roleAId: string; roleBId: string; reason: string }[];
    oooUsers?: Record<string, { outOfOffice: boolean; summary?: string }>;
  } = {},
) {
  const repository = memoryApprovals();
  const byId = new Map(people.map((p) => [p.id, p]));

  const memberships: Memberships = {
    async of() {
      return [];
    },
    async admit() {},
    async invitations() {
      return [];
    },
    async answer() {
      return undefined;
    },
    async local() {
      return { id: WORKSPACE, name: "Test", role: "owner", state: "active", joinedAt: 0 };
    },
    async membership(_ws, userId) {
      const p = byId.get(userId);
      return p ? { role: "member", state: "active" } : undefined;
    },
    async people(_ws, ids) {
      return ids
        .map((id) => byId.get(id))
        .filter((p): p is MockPerson => Boolean(p))
        .map((p) => ({ id: p.id, name: p.name }));
    },
    async groupsOf() {
      return [];
    },
    async departmentChain(_ws, target) {
      if (target.user) return byId.get(target.user)?.deptChain ?? [];
      if (target.department) {
        for (const p of people) {
          const chain = p.deptChain ?? [];
          const idx = chain.indexOf(target.department);
          if (idx >= 0) return chain.slice(0, idx + 1);
        }
        return [target.department];
      }
      return [];
    },
    async organizationHeadsOf() {
      return options.businessHeads ?? [];
    },
    async roles(_workspace, users) {
      return new Map(users.filter((id) => byId.has(id)).map((id) => [id, "member" as const]));
    },
    async departmentHeadsOf(_ws, departmentId) {
      return options.deptHeads?.[departmentId] ?? [];
    },
    async managerOf(_ws, userId) {
      return byId.get(userId)?.managerId ?? undefined;
    },
    async memberProfiles(_ws, userIds) {
      const out = new Map<
        string,
        { userId: string; name: string; title?: string; managerId?: string | null; primaryDepartmentId?: string | null }
      >();
      for (const uid of userIds ?? []) {
        const p = byId.get(uid);
        if (p) {
          out.set(uid, {
            userId: p.id,
            name: p.name,
            ...(p.title ? { title: p.title } : {}),
            managerId: p.managerId ?? null,
            primaryDepartmentId: p.primaryDepartmentId ?? null,
          });
        }
      }
      return out;
    },
  };

  const allRoles = Object.entries(options.roleHolders ?? {}).map(([roleId, entry]) => ({
    id: roleId,
    workspaceId: WORKSPACE,
    name: entry.roleName,
    description: "",
    ...(entry.limit ? { approvalLimit: entry.limit, attributes: { approvalLimit: entry.limit } } : {}),
    createdAt: 0,
    createdBy: "admin",
    updatedAt: 0,
    version: 1,
  }));
  const rolesById = new Map(allRoles.map((r) => [r.id, r]));

  const orgRoles: OrganizationRolesPort = {
    async roleExists(_ws, roleId) {
      return rolesById.has(roleId);
    },
    async roleNames(_ws, roleIds) {
      const m = new Map<string, string>();
      for (const id of roleIds) {
        const r = rolesById.get(id);
        if (r) m.set(id, r.name);
      }
      return m;
    },
    async rolesHeldBy(_ws, userId) {
      const held = new Set(byId.get(userId)?.roles ?? []);
      for (const [roleId, entry] of Object.entries(options.roleHolders ?? {})) {
        if (entry.userIds.includes(userId)) held.add(roleId);
      }
      return [...held];
    },
    async getRole(_ws, roleId) {
      return rolesById.get(roleId);
    },
    async listRoles() {
      return allRoles;
    },
    async resolveHolders(_ws, roleId, departmentId) {
      const role = rolesById.get(roleId);
      const entry = options.roleHolders?.[roleId];
      if (!role || !entry) return undefined;
      return {
        role,
        departmentId,
        source: "direct",
        matchedDepartmentId: departmentId,
        ...(entry.limit ? { approvalLimit: entry.limit } : {}),
        holders: entry.userIds.map((uid) => ({
          userId: uid,
          name: byId.get(uid)?.name ?? uid,
          assignmentId: `a-${roleId}-${uid}`,
          assignedDepartmentId: departmentId,
          scope: "department_and_below",
        })),
      };
    },
    async holdsRole(_ws, userId, roleId) {
      return (await orgRoles.rolesHeldBy(WORKSPACE, userId)).includes(roleId);
    },
    async conflictsBetween(_ws, roleAId, roleBId) {
      const c = (options.sodConflicts ?? []).find(
        (rule) =>
          (rule.roleAId === roleAId && rule.roleBId === roleBId) ||
          (rule.roleAId === roleBId && rule.roleBId === roleAId),
      );
      if (!c) return undefined;
      return {
        id: `sod-${roleAId}-${roleBId}`,
        workspaceId: WORKSPACE,
        roleAId: c.roleAId,
        roleBId: c.roleBId,
        reason: c.reason,
        createdAt: 0,
        createdBy: "admin",
      };
    },
  };

  const calendarOoo: CalendarOooPort = {
    async isOutOfOffice(_ws, userId) {
      return options.oooUsers?.[userId] ?? { outOfOffice: false };
    },
  };

  return {
    repository,
    deps: {
      repository,
      memberships,
      orgRoles: () => orgRoles,
      calendarOoo: () => calendarOoo,
      now: () => 1_700_000_000_000,
    },
  };
}

function makeRules(
  chainSpec: ApprovalChainSpec,
  overrides: {
    formSchema?: ApprovalFormSchema;
    specialCases?: Partial<ApprovalSpecialCasesConfig>;
    templateAdminIds?: string[];
  } = {},
): EffectiveTemplateRules {
  const base = defaultSpecialCases();
  return {
    templateId: "tpl-1",
    templateVersion: 1,
    templateName: "Test Template",
    formSchema: overrides.formSchema ?? {
      amountFieldId: "totalAmount",
      currencyFieldId: "currency",
      defaultCurrency: "USD",
      fields: [
        { id: "title", label: "Title", type: "short_text", required: true },
        { id: "totalAmount", label: "Amount", type: "currency" },
        { id: "currency", label: "Currency", type: "short_text" },
        { id: "category", label: "Category", type: "short_text" },
      ],
    },
    chainSpec,
    specialCases: {
      ...base,
      ...overrides.specialCases,
      timeouts: { ...base.timeouts, ...overrides.specialCases?.timeouts },
      awayDelegate: { ...base.awayDelegate, ...overrides.specialCases?.awayDelegate },
      separationOfDuties: { ...base.separationOfDuties, ...overrides.specialCases?.separationOfDuties },
    },
    templateAdminIds: overrides.templateAdminIds ?? ["u-admin"],
  };
}

test("server recomputes line_items totals and ignores tampered client totalAmount", () => {
  const expense = approvalStarterTemplates.find((s) => s.slug === "expense-claim")!;
  const res = validateAndComputeFormValues(expense.formSchema, {
    title: "Q4 travel",
    currency: "USD",
    items: [
      { description: "Flight", category: "Travel", amount: 6500 },
      { description: "Hotel", category: "Lodging", amount: 5200 },
    ],
    totalAmount: 10, // Tampered client total MUST be overwritten!
  });
  assert.deepEqual(res.errors, []);
  assert.equal(res.values.totalAmount, 11700);
  assert.equal(res.amount, 11700);
  assert.equal(res.currency, "USD");
});

test("stop rule 1 (levels) + stop rule 2 (until_title_or_role) + stop rule 3 (until_department_level)", async () => {
  const { deps } = makeFixture(
    [
      {
        id: "u-emp",
        name: "Alice Emp",
        title: "Engineer",
        managerId: "u-lead",
        primaryDepartmentId: "d-sub",
        deptChain: ["d-root", "d-eng", "d-sub"],
      },
      {
        id: "u-lead",
        name: "Bob Lead",
        title: "Team Lead",
        managerId: "u-dir",
        primaryDepartmentId: "d-sub",
        deptChain: ["d-root", "d-eng", "d-sub"],
      },
      {
        id: "u-dir",
        name: "Carol Director",
        title: "Director",
        managerId: "u-vp",
        primaryDepartmentId: "d-eng",
        deptChain: ["d-root", "d-eng"],
      },
      {
        id: "u-vp",
        name: "Dave VP",
        title: "VP Engineering",
        managerId: null,
        primaryDepartmentId: "d-root",
        deptChain: ["d-root"],
      },
    ],
    { deptHeads: { "d-sub": ["u-lead"], "d-eng": ["u-dir"], "d-root": ["u-vp"] } },
  );

  // Stop rule 1: levels = 2 -> Bob Lead, Carol Director
  const rLevels = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "s1",
          kind: "step",
          label: "Managers",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "levels", maxLevels: 2 } },
        },
      ],
    }),
    { title: "Test" },
  );
  assert.deepEqual(
    rLevels.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-lead"], ["u-dir"]],
  );

  // Stop rule 2: until_title_or_role title="Director" -> stops at Carol Director (does NOT escalate to Dave VP)
  const rTitle = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "s1",
          kind: "step",
          label: "Until Director",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "until_title_or_role", title: "Director" } },
        },
      ],
    }),
    { title: "Test" },
  );
  assert.deepEqual(
    rTitle.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-lead"], ["u-dir"]],
  );

  // Stop rule 3: until_department_level targetDepth=1 -> stops at d-eng (u-dir); targetDepth=0 -> reaches d-root (u-vp)
  const rDept1 = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "s1",
          kind: "step",
          label: "Dept heads",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "until_department_level", targetDepth: 1 } },
        },
      ],
    }),
    { title: "Test" },
  );
  assert.deepEqual(
    rDept1.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-lead"], ["u-dir"]],
  );

  const rDept0 = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "s1",
          kind: "step",
          label: "Dept heads to root",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "until_department_level", targetDepth: 0 } },
        },
      ],
    }),
    { title: "Test" },
  );
  assert.deepEqual(
    rDept0.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-lead"], ["u-dir"], ["u-vp"]],
  );
});

test("stop rule 4 (until_approval_limit DoA matrix) with manager chain, role holders, and currency conversion", async () => {
  const { deps } = makeFixture(
    [
      { id: "u-emp", name: "Alice", managerId: "u-mgr", primaryDepartmentId: "d-eng", deptChain: ["d-root", "d-eng"] },
      {
        id: "u-mgr",
        name: "Bob Mgr",
        managerId: "u-dir",
        primaryDepartmentId: "d-eng",
        deptChain: ["d-root", "d-eng"],
        roles: ["r-mgr-doa"],
      },
      {
        id: "u-dir",
        name: "Carol Dir",
        managerId: "u-cfo",
        primaryDepartmentId: "d-eng",
        deptChain: ["d-root", "d-eng"],
        roles: ["r-dir-doa"],
      },
      {
        id: "u-cfo",
        name: "Eve CFO",
        managerId: null,
        primaryDepartmentId: "d-root",
        deptChain: ["d-root"],
        roles: ["r-cfo-doa"],
      },
    ],
    {
      roleHolders: {
        "r-mgr-doa": { roleName: "Manager DoA", limit: { amount: 5000, currency: "USD" }, userIds: ["u-mgr"] },
        "r-dir-doa": { roleName: "Director DoA", limit: { amount: 25000, currency: "USD" }, userIds: ["u-dir"] },
        "r-cfo-doa": { roleName: "CFO DoA", limit: { amount: 200000, currency: "USD" }, userIds: ["u-cfo"] },
        "r-fin-mgr": { roleName: "Finance Manager", limit: { amount: 10000, currency: "USD" }, userIds: ["u-mgr"] },
        "r-fin-dir": { roleName: "Finance Director", limit: { amount: 50000, currency: "USD" }, userIds: ["u-dir"] },
        "r-cfo": { roleName: "CFO", limit: { amount: 250000, currency: "USD" }, userIds: ["u-cfo"] },
      },
    },
  );

  // Manager chain DoA for $15,000 -> walks Bob ($5k) -> stops at Carol ($25k), does NOT include Eve ($200k)
  const rDoaMgr = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "doa",
          kind: "step",
          label: "Budget DoA",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: { kind: "until_approval_limit", source: "manager_chain", currency: "USD" },
          },
        },
      ],
    }),
    { title: "Servers", totalAmount: 15000, currency: "USD" },
  );
  assert.deepEqual(
    rDoaMgr.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-mgr"], ["u-dir"]],
  );
  assert.equal(rDoaMgr.steps[1].approvers[0].approvalLimit?.amount, 50000);

  // Role-holder DoA with currency conversion (EUR -> USD at 1.1: 40,000 EUR = 44,000 USD -> stops at Finance Director $50k)
  assert.equal(convertCurrencyAmount(40000, "EUR", "USD", { USD: 1, EUR: 1.1 }), 44000);
  const rDoaRoles = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "doa-roles",
          kind: "step",
          label: "Finance DoA",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: {
              kind: "until_approval_limit",
              source: "role_holders",
              roleIds: ["r-fin-mgr", "r-fin-dir", "r-cfo"],
              currency: "USD",
              exchangeRates: { USD: 1, EUR: 1.1 },
            },
          },
        },
      ],
    }),
    { title: "EU Contract", totalAmount: 40000, currency: "EUR" },
  );
  assert.deepEqual(
    rDoaRoles.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-mgr"], ["u-dir"]],
  );
});

test("manager and holder chains use the same role limits at zero, equality and the next level", async () => {
  const { deps } = makeFixture(
    [
      { id: "requester", name: "Requester", managerId: "manager" },
      { id: "manager", name: "Manager", managerId: "director" },
      { id: "director", name: "Director" },
    ],
    {
      roleHolders: {
        missing: { roleName: "Engineering", userIds: ["manager"] },
        zero: { roleName: "Team lead", limit: { amount: 0, currency: "CNY" }, userIds: ["manager"] },
        high: { roleName: "Director", limit: { amount: 8000, currency: "CNY" }, userIds: ["director"] },
      },
    },
  );
  for (const source of ["manager_chain", "role_holders"] as const) {
    const rules = makeRules({
      nodes: [
        {
          kind: "step",
          id: "review",
          label: "Review",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "until_approval_limit", source } },
        },
      ],
    });
    const route = (totalAmount: number) =>
      resolveApprovalChain(deps, WORKSPACE, "requester", rules, { title: "Purchase", currency: "CNY", totalAmount });
    const zero = await route(0);
    assert.deepEqual(
      zero.steps.map((step) => step.approvers[0].roleId),
      ["zero"],
    );
    const equal = await route(8000);
    assert.deepEqual(
      equal.steps.map((step) => step.approvers[0].roleId),
      ["zero", "high"],
    );
    assert.deepEqual(
      equal.steps.map((step) => step.limitCovered),
      [false, true],
    );
    assert.deepEqual(equal.blockingErrors, []);
    assert.deepEqual(equal.warnings, []);
    const legacy = await route(8001);
    assert.deepEqual(legacy.blockingErrors, []);
    assert.equal(legacy.warnings.length, 1);
    const first = rules.chainSpec.nodes[0];
    assert.ok(
      first.kind === "step" &&
        first.target.kind === "manager_chain" &&
        first.target.stopRule.kind === "until_approval_limit",
    );
    first.target.stopRule.requireCoverage = true;
    assert.deepEqual((await route(0)).blockingErrors, []);
    assert.deepEqual((await route(8000)).blockingErrors, []);
    assert.equal((await route(8001)).blockingErrors.length, 1);
    const blank = await resolveApprovalChain(deps, WORKSPACE, "requester", rules, {
      title: "Purchase",
      currency: "CNY",
    });
    assert.match(blank.blockingErrors[0], /enter an amount/i);
    assert.equal(blank.steps.length, 0);
  }
});

test("a manager compares each effective role after conversion without borrowing its higher general limit", async () => {
  const { deps } = makeFixture(
    [
      { id: "requester", name: "Requester", managerId: "manager" },
      { id: "manager", name: "Manager" },
    ],
    {
      roleHolders: {
        a: { roleName: "Buyer", limit: { amount: 10000, currency: "CNY" }, userIds: ["manager"] },
        b: { roleName: "Lead", limit: { amount: 4000, currency: "CNY" }, userIds: ["manager"] },
      },
    },
  );
  const rules = makeRules({
    nodes: [
      {
        kind: "step",
        id: "review",
        label: "Review",
        mode: "any_one",
        target: { kind: "manager_chain", stopRule: { kind: "until_approval_limit", source: "manager_chain" } },
      },
    ],
  });
  rules.limits = [
    { roleId: "a", templateId: rules.templateId, version: 1, approvalLimit: { amount: 1000, currency: "USD" } },
    { roleId: "b", version: 1, approvalLimit: { amount: 4000, currency: "CNY" } },
  ];
  const route = (totalAmount: number) =>
    resolveApprovalChain(deps, WORKSPACE, "requester", rules, { title: "Purchase", currency: "CNY", totalAmount });
  assert.equal((await route(4000)).steps[0].approvers[0].roleId, "b");
  const missing = await route(7000);
  assert.ok(missing.blockingErrors.some((error) => error.includes("USD")));
  const node = rules.chainSpec.nodes[0];
  assert.ok(
    node.kind === "step" &&
      node.target.kind === "manager_chain" &&
      node.target.stopRule?.kind === "until_approval_limit",
  );
  node.target.stopRule.exchangeRates = { CNY: 1, USD: 7 };
  const converted = await route(7000);
  assert.deepEqual(converted.blockingErrors, []);
  assert.equal(converted.steps[0].approvers[0].roleId, "a");
  assert.equal(converted.steps[0].approvers[0].limitSource, "template");
  assert.ok((await route(7001)).blockingErrors.length);
});

test("a template amount must be covered by somebody other than the requester", async () => {
  const { deps } = makeFixture(
    [
      { id: "requester", name: "Requester" },
      { id: "director", name: "Director" },
    ],
    {
      roleHolders: {
        own: { roleName: "Manager", userIds: ["requester"] },
        next: { roleName: "Director", userIds: ["director"] },
      },
    },
  );
  for (const source of ["manager_chain", "role_holders"] as const) {
    const rules = makeRules({
      nodes: [
        {
          kind: "step",
          id: "review",
          label: "Review",
          mode: "any_one",
          target: { kind: "manager_chain", stopRule: { kind: "until_approval_limit", source } },
        },
      ],
    });
    rules.limits = [
      { roleId: "own", templateId: rules.templateId, version: 1, approvalLimit: { amount: 6000, currency: "USD" } },
    ];
    const route = () =>
      resolveApprovalChain(deps, WORKSPACE, "requester", rules, { title: "Travel", totalAmount: 5000 });
    assert.ok((await route()).blockingErrors.length);
    rules.limits.push({ roleId: "next", version: 1, approvalLimit: { amount: 10000, currency: "USD" } });
    const escalated = await route();
    assert.deepEqual(escalated.blockingErrors, []);
    assert.deepEqual(
      escalated.steps.flatMap((step) => step.approvers.map((person) => person.userId)),
      ["director"],
    );
  }
});

test("a strict manager route only accepts the designated fallback, including when there is no manager", async () => {
  const { deps } = makeFixture(
    [
      { id: "requester", name: "Requester" },
      { id: "director", name: "Director" },
      { id: "other", name: "Other" },
    ],
    {
      roleHolders: {
        self: { roleName: "Self", userIds: ["requester"], limit: { amount: 50000, currency: "USD" } },
        finance: { roleName: "Finance", userIds: ["director"], limit: { amount: 5000, currency: "USD" } },
        unrelated: { roleName: "Legal", userIds: ["other"], limit: { amount: 50000, currency: "USD" } },
      },
    },
  );
  const route = (totalAmount: number, fallbackRoleId?: string) =>
    resolveApprovalChain(
      deps,
      WORKSPACE,
      "requester",
      makeRules(
        {
          nodes: [
            {
              kind: "step",
              id: "review",
              label: "Review",
              mode: "any_one",
              target: {
                kind: "manager_chain",
                stopRule: {
                  kind: "until_approval_limit",
                  source: "manager_chain",
                  requireCoverage: true,
                  fallbackRoleId,
                },
              },
            },
          ],
        },
        { specialCases: { noApproverFound: "route_to_template_admins" } },
      ),
      { title: "Travel", totalAmount },
    );
  const exact = await route(5000, "finance");
  assert.deepEqual(exact.blockingErrors, []);
  assert.equal(exact.steps[0].fallback, true);
  assert.deepEqual(
    exact.steps[0].approvers.map((person) => person.userId),
    ["director"],
  );
  for (const fallback of [undefined, "finance", "self", "missing"]) {
    const blocked = await route(5001, fallback);
    assert.ok(blocked.blockingErrors.length);
    assert.deepEqual(blocked.steps, []);
  }
});

test("self escalation cannot add an unauthorized manager alongside the covering holder", async () => {
  const { deps } = makeFixture(
    [
      { id: "requester", name: "Requester", managerId: "manager" },
      { id: "manager", name: "Manager" },
      { id: "director", name: "Director" },
    ],
    {
      roleHolders: {
        finance: { roleName: "Finance", userIds: ["requester", "director"], limit: { amount: 5000, currency: "USD" } },
      },
    },
  );
  const rules = makeRules(
    {
      nodes: [
        {
          kind: "step",
          id: "review",
          label: "Review",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: { kind: "until_approval_limit", source: "role_holders", requireCoverage: true },
          },
        },
      ],
    },
    { specialCases: { approverIsSubmitter: "escalate_next_level" } },
  );
  const preview = await resolveApprovalChain(deps, WORKSPACE, "requester", rules, {
    title: "Travel",
    totalAmount: 5000,
  });
  assert.deepEqual(preview.blockingErrors, []);
  assert.deepEqual(
    preview.steps[0].approvers.map((person) => person.userId),
    ["director"],
  );
});

test("nested conditional branching with default branch", async () => {
  const { deps } = makeFixture([
    { id: "u-emp", name: "Alice", managerId: "u-mgr" },
    { id: "u-mgr", name: "Bob Mgr" },
    { id: "u-fin", name: "Finance Lead" },
    { id: "u-legal", name: "Legal Lead" },
    { id: "u-ops", name: "Ops Default" },
  ]);

  const chain: ApprovalChainSpec = {
    nodes: [
      { id: "s-mgr", kind: "step", label: "Manager", mode: "any_one", target: { kind: "manager", level: 1 } },
      {
        id: "b-outer",
        kind: "branch",
        branches: [
          {
            id: "high",
            label: "Amount > 10000",
            when: { kind: "leaf", field: "totalAmount", op: "gt", value: 10000 },
            steps: [
              {
                id: "s-fin",
                kind: "step",
                label: "Finance",
                mode: "any_one",
                target: { kind: "users", userIds: ["u-fin"] },
              },
              {
                id: "b-inner",
                kind: "branch",
                branches: [
                  {
                    id: "legal-cat",
                    label: "Category is vendor",
                    when: { kind: "leaf", field: "category", op: "eq", value: "vendor" },
                    steps: [
                      {
                        id: "s-legal",
                        kind: "step",
                        label: "Legal",
                        mode: "any_one",
                        target: { kind: "users", userIds: ["u-legal"] },
                      },
                    ],
                  },
                ],
                defaultSteps: [],
              },
            ],
          },
        ],
        defaultSteps: [
          {
            id: "s-default",
            kind: "step",
            label: "Ops Review",
            mode: "any_one",
            target: { kind: "users", userIds: ["u-ops"] },
          },
        ],
      },
    ],
  };

  assert.equal(
    evaluateCondition(
      {
        kind: "and",
        conditions: [
          { kind: "leaf", field: "a", op: "gt", value: 5 },
          { kind: "leaf", field: "b", op: "in", value: ["x", "y"] },
        ],
      },
      { a: 10, b: "x" },
    ),
    true,
  );

  const highVendor = await resolveApprovalChain(deps, WORKSPACE, "u-emp", makeRules(chain), {
    title: "Vendor",
    totalAmount: 15000,
    category: "vendor",
  });
  assert.deepEqual(
    highVendor.steps.map((s) => s.label),
    ["Manager", "Finance", "Legal"],
  );

  const lowDefault = await resolveApprovalChain(deps, WORKSPACE, "u-emp", makeRules(chain), {
    title: "Small",
    totalAmount: 200,
    category: "supplies",
  });
  assert.deepEqual(
    lowDefault.steps.map((s) => s.label),
    ["Manager", "Ops Review"],
  );
});

test("all 6 special cases: no self-approval, duplicate auto-pass, no-approver fallback/stop, away delegate + OOO, SoD", async () => {
  const { repository, deps } = makeFixture(
    [
      { id: "u-emp", name: "Alice", managerId: "u-mgr", primaryDepartmentId: "d-sub", deptChain: ["d-root", "d-sub"] },
      {
        id: "u-mgr",
        name: "Bob Mgr",
        managerId: "u-vp",
        primaryDepartmentId: "d-sub",
        deptChain: ["d-root", "d-sub"],
        roles: ["r-purchasing", "r-finance"],
      },
      { id: "u-vp", name: "Carol VP", managerId: null, primaryDepartmentId: "d-root", deptChain: ["d-root"] },
      { id: "u-del", name: "Dana Delegate", primaryDepartmentId: "d-sub", deptChain: ["d-root", "d-sub"] },
      { id: "u-admin", name: "Admin", primaryDepartmentId: "d-root", deptChain: ["d-root"] },
    ],
    {
      deptHeads: { "d-root": ["u-vp"] },
      roleHolders: {
        "r-purchasing": { roleName: "Purchasing", userIds: ["u-mgr"] },
        "r-finance": { roleName: "Finance", userIds: ["u-mgr"] },
        "r-empty": { roleName: "Missing Role", userIds: [] },
      },
      sodConflicts: [
        { roleAId: "r-purchasing", roleBId: "r-finance", reason: "Cannot both procure and approve payment" },
      ],
      oooUsers: { "u-vp": { outOfOffice: true, summary: "Annual leave" } },
    },
  );

  // 1. Approver is submitter -> escalates to next level (u-vp), NEVER lets u-mgr approve own request!
  const selfEsc = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-mgr",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Self step",
            mode: "any_one",
            target: { kind: "users", userIds: ["u-mgr"] },
          },
        ],
      },
      { specialCases: { approverIsSubmitter: "escalate_next_level" } },
    ),
    { title: "Self request" },
  );
  assert.equal(selfEsc.steps[0].approvers[0].userId, "u-vp");

  // 2. Duplicate approver -> flagged autoPassCandidate on second appearance
  const dup = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          { id: "s1", kind: "step", label: "Step 1", mode: "any_one", target: { kind: "users", userIds: ["u-vp"] } },
          { id: "s2", kind: "step", label: "Step 2", mode: "any_one", target: { kind: "users", userIds: ["u-vp"] } },
        ],
      },
      { specialCases: { duplicateApprover: "auto_pass", awayDelegate: { enabled: false, checkCalendarOoo: false } } },
    ),
    { title: "Duplicate test" },
  );
  assert.equal(Boolean(dup.steps[0].autoPassCandidate), false);
  assert.equal(dup.steps[1].autoPassCandidate, true);

  // 3a. No approver found -> stop_with_reason gives actionable blockingError
  const stopErr = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Missing role",
            mode: "any_one",
            target: { kind: "role", roleId: "r-empty" },
          },
        ],
      },
      { specialCases: { noApproverFound: "stop_with_reason" } },
    ),
    { title: "Stop test" },
  );
  assert.ok(stopErr.blockingErrors.length > 0);

  // 3b. No approver found -> route_to_template_admins falls back cleanly
  const adminFallback = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Missing role",
            mode: "any_one",
            target: { kind: "role", roleId: "r-empty" },
          },
        ],
      },
      { specialCases: { noApproverFound: "route_to_template_admins" }, templateAdminIds: ["u-admin"] },
    ),
    { title: "Admin fallback" },
  );
  assert.equal(adminFallback.blockingErrors.length, 0);
  assert.equal(adminFallback.steps[0].approvers[0].userId, "u-admin");

  // 5. Away delegate (both active date window and Calendar OOO) -> stamped with delegatedFromUserId / delegatedFromName
  await repository.putAwayDelegate({
    workspaceId: WORKSPACE,
    userId: "u-vp",
    delegateUserId: "u-del",
    startsAt: 1_699_000_000_000,
    endsAt: 1_701_000_000_000,
    reason: "PTO",
    active: true,
    updatedAt: 1_699_000_000_000,
  });
  const delegated = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        { id: "s1", kind: "step", label: "VP Review", mode: "any_one", target: { kind: "users", userIds: ["u-vp"] } },
      ],
    }),
    { title: "OOO test" },
  );
  assert.equal(delegated.steps[0].approvers[0].userId, "u-del");
  assert.equal(delegated.steps[0].approvers[0].delegatedFromUserId, "u-vp");
  assert.equal(delegated.steps[0].approvers[0].delegatedFromName, "Carol VP");

  // 6. SoD conflict across two conflicting role steps filled by the same person -> u-mgr is NEVER allowed on both steps!
  const sod = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Purchasing",
            mode: "any_one",
            target: { kind: "role", roleId: "r-purchasing" },
          },
          { id: "s2", kind: "step", label: "Finance", mode: "any_one", target: { kind: "role", roleId: "r-finance" } },
        ],
      },
      {
        specialCases: {
          separationOfDuties: { enforceRoleConflicts: true, blockSubmitterAsApprover: true },
          noApproverFound: "stop_with_reason",
        },
      },
    ),
    { title: "SoD conflict" },
  );
  assert.equal(sod.steps[0].approvers[0].userId, "u-mgr");
  assert.ok(!sod.steps[1].approvers.some((a) => a.userId === "u-mgr"), "conflicting user must be excluded from step 2");
  assert.ok(sod.warnings.some((w) => /separation of duties/i.test(w)));
  assert.ok(sod.blockingErrors.length > 0, "stop_with_reason blocks when SoD leaves no eligible approver");
});

test("cross-department review requires distinct eligible heads and preserves both seats through delegation", async () => {
  const people = ["requester", "legal", "operations", "deputy"].map((id) => ({ id, name: id }));
  const rules = makeRules({
    nodes: [
      {
        id: "review",
        kind: "step",
        mode: "all",
        label: "Joint review",
        target: { kind: "department_heads", departmentIds: ["legal", "operations"] },
      },
    ],
  });
  for (const operations of [[], ["requester"], ["legal"], ["departed"]]) {
    const { deps } = makeFixture(people, { deptHeads: { legal: ["legal"], operations } });
    const blocked = await resolveApprovalChain(deps, WORKSPACE, "requester", rules, { title: "Proposal" });
    assert.ok(blocked.blockingErrors.length);
  }
  const { deps, repository } = makeFixture(people, { deptHeads: { legal: ["legal"], operations: ["operations"] } });
  const route = () => resolveApprovalChain(deps, WORKSPACE, "requester", rules, { title: "Proposal" });
  const away = {
    workspaceId: WORKSPACE,
    userId: "legal",
    delegateUserId: "deputy",
    active: true,
    startsAt: 1_699_000_000_000,
    endsAt: 1_701_000_000_000,
    updatedAt: 1_699_000_000_000,
  };
  await repository.putAwayDelegate(away);
  assert.deepEqual(
    (await route()).steps[0].approvers.map((a) => a.userId),
    ["deputy", "operations"],
  );
  await repository.putAwayDelegate({ ...away, userId: "operations" });
  assert.ok((await route()).blockingErrors.length);
});

test("organization signatories are independent of department heads and technical administrators", async () => {
  const people = [
    { id: "requester", name: "Applicant", managerId: "admin" },
    { id: "business", name: "Signatory" },
    { id: "admin", name: "Administrator" },
    { id: "other", name: "Second signatory" },
  ];
  const route = (businessHeads: string[]) =>
    resolveApprovalChain(
      makeFixture(people, { businessHeads }).deps,
      WORKSPACE,
      "requester",
      makeRules(
        {
          nodes: [
            {
              id: "sign",
              kind: "step",
              label: "Business approval",
              mode: "all",
              target: { kind: "organization_head" },
            },
          ],
        },
        {
          specialCases: { approverIsSubmitter: "escalate_next_level", noApproverFound: "route_to_template_admins" },
          templateAdminIds: ["admin"],
        },
      ),
      { title: "Review" },
    );
  const result = await route(["business", "requester", "other"]);
  assert.deepEqual(
    result.steps[0].approvers.map((person) => person.userId),
    ["business", "other"],
  );
  for (const heads of [[], ["requester"], ["departed"]]) {
    const blocked = await route(heads);
    assert.ok(blocked.blockingErrors.length);
    assert.deepEqual(
      blocked.steps.flatMap((step) => step.approvers),
      [],
    );
  }
});

test("per-department route override matches nearest ancestor with includeDescendants", () => {
  const baseChain: ApprovalChainSpec = {
    nodes: [
      { id: "s1", kind: "step", label: "Default Manager", mode: "any_one", target: { kind: "manager", level: 1 } },
    ],
  };
  const overrides: DepartmentRouteOverride[] = [
    {
      departmentId: "d-eng",
      includeDescendants: true,
      chainSpec: {
        nodes: [
          {
            id: "s-eng",
            kind: "step",
            label: "Eng Director",
            mode: "any_one",
            target: { kind: "department_head", departmentId: "d-eng" },
          },
        ],
      },
    },
  ];
  const effective = resolveEffectiveTemplateConfig(
    {
      id: "tpl-1",
      name: "Expense",
      activeVersion: 1,
      formSchema: { fields: [{ id: "title", label: "Title", type: "short_text" }] },
      chainSpec: baseChain,
      specialCases: defaultSpecialCases(),
      departmentOverrides: overrides,
      templateAdminIds: [],
    },
    undefined,
    ["d-root", "d-eng", "d-sub"],
  );
  assert.equal(effective.appliedOverrideDepartmentId, "d-eng");
  assert.equal(effective.chainSpec.nodes[0].id, "s-eng");
});

test("security regressions: no allSkipped auto-approval, DoA FX fail-closed, negative amounts, inactive manager, fallback away/SoD, depth & empty-string guards", async () => {
  const { repository, deps } = makeFixture(
    [
      { id: "u-emp", name: "Alice", managerId: "u-mgr", primaryDepartmentId: "d-sub", deptChain: ["d-root", "d-sub"] },
      {
        id: "u-mgr",
        name: "Bob Mgr",
        managerId: "u-vp",
        primaryDepartmentId: "d-sub",
        deptChain: ["d-root", "d-sub"],
        roles: ["r-purchasing", "r-finance"],
      },
      { id: "u-vp", name: "Carol VP", managerId: null, primaryDepartmentId: "d-root", deptChain: ["d-root"] },
      { id: "u-del", name: "Dana Delegate", primaryDepartmentId: "d-sub", deptChain: ["d-root", "d-sub"] },
      { id: "u-admin", name: "Admin", primaryDepartmentId: "d-root", deptChain: ["d-root"] },
    ],
    {
      deptHeads: { "d-root": ["u-vp"] },
      roleHolders: {
        "r-purchasing": { roleName: "Purchasing", userIds: ["u-mgr"] },
        "r-finance": { roleName: "Finance", userIds: ["u-mgr"] },
        "r-empty": { roleName: "Missing Role", userIds: [] },
      },
      sodConflicts: [{ roleAId: "r-purchasing", roleBId: "r-finance", reason: "Conflicting roles" }],
    },
  );

  // 1. Submitter-as-approver fallback & rejection (Finding #1):
  //    NEVER return zero active non-submitter approval steps!
  const skipWithFallback = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-mgr",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Self step",
            mode: "any_one",
            target: { kind: "users", userIds: ["u-mgr"] },
          },
        ],
      },
      {
        specialCases: { approverIsSubmitter: "skip", noApproverFound: "route_to_template_admins" },
        templateAdminIds: ["u-admin"],
      },
    ),
    { title: "Skip self fallback" },
  );
  assert.equal(skipWithFallback.blockingErrors.length, 0);
  const activeFallback = skipWithFallback.steps.filter((s) => !s.skippedReason && s.approvers.length > 0);
  assert.equal(activeFallback.length, 1, "must append a non-submitter fallback step instead of auto-approving");
  assert.equal(activeFallback[0].approvers[0].userId, "u-admin");

  const skipBlocked = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-mgr",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Self step",
            mode: "any_one",
            target: { kind: "users", userIds: ["u-mgr"] },
          },
        ],
      },
      {
        specialCases: { approverIsSubmitter: "skip", noApproverFound: "stop_with_reason" },
        templateAdminIds: ["u-mgr"],
      },
    ),
    { title: "Skip self blocked" },
  );
  assert.ok(skipBlocked.blockingErrors.length > 0, "must fail closed when no non-submitter approver remains");

  // 2. DoA currency conversion, currency mismatch fail-closed, and negative amount rejection (Finding #2)
  const doaFixture = makeFixture(
    [
      { id: "u-emp", name: "Alice", managerId: "u-mgr", primaryDepartmentId: "d-eng", deptChain: ["d-root", "d-eng"] },
      {
        id: "u-mgr",
        name: "Bob Mgr",
        managerId: "u-dir",
        primaryDepartmentId: "d-eng",
        deptChain: ["d-root", "d-eng"],
        roles: ["r-fin-mgr"],
      },
      {
        id: "u-dir",
        name: "Carol Dir",
        managerId: "u-cfo",
        primaryDepartmentId: "d-eng",
        deptChain: ["d-root", "d-eng"],
        roles: ["r-fin-dir"],
      },
      {
        id: "u-cfo",
        name: "Eve CFO",
        managerId: null,
        primaryDepartmentId: "d-root",
        deptChain: ["d-root"],
        roles: ["r-cfo"],
      },
    ],
    {
      roleHolders: {
        "r-fin-mgr": { roleName: "Finance Manager", limit: { amount: 10000, currency: "USD" }, userIds: ["u-mgr"] },
        "r-fin-dir": { roleName: "Finance Director", limit: { amount: 50000, currency: "USD" }, userIds: ["u-dir"] },
        "r-cfo": { roleName: "CFO", limit: { amount: 250000, currency: "USD" }, userIds: ["u-cfo"] },
      },
    },
  );
  // 48,000 EUR * 1.1 = 52,800 USD -> MUST exceed Finance Director ($50k) and escalate to CFO ($250k)!
  const doaConverted = await resolveApprovalChain(
    doaFixture.deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "doa-eur",
          kind: "step",
          label: "Finance DoA",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: {
              kind: "until_approval_limit",
              source: "role_holders",
              roleIds: ["r-fin-mgr", "r-fin-dir", "r-cfo"],
              currency: "USD",
              exchangeRates: { USD: 1, EUR: 1.1 },
            },
          },
        },
      ],
    }),
    { title: "EU Purchase", totalAmount: 48000, currency: "EUR" },
  );
  assert.equal(doaConverted.blockingErrors.length, 0);
  assert.deepEqual(
    doaConverted.steps.map((s) => s.approvers.map((a) => a.userId)),
    [["u-mgr"], ["u-dir"], ["u-cfo"]],
  );

  // Missing exchange rate when stop.currency differs -> MUST fail closed with blockingError!
  const doaMissingRate = await resolveApprovalChain(
    doaFixture.deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "doa-no-rate",
          kind: "step",
          label: "Finance DoA",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: {
              kind: "until_approval_limit",
              source: "role_holders",
              roleIds: ["r-fin-mgr", "r-fin-dir", "r-cfo"],
              currency: "USD",
            },
          },
        },
      ],
    }),
    { title: "EU Purchase no FX", totalAmount: 48000, currency: "EUR" },
  );
  assert.ok(
    doaMissingRate.blockingErrors.some((e) => /exchange rate/i.test(e)),
    "missing FX rate must produce blocking error",
  );

  // Missing exchange rate when stop.currency is unset and role limits are in USD while request is EUR -> fail closed!
  const doaImplicitMismatch = await resolveApprovalChain(
    doaFixture.deps,
    WORKSPACE,
    "u-emp",
    makeRules({
      nodes: [
        {
          id: "doa-implicit",
          kind: "step",
          label: "Manager DoA",
          mode: "any_one",
          target: {
            kind: "manager_chain",
            stopRule: { kind: "until_approval_limit", source: "manager_chain" },
          },
        },
      ],
    }),
    { title: "EUR vs USD limits", totalAmount: 20000, currency: "EUR" },
  );
  assert.ok(
    doaImplicitMismatch.blockingErrors.some((e) => /exchange rate/i.test(e)),
    "unconvertible role limits must produce blocking error",
  );

  // Negative currency values and negative line-item currency amounts MUST be rejected!
  const expense = approvalStarterTemplates.find((s) => s.slug === "expense-claim")!;
  const negLineItem = validateAndComputeFormValues(expense.formSchema, {
    title: "Negative line item attempt",
    currency: "USD",
    items: [
      { description: "Laptop", category: "Hardware", amount: 25000 },
      { description: "Fake credit", category: "Hardware", amount: -24999 },
    ],
  });
  assert.ok(
    negLineItem.errors.some((e) => /must not be negative/i.test(e)),
    "negative currency line item must be rejected",
  );

  // 3. Inactive/guest manager filtered out + fallback away-delegate & SoD (Finding #10)
  const inactiveRoles = new Map<string, "member" | "admin" | "guest">([
    ["u-emp", "member"],
    ["u-guest-mgr", "guest"],
    ["u-admin", "admin"],
  ]);
  const inactiveFixture = makeFixture([
    {
      id: "u-emp",
      name: "Alice",
      managerId: "u-inactive-mgr",
      primaryDepartmentId: "d-sub",
      deptChain: ["d-root", "d-sub"],
    },
    { id: "u-inactive-mgr", name: "Deactivated Bob", managerId: null },
    { id: "u-admin", name: "Admin" },
  ]);
  inactiveFixture.deps.memberships.roles = async (_ws, ids) => {
    const out = new Map<string, "owner" | "admin" | "member" | "guest">();
    for (const id of ids) {
      const r = inactiveRoles.get(id);
      if (r) out.set(id, r);
    }
    return out;
  };
  const inactiveRes = await resolveApprovalChain(
    inactiveFixture.deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      { nodes: [{ id: "s1", kind: "step", label: "Manager", mode: "any_one", target: { kind: "manager", level: 1 } }] },
      { specialCases: { noApproverFound: "route_to_template_admins" }, templateAdminIds: ["u-admin"] },
    ),
    { title: "Inactive manager test" },
  );
  assert.equal(
    inactiveRes.steps[0].approvers[0].userId,
    "u-admin",
    "inactive manager must be filtered out and fall back",
  );

  // Fallback candidate respects away delegate & SoD!
  await repository.putAwayDelegate({
    workspaceId: WORKSPACE,
    userId: "u-admin",
    delegateUserId: "u-del",
    startsAt: 1_699_000_000_000,
    endsAt: 1_701_000_000_000,
    reason: "Out",
    active: true,
    updatedAt: 1_699_000_000_000,
  });
  const fallbackAway = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Missing role",
            mode: "any_one",
            target: { kind: "role", roleId: "r-empty" },
          },
        ],
      },
      { specialCases: { noApproverFound: "route_to_template_admins" }, templateAdminIds: ["u-admin"] },
    ),
    { title: "Fallback away delegate" },
  );
  assert.equal(fallbackAway.steps[0].approvers[0].userId, "u-del", "fallback candidate must honor away delegate");
  assert.equal(fallbackAway.steps[0].approvers[0].delegatedFromUserId, "u-admin");

  // Fallback candidate violating SoD with earlier step is excluded (Finding #10)!
  const fallbackSod = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "s1",
            kind: "step",
            label: "Purchasing",
            mode: "any_one",
            target: { kind: "role", roleId: "r-purchasing" },
          },
          {
            id: "s2",
            kind: "step",
            label: "Missing role",
            mode: "any_one",
            target: { kind: "role", roleId: "r-empty" },
          },
        ],
      },
      {
        specialCases: {
          noApproverFound: "route_to_template_admins",
          separationOfDuties: { enforceRoleConflicts: true, blockSubmitterAsApprover: true },
        },
        templateAdminIds: ["u-mgr"],
      },
    ),
    { title: "Fallback SoD block" },
  );
  assert.ok(
    fallbackSod.blockingErrors.length > 0,
    "fallback candidate with SoD conflict must be excluded and block submission",
  );

  // 4. Empty-string numeric coercion & max depth guard (Finding #15)
  assert.equal(evaluateCondition({ kind: "leaf", field: "amount", op: "lt", value: 100 }, { amount: "" }), false);
  assert.equal(evaluateCondition({ kind: "leaf", field: "amount", op: "lte", value: 0 }, { amount: null }), false);
  assert.equal(evaluateCondition({ kind: "leaf", field: "amount", op: "gt", value: -1 }, { amount: "   " }), false);
  let deepExpr: import("@open-workspace/core/approvals").ApprovalConditionExpr = {
    kind: "leaf",
    field: "x",
    op: "eq",
    value: 1,
  };
  for (let i = 0; i < 24; i++) deepExpr = { kind: "and", conditions: [deepExpr] };
  assert.equal(evaluateCondition(deepExpr, { x: 1 }), false, "depth > 16 fails closed without stack overflow");
});

test("personal approved requests survive a page of newer submissions from other employees", async () => {
  const { deps, repository } = makeFixture([
    { id: "me", name: "Me" },
    { id: "other", name: "Other" },
  ]);
  const events = approvalEventsFixture();
  const service = createApprovalsService({ ...deps, events });
  for (let i = 0; i <= 500; i++) {
    await repository.putRequest({
      workspaceId: WORKSPACE,
      id: "r" + i,
      templateId: null,
      templateVersion: null,
      subjectKind: "template",
      subjectRefId: null,
      title: "Renewal",
      requesterId: i ? "other" : "me",
      requesterDepartmentId: null,
      status: "approved",
      formValues: {},
      attachments: [],
      copyToUserIds: [],
      currentStepIndex: 0,
      resolvedChain: {},
      resubmissionCount: 0,
      createdAt: i,
      completedAt: 501,
      updatedAt: 600,
    });
  }
  const page = (completedFrom: number, completedBefore: number) =>
    service.listHub(
      {
        workspace: WORKSPACE,
        actor: { id: "me", name: "Me", kind: "person" },
        scopes: ["read"],
        channel: "http",
        requestId: "report",
      },
      { view: "sent", state: "approved", kind: "template", completedFrom, completedBefore, limit: 200 },
    );
  assert.deepEqual(
    (await page(501, 502)).items.map((item) => [item.id, item.completedAt]),
    [["r0", 501]],
  );
  const context = {
    workspace: WORKSPACE,
    actor: { id: "me", name: "Me", kind: "person" as const },
    scopes: ["read" as const],
    channel: "http" as const,
    requestId: "picker",
  };
  const linked = await service.listHub(context, { picker: { query: "Renewal" }, limit: 1 });
  assert.deepEqual(
    linked.items.map((item) => item.id),
    ["r0"],
  );
  assert.equal(linked.hasMore, false);
  assert.deepEqual((await service.listHub(context, { picker: { query: "Other" } })).items, []);
  const source = await repository.getRequest(WORKSPACE, "r0");
  assert.ok(source);
  for (let i = 1; i <= 200; i++) {
    await repository.putRequest({ ...source, id: "mine" + i, completedAt: 501 + i });
  }
  const first = await service.listHub(context, { picker: { query: "ME" }, state: "approved", limit: 200 });
  assert.equal(first.hasMore, true);
  const last = first.items.at(-1)!;
  const rest = await service.listHub(context, { picker: { after: { id: last.id, createdAt: last.createdAt } } });
  assert.equal(rest.hasMore, false);
  assert.equal(rest.items.length, 1);
  assert.ok(first.items.every((item) => item.id !== rest.items[0].id));
  const exact = await page(501, 701);
  assert.equal(exact.items.length, 200);
  assert.ok(!exact.hasMore);
  const overflow = await page(501, 702);
  assert.equal(overflow.items.length, 200);
  assert.equal(overflow.hasMore, true);
  assert.equal(overflow.items[0].completedAt, 701);
  assert.equal(overflow.items.at(-1)?.completedAt, 502);
});

test("custom legacy template keys remain manageable and category changes reject stale revisions", async () => {
  const { deps, repository } = makeFixture([{ id: "owner", name: "Owner" }]);
  const events = approvalEventsFixture();
  const service = createApprovalsService({ ...deps, events });
  const owner = {
    workspace: WORKSPACE,
    actor: { id: "owner", name: "Owner", kind: "person" as const },
    role: "admin" as const,
    scopes: ["read" as const, "write" as const],
    channel: "http" as const,
    requestId: "settings",
  };
  const template = await service.createTemplate(owner, {
    name: "Partner review",
    category: "project",
    publish: true,
    formSchema: { fields: [{ id: "scope", label: "Scope", type: "short_text" }] },
    chainSpec: {
      nodes: [{ id: "lead", kind: "step", label: "Leader", mode: "any_one", target: { kind: "manager", level: 1 } }],
    },
  });
  const stored = await repository.getTemplate(WORKSPACE, template.id);
  assert.ok(stored);
  await repository.putTemplate({ ...stored, category: "operations" });
  const catalog = await service.management.catalog(owner);
  assert.equal(catalog.categories.find((c) => c.id === "operations")?.templateCount, 1);
  assert.equal(catalog.categories.find((c) => c.id === "project")?.templateCount, 1);
  await assert.rejects(service.management.change(owner, { revision: 0, action: "disable", id: "project" }), {
    code: "conflict",
  });
  const disabled = await service.management.change(owner, { revision: 0, action: "disable", id: "it" });
  await assert.rejects(service.management.resolve(owner, "it"), { code: "invalid_input" });
  await assert.rejects(service.management.change(owner, { revision: 0, action: "enable", id: "it" }), {
    code: "conflict",
  });
  const restored = await service.management.change(owner, { revision: disabled.revision, action: "enable", id: "it" });
  assert.equal((await service.management.resolve(owner, "it")).id, "it");
  await assert.rejects(
    service.management.change(owner, {
      revision: restored.revision,
      action: "merge",
      id: "operations",
      target: "operations",
    }),
    { code: "invalid_input" },
  );
  const merged = await service.management.change(owner, {
    revision: restored.revision,
    action: "merge",
    id: "operations",
    target: "project",
  });
  assert.equal(merged.categories.find((c) => c.id === "project")?.templateCount, 1);
  await service.management.change(owner, {
    revision: merged.revision,
    action: "merge",
    id: "project",
    target: "general",
  });
  assert.equal((await service.management.resolve(owner, "operations")).id, "general");
  const elsewhere = await service.management.catalog({ ...owner, workspace: "another-workspace" });
  assert.equal(
    elsewhere.categories.some((c) => c.id === "operations"),
    false,
  );
  assert.ok(elsewhere.categories.find((c) => c.id === "project")?.enabled);
});

test("large approval reports keep unclassified history separate and enforce delivery permissions", async () => {
  const { deps, repository } = makeFixture([{ id: "owner", name: "Owner" }]);
  const events = approvalEventsFixture();
  let at = Date.UTC(2026, 11, 5);
  let authorized = true;
  const deliveries: string[] = [];
  const service = createApprovalsService({
    ...deps,
    events,
    now: () => at,
    memberships: {
      ...deps.memberships,
      async membership() {
        return { state: "active", role: authorized ? "admin" : "member" };
      },
    },
    notifications: {
      catalog() {},
      async withdraw() {},
      async notify(_context, request) {
        deliveries.push(request.key);
        return { told: request.recipients };
      },
    },
  });
  const owner = {
    workspace: WORKSPACE,
    actor: { id: "owner", name: "Owner", kind: "person" as const },
    role: "admin" as const,
    scopes: ["read" as const, "write" as const],
    channel: "http" as const,
    requestId: "report",
  };
  for (let i = 0; i < 502; i++) {
    await repository.putRequest({
      workspaceId: WORKSPACE,
      id: "r" + i,
      templateId: null,
      templateVersion: null,
      subjectKind: "template",
      subjectRefId: null,
      title: "Private renewal",
      requesterId: i ? "owner" : "other",
      requesterDepartmentId: null,
      status: "approved",
      formValues: {},
      attachments: [],
      copyToUserIds: [],
      currentStepIndex: 0,
      resolvedChain: i > 400 ? {} : { classification: { id: "hr", name: "People" } },
      resubmissionCount: 0,
      createdAt: at - 1000,
      completedAt: at,
      updatedAt: at,
    });
  }
  const report = await service.management.report(owner, {});
  assert.equal(report.total.total, 502);
  assert.equal(report.total.duration, 502000);
  assert.equal(JSON.stringify(report).includes("Private renewal"), false);
  assert.equal((await service.management.report(owner, { categoryId: "" })).total.total, 101);
  assert.equal((await service.management.report(owner, { dateFrom: at, dateTo: at })).total.total, 0);
  const last = await service.listHub(owner, { records: true, categoryId: "hr", offset: 399, limit: 10 });
  assert.equal(last.items.length, 1);
  assert.equal(last.items[0].classification?.name, "People");
  assert.equal(last.hasMore, undefined);
  const settings = await service.management.saveReport(owner, { name: "Review", frequency: "weekly", revision: 0 });
  await service.management.deliverReports();
  assert.deepEqual(deliveries, []);
  at += 7 * 86_400_000;
  await service.management.deliverReports();
  await service.management.deliverReports();
  assert.deepEqual(deliveries, [`approvals.report:${settings.id}:${at}`]);
  authorized = false;
  at += 7 * 86_400_000;
  await service.management.deliverReports();
  assert.equal(deliveries.length, 1);

  authorized = true;
  async function removeReport(remove: string) {
    const current = await service.management.report(owner, {});
    await service.management.saveReport(owner, { remove, revision: current.revision });
  }
  await removeReport(settings.id);
  at = Date.UTC(2027, 0, 31);
  const monthly = await service.management.saveReport(owner, {
    name: "Month end",
    frequency: "monthly",
    revision: (await service.management.report(owner, {})).revision,
  });
  at = Date.UTC(2027, 1, 28) - 1;
  await service.management.deliverReports();
  assert.equal(deliveries.length, 1);
  at++;
  await service.management.deliverReports();
  assert.equal(deliveries[1], `approvals.report:${monthly.id}:${at}`);
  await removeReport(monthly.id);
  at = Date.UTC(2027, 3, 1);
  await service.management.deliverReports();
  assert.equal(deliveries.length, 2);
});

test("sweepRetention fails closed with not_configured when BP21 retention port is unavailable (Finding #8)", async () => {
  const repository = memoryApprovals();
  const service = createApprovalsService({
    repository,
    events: {
      publish: async () => ({ id: "ev-1", workspace: WORKSPACE, type: "test", version: 1, at: Date.now(), data: {} }),
      subscribe() {},
    } as never,
    retention: undefined,
  });
  await assert.rejects(
    service.sweepRetention(
      {
        workspace: WORKSPACE,
        role: "admin",
        actor: { id: "u-admin", name: "Admin", kind: "person" },
        scopes: ["read", "write", "admin"],
        channel: "http",
        requestId: "req-1",
      },
      { olderThanDays: 1, dryRun: false },
    ),
    (err: { code?: string }) => err.code === "not_configured",
    "sweepRetention must fail closed rather than purging records when retention service is absent",
  );
});

test("validateAndComputeFormValues strips undeclared condition-shadowing keys and unconditionally overwrites line_items totalFieldId", async () => {
  // 1. Attacker injects undeclared `amount: 1` and `currency: "JPY"` trying to shadow `contextData.amount` (> 3000) & bypass high-value branch!
  const schemaWithItems: import("@open-workspace/core/approvals").ApprovalFormSchema = {
    amountFieldId: "items",
    defaultCurrency: "USD",
    fields: [
      { id: "title", label: "Title", type: "short_text", required: true },
      { id: "items", label: "Line Items", type: "line_items", totalFieldId: "computedTotal", required: true },
      { id: "computedTotal", label: "Total", type: "currency" },
    ],
  };
  const computed = validateAndComputeFormValues(schemaWithItems, {
    title: "Enterprise License",
    items: [{ description: "Seats", quantity: 2, unitPrice: 2500 }],
    computedTotal: 1, // Tampered client total on default-column line_items!
    amount: 1, // Undeclared key trying to shadow contextData.amount!
    currency: "JPY", // Undeclared key trying to shadow contextData.currency!
  });
  assert.deepEqual(computed.errors, []);
  assert.equal("amount" in computed.values, false, "Undeclared attacker key `amount` MUST be stripped");
  assert.equal("currency" in computed.values, false, "Undeclared attacker key `currency` MUST be stripped");
  assert.equal(
    computed.values.computedTotal,
    5000,
    "Default-column line_items MUST unconditionally overwrite totalFieldId",
  );
  assert.equal(computed.amount, 5000);
  assert.equal(computed.currency, "USD");

  // Also test omitted/empty line_items unconditionally zeroes tampered totalFieldId!
  const emptySchema: import("@open-workspace/core/approvals").ApprovalFormSchema = {
    amountFieldId: "computedTotal",
    defaultCurrency: "USD",
    fields: [
      { id: "items", label: "Line Items", type: "line_items", totalFieldId: "computedTotal", required: false },
      { id: "computedTotal", label: "Total", type: "currency" },
    ],
  };
  const emptyRes = validateAndComputeFormValues(emptySchema, { computedTotal: 999999 });
  assert.equal(emptyRes.values.computedTotal, 0, "Omitted line_items MUST overwrite tampered totalFieldId to 0");
  assert.equal(emptyRes.amount, 0);

  // End-to-end chain resolution: undeclared `amount: 1` MUST NOT bypass `amount > 3000` VP Finance branch!
  const { deps } = makeFixture([
    { id: "u-emp", name: "Emp", managerId: "u-mgr" },
    { id: "u-mgr", name: "Mgr" },
    { id: "u-vp", name: "VP Finance" },
  ]);
  const chainPreview = await resolveApprovalChain(
    deps,
    WORKSPACE,
    "u-emp",
    makeRules(
      {
        nodes: [
          {
            id: "tier",
            kind: "branch",
            branches: [
              {
                id: "high",
                label: "Over 3000",
                when: { kind: "leaf", field: "amount", op: "gt", value: 3000 },
                steps: [
                  {
                    id: "vp",
                    kind: "step",
                    label: "VP Finance",
                    mode: "any_one",
                    target: { kind: "users", userIds: ["u-vp"] },
                  },
                ],
              },
            ],
            defaultSteps: [
              {
                id: "mgr",
                kind: "step",
                label: "Manager Only",
                mode: "any_one",
                target: { kind: "users", userIds: ["u-mgr"] },
              },
            ],
          },
        ],
      },
      { formSchema: schemaWithItems },
    ),
    {
      title: "High Value Bypass Attempt",
      items: [{ description: "Seats", quantity: 2, unitPrice: 2500 }],
      computedTotal: 1,
      amount: 1,
      currency: "JPY",
    },
  );
  assert.equal(
    chainPreview.steps[0].label,
    "VP Finance",
    "High-value branch MUST NOT be bypassed by undeclared `amount: 1`",
  );
});

test("legacy leave preview separates field feedback and route blockers in the caller's locale", async () => {
  const { deps } = makeFixture([{ id: "staff", name: "Staff" }]);
  const source = approvalStarterTemplates.find((item) => item.slug === "leave-request")!;
  const formSchema = structuredClone(source.formSchema);
  formSchema.fields.find((field) => field.id === "reason")!.label = "Team handoff";
  const rules = makeRules(source.chainSpec, { formSchema, templateAdminIds: [] });
  const preview = (uiLocale: string) =>
    resolveApprovalChain(
      {
        ...deps,
        templateSlug: source.slug,
        localization: { ...productLocalization, uiLocale },
      },
      WORKSPACE,
      "staff",
      rules,
      { leaveType: "Annual" },
    );
  const zh = await preview("zh-CN");
  assert.deepEqual(
    zh.fieldErrors?.map((error) => error.fieldId),
    ["startDate", "endDate", "days", "reason"],
  );
  assert.ok(zh.blockingErrors.includes("请填写“开始日期”。"));
  assert.ok(zh.blockingErrors.includes("请填写“Team handoff”。"));
  assert.match(zh.blockingErrors.at(-1)!, /直属主管审批.*管理员/);
  assert.equal(zh.computedValues.leaveType, "Annual");
  const en = await preview("en-US");
  assert.ok(en.blockingErrors.includes('"Start date" is required.'));
  assert.equal(en.steps[0].label, "Direct manager approval");
  assert.equal(en.steps[0].stepSpecId, zh.steps[0].stepSpecId);
});
