import { appById } from "@open-workspace/client-core/apps";
import type { ApprovalFormProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { displayDateTime, formatWhen } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { Check, ExternalLink, Link as LinkIcon, Plus, RefreshCw, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import {
  APPROVAL_REQUEST_RESOURCE,
  approvalFormFieldsOf,
  toSharedFormDefinition,
} from "@open-workspace/core/approvals";
import type {
  ApprovalAttachment,
  ApprovalHubItem,
  ApprovalRequestDetail,
  ApprovalTemplateView,
} from "@open-workspace/core/approvals";
import type { FileVersionEntry, FileVersionsAndApprovals } from "@open-workspace/core/drive-approvals";
import { evaluateFormPath } from "@open-workspace/core/forms";
import type { FormAnswers } from "@open-workspace/core/forms";
import type { GoalBinding, ProjectRecord } from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { Suspense, useEffect, useId, useRef, useState } from "react";
import { nativePin } from "./material-source";
import { projectApi } from "./project-api";
import { projectRetention } from "./project-sources";
import "./project-sections.css";
import "./project-approvals.css";

interface Props {
  goal: ProjectRecord;
  canEdit: boolean;
  reload(): void;
}
type Row = { binding: GoalBinding; request?: ApprovalRequestDetail };
type Supplement = Parameters<NonNullable<ApprovalFormProps["supplement"]>>[0];
type Material = { binding: GoalBinding; name?: string; version?: FileVersionEntry };
const requestLink = (id: string) => "#/approvals/" + encodeURIComponent(id);
const readRequest = (id: string, signal?: AbortSignal) =>
  callCapability<ApprovalRequestDetail>("approvals.request.get", { id }, { signal });
const isApproval = (binding: GoalBinding) => binding.resource.type === APPROVAL_REQUEST_RESOURCE;
const isFile = (binding: GoalBinding) => binding.resource.type === FILE_RESOURCE || binding.resource.type === "file";

// Drive save numbers, Drive content timestamps and Office revisions belong to three different sequences.
export function matchingDriveVersion(binding: GoalBinding, versions: FileVersionEntry[]): FileVersionEntry | undefined {
  const native = nativePin(binding);
  const nativeSource = binding.pinnedNativeRevision !== undefined || binding.pinnedRevision?.startsWith("collab:");
  return versions.find((version) => {
    if (version.fileId !== binding.resource.id) return false;
    if (nativeSource)
      return native !== undefined && Number(/\bcollab:(\d+)\b/.exec(version.note ?? "")?.[1]) === native;
    return !!binding.pinnedRevision && String(version.contentRevision) === binding.pinnedRevision;
  });
}

async function linkedFiles(bindings: GoalBinding[], signal?: AbortSignal): Promise<Material[]> {
  const results: Material[] = [];
  const ids = new Set(bindings.filter(isFile).map((binding) => binding.resource.id));
  for (const id of ids) {
    if (signal?.aborted) break;
    const data = await callCapability<FileVersionsAndApprovals>("drive.file.versions", { id }, { signal }).catch(
      () => undefined,
    );
    for (const binding of bindings.filter((entry) => isFile(entry) && entry.resource.id === id)) {
      if (!data || data.fileId !== id) results.push({ binding });
      else results.push({ binding, name: data.fileName, version: matchingDriveVersion(binding, data.versions) });
    }
  }
  return results;
}

function EarlierRequest({
  requests,
  schema,
  values,
  onChange,
  disabled,
}: Supplement & { requests: ApprovalRequestDetail[] }) {
  const t = useT();
  const [requestId, setRequestId] = useState("");
  const [fieldId, setFieldId] = useState("");
  const readable = requests.filter((request) => request.status === "approved");
  if (!readable.length) return null;
  const { reachableQuestionIds } = evaluateFormPath(toSharedFormDefinition(schema), values as FormAnswers);
  const fields = approvalFormFieldsOf(schema).filter(
    (field) =>
      !field.readOnly &&
      reachableQuestionIds.has(field.id) &&
      ["paragraph", "short_text", "short_answer"].includes(field.type) &&
      !values[field.id],
  );
  const selected = readable.find((request) => request.id === requestId);
  const field = fields.find((entry) => entry.id === fieldId);
  if (!fields.length) return null;
  return (
    <div className="ap-field">
      <span>{t("projects.approval.earlier")}</span>
      <SelectControl
        aria-label={t("projects.approval.earlier")}
        disabled={disabled}
        value={selected?.id ?? ""}
        onChange={(event) => setRequestId(event.target.value)}
      >
        <option value="">{t("projects.approval.pickEarlier")}</option>
        {readable.map((request) => (
          <option key={request.id} value={request.id}>
            {request.title}
          </option>
        ))}
      </SelectControl>
      {selected && (
        <>
          <SelectControl
            aria-label={t("projects.approval.target")}
            disabled={disabled}
            value={field?.id ?? ""}
            onChange={(event) => setFieldId(event.target.value)}
          >
            <option value="">{t("projects.approval.target")}</option>
            {fields.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.label}
              </option>
            ))}
          </SelectControl>
          <button
            type="button"
            disabled={disabled || !field}
            onClick={() => {
              if (field) onChange({ ...values, [field.id]: requestLink(selected.id) });
              setRequestId("");
              setFieldId("");
            }}
          >
            {t("projects.approval.insert")}
          </button>
          <small className="ap-muted">{t("projects.approval.private")}</small>
        </>
      )}
    </div>
  );
}

function StartRequest({
  goal,
  templates,
  requests,
  close,
  done,
}: {
  goal: ProjectRecord;
  templates: ApprovalTemplateView[];
  requests: ApprovalRequestDetail[];
  close(): void;
  done(): void;
}) {
  const t = useT();
  const Form = appById("approvals")?.approvalForm;
  // Keep the versions shown when the dialog opened. Submission rechecks them against live access and pins.
  const [bindings] = useState(goal.bindings);
  const [materials, setMaterials] = useState<Material[]>();
  const [checked, setChecked] = useState<string[]>([]);
  useEffect(() => {
    const controller = new AbortController();
    void linkedFiles(bindings, controller.signal).then((items) => {
      if (!controller.signal.aborted) setMaterials(items);
    });
    return () => controller.abort();
  }, [bindings]);
  async function submit(input: Parameters<ApprovalFormProps["onSubmit"]>[0]) {
    const attachments: ApprovalAttachment[] = [];
    if (checked.length) {
      const current = await projectApi.getGoal(goal.id);
      const sources = await linkedFiles(current.bindings.filter((binding) => checked.includes(binding.id)));
      for (const id of checked) {
        const selected = materials?.find((item) => item.binding.id === id);
        const live = sources.find((item) => item.binding.id === id);
        if (
          !live?.version ||
          !selected?.version ||
          live.binding.resource.id !== selected.binding.resource.id ||
          live.version.id !== selected.version.id ||
          live.name !== selected.name ||
          live.version.versionNumber !== selected.version.versionNumber
        ) {
          throw new Error(t("projects.approval.changed"));
        }
        attachments.push({
          fileId: live.binding.resource.id,
          name: live.name,
          versionNumber: live.version.versionNumber,
        });
      }
    }
    // The form stores only an internal link. No copy of the earlier request or its title goes to this audience.
    for (const request of requests) {
      if (request.status !== "approved" || !Object.values(input.formValues).includes(requestLink(request.id))) continue;
      if ((await readRequest(request.id)).status !== "approved") throw new Error(t("projects.approval.changed"));
    }
    await projectApi.startApproval({ projectId: goal.id, ...input, attachments });
    done();
  }
  if (!Form) return <p role="alert">{t("projects.approval.unavailable")}</p>;
  return (
    <Suspense fallback={<LoadingBar placement="dialog" label={t("projects.panel.loading")} />}>
      <Form
        templates={templates}
        initialTitle={goal.title}
        onClose={close}
        onSubmit={submit}
        testIds={{
          dialog: "goal-start-approval-modal",
          template: "goal-approval-template-select",
          submit: "goal-approval-submit-btn",
        }}
        supplement={(fields) => (
          <>
            <EarlierRequest {...fields} requests={requests} />
            {!materials ? (
              <LoadingBar label={t("projects.panel.loading")} />
            ) : (
              materials.length > 0 && (
                <div className="ap-field">
                  <span>{t("projects.approval.materials")}</span>
                  {materials.map(({ binding, name, version }) => {
                    const approved = version?.approvals.some(
                      (stamp) => stamp.status === "approved" && stamp.versionNumber === version.versionNumber,
                    );
                    return (
                      <label key={binding.id} className="ap-check">
                        <Checkbox
                          disabled={fields.disabled || !version}
                          checked={checked.includes(binding.id)}
                          onChange={() =>
                            setChecked((ids) =>
                              ids.includes(binding.id) ? ids.filter((id) => id !== binding.id) : [...ids, binding.id],
                            )
                          }
                        />
                        <span>
                          {name ?? t("projects.panel.unavailable")}
                          {name && (
                            <small className="ap-muted">
                              {" "}
                              ·{" "}
                              {version
                                ? t(approved ? "projects.approval.stamped" : "projects.approval.version", {
                                    version: version.versionNumber,
                                  })
                                : t("projects.approval.unmapped")}
                            </small>
                          )}
                        </span>
                      </label>
                    );
                  })}
                  <small className="ap-muted">{t("projects.approval.filesHelp")}</small>
                </div>
              )
            )}
          </>
        )}
      />
    </Suspense>
  );
}

function LinkRequest({ goal, close, done }: { goal: ProjectRecord; close(): void; done(): void }) {
  const t = useT();
  const locale = useLocale();
  const heading = useId();
  const [items, setItems] = useState<ApprovalHubItem[]>();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const linked = new Set(goal.bindings.filter(isApproval).map((binding) => binding.resource.id));
    void callCapability<{ items: ApprovalHubItem[] }>(
      "approvals.hub.list",
      { view: "all", kind: "template", limit: 200 },
      { signal },
    ).then(
      (result) => {
        if (!signal.aborted) setItems(result.items.filter((item) => item.kind === "template" && !linked.has(item.id)));
      },
      (reason) => {
        if (!signal.aborted) setError(errorText(reason));
      },
    );
    return () => controller.abort();
  }, [goal.bindings]);
  async function link(id: string) {
    setBusy(true);
    setError("");
    try {
      await projectApi.bindResource({
        projectId: goal.id,
        resource: { type: APPROVAL_REQUEST_RESOURCE, workspace: goal.workspaceId, id },
        bindingRole: "approval",
      });
      done();
    } catch (reason) {
      setError(errorText(reason));
      setBusy(false);
    }
  }
  const found = items?.filter((item) =>
    item.title.toLocaleLowerCase(locale).includes(query.trim().toLocaleLowerCase(locale)),
  );
  const chosen = found?.find((item) => item.id === selected);
  return (
    <Modal
      labelledBy={heading}
      focus={search}
      className="psect-dialog prq-link"
      onClose={() => {
        if (!busy) close();
      }}
    >
      <div className="psect-header">
        <h2 id={heading}>{t("projects.approval.link")}</h2>
        <button type="button" disabled={busy} aria-label={t("projects.panel.close")} onClick={close}>
          <X size={18} aria-hidden />
        </button>
      </div>
      <p>{t("projects.panel.permission")}</p>
      <input
        ref={search}
        type="search"
        disabled={busy}
        placeholder={t("projects.panel.search")}
        aria-label={t("projects.panel.search")}
        value={query}
        onChange={(event) => {
          setSelected("");
          setQuery(event.target.value);
        }}
      />
      {error && <p role="alert">{error}</p>}
      <div className="psect-picker">
        {!found ? (
          !error && <LoadingBar label={t("projects.panel.loading")} />
        ) : !found.length ? (
          <p>{t("projects.panel.noResults")}</p>
        ) : (
          found.map((item) => (
            <div className="psect-row" key={item.id}>
              <button
                type="button"
                disabled={busy}
                aria-pressed={selected === item.id}
                onClick={() => setSelected(selected === item.id ? "" : item.id)}
              >
                <span className="prq-check">{selected === item.id && <Check size={16} aria-hidden />}</span>
                <span>{item.title}</span>
                <small>
                  {t(`projects.approval.state.${item.status}`)} · {displayDateTime(item.updatedAt, locale)}
                </small>
              </button>
              <PersonChip id={item.requester.id} name={item.requester.name} size={20} defer />
            </div>
          ))
        )}
      </div>
      <div className="prq-actions">
        <button type="button" disabled={busy} onClick={close}>
          {t("projects.workspace.cancel")}
        </button>
        <button
          type="button"
          className="psect-primary"
          disabled={busy || !chosen}
          onClick={() => {
            if (chosen) void link(chosen.id);
          }}
        >
          {t("projects.approval.linkConfirm")}
        </button>
      </div>
    </Modal>
  );
}

export function ProjectApprovals(props: Props) {
  return <ApprovalList key={props.goal.id} {...props} />;
}

export function useApprovalRows(goal: ProjectRecord) {
  const [rows, setRows] = useState<Row[]>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    async function load() {
      const next: Row[] = [];
      const linked = goal.bindings.filter(isApproval);
      // Retain the list while revalidating on focus, dropping any revoked bindings immediately.
      const ids = new Set(linked.map((binding) => binding.id));
      setRows((current) => current?.filter((row) => ids.has(row.binding.id)));
      for (let index = 0; index < linked.length && !signal.aborted; index += 4) {
        const batch = await Promise.all(
          linked.slice(index, index + 4).map(async (binding) => {
            const request = await readRequest(binding.resource.id, signal).catch(() => undefined);
            return { binding, request };
          }),
        );
        next.push(...batch);
      }
      if (!signal.aborted) setRows(next.sort((a, b) => (b.request?.updatedAt ?? 0) - (a.request?.updatedAt ?? 0)));
    }
    void load();
    const refresh = () => setAttempt((value) => value + 1);
    window.addEventListener("focus", refresh);
    return () => {
      controller.abort();
      window.removeEventListener("focus", refresh);
    };
  }, [goal.bindings, attempt]);
  return [rows, () => setAttempt((value) => value + 1)] as const;
}

type Filter = "all" | "mine" | "others" | "closed";

function bucket(request: ApprovalRequestDetail) {
  if (request.status !== "pending" && request.status !== "returned") return "closed";
  return request.canDecide || request.canReturn || request.canResubmit ? "mine" : "others";
}

function ApprovalStatus({ status }: { status: ApprovalRequestDetail["status"] }) {
  const t = useT();
  return (
    <span className="prq-status" data-status={status}>
      {t(`projects.approval.state.${status}`)}
    </span>
  );
}

// Limit the preview to visible, plain answers. Rich answers stay in the full approval form.
function RequestSummary({ request }: { request: ApprovalRequestDetail }) {
  const { formSchema, formValues } = request;
  if (!formSchema) return null;
  const { reachableQuestionIds } = evaluateFormPath(toSharedFormDefinition(formSchema), formValues as FormAnswers);
  const answers = approvalFormFieldsOf(formSchema).flatMap((field) => {
    if (!reachableQuestionIds.has(field.id)) return [];
    const value = formValues[field.id];
    if (field.type === "number" && typeof value === "number") {
      return [{ field, text: displayNumber(value, { maximumFractionDigits: 20 }) }];
    }
    if (typeof value !== "string" || !value.trim() || value.startsWith("#/")) return [];
    if (!["paragraph", "short_text", "short_answer"].includes(field.type)) return [];
    return [{ field, text: value }];
  });
  if (!answers.length) return null;
  return (
    <dl className="prq-answers">
      {answers.slice(0, 3).map(({ field, text }) => (
        <div key={field.id}>
          <dt>{field.label}</dt>
          <dd dir="auto">{text}</dd>
        </div>
      ))}
    </dl>
  );
}

function RequestPreview({
  request,
  close,
  held,
  unlink,
}: {
  request: ApprovalRequestDetail;
  close(): void;
  held?: boolean;
  unlink?: () => Promise<void>;
}) {
  const t = useT();
  const locale = useLocale();
  const heading = useId();
  const keep = useRef<HTMLButtonElement>(null);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  // Cancelled and returned requests can retain the original route without an active reviewer.
  const steps =
    request.status === "pending"
      ? request.steps
      : request.steps.filter((step) => step.status !== "active" && step.status !== "waiting");
  const action = t(bucket(request) === "mine" ? "projects.approval.process" : "projects.approval.view");
  async function remove() {
    if (busy || !unlink) return;
    setBusy(true);
    try {
      await unlink();
    } catch (error) {
      setFailure(errorText(error));
      setBusy(false);
    }
  }
  if (confirm && unlink)
    return (
      <Modal
        key="confirm"
        className="psect-dialog prq-confirm"
        labelledBy={heading}
        focus={keep}
        onClose={() => {
          if (!busy) setConfirm(false);
        }}
      >
        <h2 id={heading}>{t("projects.approval.unlinkConfirm", { title: request.title })}</h2>
        <p>{t("projects.approval.unlinkNote")}</p>
        {failure && <p role="alert">{failure}</p>}
        <div className="prq-actions">
          <button type="button" ref={keep} disabled={busy} onClick={() => setConfirm(false)}>
            {t("projects.approval.keep")}
          </button>
          <button type="button" className="psect-primary" disabled={busy} onClick={() => void remove()}>
            {t("projects.approval.unlinkNow")}
          </button>
        </div>
      </Modal>
    );
  return (
    <Modal className="psect-dialog prq-preview" labelledBy={heading} onClose={close}>
      <div className="psect-header">
        <ApprovalStatus status={request.status} />
        <button type="button" aria-label={t("projects.panel.close")} onClick={close}>
          <X size={20} />
        </button>
      </div>
      <h2 id={heading}>{request.title}</h2>
      <div className="prq-meta">
        {t("projects.approval.requester")}
        <PersonChip id={request.requesterId} name={request.requesterName} size={24} />
        <time>{displayDateTime(request.createdAt, locale)}</time>
      </div>
      <RequestSummary request={request} />
      {!!steps.length && <h3>{t("projects.approval.steps")}</h3>}
      {!!steps.length && (
        <ol className="prq-steps">
          {steps.map((step) => (
            <li key={step.id} data-step={step.status}>
              <div>
                <strong>{step.label}</strong>
                <span>{t(`projects.approval.step.${step.status}`)}</span>
              </div>
              {!!step.assignedUsers.length && (
                <div className="prq-meta">
                  {step.assignedUsers.map((user) => (
                    <PersonChip key={user.userId} id={user.userId} name={user.name} size={20} />
                  ))}
                </div>
              )}
              {step.decisions.map((decision, index) => (
                <div key={index} className="prq-decision">
                  {step.assignedUsers.length !== 1 || step.assignedUsers[0].userId !== decision.userId ? (
                    <PersonChip id={decision.userId} name={decision.userName} size={20} />
                  ) : null}
                  {step.assignedUsers.length > 1 && <span>{t(`projects.approval.step.${decision.decision}`)}</span>}
                  <time>{displayDateTime(decision.decidedAt, locale)}</time>
                  {decision.comment && <p dir="auto">{decision.comment}</p>}
                </div>
              ))}
            </li>
          ))}
        </ol>
      )}
      <div className="prq-actions">
        {held && <small>{t("projects.head.protected")}</small>}
        {unlink && !held && (
          <button
            type="button"
            className="prq-unlink"
            onClick={() => {
              setFailure("");
              setConfirm(true);
            }}
          >
            {t("projects.panel.unlink")}
          </button>
        )}
        <a
          href={requestLink(request.id)}
          target="_blank"
          rel="noopener noreferrer"
          title={t("projects.panel.newTab", { name: action })}
        >
          {action}
          <ExternalLink size={16} aria-hidden />
        </a>
      </div>
    </Modal>
  );
}

function ApprovalList({ goal, canEdit, reload }: Props) {
  const t = useT();
  const locale = useLocale();
  const [dialog, setDialog] = useState<"link" | "start">();
  const [templates, setTemplates] = useState<ApprovalTemplateView[]>();
  const [rows, refresh] = useApprovalRows(goal);
  const [filter, setFilter] = useState<Filter>("all");
  const [inspecting, setInspecting] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const editable = canEdit && goal.state === "active";
  function done() {
    setDialog(undefined);
    setTemplates(undefined);
    setFilter("all");
    setFailure("");
    reload();
  }
  async function start() {
    if (busy) return;
    setBusy(true);
    setFailure("");
    try {
      const result = await callCapability<{ templates: ApprovalTemplateView[] }>("approvals.template.list", {
        status: "published",
      });
      setTemplates(result.templates);
      setDialog("start");
    } catch (error) {
      setFailure(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  const selected = rows?.find((row) => row.binding.id === inspecting);
  const filters: Filter[] = ["all", "mine", "others", "closed"];
  const counts = { all: rows?.length ?? 0, mine: 0, others: 0, closed: 0 };
  for (const row of rows ?? []) if (row.request) counts[bucket(row.request)]++;
  const visible = rows?.filter((row) => filter === "all" || (row.request && bucket(row.request) === filter));

  return (
    <section className="psect prq" aria-label={t("projects.approval.title")} aria-busy={busy}>
      <div className="psect-header">
        <fieldset className="ow-group prq-filters" aria-label={t("projects.approval.title")}>
          {filters.map((value) => (
            <button key={value} type="button" aria-pressed={filter === value} onClick={() => setFilter(value)}>
              {t(`projects.approval.filter.${value}`)}
              {rows && <span>{displayNumber(counts[value])}</span>}
            </button>
          ))}
        </fieldset>
        <div className="psect-tools">
          <a
            href="#/approvals"
            target="_blank"
            rel="noopener noreferrer"
            title={t("projects.panel.newTab", { name: t("projects.approval.center") })}
          >
            {t("projects.approval.center")}
            <ExternalLink size={16} aria-hidden />
          </a>
          <button
            type="button"
            disabled={busy}
            aria-label={t("projects.panel.refresh")}
            title={t("projects.panel.refresh")}
            onClick={refresh}
          >
            <RefreshCw size={16} aria-hidden />
          </button>
          {editable && (
            <>
              <button type="button" disabled={busy} onClick={() => setDialog("link")}>
                <LinkIcon size={16} aria-hidden />
                {t("projects.approval.link")}
              </button>
              <button
                type="button"
                className="psect-primary"
                disabled={!appById("approvals")?.approvalForm}
                aria-disabled={busy || undefined}
                data-testid="goal-start-approval-btn"
                onClick={() => void start()}
              >
                <Plus size={16} aria-hidden />
                {t("projects.approval.start")}
              </button>
            </>
          )}
        </div>
      </div>
      {failure && <p role="alert">{failure}</p>}
      {!visible ? (
        <LoadingBar label={t("projects.panel.loading")} />
      ) : !visible.length ? (
        <p>
          <output>{t(rows?.length ? "projects.approval.none" : "projects.approval.empty")}</output>
        </p>
      ) : (
        <>
          <div className="prq-columns">
            <span>{t("projects.approval.request")}</span>
            <span>{t("projects.approval.requester")}</span>
            <span>{t("projects.approval.stage")}</span>
            <span>{t("projects.approval.updated")}</span>
            <span>{t("projects.approval.status")}</span>
          </div>
          <ul className="psect-list">
            {visible.map(({ binding, request }) => {
              if (!request)
                return (
                  <li className="psect-row" key={binding.id}>
                    {t("projects.panel.unavailable")}
                  </li>
                );
              const active = request.status === "pending" && request.steps.find((step) => step.status === "active");
              return (
                <li key={binding.id} className="prq-item" data-testid={"goal-oa-approval-" + request.id}>
                  <div className="prq-name">
                    <button type="button" onClick={() => setInspecting(binding.id)} aria-haspopup="dialog">
                      <bdi>{request.title}</bdi>
                    </button>
                    {request.templateName && <small>{request.templateName}</small>}
                  </div>
                  <div className="prq-requester">
                    <span>{t("projects.approval.requester")}</span>
                    <PersonChip id={request.requesterId} name={request.requesterName} size={24} />
                  </div>
                  <div className="prq-stage" data-empty={!active && request.status !== "returned"}>
                    {active ? (
                      <>
                        <span>{active.label}</span>
                        {active.assignedUsers.map((user) => (
                          <PersonChip key={user.userId} id={user.userId} name={user.name} size={20} />
                        ))}
                      </>
                    ) : request.status === "returned" ? (
                      t("projects.approval.edit")
                    ) : (
                      "—"
                    )}
                  </div>
                  <time title={displayDateTime(request.updatedAt, locale)}>
                    {formatWhen(request.updatedAt, locale)}
                  </time>
                  <ApprovalStatus status={request.status} />
                </li>
              );
            })}
          </ul>
        </>
      )}
      {selected?.request && (
        <RequestPreview
          held={editable && projectRetention(goal)?.held}
          request={selected.request}
          close={() => setInspecting(undefined)}
          unlink={
            editable
              ? async () => {
                  await projectApi.unbindResource(goal.id, selected.binding.resource, selected.binding.id);
                  setInspecting(undefined);
                  reload();
                }
              : undefined
          }
        />
      )}
      {editable && dialog === "link" && <LinkRequest goal={goal} close={() => setDialog(undefined)} done={done} />}
      {editable && dialog === "start" && templates && (
        <StartRequest
          goal={goal}
          templates={templates}
          requests={rows?.flatMap((row) => (row.request ? [row.request] : [])) ?? []}
          close={() => setDialog(undefined)}
          done={done}
        />
      )}
    </section>
  );
}
