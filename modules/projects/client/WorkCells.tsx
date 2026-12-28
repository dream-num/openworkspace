import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { Check, ChevronDown, ExternalLink } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { conversationRoute } from "@open-workspace/core/navigation";
import type { WorkField, WorkOption } from "@open-workspace/core/projects";
import { useState } from "react";
import { available } from "./project-groups";
import type { ProjectItem } from "./project-sources";
import { useApprovalRows } from "./ProjectApprovals";
import type { Work } from "./use-work";

export function ValueInput({
  field,
  value,
  change,
  options,
  name,
}: {
  field?: WorkField;
  value: string[];
  change(value: string[]): void;
  options?: WorkOption[];
  name: string;
}) {
  const t = useT();
  const [first = "", last = ""] = value;
  const single = (raw: string) => change(raw ? [raw] : []);
  const kind = field?.kind;
  if (kind === "checkbox")
    return (
      <Checkbox aria-label={name} checked={first === "1"} onChange={(e) => single(e.target.checked ? "1" : "0")} />
    );
  if (options) {
    if (kind === "people" || kind === "multiple" || kind === "file") {
      return (
        <div className="pw-multi">
          {!options.length && <small>{t("projects.work.noOptions")}</small>}
          {options.map((option) => (
            <label key={option.id} className="pw-inline">
              <Checkbox
                checked={value.includes(option.id)}
                onChange={(e) =>
                  change(e.target.checked ? [...value, option.id] : value.filter((id) => id !== option.id))
                }
              />
              <span className="pw-dot" data-tone={option.color} />
              {option.name}
            </label>
          ))}
        </div>
      );
    }
    return (
      <SelectControl className="ow-ui-select" value={first} aria-label={name} onChange={(e) => single(e.target.value)}>
        <option value="">{t("projects.work.none")}</option>
        {options.map((option) => (
          <option key={option.id} value={option.id}>
            {option.name}
          </option>
        ))}
      </SelectControl>
    );
  }
  if (kind === "range")
    return (
      <div className="pw-inline">
        <LocalDateField type="date" aria-label={name} value={first} onChange={(e) => change([e.target.value, last])} />
        <LocalDateField
          type="date"
          aria-label={t("projects.work.end")}
          value={last}
          onChange={(e) => change([first, e.target.value])}
        />
      </div>
    );
  if (kind === "date")
    return <LocalDateField type="date" aria-label={name} value={first} onChange={(e) => single(e.target.value)} />;
  if (kind === "longText")
    return (
      <textarea aria-label={name} rows={4} maxLength={4000} value={first} onChange={(e) => single(e.target.value)} />
    );
  const numeric = kind === "number" || kind === "percent" || kind === "currency";
  return (
    <input
      type={numeric ? "number" : kind === "url" ? "url" : "text"}
      aria-label={name}
      value={first}
      step={numeric ? "any" : undefined}
      min={kind === "percent" ? 0 : undefined}
      max={kind === "percent" ? 100 : undefined}
      maxLength={4000}
      onChange={(e) => single(e.target.value)}
    />
  );
}

export function Value({ w, item, id }: { w: Work; item: ProjectItem; id: string }) {
  const { values, fields, options } = w.model;
  const raw = values(item, id);
  if (!raw.length) return <span className="pw-blank">—</span>;
  const field = fields.get(id);
  const choices = options.get(id);
  if (choices)
    return (
      <span className="pw-tags">
        {raw.map((value) => {
          const option = choices.find((option) => option.id === value);
          return (
            <span className="pw-tag" data-tone={option?.color} key={value}>
              <span className="pw-dot" />
              <bdi>{option?.name ?? w.label("none")}</bdi>
            </span>
          );
        })}
      </span>
    );
  if (field?.kind === "currency")
    return <bdi>{displayNumber(Number(raw[0]), { style: "currency", currency: field.currency ?? "USD" })}</bdi>;
  if (field?.kind === "percent")
    return (
      <span className="pw-inline">
        <progress value={Number(raw[0])} max={100} />
        {displayNumber(Number(raw[0]) / 100, { style: "percent", maximumFractionDigits: 2 })}
      </span>
    );
  if (field?.kind === "number") return <bdi>{displayNumber(Number(raw[0]), { maximumFractionDigits: 10 })}</bdi>;
  return <bdi>{raw.join(" – ")}</bdi>;
}

export function Cell({ w, item, id, card = false }: { w: Work; item: ProjectItem; id: string; card?: boolean }) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<string[]>([]);
  const { model, label, goal } = w;
  const field = model.fields.get(id);
  const name = model.names.get(id)!;
  const raw = model.values(item, id);
  const canAssign =
    id === "owner" &&
    goal.scheduleId &&
    item.projectList === goal.scheduleId &&
    item.editable &&
    item.status === "open";
  const editable = item.kind === "task" && w.canEdit && (!!field || id === "stage" || id === "priority" || canAssign);
  const trigger =
    id === "owner" && (item.assigneeId || item.assignee) ? (
      <PersonChip id={item.assigneeId} name={item.assignee} size={22} />
    ) : (
      <Value w={w} item={item} id={id} />
    );
  if (canAssign && w.canEdit)
    return (
      <div className="pw-inline pw-owner">
        {trigger}
        <Popover
          open={open}
          onOpenChange={setOpen}
          triggerLabel={name + " · " + item.title}
          trigger={<ChevronDown size={16} />}
        >
          <div className="pw-popup pw-values psect-dialog">
            {[...model.people].map(([person, title]) => (
              <button
                type="button"
                key={person}
                disabled={w.busy}
                onClick={async () => {
                  if (await w.edit(item, { projectAssignee: person })) setOpen(false);
                }}
              >
                {title}
                {item.assigneeId === person && <Check size={16} />}
              </button>
            ))}
          </div>
        </Popover>
      </div>
    );
  if (!editable) return trigger;
  const options = model.options.get(id)?.filter((option) => id !== "owner" || model.people.has(option.id));
  const quick = options && !(field && ["multiple", "file", "people"].includes(field.kind));
  async function save(values: string[]) {
    if (await w.change([item.id], id, values)) setOpen(false);
  }
  return (
    <Popover
      open={open}
      onOpenChange={(show) => {
        setOpen(show);
        setDraft(raw);
      }}
      align="start"
      triggerClassName="pw-cell"
      triggerLabel={name + " · " + item.title}
      trigger={
        <>
          {card && !model.options.has(id) && <span className="pw-caption">{name}</span>}
          {trigger}
          {!card && <ChevronDown size={14} />}
        </>
      }
    >
      <div className="pw-popup psect-dialog">
        <strong>{name}</strong>
        {quick ? (
          <div className="pw-values">
            {!field?.required && id !== "owner" && (
              <button type="button" disabled={w.busy} onClick={() => void save([])}>
                {label("none")}
              </button>
            )}
            {options.map((option) => (
              <button type="button" key={option.id} disabled={w.busy} onClick={() => void save([option.id])}>
                <span className="pw-dot" data-tone={option.color} />
                {option.name}
                {raw.includes(option.id) && <Check size={16} />}
              </button>
            ))}
          </div>
        ) : (
          <>
            <ValueInput field={field} value={draft} change={setDraft} options={options} name={name} />
            <div className="pw-inline">
              {field?.kind === "url" && raw[0] && (
                <a href={raw[0]} target="_blank" rel="noopener noreferrer">
                  <ExternalLink size={16} />
                  {label("visit")}
                </a>
              )}
              {!field?.required && (
                <button type="button" onClick={() => void save([])} disabled={w.busy}>
                  {label("clear")}
                </button>
              )}
              <button
                type="button"
                className="psect-primary"
                disabled={w.busy || (field?.required && !draft.length)}
                onClick={() => void save(draft)}
              >
                {label("save")}
              </button>
            </div>
          </>
        )}
        {w.error && <small role="alert">{w.error}</small>}
      </div>
    </Popover>
  );
}

export function TaskProperties({ w, item }: { w: Work; item: ProjectItem }) {
  const t = useT();
  const locale = useLocale();
  const { label, model } = w;
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(item.title);
  const [date, setDate] = useState(item.dueDate ?? "");
  const writable = item.editable && w.canEdit && item.status === "open";
  return (
    <div className="pw-details">
      {editing ? (
        <>
          <input value={title} aria-label={label("title")} onChange={(event) => setTitle(event.target.value)} />
          <label className="pw-inline">
            {label("due")}
            <LocalDateField type="date" value={date} onChange={(event) => setDate(event.target.value)} />
          </label>
          <div className="pw-inline">
            <button type="button" onClick={() => setEditing(false)}>
              {label("cancel")}
            </button>
            <button
              type="button"
              className="psect-primary"
              disabled={!title.trim() || w.busy}
              onClick={async () => {
                if (await w.edit(item, { title, ...(date !== (item.dueDate ?? "") && { due: date || null }) }))
                  setEditing(false);
              }}
            >
              {label("save")}
            </button>
          </div>
        </>
      ) : (
        <div className="pw-inline">
          {item.status === "pending" && item.assigneeId === w.me && w.canEdit && (
            <>
              <button type="button" disabled={w.busy} onClick={() => void w.respond(item, true)}>
                {t("workspace.attention.defaultText.confirm")}
              </button>
              <button type="button" disabled={w.busy} onClick={() => void w.respond(item, false)}>
                {t("workspace.decline")}
              </button>
            </>
          )}
          {item.editable && w.canEdit && ["open", "done"].includes(item.status ?? "") && (
            <button type="button" disabled={w.busy} onClick={() => void w.complete(item)}>
              {label(item.status === "done" ? "reopen" : "complete")}
            </button>
          )}
          {writable && (
            <button type="button" onClick={() => setEditing(true)}>
              {label("edit")}
            </button>
          )}
        </div>
      )}
      <TaskRoom w={w} item={item} />
      {[
        "owner",
        "due",
        "priority",
        "stage",
        ...(model.blocked.has(item.id) ? ["blocked"] : []),
        ...model.fields.keys(),
      ].map((id) => (
        <div key={id} className="pw-prop">
          <span>{model.names.get(id)}</span>
          {id === "due" && item.start !== undefined ? (
            <span>
              {item.end !== undefined &&
                displayDate(item.start, locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}
              {item.end !== undefined && item.dueDate && " · "}
              {item.dueDate && t("projects.plan.due", { date: item.dueDate })}
            </span>
          ) : (
            <Cell w={w} item={item} id={id} />
          )}
        </div>
      ))}
      {w.error && <small role="alert">{w.error}</small>}
    </div>
  );
}

function TaskRoom({ w, item }: { w: Work; item: ProjectItem }) {
  const { goal } = w;
  const t = useT();
  const schedule = goal.bindings.find(
    (b) => b.resource.type === "todos.item" && b.resource.id === item.id,
  )?.taskSchedule;
  const source = schedule?.source?.type === "chat.conversation" ? schedule.source : undefined;
  const room = source?.id ?? schedule?.space;
  if (!room || !available("chat")) return null;
  const message = source?.anchor?.kind === "message" ? source.anchor : undefined;
  return (
    <div className="pw-prop">
      <span>{t("projects.workspace.openSourceLink")}</span>
      <a className="pw-origin" href={"#" + conversationRoute(room, message?.thread, message?.id)}>
        {t("projects.panel.kind.conversation")}
        <ExternalLink size={14} aria-hidden />
      </a>
    </div>
  );
}

export function TaskContext({ w, item }: { w: Work; item: ProjectItem }) {
  const { goal } = w;
  const t = useT();
  const [approvals] = useApprovalRows(goal);
  const attachments = new Set(
    w.work.fields.flatMap((field) => (field.kind === "file" ? w.model.values(item, field.id) : [])),
  );
  const pinned = goal.bindings.filter(
    (b) => b.resource.type === "drive.file" && (b.pinnedRevision || attachments.has(b.resource.id)) && b.title,
  );
  const requests =
    approvals?.flatMap((row) =>
      row.request && ["pending", "returned"].includes(row.request.status) ? [row.request] : [],
    ) ?? [];
  return (
    <>
      {!!pinned.length && (
        <details className="pw-related">
          <summary>
            {t("projects.files")} · {displayNumber(pinned.length)}
          </summary>
          {pinned.map((b) => (
            <a
              key={b.id}
              href={"#/projects/p/" + encodeURIComponent(goal.id) + "?material=" + encodeURIComponent(b.id)}
            >
              <bdi>{b.title}</bdi> ·{" "}
              {b.pinnedRevision
                ? t("projects.version") + " " + (b.pinnedNativeRevision ?? b.pinnedRevision)
                : t("projects.latest")}
            </a>
          ))}
        </details>
      )}
      {!!requests.length && (
        <details className="pw-related">
          <summary>
            {t("projects.summary.approvals")} · {displayNumber(requests.length)}
          </summary>
          {requests.map((request) => {
            const step = request.status === "pending" && request.steps.find((row) => row.status === "active");
            return (
              <div key={request.id}>
                <a href={"#/approvals/" + encodeURIComponent(request.id)}>
                  <bdi>{request.title}</bdi> · {t(`projects.approval.state.${request.status}`)}
                </a>
                <div className="pw-inline pw-wrap">
                  {step ? (
                    step.assignedUsers.map((user) => (
                      <PersonChip key={user.userId} id={user.userId} name={user.name} size={20} />
                    ))
                  ) : (
                    <PersonChip id={request.requesterId} name={request.requesterName} size={20} />
                  )}
                </div>
              </div>
            );
          })}
        </details>
      )}
    </>
  );
}
