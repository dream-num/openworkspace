import { useModelsConfigured } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  AppWindow,
  Building,
  Check,
  Copy,
  FileText,
  Share2,
  Slideshow,
  UserPlus,
  Users,
  X,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { Role, Subject } from "@open-workspace/core/access";
import type { GoalReportFormat, GoalShareGrantView, ProjectRecord } from "@open-workspace/core/projects";
import { useEffect, useRef, useState } from "react";
import type { FormEvent, ReactNode } from "react";
import { projectApi } from "./project-api";
import { projectRetention } from "./project-sources";
import { SourceLink } from "./ProjectLinks";
import "./project-actions.css";

const DEPARTMENT_SUBJECT_KIND = ["organization", "department"].join(".") as `${string}.${string}`;

interface DirectoryGroup {
  id: string;
  name: string;
}

interface DirectoryDepartment {
  id: string;
  name: string;
  displayPath?: string;
}

export function ReportFormatIcon({ format }: { format: GoalReportFormat }) {
  if (format === "site") return <AppWindow size={16} aria-hidden />;
  if (format === "slide") return <Slideshow size={16} aria-hidden />;
  return <FileText size={16} aria-hidden />;
}

async function fetchDirectoryCatalog(): Promise<{
  groups: DirectoryGroup[];
  departments: DirectoryDepartment[];
}> {
  const [rawGroups, rawDepts] = await Promise.all([
    callCapability<DirectoryGroup[]>("organization.group.list", {}).catch(() => []),
    callCapability<{ departments?: DirectoryDepartment[] }>("organization.department.list", {
      includeArchived: false,
    }).catch(() => ({ departments: [] })),
  ]);
  const groups = (Array.isArray(rawGroups) ? rawGroups : []).sort((a, b) => a.name.localeCompare(b.name));
  const departments = (rawDepts?.departments ?? []).sort((a, b) =>
    (a.displayPath || a.name).localeCompare(b.displayPath || b.name),
  );
  return { groups, departments };
}

function GoalDialog({
  id,
  title,
  icon,
  onClose,
  busy,
  children,
}: {
  id: string;
  title: string;
  icon: ReactNode;
  busy: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const t = useT();
  const heading = id + "-title";
  return (
    <Modal
      className="dc-modal dg-dialog"
      labelledBy={heading}
      onClose={() => {
        if (!busy) onClose();
      }}
    >
      <div className="dg-modal" data-testid={id}>
        <div className="dg-modal-head">
          <h2 id={heading}>
            {icon}
            {title}
          </h2>
          <button
            type="button"
            className="dc-icon-btn"
            disabled={busy}
            onClick={onClose}
            aria-label={t("projects.workspace.cancel")}
          >
            <X size={20} aria-hidden />
          </button>
        </div>
        {children}
      </div>
    </Modal>
  );
}

export function ShareGoalModal({
  goal,
  shares,
  canManage,
  updated,
  onClose,
  link,
  unavailable,
  retry,
}: {
  goal: ProjectRecord;
  shares: GoalShareGrantView[];
  canManage: boolean;
  updated(grants: GoalShareGrantView[]): void;
  onClose(): void;
  link: string;
  unavailable: boolean;
  retry(): void;
}) {
  const t = useT();
  const actions = usePendingAction();
  const [savingTeam, setSavingTeam] = useState(false);
  const busy = !!actions.pending || savingTeam;
  const [feedback, setFeedback] = useState("");
  const [failure, setFailure] = useState("");
  const [copyFailed, setCopyFailed] = useState(false);
  const [confirm, setConfirm] = useState<{ subject: Subject; role?: Role; progressOnly?: boolean; label: string }>();
  const sharedWithAll = shares.some((grant) => grant.subject.kind === "members");
  const [tab, setTab] = useState<"user" | "group" | "department" | "members">("user");
  const [catalog, setCatalog] = useState<{
    groups: DirectoryGroup[];
    departments: DirectoryDepartment[];
  }>({ groups: [], departments: [] });
  const [selectedId, setSelectedId] = useState("");
  const [selectedRole, setSelectedRole] = useState<Role | "progress">("viewer");

  useEffect(() => {
    void fetchDirectoryCatalog().then(setCatalog);
  }, []);

  const groupNameById = new Map(catalog.groups.map((g) => [g.id, g.name]));
  const deptNameById = new Map(catalog.departments.map((d) => [d.id, d.displayPath || d.name]));

  function resetFeedback() {
    setFeedback("");
    setFailure("");
    setCopyFailed(false);
  }

  async function copyLink() {
    resetFeedback();
    try {
      await navigator.clipboard.writeText(link);
      setFeedback(t("projects.workspace.shareLinkCopied"));
    } catch {
      setCopyFailed(true);
    }
  }

  async function chooseTeam(teamId?: string, roomId?: string) {
    setSavingTeam(true);
    resetFeedback();
    try {
      await projectApi.progress({
        projectId: goal.id,
        version: goal.progress?.version ?? 0,
        action: "team",
        teamId: teamId || undefined,
        roomId: roomId || undefined,
      });
      updated(shares);
    } catch (reason) {
      setFailure(errorText(reason));
    } finally {
      setSavingTeam(false);
    }
  }

  async function changeAccess(subject: Subject, role?: Role, progressOnly = false) {
    resetFeedback();
    try {
      const result = role
        ? await projectApi.grantShare(goal.id, subject, role, progressOnly)
        : await projectApi.revokeShare(goal.id, subject, progressOnly);
      updated(result.grants);
      setConfirm(undefined);
      setSelectedId("");
      setSelectedRole("viewer");
      setFeedback(t("projects.workspace.shareUpdatedNotice"));
    } catch (reason) {
      setFailure(errorText(reason));
    }
  }

  function handleGrant(event: FormEvent) {
    event.preventDefault();
    const id = selectedId.trim();
    if (busy || unavailable) return;
    resetFeedback();
    if (tab === "members") {
      if (!sharedWithAll)
        setConfirm({ subject: { kind: "members" }, role: "viewer", label: t("projects.workspace.members") });
      return;
    }
    if (!id) return;
    const subject: Subject =
      tab === "user"
        ? { kind: "user", id }
        : tab === "group"
          ? { kind: "group", id }
          : { kind: DEPARTMENT_SUBJECT_KIND, id };
    if (selectedRole === "manager") {
      setConfirm({ subject, role: selectedRole, label: groupNameById.get(id) ?? deptNameById.get(id) ?? "" });
      return;
    }
    void actions.run("grant", () =>
      selectedRole === "progress" ? changeAccess(subject, "viewer", true) : changeAccess(subject, selectedRole),
    );
  }

  const sharedAccess = shares;

  function coreRoleLabel(role: Role): string {
    if (role === "manager") return t("projects.workspace.shareManager");
    if (role === "editor") return t("projects.workspace.shareRoleEditor");
    if (role === "commenter") return t("projects.workspace.shareRoleCommenter");
    return t("projects.workspace.shareRoleViewer");
  }

  if (confirm) {
    const { role, subject, label } = confirm;
    const all = subject.kind === "members" && role;
    const cancel = () => {
      if (!busy) {
        setConfirm(undefined);
        resetFeedback();
      }
    };
    return (
      <GoalDialog
        id="goal-share-confirm"
        title={t(!role ? "projects.head.remove" : all ? "projects.head.shareAll" : "projects.head.grant")}
        icon={<Share2 size={24} />}
        onClose={cancel}
        busy={busy}
      >
        <div className="prj-action-grant">
          <bdi>{goal.title}</bdi>
          {subject.kind === "user" ? <PersonChip id={subject.id} name={label || undefined} /> : <bdi>{label}</bdi>}
        </div>
        <p className="prj-action-help">
          {t(!role ? "projects.head.revoke" : all ? "projects.workspace.allNotice" : "projects.head.confirmManager")}
        </p>
        {failure && (
          <p role="alert" className="dc-error">
            {failure}
          </p>
        )}
        <div className="dg-modal-footer">
          <button className="text-button" type="button" disabled={busy} ref={focusOnMount} onClick={cancel}>
            {t(role ? "workspace.cancel" : "projects.head.maintain")}
          </button>
          <button
            className="dc-primary dg-btn"
            type="button"
            data-testid="goal-share-confirm-btn"
            {...actions.click("confirm", () => changeAccess(subject, role, confirm.progressOnly))}
          >
            {t(!role ? "projects.head.remove" : all ? "projects.head.shareAll" : "projects.head.grant")}
          </button>
        </div>
      </GoalDialog>
    );
  }

  return (
    <GoalDialog
      id="goal-share-modal"
      title={t("projects.workspace.shareHeading")}
      icon={<Share2 size={24} />}
      onClose={onClose}
      busy={busy}
    >
      <p className="dg-item-meta">{t("projects.workspace.shareLead")}</p>

      {unavailable && canManage && (
        <p className="dc-error" role="alert">
          {t("projects.head.saveFailed")}{" "}
          <button type="button" className="text-button" onClick={retry}>
            {t("projects.panel.retry")}
          </button>
        </p>
      )}
      {canManage && !unavailable && (
        <form className="dg-inline-form" onSubmit={handleGrant}>
          <div className="dg-segmented" style={{ alignSelf: "flex-start" }}>
            {(["user", "group", "department", "members"] as const).map((kind) => (
              <button
                key={kind}
                type="button"
                className={tab === kind ? "dg-seg-active" : undefined}
                data-testid={`goal-share-tab-${kind}`}
                aria-pressed={tab === kind}
                disabled={busy}
                onClick={() => {
                  setTab(kind);
                  setSelectedId("");
                  setSelectedRole("viewer");
                  resetFeedback();
                }}
              >
                {kind === "user"
                  ? t("projects.workspace.shareTabUser")
                  : kind === "group"
                    ? t("projects.workspace.shareTabGroup")
                    : kind === "department"
                      ? t("projects.workspace.shareTabDepartment")
                      : t("projects.workspace.members")}
              </button>
            ))}
          </div>

          {tab === "members" ? (
            <p>{t(sharedWithAll ? "projects.head.already" : "projects.workspace.allNotice")}</p>
          ) : (
            <div className="dg-inline-form-row">
              {tab === "user" ? (
                selectedId ? (
                  <div className="dg-person-meta">
                    <PersonChip id={selectedId} />
                    <button
                      type="button"
                      className="dc-icon-btn"
                      disabled={busy}
                      aria-label={t("projects.workspace.cancel")}
                      onClick={() => setSelectedId("")}
                    >
                      <X size={16} />
                    </button>
                  </div>
                ) : (
                  <PeoplePicker
                    floating
                    kinds={["person"]}
                    exclude={[goal.ownerId]}
                    disabled={busy}
                    label={t("projects.workspace.sharePersonLabel")}
                    placeholder={t("projects.team.find")}
                    onPick={(person) => setSelectedId(person.id)}
                  />
                )
              ) : tab === "group" ? (
                <SelectControl
                  className="dg-select"
                  disabled={busy}
                  value={selectedId}
                  aria-label={t("projects.workspace.shareTabGroup")}
                  data-testid="goal-share-group-select"
                  onChange={(e) => setSelectedId(e.target.value)}
                >
                  <option value="">{t("projects.workspace.shareSelectGroup")}</option>
                  {catalog.groups.map((g) => (
                    <option key={g.id} value={g.id}>
                      {g.name}
                    </option>
                  ))}
                </SelectControl>
              ) : (
                <SelectControl
                  className="dg-select"
                  disabled={busy}
                  value={selectedId}
                  aria-label={t("projects.workspace.shareTabDepartment")}
                  data-testid="goal-share-dept-select"
                  onChange={(e) => setSelectedId(e.target.value)}
                >
                  <option value="">{t("projects.workspace.shareSelectDepartment")}</option>
                  {catalog.departments.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.displayPath || d.name}
                    </option>
                  ))}
                </SelectControl>
              )}

              <SelectControl
                className="dg-select"
                disabled={busy}
                value={selectedRole}
                aria-label={t("projects.workspace.roleSelectLabel")}
                data-testid="goal-share-role-select"
                onChange={(e) => setSelectedRole(e.target.value as Role | "progress")}
              >
                <option value="progress">{t("projects.collab.only")}</option>
                <option value="viewer">{t("projects.workspace.shareRoleViewer")}</option>
                <option value="commenter">{t("projects.workspace.shareRoleCommenter")}</option>
                <option value="editor">{t("projects.workspace.shareRoleEditor")}</option>
                <option value="manager">{t("projects.workspace.shareManager")}</option>
              </SelectControl>
            </div>
          )}
          <div style={{ display: "flex", justifyContent: "flex-end" }}>
            <button
              type="submit"
              className="dc-primary dg-btn dg-btn-sm"
              {...actions.button("grant", tab === "members" ? sharedWithAll : !selectedId.trim())}
              data-testid="goal-share-add-btn"
            >
              <UserPlus size={16} aria-hidden />
              <span>
                {t(
                  tab === "members" || selectedRole === "manager"
                    ? "projects.head.next"
                    : "projects.workspace.addParticipantSubmit",
                )}
              </span>
            </button>
          </div>
        </form>
      )}

      {failure && (
        <p className="dc-error" role="alert">
          {failure}
        </p>
      )}
      {feedback && (
        <p className="prj-action-feedback">
          <output>{feedback}</output>
        </p>
      )}
      {copyFailed && (
        <label className="dc-field">
          {t("projects.head.copiedError")}
          <input readOnly className="dg-input" value={link} onFocus={(event) => event.target.select()} />
        </label>
      )}
      <div className="dg-list prj-action-access">
        <strong>{t("projects.head.memberList")}</strong>
        {goal.participants.map((p) => (
          <div key={p.userId} className="dg-person-row">
            <div className="dg-person-meta">
              <PersonChip id={p.userId} name={p.name ?? p.email} />
              <span className="dg-badge dg-badge-neutral">{t(`workspace.project.role.${p.role}`)}</span>
            </div>
          </div>
        ))}

        {goal.teamMembers?.map((person) => (
          <div key={person.userId} className="dg-person-row">
            <div className="dg-person-meta">
              <PersonChip id={person.userId} name={person.name ?? person.email} defer />
              <span className="dg-badge dg-badge-neutral">{t("projects.collab.team")}</span>
            </div>
          </div>
        ))}
        {canManage && !unavailable && (
          <details className="pc-team">
            <summary>{t("projects.team.groups")}</summary>
            <div className="pw-stack">
              <label>
                {t("projects.collab.team")}
                <SelectControl
                  value={goal.progress?.teamId ?? ""}
                  disabled={busy}
                  onChange={(e) => void chooseTeam(e.target.value, goal.progress?.roomId)}
                >
                  <option value="">{t("projects.collab.direct")}</option>
                  {shares.flatMap((g) =>
                    g.subject.kind === "group" && (g.role === "editor" || g.role === "manager")
                      ? [
                          <option key={g.subject.id} value={g.subject.id}>
                            {groupNameById.get(g.subject.id) ?? g.label ?? g.subject.id}
                          </option>,
                        ]
                      : [],
                  )}
                </SelectControl>
              </label>
              <label>
                {t("projects.collab.room")}
                <SelectControl
                  value={goal.progress?.roomId ?? ""}
                  disabled={busy}
                  onChange={(e) => void chooseTeam(goal.progress?.teamId, e.target.value)}
                >
                  <option value="">{t("projects.collab.choose")}</option>
                  {goal.bindings
                    .filter((b) => b.space)
                    .map((b) => (
                      <option key={b.id} value={b.resource.id}>
                        {b.space?.name}
                      </option>
                    ))}
                </SelectControl>
              </label>
              <small>{t("projects.collab.accessHint")}</small>
            </div>
          </details>
        )}
        {sharedAccess.length > 0 && (
          <>
            <div className="dg-item-meta" style={{ fontWeight: 600, marginTop: "4px" }}>
              {t("projects.workspace.shareGroupsHeading")}
            </div>
            {sharedAccess.map((g, idx) => {
              const display =
                g.subject.kind === "group"
                  ? (groupNameById.get(g.subject.id) ?? g.label ?? g.subject.id)
                  : g.subject.kind === DEPARTMENT_SUBJECT_KIND
                    ? (deptNameById.get(g.subject.id) ?? g.label ?? g.subject.id)
                    : g.subject.kind === "members"
                      ? t("projects.workspace.members")
                      : (g.label ?? g.subject.kind);
              return (
                <div
                  key={`${g.subject.kind}-${idx}`}
                  className="dg-person-row"
                  data-testid={`goal-share-grant-${g.subject.kind}`}
                >
                  <div className="dg-person-meta">
                    {g.subject.kind === "user" ? (
                      <PersonChip id={g.subject.id} name={g.label} />
                    ) : (
                      <>
                        {g.subject.kind === DEPARTMENT_SUBJECT_KIND ? (
                          <Building size={16} aria-hidden />
                        ) : (
                          <Users size={16} aria-hidden />
                        )}
                        <strong style={{ fontSize: "13px" }}>{display}</strong>
                      </>
                    )}
                    <span className="dg-badge dg-badge-primary">
                      {g.progressOnly ? t("projects.collab.only") : coreRoleLabel(g.role)}
                    </span>
                  </div>
                  {canManage && (
                    <button
                      type="button"
                      className="dg-btn dg-btn-sm dg-btn-ghost"
                      disabled={busy}
                      onClick={() => {
                        resetFeedback();
                        setConfirm({ subject: g.subject, label: display, progressOnly: g.progressOnly });
                      }}
                    >
                      {t("projects.workspace.removeParticipant")}
                    </button>
                  )}
                </div>
              );
            })}
          </>
        )}
      </div>

      <div className="dg-modal-footer">
        <button
          type="button"
          className="dg-btn dg-btn-sm dg-btn-ghost"
          {...actions.click("copy", copyLink)}
          data-testid="goal-share-copy-link"
        >
          <Copy size={16} aria-hidden />
          <span>{t("projects.workspace.shareCopyLink")}</span>
        </button>
        <button type="button" className="dc-primary dg-btn dg-btn-sm" disabled={busy} onClick={onClose}>
          {t("projects.workspace.done")}
        </button>
      </div>
    </GoalDialog>
  );
}

export function GenerateBriefingModal({
  goal,
  close,
  refresh,
}: {
  goal: ProjectRecord;
  close(): void;
  refresh(): void;
}) {
  const t = useT();
  const configured = useModelsConfigured();
  const [format, setFormat] = useState<"smartdoc" | "slide" | "site">("smartdoc");
  const [audience, setAudience] = useState("");
  const [prompt, setPrompt] = useState("");
  const [assist, setAssist] = useState(true);
  const [error, setError] = useState("");
  const [result, setResult] = useState<Awaited<ReturnType<typeof projectApi.generateReport>>>();
  const actions = usePendingAction();
  const busy = !!actions.pending;
  const useModel = configured && assist;
  const retention = projectRetention(goal);
  const formats = [
    { id: "smartdoc", label: t("projects.workspace.generateSmartDoc"), hint: t("projects.head.docHint") },
    { id: "slide", label: t("projects.workspace.generateSlide"), hint: t("projects.head.slideHint") },
    { id: "site", label: t("projects.workspace.generateSite"), hint: t("projects.head.siteHint") },
  ] as const;

  async function generate() {
    setError("");
    try {
      const report = await projectApi.generateReport({
        projectId: goal.id,
        purpose: "progress",
        format,
        useModel,
        ...(audience.trim() && { audience: audience.trim() }),
        ...(useModel && prompt.trim() && { prompt: prompt.trim() }),
      });
      setResult(report);
      refresh();
    } catch (reason) {
      setError(errorText(reason));
    }
  }
  return (
    <GoalDialog
      id="goal-report-modal"
      title={t(
        result?.modelFallback
          ? "projects.head.fallbackTitle"
          : result
            ? "projects.workspace.reportGeneratedNotice"
            : "projects.workspace.reportsHeading",
      )}
      icon={result && !result.modelFallback ? <Check size={24} /> : <AppWindow size={24} />}
      onClose={close}
      busy={busy}
    >
      {result ? (
        <>
          {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The export status includes a title and the report source paragraph. Output only permits phrasing content. */}
          <div role="status" className="prj-action-result">
            <ReportFormatIcon format={result.format} />
            <bdi>{result.title}</bdi>
            <p>
              {t(
                result.modelFallback
                  ? "projects.head.fallback"
                  : result.generatedByKind === "model"
                    ? "projects.head.aiResult"
                    : "projects.head.templateResult",
              )}
            </p>
          </div>
          {error && (
            <p className="dc-error" role="alert">
              {error}
            </p>
          )}
          <div className="dg-modal-footer">
            <button type="button" className="text-button" onClick={close}>
              {t("projects.workspace.done")}
            </button>
            {result.modelFallback && (
              <button
                type="button"
                className="text-button"
                {...actions.button("generate", false, t("projects.workspace.generating"))}
                onClick={() => void actions.run("generate", generate)}
              >
                {t("projects.head.retry")}
              </button>
            )}
            <SourceLink href={result.href} title={result.title}>
              {t("projects.head.open")}
            </SourceLink>
          </div>
        </>
      ) : (
        <>
          <p className="prj-action-help">
            <strong>{t("projects.head.progressQuestion")}</strong>
            {t("projects.workspace.reportsLead")}
          </p>
          <fieldset className="ow-group prj-action-formats" aria-label={t("projects.head.format")}>
            {formats.map((option) => (
              <button
                type="button"
                key={option.id}
                disabled={busy}
                data-testid={`goal-generate-${option.id}-btn`}
                aria-pressed={format === option.id}
                onClick={() => setFormat(option.id)}
              >
                <ReportFormatIcon format={option.id} />
                <span>{option.label}</span>
                <small>{option.hint}</small>
                {format === option.id && <Check size={16} aria-hidden />}
              </button>
            ))}
          </fieldset>
          <label className="dc-field">
            <span>{t("projects.workspace.reportAudienceLabel")}</span>
            <input
              className="dg-input"
              maxLength={200}
              disabled={busy}
              value={audience}
              data-testid="goal-report-audience-input"
              placeholder={t("projects.workspace.reportAudiencePlaceholder")}
              onChange={(event) => setAudience(event.target.value)}
            />
          </label>
          {configured ? (
            <label className="prj-action-assist">
              <Checkbox checked={assist} disabled={busy} onChange={(event) => setAssist(event.target.checked)} />
              {t("projects.head.manual")}
            </label>
          ) : (
            <p className="prj-action-template">{t("projects.head.template")}</p>
          )}
          {useModel && (
            <label className="dc-field">
              <span>{t("projects.workspace.reportPromptLabel")}</span>
              <input
                className="dg-input"
                maxLength={2000}
                disabled={busy}
                value={prompt}
                data-testid="goal-report-prompt-input"
                placeholder={t("projects.workspace.reportPromptPlaceholder")}
                onChange={(event) => setPrompt(event.target.value)}
              />
            </label>
          )}
          {retention && <p className="prj-action-help">{t(retention.message)}</p>}
          {error && (
            <p className="dc-error" role="alert">
              {error}
            </p>
          )}
          <div className="dg-modal-footer">
            <small>{t("projects.head.private")}</small>
            <button
              type="button"
              className="dc-primary dg-btn"
              data-testid="goal-report-create"
              {...actions.button("generate", false, t("projects.workspace.generating"))}
              onClick={() => void actions.run("generate", generate)}
            >
              {t("projects.head.generate")}
            </button>
          </div>
        </>
      )}
    </GoalDialog>
  );
}

export function ArchiveProject({
  goal,
  close,
  archived,
}: {
  goal: ProjectRecord;
  close(): void;
  archived(project: ProjectRecord): void;
}) {
  const t = useT();
  const cancel = useRef<HTMLButtonElement>(null);
  const actions = usePendingAction();
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const tasks = goal.bindings.filter(
    (binding) => binding.taskSchedule?.state === "open" || binding.taskSchedule?.state === "pending",
  );
  async function archive() {
    setError("");
    try {
      archived(await projectApi.archiveGoal(goal.id, note.trim()));
    } catch (reason) {
      setError(errorText(reason));
    }
  }
  return (
    <Dialog
      title={t("projects.head.archiveTitle", { name: goal.title })}
      className="prj-dialog prj-action-archive"
      focus={cancel}
      onClose={() => {
        if (!actions.pending) close();
      }}
    >
      <p>{t("projects.head.archiveBody")}</p>
      {(tasks.length > 0 || goal.openFindingsCount > 0) && (
        <p className="prj-action-template">
          {t("projects.head.archiveCounts", { tasks: tasks.length, issues: goal.openFindingsCount })}
        </p>
      )}
      <label>
        {t("projects.head.archiveNote")}
        <textarea
          rows={2}
          maxLength={2000}
          disabled={!!actions.pending}
          value={note}
          placeholder={t("projects.head.archiveHint")}
          onChange={(event) => setNote(event.target.value)}
        />
      </label>
      {error && (
        <p role="alert" className="dc-error">
          {error}
        </p>
      )}
      <div className="dialog-actions">
        <button type="button" className="text-button" ref={cancel} onClick={close} disabled={!!actions.pending}>
          {t("workspace.cancel")}
        </button>
        <button
          type="button"
          className="primary"
          data-testid="goal-archive-confirm"
          {...actions.click("archive", archive)}
        >
          {t("projects.head.archiveConfirm")}
        </button>
      </div>
    </Dialog>
  );
}
