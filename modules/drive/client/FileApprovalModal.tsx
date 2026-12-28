import { useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import {
  driveAccessCheck,
  FileAccessDialog,
  needsAccessDialog,
} from "@open-workspace/client-core/files/FileAccessDialog";
import { useT } from "@open-workspace/client-core/i18n";
import { activityCalendar } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ConfirmAction, errorText, Modal } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { FormattedTextEditor } from "@open-workspace/client-core/ui/FormattedText";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ArrowDown, ArrowUp, Plus, X } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { ApprovalAttachment, ApprovalCatalog, ApprovalCategory } from "@open-workspace/core/approvals";
import type {
  DriveApprovalPolicy,
  FileApprovalMode,
  FileApprovalTarget,
  FileApprovalTargetKind,
  FileApprovalView,
} from "@open-workspace/core/drive-approvals";
import type { FileAccessCheck, FileRecipient } from "@open-workspace/core/file-sending";
import { Suspense, useEffect, useState } from "react";
import ReviewFiles from "./ReviewFiles";

interface OrgGroup {
  departmentId?: string;
  includeDescendants?: boolean;
  policyOnly?: boolean;
  id: string;
  name: string;
  kind?: string;
}
interface OrgDepartment {
  id: string;
  name: string;
  displayPath?: string;
}

interface DraftApprover {
  key: string;
  target: FileApprovalTarget;
  label: string;
}

export interface FileApprovalModalProps {
  file: WorkspaceFile;
  policy?: DriveApprovalPolicy;
  onClose: () => void;
  onRequested: (approval: FileApprovalView) => void;
}

export default function FileApprovalModal({ file, policy, onClose, onRequested }: FileApprovalModalProps) {
  const t = useT();
  const session = useSession();
  const selfId = session?.principal?.user?.id;
  const [discard, setDiscard] = useState(false);
  const [preview, setPreview] = useState(false);
  const [accessCheck, setAccessCheck] = useState<FileAccessCheck>();
  const [personQuery, setPersonQuery] = useState("");
  const [groups, setGroups] = useState<OrgGroup[]>([]);
  const [departments, setDepartments] = useState<OrgDepartment[]>([]);
  const [targetKind, setTargetKind] = useState<FileApprovalTargetKind>("user");
  const [selectedGroupId, setSelectedGroupId] = useState("");
  const selectedGroup = groups.find((group) => group.id === selectedGroupId);
  const alternate =
    selectedGroup?.departmentId &&
    groups.find(
      (group) =>
        group.departmentId === selectedGroup.departmentId &&
        group.includeDescendants !== selectedGroup.includeDescendants,
    );
  const [selectedDeptId, setSelectedDeptId] = useState("");
  const [requireAll, setRequireAll] = useState(false);
  const [externalEmail, setExternalEmail] = useState("");
  const [externalName, setExternalName] = useState("");
  const [approvers, setApprovers] = useState<DraftApprover[]>([]);
  const [mode, setMode] = useState<FileApprovalMode>("parallel");
  const [message, setMessage] = useState("");
  const [dueDate, setDueDate] = useState("");
  const Materials = appById("approvals")?.approvalMaterials;
  const [files, setFiles] = useState<ApprovalAttachment[]>([]);
  const [error, setError] = useState("");
  const [categories, setCategories] = useState<ApprovalCategory[]>([]);
  const [categoryId, setCategoryId] = useState("");
  useEffect(() => {
    if (!appById("approvals")) return;
    let live = true;
    void callCapability<ApprovalCatalog>("approvals.category.list", {})
      .then((result) => {
        if (live) setCategories(result.categories.filter((c) => c.enabled));
      })
      .catch(() => {
        if (live) setError(t("drive.approvals.categoriesUnavailable"));
      });
    return () => {
      live = false;
    };
  }, [t]);
  const [relatedRequestIds, setRelatedRequestIds] = useState<string[]>([]);
  const attachmentIds = files.map((file) => file.fileId);
  const [lockOnRequest, setLockOnRequest] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void callCapability<OrgGroup[]>("organization.group.list", {})
      .then((list) => {
        if (active) setGroups(list.filter((group) => !group.policyOnly));
      })
      .catch(() => undefined);
    void callCapability<{ departments: OrgDepartment[] }>("organization.department.list", {})
      .then((res) => {
        if (active) setDepartments(res.departments ?? []);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  const allowExternal = policy?.allowExternalApprovers === true;
  const excluded = approvers.flatMap(({ target }) => (target.kind === "user" ? [target.userId] : []));
  if (selfId) excluded.push(selfId);

  function addApprover() {
    setError("");
    if (targetKind === "group") {
      if (!selectedGroupId) {
        setError(t("drive.approvals.errorSelectGroup"));
        return;
      }
      const grp = groups.find((g) => g.id === selectedGroupId);
      setApprovers((prev) => [
        ...prev,
        {
          key: `group:${selectedGroupId}:${Date.now()}`,
          target: { kind: "group", groupId: selectedGroupId, ...(requireAll ? { requireAll: true } : {}) },
          label: `${grp?.name ?? selectedGroupId}${requireAll ? ` (${t("drive.approvals.allMembers")})` : ""}`,
        },
      ]);
      setSelectedGroupId("");
      setRequireAll(false);
      return;
    }
    if (targetKind === "manager") {
      setApprovers((prev) => [
        ...prev,
        {
          key: `manager:${Date.now()}`,
          target: { kind: "manager", level: 1 },
          label: t("drive.approvals.target.manager"),
        },
      ]);
      return;
    }
    if (targetKind === "department_head") {
      const dept = departments.find((d) => d.id === selectedDeptId);
      setApprovers((prev) => [
        ...prev,
        {
          key: `dept:${selectedDeptId || "own"}:${Date.now()}`,
          target: {
            kind: "department_head",
            ...(selectedDeptId ? { departmentId: selectedDeptId } : {}),
            ...(requireAll ? { requireAll: true } : {}),
          },
          label: dept ? t("drive.approvals.deptHeadNamed", { name: dept.name }) : t("drive.approvals.deptHeadOwn"),
        },
      ]);
      setSelectedDeptId("");
      setRequireAll(false);
      return;
    }
    if (targetKind === "external") {
      const email = externalEmail.trim();
      if (!email || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
        setError(t("drive.approvals.errorExternalEmail"));
        return;
      }
      setApprovers((prev) => [
        ...prev,
        {
          key: `ext:${email}:${Date.now()}`,
          target: { kind: "external", email, ...(externalName.trim() ? { name: externalName.trim() } : {}) },
          label: externalName.trim() ? `${externalName.trim()} (${email})` : email,
        },
      ]);
      setExternalEmail("");
      setExternalName("");
    }
  }

  function moveStep(index: number, delta: -1 | 1) {
    const next = index + delta;
    if (next < 0 || next >= approvers.length) return;
    setApprovers((prev) => {
      const copy = [...prev];
      const [item] = copy.splice(index, 1);
      copy.splice(next, 0, item);
      return copy;
    });
  }

  async function checkAccess() {
    const recipients: FileRecipient[] = [];
    for (const { target, label } of approvers) {
      if (target.kind === "user") recipients.push({ kind: "user", id: target.userId, name: label });
      if (target.kind === "group") recipients.push({ kind: "group", id: target.groupId, name: label });
    }
    if (!recipients.length) return;
    const check = await driveAccessCheck([file.id, ...attachmentIds], recipients);
    if (needsAccessDialog(check)) return check;
  }

  async function send() {
    if (busy || !approvers.length || unadded) return;
    setBusy(true);
    setError("");
    try {
      if (!accessCheck) {
        const check = await checkAccess();
        if (check) {
          setAccessCheck(check);
          return;
        }
      }
      setAccessCheck(undefined);
      const dueAt = dueDate ? activityCalendar().end(dueDate) - 1 : undefined;
      const created = await callCapability<FileApprovalView>("drive.approval.request", {
        fileId: file.id,
        approvers: approvers.map((a) => a.target),
        mode,
        ...(message.trim() ? { message: message.trim() } : {}),
        ...(dueAt !== undefined ? { dueAt } : {}),
        lockOnRequest,
        ...(attachmentIds.length ? { attachmentIds } : {}),
        ...(categoryId && { categoryId }),
        ...(relatedRequestIds.length ? { relatedRequestIds } : {}),
      });
      onRequested(created);
    } catch (err) {
      const reason =
        err instanceof CapabilityRefusal ? (err.detail as { reason?: string } | undefined)?.reason : undefined;
      switch (reason) {
        case "no_manager":
          setError(t("drive.approvals.noManager"));
          break;
        case "no_department_head":
          setError(t("drive.approvals.noHead"));
          break;
        case "empty_group":
          setError(t("drive.approvals.emptyGroup"));
          break;
        case "member_email":
          setError(t("drive.approvals.memberEmail"));
          break;
        case "external_approvers_disabled":
          setError(t("drive.approvals.externalDisabledHint"));
          break;
        case "approval_requests_disabled":
          setError(t("drive.approvals.requestDisabled"));
          break;
        default:
          setError(errorText(err));
      }
    } finally {
      setBusy(false);
    }
  }

  const unadded =
    (targetKind === "user" && personQuery.trim()) ||
    (targetKind === "group" && selectedGroupId) ||
    (targetKind === "external" && (externalEmail.trim() || externalName.trim())) ||
    (targetKind === "department_head" && selectedDeptId);

  if (accessCheck) {
    return <FileAccessDialog check={accessCheck} onCancel={() => setAccessCheck(undefined)} onDone={send} />;
  }

  function close() {
    if (busy) return;
    if (
      categoryId ||
      unadded ||
      approvers.length ||
      message ||
      files.length ||
      relatedRequestIds.length ||
      dueDate ||
      lockOnRequest
    )
      return setDiscard(true);
    onClose();
  }

  return (
    <Modal className="dr-approval-modal" labelledBy="dr-approval-modal-title" onClose={close}>
      <header className="dr-review-head">
        <div>
          <h2 id="dr-approval-modal-title">{t("drive.approvals.requestTitle")}</h2>
          <p className="dr-approval-subtitle" title={file.name}>
            <UserText>{file.name}</UserText>
          </p>
        </div>
        {!file.protected && (
          <button type="button" className="text-button" onClick={() => setPreview(true)}>
            {t("drive.review.view")}
          </button>
        )}
        <IconButton icon={X} label={t("workspace.close")} disabled={busy} onClick={close} />
      </header>

      <form
        id="dr-approval-form"
        className="dr-approval-form"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <fieldset disabled={busy} className="dr-approval-fieldset">
          <legend>{t("drive.approvals.addApprovers")}</legend>
          <div className="dr-approval-picker">
            <SelectControl
              aria-label={t("drive.approvals.approverType")}
              value={targetKind}
              onChange={(e) => {
                setTargetKind(e.target.value as FileApprovalTargetKind);
                setRequireAll(false);
                setError("");
              }}
            >
              <option value="user">{t("drive.approvals.target.user")}</option>
              <option value="group">{t("drive.approvals.target.group")}</option>
              <option value="manager">{t("drive.approvals.target.manager")}</option>
              {departments.length > 0 && (
                <option value="department_head">{t("drive.approvals.target.departmentHead")}</option>
              )}
              <option value="external" disabled={!allowExternal}>
                {t("drive.approvals.target.external")}
              </option>
            </SelectControl>

            {targetKind === "user" && (
              <PeoplePicker
                label={t("drive.approvals.selectPerson")}
                placeholder={t("drive.approvals.selectPersonPlaceholder")}
                kinds={["person"]}
                exclude={excluded}
                value={personQuery}
                onValueChange={setPersonQuery}
                onPick={(entry) => {
                  setPersonQuery("");
                  if (entry.guest && !allowExternal) {
                    setError(t("drive.approvals.externalDisabledHint"));
                    return;
                  }
                  setError("");
                  setApprovers((prev) => [
                    ...prev,
                    {
                      key: `user:${entry.id}`,
                      target: { kind: "user", userId: entry.id },
                      label: entry.name,
                    },
                  ]);
                }}
              />
            )}

            {targetKind === "group" && (
              <SelectControl
                aria-label={t("drive.approvals.selectGroup")}
                value={selectedGroupId}
                onChange={(e) => setSelectedGroupId(e.target.value)}
              >
                <option value="">{t("drive.approvals.selectGroupPlaceholder")}</option>
                {groups
                  .filter(
                    (group) => group.kind !== "department" || group.includeDescendants || group.id === selectedGroupId,
                  )
                  .filter(
                    (group) =>
                      !selectedGroup?.departmentId ||
                      group.departmentId !== selectedGroup.departmentId ||
                      group.id === selectedGroupId,
                  )
                  .map((group) => (
                    <option key={group.id} value={group.id}>
                      {group.kind === "department"
                        ? group.name.replace(/ (?:and below|\(direct only\))$/, "")
                        : group.name}
                    </option>
                  ))}
              </SelectControl>
            )}

            {targetKind === "department_head" && (
              <SelectControl
                aria-label={t("drive.approvals.selectDepartment")}
                value={selectedDeptId}
                onChange={(e) => setSelectedDeptId(e.target.value)}
              >
                <option value="">{t("drive.approvals.deptHeadOwn")}</option>
                {departments.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.displayPath ?? d.name}
                  </option>
                ))}
              </SelectControl>
            )}

            {targetKind === "external" && (
              <>
                <input
                  type="email"
                  aria-label={t("drive.approvals.externalEmail")}
                  placeholder={t("drive.approvals.externalEmailPlaceholder")}
                  value={externalEmail}
                  onChange={(e) => setExternalEmail(e.target.value)}
                />
                <input
                  type="text"
                  aria-label={t("drive.approvals.externalName")}
                  placeholder={t("drive.approvals.externalNamePlaceholder")}
                  value={externalName}
                  onChange={(e) => setExternalName(e.target.value)}
                />
              </>
            )}

            {targetKind !== "user" && (
              <button type="button" className="dr-approval-add-btn" onClick={addApprover}>
                <Plus size={16} />
                {t("drive.approvals.add")}
              </button>
            )}
          </div>

          {targetKind === "group" && alternate && (
            <label className="dr-approval-check">
              <Checkbox
                checked={Boolean(selectedGroup?.includeDescendants)}
                onChange={() => setSelectedGroupId(alternate.id)}
              />
              {t("workspace.people.includeDepartments")}
            </label>
          )}
          {(targetKind === "group" || targetKind === "department_head") && (
            <label className="dr-approval-check">
              <Checkbox checked={requireAll} onChange={(e) => setRequireAll(e.target.checked)} />
              <span>{t("drive.approvals.requireAll")}</span>
            </label>
          )}

          {!allowExternal && <p className="dr-approval-hint">{t("drive.approvals.externalDisabledHint")}</p>}

          {approvers.length > 0 && (
            <ol className="dr-approval-step-list">
              {approvers.map((entry, idx) => (
                <li key={entry.key} className="dr-approval-step-row">
                  <span className="dr-approval-step-num">{idx + 1}</span>
                  <span className="dr-approval-step-label">
                    {entry.target.kind === "user" ? (
                      <PersonChip id={entry.target.userId} name={entry.label} size={20} />
                    ) : (
                      <UserText>{entry.label}</UserText>
                    )}
                  </span>
                  <span className="dr-approval-step-controls">
                    {mode === "sequential" && (
                      <>
                        <button
                          type="button"
                          aria-label={t("drive.approvals.moveUp")}
                          disabled={idx === 0}
                          onClick={() => moveStep(idx, -1)}
                        >
                          <ArrowUp size={14} />
                        </button>
                        <button
                          type="button"
                          aria-label={t("drive.approvals.moveDown")}
                          disabled={idx === approvers.length - 1}
                          onClick={() => moveStep(idx, 1)}
                        >
                          <ArrowDown size={14} />
                        </button>
                      </>
                    )}
                    <button
                      type="button"
                      aria-label={t("drive.approvals.removeApprover")}
                      onClick={() => setApprovers((prev) => prev.filter((item) => item.key !== entry.key))}
                    >
                      <X size={14} />
                    </button>
                  </span>
                </li>
              ))}
            </ol>
          )}
        </fieldset>

        {categories.length > 0 && (
          <label className="dr-labels-field">
            <span>{t("drive.approvals.category")}</span>
            <SelectControl value={categoryId} disabled={busy} onChange={(event) => setCategoryId(event.target.value)}>
              <option value="">{t("drive.approvals.unclassified")}</option>
              {categories.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        <div className="dr-approval-row-grid">
          <label className="dr-labels-field">
            <span>{t("drive.approvals.order")}</span>
            <SelectControl
              aria-label={t("drive.approvals.order")}
              disabled={busy}
              value={mode}
              onChange={(e) => setMode(e.target.value as FileApprovalMode)}
            >
              <option value="parallel">{t("drive.approvals.mode.parallel")}</option>
              <option value="sequential">{t("drive.approvals.mode.sequential")}</option>
            </SelectControl>
          </label>
          <label className="dr-labels-field">
            <span>{t("drive.approvals.dueDate")}</span>
            <input
              type="date"
              disabled={busy}
              min={activityCalendar().today}
              aria-label={t("drive.approvals.dueDate")}
              value={dueDate}
              onChange={(e) => setDueDate(e.target.value)}
            />
          </label>
        </div>

        <div className="dr-labels-field">
          <span>{t("drive.approvals.message")}</span>
          <FormattedTextEditor
            disabled={busy}
            label={t("drive.approvals.message")}
            placeholder={t("drive.approvals.messagePlaceholder")}
            value={message}
            onChange={setMessage}
          />
        </div>

        {Materials && (
          <Suspense fallback={null}>
            <Materials
              files={files}
              requestIds={relatedRequestIds}
              excludeFileId={file.id}
              disabled={busy}
              onChange={(attachments, ids) => {
                setFiles(attachments);
                setRelatedRequestIds(ids);
              }}
            />
          </Suspense>
        )}

        <label className="dr-approval-check">
          <Checkbox disabled={busy} checked={lockOnRequest} onChange={(e) => setLockOnRequest(e.target.checked)} />
          <span>{t("drive.approvals.lockOnRequest")}</span>
        </label>
      </form>
      <footer className="dr-approval-footer">
        {error && (
          <p className="dr-labels-error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="text-button" disabled={busy} onClick={close}>
            {t("drive.approvals.cancel")}
          </button>
          <button
            type="submit"
            form="dr-approval-form"
            className="primary"
            disabled={busy || !approvers.length || Boolean(unadded)}
            title={!approvers.length ? t("drive.approvals.errorNoApprovers") : undefined}
          >
            {t("drive.approvals.sendRequest")}
          </button>
        </div>
      </footer>
      {discard && (
        <ConfirmAction
          title={t("drive.review.discard")}
          action={t("drive.review.discardAction")}
          onClose={() => setDiscard(false)}
          onConfirm={onClose}
        >
          <p>
            <UserText>{file.name}</UserText>
          </p>
        </ConfirmAction>
      )}
      {preview && <ReviewFiles files={[file]} initialId={file.id} mainId={file.id} onClose={() => setPreview(false)} />}
    </Modal>
  );
}
