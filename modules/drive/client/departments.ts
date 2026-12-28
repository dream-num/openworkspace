import { callCapability } from "@open-workspace/client-core/capabilities";

export interface OrgDepartment {
  id: string;
  name: string;
  displayPath?: string;
}

export async function listDepartments() {
  const result = await callCapability<{ departments?: OrgDepartment[] } | OrgDepartment[]>(
    "organization.department.list",
    {},
  );
  const items = Array.isArray(result) ? result : (result.departments ?? []);
  return items.map((item) => ({ ...item, displayPath: item.displayPath?.replace(/^\//, "").split("/").join(" › ") }));
}
