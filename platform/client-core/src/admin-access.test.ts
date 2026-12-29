import assert from "node:assert/strict";
import { test } from "node:test";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import type { AdminRoleAssignment } from "@open-workspace/core/admin-roles";
import { adminPanels, mayOpenAdminPage } from "./admin-access.ts";
import type { AdminGrants } from "./admin-access.ts";
import type { AdminPage } from "./admin.ts";

const assigned = (scopeKind: "organization" | "department", ...effectivePrivileges: string[]): AdminGrants => ({
  scopes: [],
  roleAssignments: [{ scopeKind, effectivePrivileges, scopes: [] } as unknown as AdminRoleAssignment],
});
const panel = (id: string, privileges?: AdminPage["privileges"]) => ({
  id,
  label: id,
  help: id,
  ...(privileges && { privileges }),
});
const wide = { organization: [ids.chatPolicyManage] };
const page: Pick<AdminPage, "privileges" | "panels"> = {
  privileges: { ...wide, department: [ids.chatPolicyManage] },
  panels: {
    title: "Chat",
    setting: () => "policy",
    items: [panel("policy", wide), panel("style"), panel("service", wide)],
  },
};
const seen = (grants: AdminGrants | undefined, of = page) => adminPanels(of, grants).map((item) => item.id);

test("a panel is offered by the rule of the page", () => {
  assert.deepEqual(seen(undefined), ["policy", "style", "service"], "owners and administrators see every panel");
  assert.deepEqual(seen(assigned("organization", ids.chatPolicyManage)), ["policy", "style", "service"]);
  const department = assigned("department", ids.chatPolicyManage);
  assert.equal(mayOpenAdminPage(page, department), true);
  assert.deepEqual(seen(department), ["style"], "a department's administrator sees what a department may set");
  assert.deepEqual(seen(assigned("department", ids.peopleManage)), []);
});

test("a panel that names no privileges asks for what its page asks for", () => {
  const plain = { privileges: wide, panels: { ...page.panels!, items: [panel("policy"), panel("service")] } };
  assert.deepEqual(seen(assigned("organization", ids.chatPolicyManage), plain), ["policy", "service"]);
  assert.deepEqual(seen(assigned("department", ids.chatPolicyManage), plain), []);
  assert.deepEqual(
    seen(assigned("organization", ids.chatPolicyManage), { panels: plain.panels }),
    [],
    "a page without privileges stays the administrators' own",
  );
  assert.deepEqual(seen(undefined, { panels: plain.panels }), ["policy", "service"]);
  assert.deepEqual(adminPanels(undefined, undefined), []);
});
