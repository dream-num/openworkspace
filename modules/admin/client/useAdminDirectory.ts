import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLiveRevision } from "@open-workspace/client-core/live";
import { errorText } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { departmentCapabilities } from "@open-workspace/core/departments";
import type { Department } from "@open-workspace/core/departments";
import { directoryChanged } from "@open-workspace/core/directory-admin";
import type { DirectoryChange } from "@open-workspace/core/directory-admin";
import type { Group, Member } from "@open-workspace/core/organization";
import { useCallback, useEffect, useState } from "react";

type List = "members" | "groups" | "departments";
export function useAdminDirectoryRevision(list?: List) {
  return useLiveRevision(list ? [directoryChanged.type] : [], (event) => {
    const { lists } = event.data as DirectoryChange;
    return Boolean(list && (lists.includes(list) || (list === "groups" && lists.includes("departments"))));
  });
}

/** Refresh the choices separately so the live update never replaces the form draft. */
function useChoices<T>(list: List | undefined, read: (signal: AbortSignal) => Promise<T>) {
  const revision = useAdminDirectoryRevision(list);
  const [attempt, setAttempt] = useState(0);
  const [answer, setAnswer] = useState<T>();
  const [failure, setFailure] = useState("");
  const reload = useCallback(() => setAttempt((value) => value + 1), []);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!list) return;
        const controller = new AbortController();
        const { signal } = controller;
        void read(signal).then(
          (value) => {
            if (signal.aborted) return;
            setAnswer(value);
            setFailure("");
          },
          (error) => {
            if (!signal.aborted) setFailure(errorText(error));
          },
        );
        return () => controller.abort();
      }),
    [list, read, revision, attempt],
  );
  return { answer, failure, reload };
}

const members = (signal: AbortSignal) => callCapability<Member[]>("organization.member.list", {}, { signal });
const groups = (signal: AbortSignal) => callCapability<Group[]>("organization.group.list", {}, { signal });
const departments = (signal: AbortSignal) =>
  callCapability<{ departments: Department[] }>(departmentCapabilities.list.id, {}, { signal });
const allDepartments = (signal: AbortSignal) =>
  callCapability<{ departments: Department[] }>(departmentCapabilities.list.id, { includeArchived: true }, { signal });

export function useAdminMembers(enabled = true) {
  const result = useChoices(enabled ? "members" : undefined, members);
  return { ...result, members: result.answer };
}

export function useAdminGroups() {
  return useChoices("groups", groups);
}

export function useAdminDepartments(includeArchived = false) {
  return useChoices("departments", includeArchived ? allDepartments : departments);
}
