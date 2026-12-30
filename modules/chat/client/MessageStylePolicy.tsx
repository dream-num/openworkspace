import { holdsPrivilege, useAdminGrants } from "@open-workspace/client-core/admin";
import type { AdminPageProps } from "@open-workspace/client-core/admin";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { DepartmentSelect } from "@open-workspace/client-core/people/DepartmentPicker";
import { PeopleSelect } from "@open-workspace/client-core/people/PeoplePicker";
import { errorText } from "@open-workspace/client-core/shell";
import { Card } from "@open-workspace/client-core/ui/Card";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import { isDescendantPath } from "@open-workspace/core/departments";
import type { Department } from "@open-workspace/core/departments";
import type { Group } from "@open-workspace/core/organization";
import { useEffect, useId, useMemo, useState } from "react";
import { useMessageStylePolicy } from "./message-style";
import type { MessageStylePlace, MessageStylePolicyChange } from "./message-style";
import { MessageStyleChoices, StyleSource } from "./MessageStylePanel";
import "./message-style.css";

/*
 * Admin › Apps › Chat › Message style (CHAT-175): the style the organization, a department or a group gives its people,
 * and whether they may choose their own. Who administers departments only has theirs to choose from.
 */

type Scopes = Pick<AdminPageProps, "roleAssignments"> & { scopes?: AdminPageProps["delegatedScopes"] };

/** The departments someone may set Chat's policies for, by the departments they were given it in. */
function administered(departments: Department[], { scopes = [], roleAssignments = [] }: Scopes) {
  const privilege = adminPrivilegeIds.chatPolicyManage;
  const targets = [
    ...scopes.filter((scope) => (scope.privileges as readonly string[]).includes(privilege)),
    ...roleAssignments.filter((assignment) => assignment.effectivePrivileges?.includes(privilege)),
  ].flatMap((entry) => entry.scopes);
  const paths = new Map(departments.map((department) => [department.id, department.path]));
  return departments.filter((department) =>
    targets.some(
      (target) =>
        department.id === target.departmentId ||
        (target.includeDescendants &&
          paths.has(target.departmentId) &&
          isDescendantPath(department.path, paths.get(target.departmentId)!)),
    ),
  );
}

function PolicyForm({ place }: { place: MessageStylePlace }) {
  const t = useT();
  const label = useId();
  const { view, failure, change } = useMessageStylePolicy(place);
  const [error, setError] = useState("");
  function set(next: MessageStylePolicyChange) {
    setError("");
    change?.(next).catch((reason) => setError(errorText(reason)));
  }
  if (!view)
    return failure ? (
      <p className="ad-error" role="alert">
        {errorText(failure)}
      </p>
    ) : (
      <LoadingBar label={t("chat.loading")} />
    );
  const { personal, locked } = view;
  const source = (from: { chosen: boolean; level: string }, byDefault?: string) =>
    byDefault && from.level === "default"
      ? t(byDefault)
      : t("chat.style.admin.from", { level: from.chosen ? "here" : from.level });
  const inherit = (name: string) => ({ label: t("chat.style.admin.inherit"), name: t(name) });
  return (
    <Card className="ch-style-admin">
      <div className="ch-style" data-testid="chat-style-policy">
        {error && (
          <p className="ch-error" role="alert">
            {error}
          </p>
        )}
        <MessageStyleChoices style={view.style} onChange={set} />
        <StyleSource
          text={source(view)}
          action={view.chosen ? inherit("chat.style.admin.inheritStyle") : undefined}
          onAction={() => set({ reset: true })}
        />
        <div className="ch-style-personal">
          <div className="ch-settings-row">
            <div>
              <span id={label}>{t("chat.style.admin.personal")}</span>
              <small id={`${label}-hint`}>{t("chat.style.admin.personalHint")}</small>
            </div>
            <Switch
              checked={personal.value}
              disabled={Boolean(locked)}
              aria-labelledby={label}
              aria-describedby={`${label}-hint`}
              onCheckedChange={(value) => set({ personal: value })}
            />
          </div>
          <StyleSource
            text={
              locked
                ? t("chat.settings.locked", { level: locked.level, reason: locked.reason })
                : source(personal, "chat.style.admin.personalDefault")
            }
            action={personal.chosen && !locked ? inherit("chat.style.admin.inheritPersonal") : undefined}
            onAction={() => set({ personal: null })}
          />
        </div>
      </div>
    </Card>
  );
}

export function MessageStylePolicy(scopes: Scopes) {
  const t = useT();
  const grants = useAdminGrants();
  const whole = !grants || holdsPrivilege(grants, adminPrivilegeIds.chatPolicyManage);
  const [level, setLevel] = useState<"organization" | "department" | "group">(whole ? "organization" : "department");
  const [departments, setDepartments] = useState<Department[]>();
  const [groups, setGroups] = useState<Group[]>();
  const [departmentId, setDepartment] = useState("");
  const [groupId, setGroup] = useState("");
  const [failure, setFailure] = useState("");
  useEffect(() => {
    let current = true;
    const failed = (reason: unknown) => {
      if (current) setFailure(errorText(reason));
    };
    void callCapability<{ departments: Department[] }>("organization.department.list", {}).then((answer) => {
      if (current) setDepartments(answer.departments.filter((department) => department.state === "active"));
    }, failed);
    if (whole)
      void callCapability<Group[]>("organization.group.list", {}).then((answer) => {
        if (current) setGroups(answer.filter((group) => group.kind !== "department"));
      }, failed);
    return () => {
      current = false;
    };
  }, [whole]);
  const offered = useMemo(
    () => departments && (whole ? departments : administered(departments, scopes)),
    [departments, whole, scopes.scopes, scopes.roleAssignments],
  );
  // Someone who administers departments starts with the first of theirs; the whole organization's administrator chooses.
  const department = departmentId || (whole ? "" : (offered?.[0]?.id ?? ""));
  const place =
    level === "organization"
      ? {}
      : level === "department"
        ? department
          ? { departmentId: department }
          : undefined
        : groupId
          ? { groupId }
          : undefined;
  return (
    <>
      {failure && (
        <p className="ad-error" role="alert">
          {failure}
        </p>
      )}
      <div className="ch-style-place">
        {whole && (
          <label className="ad-field">
            {t("chat.style.admin.for")}
            <SelectControl
              className="ad-input"
              value={level}
              onChange={(event) => setLevel(event.target.value as typeof level)}
            >
              <option value="organization">{t("chat.style.admin.organization")}</option>
              {departments && departments.length > 0 && (
                <option value="department">{t("chat.style.admin.department")}</option>
              )}
              {groups && groups.length > 0 && <option value="group">{t("chat.style.admin.group")}</option>}
            </SelectControl>
          </label>
        )}
        {level === "department" && offered && (
          <label className="ad-field">
            {t("chat.style.admin.department")}
            <DepartmentSelect
              className="ad-input"
              label={t("chat.style.admin.department")}
              value={department}
              items={offered}
              empty={whole || !offered.length ? t("chat.style.admin.chooseDepartment") : undefined}
              onChange={setDepartment}
            />
          </label>
        )}
        {level === "group" && (
          <label className="ad-field">
            {t("chat.style.admin.group")}
            <PeopleSelect
              className="ad-input"
              label={t("chat.style.admin.group")}
              value={groupId}
              groups={groups ?? []}
              empty={t("chat.style.admin.chooseGroup")}
              onChange={setGroup}
            />
          </label>
        )}
      </div>
      {place ? (
        <PolicyForm key={`${level}:${department}:${groupId}`} place={place} />
      ) : (
        level === "department" && !offered && !failure && <LoadingBar label={t("chat.loading")} />
      )}
    </>
  );
}
