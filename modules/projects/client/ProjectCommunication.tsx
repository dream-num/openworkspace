import { translateParts, useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { formatWhen } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { isProjectCommunication } from "@open-workspace/client-core/project-communication";
import {
  ChevronDown,
  ChevronRight,
  EllipsisVertical,
  ExternalLink,
  Link,
  Mail,
  MessagesSquare,
  MessageSquareText,
  Video,
} from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { anchorQuoteOf } from "@open-workspace/core/anchors";
import { projectCommunicationHref } from "@open-workspace/core/projects";
import type { GoalBinding, ProjectRecord } from "@open-workspace/core/projects";
import { useState } from "react";
import { projectRetention } from "./project-sources";
import type { ProjectRow } from "./project-sources";
import { TaskDiscussion } from "./TaskDiscussion";
import "./project-communication.css";

const icons = { message: MessagesSquare, comment: MessageSquareText, mailPart: Mail };

function SourceMenu({ title, busy, unlink }: { title: string; busy: boolean; unlink(): void }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <Popover
      trigger={<EllipsisVertical size={18} />}
      triggerLabel={t("projects.communication.actions", { title })}
      triggerClassName="pcom-menu"
      open={open}
      onOpenChange={setOpen}
    >
      <div className="prj-menu">
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setOpen(false);
            unlink();
          }}
        >
          {t("projects.panel.unlinkItem", { title })}
        </button>
      </div>
    </Popover>
  );
}

export function ProjectCommunication({
  goal,
  rows,
  busy,
  link,
  unlink,
  reload,
}: {
  reload(): void;
  goal: ProjectRecord;
  rows?: ProjectRow[];
  busy: boolean;
  unlink?: (binding: GoalBinding) => void;
  link?: (kind: "conversation" | "meeting") => void;
}) {
  const t = useT();
  const locale = useLocale();
  const [opened, setOpened] = useState<string>();
  const [expanded, setExpanded] = useState(false);
  const held = projectRetention(goal)?.held;
  const excerpts = goal.bindings
    .filter((binding) => binding.communication)
    .sort((a, b) => b.addedAt.localeCompare(a.addedAt));
  const people = new Map(goal.participants.map((person) => [person.userId, person]));
  return (
    <div className="pcom">
      <section>
        {!!goal.threads?.length && (
          <section className="pc-list">
            <h3>
              {t("projects.updates.comment")} <span>{displayNumber(goal.threads.length)}</span>
            </h3>
            {goal.threads.map((ref) => {
              const task = goal.bindings.find((b) => b.resource.type === "todos.item" && b.resource.id === ref.taskId);
              return (
                task && (
                  <details
                    className="pc-thread"
                    key={task.id}
                    open={opened === task.id}
                    onToggle={(event) => {
                      if (event.currentTarget.open) setOpened(task.id);
                      else setOpened((value) => (value === task.id ? undefined : value));
                    }}
                  >
                    <summary>
                      <MessagesSquare size={16} />
                      {task.title}
                    </summary>
                    {opened === task.id && <TaskDiscussion compact goal={goal} taskId={ref.taskId} reload={reload} />}
                  </details>
                )
              );
            })}
          </section>
        )}
        <section>
          <h3>
            {t("projects.communication.excerpts")} <span>{displayNumber(excerpts.length)}</span>
          </h3>
          {unlink && held && excerpts.length > 0 && <p>{t("projects.head.protected")}</p>}
          {!excerpts.length && <p>{t("projects.panel.empty.communication")}</p>}
          <ul className="pcom-list">
            {excerpts.map((binding) => {
              const source = binding.communication!;
              if (!isProjectCommunication(source.anchor)) return null;
              const title = t(`projects.communication.kind.${source.anchor.kind}`);
              const Icon = icons[source.anchor.kind];
              const href = projectCommunicationHref(source);
              const person = people.get(binding.addedBy);
              return (
                <li key={binding.id}>
                  <span className="po-icon">
                    <Icon size={18} />
                  </span>
                  <div className="pcom-excerpt">
                    <div className="pcom-meta">
                      <strong>{title}</strong>
                      <span>
                        {translateParts("projects.communication.addedBy", {
                          name: (
                            <PersonChip
                              key={binding.addedBy}
                              id={binding.addedBy}
                              name={person?.name ?? person?.email}
                              size={20}
                              defer
                            />
                          ),
                        })}
                      </span>
                      <time dateTime={binding.addedAt}>{formatWhen(Date.parse(binding.addedAt), locale)}</time>
                    </div>
                    <blockquote dir="auto">{anchorQuoteOf(source.anchor)?.exact}</blockquote>
                  </div>
                  {href ? (
                    <a className="pcom-open" href={href}>
                      {t("projects.communication.open")}
                      <ExternalLink size={16} aria-hidden />
                    </a>
                  ) : (
                    <span>{t("projects.panel.unavailable")}</span>
                  )}
                  {unlink && !held && <SourceMenu title={title} busy={busy} unlink={() => unlink(binding)} />}
                </li>
              );
            })}
          </ul>
        </section>
      </section>
      {rows && (
        <section className="pcom-rooms">
          <h3>
            {t("projects.communication.rooms")} <span>{displayNumber(rows.length)}</span>
            <button
              type="button"
              className="pcom-toggle"
              aria-label={t("projects.communication.rooms")}
              aria-expanded={expanded}
              onClick={() => setExpanded(!expanded)}
            >
              <ChevronDown size={18} aria-hidden />
            </button>
          </h3>
          {!rows.length && <p>{t("projects.communication.noRooms")}</p>}
          <ul className="pcom-list">
            {rows.map(({ binding, item, kind }) => {
              const Icon = kind === "meeting" ? Video : MessagesSquare;
              const label = t(`projects.panel.kind.${kind}`);
              return (
                <li key={binding.id}>
                  <Icon size={20} />
                  {item ? (
                    <>
                      <div>
                        <bdi>{item.title || label}</bdi>
                        {item.start !== undefined && <small>{formatWhen(item.start, locale)}</small>}
                      </div>
                      <a className="pcom-open" href={item.href}>
                        {t(
                          kind === "meeting" ? "projects.communication.viewMeeting" : "projects.communication.openChat",
                        )}
                        <ChevronRight size={16} aria-hidden />
                      </a>
                    </>
                  ) : (
                    <span>{t("projects.panel.unavailable")}</span>
                  )}
                  {unlink && <SourceMenu title={item?.title || label} busy={busy} unlink={() => unlink(binding)} />}
                </li>
              );
            })}
          </ul>
          {link && (
            <div className="pcom-link">
              {(["conversation", "meeting"] as const).map((kind) => (
                <button key={kind} type="button" disabled={busy} onClick={() => link(kind)}>
                  <Link size={16} aria-hidden />
                  {t(`projects.panel.add.${kind}`)}
                </button>
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
