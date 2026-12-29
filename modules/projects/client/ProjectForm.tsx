import { useSession } from "@open-workspace/client-core/account";
import { appById, turnedOff } from "@open-workspace/client-core/apps";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import type { PickerEntry } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { useProjectIdentity } from "@open-workspace/client-core/project-identity";
import { errorText } from "@open-workspace/client-core/shell";
import { limitedInput, UserText } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { projectApi } from "./project-api";
import { available, createProjectGroup, groupCreationAllowed, groupDefaults } from "./project-groups";
import { reminderInstant, projectBindings } from "./project-sources";
import { ProjectReferencePlan } from "./ProjectSections";
import { ProjectTemplate, templateFor } from "./ProjectTemplate";

interface Props {
  workspaceId: string;
  currentUserId?: string;
  project?: ProjectRecord;
  close(): void;
  saved(project: ProjectRecord): void;
}

export function ProjectForm({ workspaceId, currentUserId, project, close, saved }: Props) {
  const t = useT();
  const identity = useProjectIdentity();
  const session = useSession();
  const owner = session?.principal?.user;
  const ownerId = currentUserId ?? owner?.id;
  const calendar = appById("calendar");
  const [initial] = useState(project);
  const [discard, setDiscard] = useState(false);
  const [title, setTitle] = useState(project?.title ?? "");
  const [summary, setSummary] = useState(project?.summary ?? "");
  const [objective, setObjective] = useState(project?.plan?.objective ?? "");
  const [criteria, setCriteria] = useState(project?.plan?.criteria ?? "");
  const original = initial?.deadlineAt
    ? createTimeService().toLocal(initial.deadlineAt, displayTimeZone()).slice(0, 16)
    : "";
  const [deadline, setDeadline] = useState(original);
  const [people, setPeople] = useState<PickerEntry[]>([]);
  const [history, setHistory] = useState<ProjectRecord[]>([]);
  const [query, setQuery] = useState("");
  const [template, select] = useState<ProjectRecord>();
  const [templateEnd, shift] = useState("");
  const [waiting, pending] = useState(false);
  const [referenceId, setReferenceId] = useState("");
  const [customGroup, setGroup] = useState<boolean>();
  const [canCreateGroup, setCanCreateGroup] = useState(false);
  const group = canCreateGroup && (customGroup ?? people.length > 0);
  useEffect(() => {
    if (project || !available("groups")) return;
    const controller = new AbortController();
    void groupCreationAllowed(controller.signal)
      .then((result) => {
        if (!controller.signal.aborted) setCanCreateGroup(result.allowed);
      })
      .catch(() => undefined);
    return () => controller.abort();
  }, [project]);
  const [chat, setChat] = useState(available("chat"));
  const [mail, setMail] = useState(false);
  const [notify, setNotify] = useState(false);
  const [busy, setBusy] = useState(false);
  const [created, setCreated] = useState<ProjectRecord>();
  const [error, setError] = useState("");
  useEffect(() => {
    if (project) return;
    let active = true;
    void projectApi
      .listGoals({ state: "archived", limit: 200 })
      .then((result) => {
        if (active) setHistory(result.goals);
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [project]);

  const changed =
    !initial ||
    title.trim() !== initial.title ||
    summary.trim() !== (initial.summary ?? "") ||
    objective !== (initial.plan?.objective ?? "") ||
    criteria !== (initial.plan?.criteria ?? "") ||
    deadline !== original;
  const stale = initial?.version !== project?.version;
  // An empty form of a new project has nothing to lose.
  const written = [title, summary, objective, criteria, deadline, referenceId].some((value) => value.trim());
  const unsaved = initial ? changed : written || !!template || people.length > 0;

  function cancel() {
    if (busy) return;
    if (unsaved) setDiscard(true);
    else close();
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || waiting || !changed || stale || !title.trim() || created) return;
    setBusy(true);
    setError("");
    try {
      const layout = !project && template?.plan ? templateFor(template.plan, templateEnd) : project?.plan;
      const details = {
        title: title.trim(),
        summary: summary.trim(),
        ...((objective || criteria || layout) && {
          plan: { milestones: [], dependencies: [], ...layout, objective, criteria },
        }),
        ...(deadline && deadline !== original && { deadlineAt: reminderInstant(deadline) }),
      };
      if (project) {
        const result = await projectApi.updateGoal({
          ...details,
          ...(original && !deadline && { deadlineAt: null }),
          projectId: project.id,
          expectedVersion: project.version,
        });
        await identity.refresh();
        saved(result);
        return;
      }
      const participants = people.map((person) => ({ userId: person.id, role: "contributor" as const }));
      const result = await projectApi.createGoal({
        ...details,
        participants: group ? [] : participants,
        bindings: projectBindings(workspaceId, { referenceId }),
      });
      // Each optional app owns its side effects. Never retry creation when only setup failed.
      const failures: string[] = [];
      if (group) {
        try {
          await createProjectGroup(result, { ...groupDefaults(result), mail, chat, notify }, participants);
        } catch (reason) {
          failures.push(errorText(reason));
        }
      }
      void identity.refresh();
      if (failures.length) {
        setCreated(result);
        setError(failures.join(" · "));
      } else saved(result);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  function keepEditing() {
    // The question took the form's place, so a structure still on its way is chosen again.
    pending(false);
    setDiscard(false);
  }
  if (discard)
    return (
      <Dialog title={t("projects.head.discardTitle")} className="prj-dialog" onClose={keepEditing}>
        <div className="dialog-actions">
          <button ref={focusOnMount} type="button" className="text-button" onClick={keepEditing}>
            {t("projects.head.keepEditing")}
          </button>
          <button type="button" className="primary" onClick={close}>
            {t("projects.head.discard")}
          </button>
        </div>
      </Dialog>
    );
  const done = created ? () => saved(created) : cancel;
  return (
    <Dialog
      title={t(project ? "projects.edit" : "projects.create")}
      className="prj-dialog"
      hasUnsavedChanges={people.length > 0 || !!referenceId}
      onClose={() => {
        if (!busy) done();
      }}
    >
      {created ? (
        <>
          <p>{t("projects.form.setup")}</p>
          <p role="alert">{error}</p>
          <button type="button" className="primary" onClick={done}>
            {t("projects.form.open")}
          </button>
        </>
      ) : (
        <form autoComplete="off" onSubmit={(event) => void submit(event)}>
          <label>
            {t("projects.name")}
            <input
              disabled={busy}
              ref={focusOnMount}
              required
              dir="auto"
              value={title}
              onChange={(event) => setTitle(limitedInput(event, 240))}
            />
          </label>
          {!project && (
            <ProjectTemplate selected={template} select={select} end={templateEnd} shift={shift} pending={pending} />
          )}
          <label>
            {t("projects.summary")}
            <textarea
              disabled={busy}
              rows={3}
              dir="auto"
              value={summary}
              onChange={(event) => setSummary(limitedInput(event, 4000))}
            />
          </label>
          <label>
            {t("projects.plan.objective")}
            <input
              disabled={busy}
              dir="auto"
              maxLength={1000}
              value={objective}
              onChange={(event) => setObjective(event.target.value)}
            />
          </label>
          <label>
            {t("projects.plan.criteria")}
            <textarea
              disabled={busy}
              dir="auto"
              rows={2}
              maxLength={4000}
              value={criteria}
              onChange={(event) => setCriteria(event.target.value)}
            />
          </label>
          <label>
            {t("projects.plan.deadline")}
            <LocalDateField
              disabled={busy}
              type="datetime-local"
              value={deadline}
              onChange={(event) => setDeadline(event.target.value)}
            />
          </label>
          {!project && (
            <>
              {history.length > 0 && (
                <details>
                  <summary>{t("projects.form.reference")}</summary>
                  <input
                    type="search"
                    value={query}
                    placeholder={t("projects.search")}
                    aria-label={t("projects.search")}
                    onChange={(event) => setQuery(event.target.value)}
                  />
                  <div className="prj-references">
                    {history
                      .filter((row) => row.title.toLowerCase().includes(query.trim().toLowerCase()))
                      .map((row) => (
                        <button
                          key={row.id}
                          className="text-button"
                          type="button"
                          aria-pressed={referenceId === row.id}
                          onClick={() => setReferenceId(referenceId === row.id ? "" : row.id)}
                        >
                          <UserText>{row.title}</UserText>
                        </button>
                      ))}
                  </div>
                  {referenceId && <ProjectReferencePlan key={referenceId} referenceId={referenceId} />}
                </details>
              )}
              {ownerId && (
                <div className="prj-actions prj-owner">
                  <span>{t("projects.team.owner")}</span>
                  <PersonChip id={ownerId} name={owner?.name ?? t("projects.plan.me")} picture={owner?.picture} />
                </div>
              )}
              <PeoplePicker
                floating
                inputId="project-member-search"
                kinds={["person"]}
                label={t("projects.team.title")}
                placeholder={t("projects.team.add")}
                disabled={busy}
                exclude={[...(ownerId ? [ownerId] : []), ...people.map((item) => item.id)]}
                onPick={(person) => {
                  if (person.guest) return setError(t("projects.team.guest"));
                  if (person.id === ownerId) return;
                  setPeople((items) => (items.some((item) => item.id === person.id) ? items : [...items, person]));
                  setError("");
                }}
              />
              {people.length > 0 && (
                <div className="prj-actions">
                  {people.map((person) => (
                    <span key={person.id} className="prj-actions">
                      <PersonChip id={person.id} name={person.name} picture={person.picture} />
                      <button
                        type="button"
                        className="text-button"
                        aria-label={t("projects.form.remove", { name: person.name })}
                        onClick={() => setPeople((items) => items.filter((item) => item.id !== person.id))}
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
              )}
              {calendar && session && !turnedOff(calendar, session.servicesOff) && (
                <p className="prj-muted">{t("projects.form.calendar")}</p>
              )}
              {canCreateGroup && (
                <label className="prj-check">
                  <Checkbox checked={group} disabled={busy} onChange={(event) => setGroup(event.target.checked)} />
                  {t("projects.form.group")}
                </label>
              )}
              {group && (
                <div className="prj-group-options">
                  <p className="prj-muted">{t("projects.collab.teamHint")}</p>
                  {available("chat") && (
                    <label className="prj-check">
                      <Checkbox checked={chat} disabled={busy} onChange={(event) => setChat(event.target.checked)} />
                      {t("projects.team.chat")}
                    </label>
                  )}
                  <label className="prj-check">
                    <Checkbox checked={mail} disabled={busy} onChange={(event) => setMail(event.target.checked)} />
                    {t("projects.team.mail")}
                  </label>
                  {mail && (
                    <label className="prj-check">
                      <Checkbox
                        checked={notify}
                        disabled={busy}
                        onChange={(event) => setNotify(event.target.checked)}
                      />
                      {t("projects.team.notify")}
                    </label>
                  )}
                </div>
              )}
            </>
          )}
          {stale && (
            <p className="error" role="alert">
              {t("projects.head.changed")}
            </p>
          )}
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          <div className="dialog-actions">
            <button type="button" className="text-button" disabled={busy} onClick={cancel}>
              {t("workspace.cancel")}
            </button>
            <button
              type="submit"
              className="primary"
              {...pendingButton(busy, waiting || !title.trim() || stale || !changed)}
            >
              {t(project ? "projects.save" : "projects.submit")}
            </button>
          </div>
        </form>
      )}
    </Dialog>
  );
}
