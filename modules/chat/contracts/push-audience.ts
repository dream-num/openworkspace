import type { JsonSchema } from "@open-workspace/core/capability";

export type PushAudience = {
  all: boolean;
  departments: string[];
  users: string[];
  excluded: string[];
};
export interface PushPublisher {
  id: string;
  name: string;
  active: boolean;
  writable: boolean;
  responsible?: { id: string; name: string };
  audience: PushAudience;
  // Preserve the limits on a department administrator's existing grants during organization edits.
  delegated: { exact: string[]; branches: string[] };
  revision: string;
  groups: { id: string; name: string }[];
}
export interface PushDirectory {
  organization: boolean;
  canSeeGroups: boolean;
  accounts: PushPublisher[];
  departments: { id: string; name: string; parentId: string | null; displayPath: string; subtree: boolean }[];
  people: { userId: string; name: string; member: boolean; email?: string; primaryDepartmentId?: string }[];
}
export type PushChange = PushAudience & {
  account: string;
  revision: string;
};

const id = { type: "string", minLength: 1 };
const array = (items: JsonSchema) => ({ type: "array", items });
const object = (properties: Record<string, JsonSchema>, optional: string[] = []) => ({
  type: "object" as const,
  additionalProperties: false,
  properties,
  required: Object.keys(properties).filter((key) => !optional.includes(key)),
});
const flag = { type: "boolean" };
const ids = { ...array(id), uniqueItems: true };
const fields = { all: flag, departments: ids, users: ids, excluded: ids };
const named = object({ id, name: id });
export const pushChangeSchema = object({ account: id, revision: id, ...fields });
export const pushDirectorySchema = object({
  organization: flag,
  canSeeGroups: flag,
  accounts: array(
    object(
      {
        id,
        name: id,
        active: flag,
        writable: flag,
        responsible: named,
        groups: array(named),
        audience: object(fields),
        delegated: object({ exact: ids, branches: ids }),
        revision: id,
      },
      ["responsible"],
    ),
  ),
  departments: array(object({ id, name: id, parentId: { type: ["string", "null"] }, displayPath: id, subtree: flag })),
  people: array(
    object({ userId: id, name: id, member: flag, email: id, primaryDepartmentId: id }, [
      "email",
      "primaryDepartmentId",
    ]),
  ),
});

// The editor and the administrator’s review must count the same current memberships.
export function pushRecipients(
  directory: Pick<PushDirectory, "people" | "departments">,
  a: PushAudience,
  delegated: PushPublisher["delegated"],
) {
  const byId = new Map(directory.departments.map((d) => [d.id, d]));
  const selected = new Set(a.departments);
  const exact = new Set(delegated.exact);
  const restricted = new Set([...delegated.exact, ...delegated.branches]);
  const covered = new Set<string>();
  const membersOnly = new Set<string>();
  for (const department of directory.departments) {
    let current: typeof department | undefined = department;
    while (current) {
      if (selected.has(current.id) && (current.id === department.id || (current.subtree && !exact.has(current.id)))) {
        if (restricted.has(current.id)) membersOnly.add(department.id);
        else {
          covered.add(department.id);
          break;
        }
      }
      current = current.parentId ? byId.get(current.parentId) : undefined;
    }
  }
  const direct = new Set(a.users);
  const excluded = new Set(a.excluded);
  return directory.people.filter(
    (person) =>
      !excluded.has(person.userId) &&
      (a.all ||
        direct.has(person.userId) ||
        Boolean(
          person.primaryDepartmentId &&
          (covered.has(person.primaryDepartmentId) || (person.member && membersOnly.has(person.primaryDepartmentId))),
        )),
  );
}
