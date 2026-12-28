import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import { departmentSettingKeys } from "@open-workspace/core/departments";
import type { WorkspaceRole } from "@open-workspace/core/organization";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import { createAddressBookDirectory } from "./address-book.ts";
import { memoryOrganization } from "./memory.ts";

const context = (id: string, role: WorkspaceRole): ExecutionContext => ({
  workspace: "default",
  role,
  actor: { id, name: id, kind: "person" },
  scopes: ["read", "write"],
  channel: "page",
  requestId: "r",
});

test("membersById applies guest, hidden-member and department visibility rules", async () => {
  const repository = memoryOrganization([
    { id: "ada", name: "Ada", email: "ada@example.com" },
    { id: "bob", name: "Bob", email: "bob@example.com" },
    { id: "grace", name: "Grace", email: "grace@example.com" },
    { id: "vera", name: "Vera", email: "vera@example.com" },
    { id: "dave", name: "Dave", email: "dave@example.com" },
    { id: "sam", name: "Sam", email: "sam@example.com" },
  ]);
  for (const [id, role, state] of [
    ["ada", "owner", "active"],
    ["bob", "member", "active"],
    ["grace", "member", "active"],
    ["vera", "guest", "active"],
    ["dave", "member", "active"],
    ["sam", "member", "suspended"],
  ] as const) {
    await repository.putMember("default", id, role, state, "test", 1);
  }
  for (const [id, name] of [["d-eng", "Engineering"], ["d-sales", "Sales"]] as const) {
    await repository.createDepartment({
      id,
      workspaceId: "default",
      parentId: null,
      name,
      sortOrder: 0,
      path: `/${id}/`,
      state: "active",
      createdAt: 1,
      updatedAt: 1,
      version: 1,
    });
  }
  for (const id of ["bob", "grace", "vera", "sam"]) {
    await repository.setMemberDepartments("default", id, "d-eng", [], 1);
  }
  await repository.setMemberDepartments("default", "dave", "d-sales", [], 1);
  await repository.updateDirectoryProfile("default", "grace", { hiddenFromDirectory: true });

  const configuration = {
    value: async (key: string) => {
      if (key === departmentSettingKeys.directoryVisibility) return "selected_departments";
      if (key === departmentSettingKeys.directoryVisibleDepartments) return ["d-eng"];
      return undefined;
    },
  } as unknown as ConfigurationService;
  const directory = createAddressBookDirectory({
    repository,
    configuration,
    sources: { places: () => [], agents: () => [] },
  });
  const requested = ["bob", "grace", "vera", "dave", "sam", "missing"];

  const memberResult = await directory.membersById(context("bob", "member"), requested);
  assert.deepEqual([...memberResult.keys()], ["bob"]);
  assert.equal((await directory.membersById(context("vera", "guest"), requested)).size, 0);

  const adminResult = await directory.membersById(context("ada", "owner"), requested);
  assert.deepEqual(new Set(adminResult.keys()), new Set(["bob", "grace", "dave"]));
});
