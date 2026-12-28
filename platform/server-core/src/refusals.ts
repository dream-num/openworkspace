import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { texts } from "./texts.ts";

type Reader = Pick<ExecutionContext, "localization">;

/**
 * An administrative act the caller may not do, in the caller's language. Which privileges would allow it is for
 * programs and stands in the detail. `over` says whose administrators may do it when a department's may, too.
 */
export async function privilegeRefusal(
  context: Reader,
  privileges: readonly string[],
  over?: "department" | "member",
): Promise<WorkspaceError> {
  const t = await texts(context);
  const message =
    over === "department"
      ? t("workspace.refusal.privilegeDepartment")
      : over === "member"
        ? t("workspace.refusal.privilegeMember")
        : t("workspace.refusal.privilege");
  return new WorkspaceError("forbidden", message, { detail: { resolution: "ask_admin", privileges: [...privileges] } });
}

/** The organization's settings do not let anybody do this. `rule` is the setting that says so. */
export async function policyRefusal(context: Reader, rule: string): Promise<WorkspaceError> {
  return new WorkspaceError("forbidden", (await texts(context))("workspace.refusal.policy"), {
    detail: { resolution: "forbidden_by_policy", rule, level: "organization" },
  });
}

/** Somebody changed what the caller is changing. `read` is the capability that reads it again, `version` the one it has now. */
export async function changedRefusal(context: Reader, read: string, version?: number): Promise<WorkspaceError> {
  return new WorkspaceError("conflict", (await texts(context))("workspace.refusal.changed"), {
    ...(version !== undefined && { detail: { version } }),
    hint: `Read it again with \`${read}\` and send the change based on what it gives.`,
    hintCapabilities: [read],
  });
}
