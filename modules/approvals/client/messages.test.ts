import assert from "node:assert/strict";
import { test } from "node:test";
import {
  approvalCategoryIcons,
  defaultApprovalCategories,
  approvalFieldTypes,
  approvalStarterTemplates,
  approvalStepModes,
} from "@open-workspace/core/approvals";
import type {
  ApprovalConditionOp,
  ApprovalSubmitterAudience,
  ApprovalTargetSpec,
} from "@open-workspace/core/approvals";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import { localizeStarter } from "./starters.ts";

test("Approvals's Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate texts whose English is kept in code: the app's name and description.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^approvals\.(app|kind|template|menu|admin)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});

test("the designer names all current and legacy field types and starter categories", () => {
  const ids = [
    ...approvalFieldTypes.map((type) => `approvals.fieldType.${type}`),
    ...approvalStarterTemplates.map((starter) => `approvals.category.${starter.category}`),
    ...Object.keys(defaultApprovalCategories).map((key) => "approvals.category." + key),
    ...approvalCategoryIcons.map((key) => "approvals.icon." + key),
    ...[
      "off",
      "weekly",
      "monthly",
      "categories",
      "departments",
      "templates",
      "stages",
      "trend",
      "pending",
      "rate",
      "average",
      "returned",
      "name",
      "total",
    ].map((key) => "approvals.report." + key),
  ];
  for (const catalog of [english, chinese] as Record<string, string>[]) {
    for (const id of ids) assert.ok(catalog[id]?.trim(), id);
  }
});

test("route helpers name every target, comparison, audience and approval mode in both languages", () => {
  const targets: Record<ApprovalTargetSpec["kind"], true> = {
    users: true,
    group: true,
    manager: true,
    manager_chain: true,
    department_head: true,
    department_heads: true,
    organization_head: true,
    role: true,
    template_admins: true,
  };
  const options: Record<ApprovalConditionOp | ApprovalSubmitterAudience["kind"] | "and" | "or" | "not", true> = {
    eq: true,
    neq: true,
    gt: true,
    gte: true,
    lt: true,
    lte: true,
    in: true,
    contains: true,
    and: true,
    or: true,
    not: true,
    users: true,
    departments: true,
    groups: true,
    everyone: true,
    roles: true,
  };
  for (const catalog of [english, chinese] as Record<string, string>[]) {
    for (const key of [...Object.keys(targets), "branch"]) assert.ok(catalog["approvals.author.help." + key], key);
    for (const key of [
      "levels",
      "until_title_or_role",
      "until_department_level",
      "until_approval_limit",
      ...approvalStepModes,
    ]) {
      assert.ok(catalog["approvals.author." + key], key);
    }
    for (const key of [...Object.keys(targets), "amount"]) assert.ok(catalog[`approvals.target.${key}`], key);
    for (const key of Object.keys(options)) assert.ok(catalog[`approvals.routing.${key}`], key);
    for (const mode of approvalStepModes) assert.ok(catalog[`approvals.mode.${mode}`], mode);
  }
});

test("quick templates have localized fields and one manager review with stable ids", () => {
  const quick = approvalStarterTemplates.filter((item) => item.simple);
  assert.deepEqual(
    quick.map((item) => item.slug),
    ["simple-memo", "simple-leave", "simple-expenses", "simple-purchase"],
  );
  for (const starter of quick) {
    const en = localizeStarter(starter, "en-US");
    const zh = localizeStarter(starter, "zh-CN");
    assert.equal(zh.name, starter.nameZh);
    assert.equal(zh.description, starter.descriptionZh);
    assert.equal(zh.chainSpec.nodes.length, 1);
    const step = zh.chainSpec.nodes[0];
    assert.equal(step.kind, "step");
    assert.equal(step.target.kind, "manager");
    assert.notEqual(step.label, en.chainSpec.nodes[0].label);
    for (const [i, field] of zh.formSchema.fields.entries()) {
      assert.equal(field.id, en.formSchema.fields[i].id);
      assert.notEqual(field.label, en.formSchema.fields[i].label);
      assert.notEqual(field.type, "line_items");
    }
  }
});
