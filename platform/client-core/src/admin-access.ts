import { SUPER_ADMIN_ROLE_ID } from "@open-workspace/core/admin-privileges";
import type { AdminPrivilegeId } from "@open-workspace/core/admin-privileges";
import type { AdminRoleAssignment } from "@open-workspace/core/admin-roles";
import type { AdminScope } from "@open-workspace/core/departments";
import type { AdminPage } from "./admin.ts";

/*
 * Which Admin pages, and which panels of them, the console offers to someone by the roles they were given (BP57).
 */

/** What a member who is neither the organization's owner nor its administrator was given: department scopes and admin roles. */
export interface AdminGrants {
  scopes: AdminScope[];
  roleAssignments: AdminRoleAssignment[];
}

const organizationWide = (grants: AdminGrants | undefined) =>
  (grants?.roleAssignments ?? []).filter((assignment) => assignment.scopeKind === "organization");
/** Whether any of the grants reaches the whole organization. */
export const administersOrganization = (grants: AdminGrants | undefined) => organizationWide(grants).length > 0;
/** Whether an admin role gives the whole organization's administration, as the server's isUnrestrictedAdmin has it. */
export const isSuperAdministrator = (grants: AdminGrants | undefined) =>
  organizationWide(grants).some((assignment) => assignment.roleId === SUPER_ADMIN_ROLE_ID);
/** Whether the grants give one of the privileges over the whole organization. */
export const holdsPrivilege = (grants: AdminGrants | undefined, ...privileges: readonly AdminPrivilegeId[]) =>
  organizationWide(grants).some((assignment) =>
    privileges.some((privilege) => assignment.effectivePrivileges?.includes(privilege)),
  );
/** Whether the grants give one of the privileges over at least one department, or over the whole organization. */
export const holdsPrivilegeSomewhere = (grants: AdminGrants | undefined, ...privileges: readonly AdminPrivilegeId[]) =>
  [
    ...(grants?.roleAssignments ?? []).map((assignment) => assignment.effectivePrivileges ?? []),
    ...(grants?.scopes ?? []).map((scope) => scope.privileges),
  ].some((held: readonly string[]) => privileges.some((privilege) => held.includes(privilege)));

/** Whether a page is offered to someone with these grants (AdminPage.privileges). The server decides what each call may do. */
export function mayOpenAdminPage(page: Pick<AdminPage, "deployment" | "privileges">, grants: AdminGrants) {
  if (page.deployment || !page.privileges) return false;
  if (page.privileges === "any") return grants.scopes.length > 0 || grants.roleAssignments.length > 0;
  return (
    holdsPrivilege(grants, ...(page.privileges.organization ?? [])) ||
    holdsPrivilegeSomewhere(grants, ...(page.privileges.department ?? []))
  );
}

/** The panels of a page for someone with these grants. The organization's owners and administrators have none, and see all. */
export const adminPanels = (
  page: Pick<AdminPage, "deployment" | "privileges" | "panels"> | undefined,
  grants: AdminGrants | undefined,
) =>
  (page?.panels?.items ?? []).filter(
    (panel) =>
      !grants ||
      mayOpenAdminPage({ deployment: page!.deployment, privileges: panel.privileges ?? page!.privileges }, grants),
  );
