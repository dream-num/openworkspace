import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Modal } from "@open-workspace/client-core/shell";
import { Check, ChevronDown, ExternalLink } from "@open-workspace/client-core/ui/icons";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { ProjectItem, ProjectRow } from "./project-sources";

type LinkSection = "related" | "reference" | "automation";
export type LinkAction = { unlink: ProjectRow } | { copy: ProjectItem; name: string };

export function SourceLink({ href, title, children }: { href: string; title: string; children: ReactNode }) {
  const t = useT();
  return (
    <a
      className="pl-external"
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      title={t("projects.panel.newTab", { name: title })}
    >
      {children}
      <ExternalLink size={16} aria-hidden />
    </a>
  );
}

function Owner({ item }: { item: ProjectItem }) {
  return item.owner && <PersonChip id={item.owner.id} name={item.owner.name} size={24} defer />;
}

function Status({ item }: { item: ProjectItem }) {
  const t = useT();
  return (
    item.status && (
      <span className="pl-status" data-state={item.status}>
        {t(`projects.panel.status.${item.status}`)}
      </span>
    )
  );
}

function Timing({ item }: { item: ProjectItem }) {
  const t = useT();
  const locale = useLocale();
  if (item.kind === "flow") {
    const run = item.lastRun;
    if (!run) return <span>{t("projects.links.never")}</span>;
    return (
      <span data-run={run.state}>
        {t(`projects.panel.run.${run.state}`)}
        <small>{displayDate(run.at, locale, { dateStyle: "medium", timeStyle: "short" })}</small>
      </span>
    );
  }
  const date = item.kind === "reference" ? item.project?.archivedAt : item.project?.deadlineAt;
  return <span>{date ? displayDate(date, locale, { dateStyle: "medium" }) : "—"}</span>;
}

export function LinkOptions({
  items,
  selected,
  busy,
  change,
}: {
  items: ProjectItem[];
  selected: string;
  busy: boolean;
  change(id: string): void;
}) {
  return items.map((item) => (
    <div className="pl-option" key={item.id}>
      <button
        type="button"
        onClick={() => change(selected === item.id ? "" : item.id)}
        disabled={busy}
        aria-pressed={selected === item.id}
      >
        <span className="pl-radio">{selected === item.id && <Check size={16} aria-hidden />}</span>
        <span>
          <bdi>{item.title}</bdi>
          {item.project?.summary && <small>{item.project.summary}</small>}
        </span>
        <Status item={item} />
      </button>
      <Owner item={item} />
    </div>
  ));
}

export function LinkConfirmation({
  action,
  busy,
  error,
  close,
  confirm,
}: {
  action: LinkAction;
  busy: boolean;
  error: ReactNode;
  close(): void;
  confirm(name: string): void;
}) {
  const t = useT();
  const heading = useId();
  const cancel = useRef<HTMLButtonElement>(null);
  const [name, setName] = useState("name" in action ? action.name : "");
  const row = "unlink" in action ? action.unlink : undefined;
  return (
    <Modal
      className="psect-dialog pl-confirm"
      labelledBy={heading}
      focus={cancel}
      onClose={() => {
        if (!busy) close();
      }}
    >
      <h2 id={heading}>
        {row
          ? t("projects.links.unlink", { name: row.item?.title || t(`projects.panel.kind.${row.kind}`) })
          : t("projects.links.copyTitle")}
      </h2>
      {"copy" in action ? (
        <>
          <p>{t("projects.links.copyFrom", { name: action.copy.title })}</p>
          <div className="psect-stack">
            <label>
              {t("projects.links.copyName")}
              <input value={name} disabled={busy} onChange={(event) => setName(event.target.value)} />
            </label>
          </div>
          <p>{t("projects.links.flowDraft")}</p>
        </>
      ) : (
        <p>{t(action.unlink.kind === "flow" ? "projects.links.unlinkFlow" : "projects.links.unlinkProject")}</p>
      )}
      {error}
      <div className="pl-actions">
        <button ref={cancel} type="button" disabled={busy} onClick={close}>
          {t(row ? "projects.links.keep" : "projects.workspace.cancel")}
        </button>
        <button
          type="button"
          className="psect-primary"
          {...pendingButton(busy, !row && !name.trim())}
          onClick={() => confirm(name.trim())}
        >
          {t(row ? "projects.links.remove" : "projects.panel.copyFlow")}
        </button>
      </div>
    </Modal>
  );
}

function FlowDetails({ item }: { item: ProjectItem }) {
  const t = useT();
  return (
    <div className="pl-facts">
      {item.status === "disabled" ? (
        <span>{t("projects.links.off")}</span>
      ) : (
        item.draftRevision !== undefined &&
        item.activeRevision !== undefined && (
          <span>
            {t(item.draftRevision === item.activeRevision ? "projects.links.current" : "projects.links.changed")}
          </span>
        )
      )}
      {item.lastRun?.id && (
        <SourceLink href={"#/flows/r/" + encodeURIComponent(item.lastRun.id)} title={t("projects.links.openRun")}>
          {t("projects.links.openRun")}
        </SourceLink>
      )}
    </div>
  );
}

function ProjectDetails({ project }: { project: ProjectRecord }) {
  const t = useT();
  const archiveNote = project.archiveSnapshot?.note;
  return (
    <>
      {project.summary && <p dir="auto">{project.summary}</p>}
      {typeof archiveNote === "string" && archiveNote && (
        <p>{t("projects.panel.archiveNote", { note: archiveNote })}</p>
      )}
      <div className="pl-facts">
        {t("projects.links.team")}
        {project.participants.map((person) => (
          <PersonChip key={person.userId} id={person.userId} name={person.name ?? person.email} size={24} defer />
        ))}
      </div>
    </>
  );
}

export function ProjectLinks({
  rows,
  section,
  busy,
  remove,
  checklist,
}: {
  rows: ProjectRow[];
  section: LinkSection;
  busy: boolean;
  remove?: (row: ProjectRow) => void;
  checklist(project: ProjectRecord): ReactNode;
}) {
  const t = useT();
  const history = section === "reference";
  const workflows = section === "automation";
  const [expanded, setExpanded] = useState<string | null>();
  const active = expanded === undefined && history && rows.length === 1 ? rows[0].binding.id : expanded;
  const timing = t(
    workflows ? "projects.links.lastRun" : history ? "projects.links.archiveDate" : "projects.links.deadline",
  );
  const unlink = (row: ProjectRow) =>
    remove && (
      <button
        className="pl-unlink"
        type="button"
        disabled={busy}
        aria-label={t("projects.panel.unlinkItem", { title: row.item?.title || t(`projects.panel.kind.${row.kind}`) })}
        onClick={() => remove(row)}
      >
        {t("projects.panel.unlink")}
      </button>
    );
  return (
    <div className="pl-links">
      <p>
        {t(
          workflows
            ? "projects.links.flowHint"
            : history
              ? "projects.links.referenceHint"
              : "projects.links.relatedHint",
        )}
      </p>
      <div className="pl-grid pl-head">
        <span>{t(workflows ? "projects.links.flow" : "projects.links.project")}</span>
        <span>{t("projects.links.owner")}</span>
        <span>{timing}</span>
        <span>{t("projects.links.state")}</span>
      </div>
      <ul className="psect-list">
        {rows.map((row) => {
          const { item, binding } = row;
          const open = active === binding.id;
          if (!item)
            return (
              <li key={binding.id} className="psect-row">
                <span>{t("projects.panel.unavailable")}</span>
                {unlink(row)}
              </li>
            );
          return (
            <li key={binding.id} className="pl-entry" data-open={open}>
              <div className="pl-grid">
                <button
                  type="button"
                  className="pl-name"
                  aria-expanded={open}
                  onClick={() => setExpanded(open ? null : binding.id)}
                >
                  <ChevronDown size={18} aria-hidden />
                  <bdi>{item.title}</bdi>
                </button>
                <div className="pl-owner">
                  <span>{t("projects.links.owner")}</span>
                  <Owner item={item} />
                </div>
                <div className="pl-time">
                  <span>{timing}</span>
                  <Timing item={item} />
                </div>
                <Status item={item} />
              </div>
              {open && (
                <div className="pl-expanded">
                  {workflows ? (
                    <FlowDetails item={item} />
                  ) : (
                    !history && item.project && <ProjectDetails project={item.project} />
                  )}
                  <div className="pl-sources">
                    <SourceLink href={item.href} title={item.title}>
                      {t(workflows ? "projects.links.openFlow" : "projects.links.openProject")}
                    </SourceLink>
                    {unlink(row)}
                  </div>
                  {history &&
                    item.project &&
                    (item.project.state === "archived" ? (
                      checklist(item.project)
                    ) : (
                      <p>{t("projects.panel.unavailable")}</p>
                    ))}
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
