import { showAttentionSnackbar } from "@open-workspace/client-core/attention";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { displayFormats } from "@open-workspace/client-core/localization";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Card } from "@open-workspace/client-core/ui/Card";
import { Bell, CalendarDays, CircleCheck, FileText, ListChecks } from "@open-workspace/client-core/ui/icons";
import type { AgentConversation, AgentNotice, ProjectAlert, ProjectSlot } from "@open-workspace/copilot-contracts";
import { requestPage } from "@open-workspace/core/request";
import { CONTEXT_MAX_RESOURCES } from "@open-workspace/core/surface";
import { useState } from "react";
import { HighlightCard } from "./ChatHighlights";
import { Followup } from "./Followup";
import { MeetingPreview } from "./MeetingPreview";
import { NextSteps } from "./NextSteps";
import { MinutesReview, orderedProjects, ReviewMaterials, suggestedTime } from "./ReviewMaterials";

type Project = NonNullable<AgentNotice["projects"]>[number];
type ReviewProject = (projects: Project[]) => void;
const taskLink = (id: string) => "#/calendar/tasks/item/" + encodeURIComponent(id);

function ProjectRisk({ item }: { item: ProjectAlert }) {
  const t = useT();
  const line = (
    <UserText>
      {t(`copilot.projectAlert.${item.kind}`, {
        title: item.title,
        date: displayFormats()?.plainDate(item.date, { year: "numeric", month: "short", day: "numeric" }) ?? item.date,
      })}
    </UserText>
  );
  const next = item.overlapWith ?? item.prerequisite ?? item.openTask;
  return (
    <li>
      {item.taskId ? <a href={taskLink(item.taskId)}>{line}</a> : line}
      {item.count > 1 && <small> {t("copilot.projectAlert.more", { count: item.count - 1 })}</small>}
      {next && (
        <p>
          {t(
            item.overlapWith
              ? "copilot.projectAlert.otherBlock"
              : item.prerequisite
                ? "copilot.projectAlert.prerequisite"
                : "copilot.projectAlert.openTask",
          )}{" "}
          <a href={taskLink(next.id)}>
            <UserText>{next.title}</UserText>
          </a>
        </p>
      )}
    </li>
  );
}

export function ProjectAgenda({
  agenda,
  projects,
  refresh,
  onScheduled,
}: {
  agenda: ProjectSlot[];
  projects?: Project[];
  refresh(): Promise<void>;
  onScheduled?(): void;
}) {
  const t = useT();
  const [saving, setSaving] = useState(false);
  const [changed, setChanged] = useState(false);
  const zones = new Set(agenda.flatMap((row) => (row.block ? [row.block.timeZone] : [])));
  const [zone] = zones;
  async function schedule(slot: ProjectSlot) {
    if (saving || !slot.block) return;
    setSaving(true);
    setChanged(false);
    try {
      const view = await callCapability<AgentConversation>("copilot.agent.conversation.get");
      const current = view.notices
        .flatMap((entry) => entry.agenda ?? [])
        .find((row) => row.taskId === slot.taskId && row.projectId === slot.projectId);
      if (
        current?.version !== slot.version ||
        current.block?.startAt !== slot.block.startAt ||
        current.block.endAt !== slot.block.endAt
      ) {
        setChanged(true);
      } else {
        const { start, end, timeZone } = current.block;
        await callCapability("todos.item.schedule", {
          item: slot.taskId,
          expectedVersion: slot.version,
          start,
          end,
          timeZone,
          onlyIfFree: true,
        });
        onScheduled?.();
        showAttentionSnackbar({
          text: t("copilot.projectAlert.scheduled", { title: slot.title, time: suggestedTime(current.block) }),
        });
      }
    } catch {
      setChanged(true);
    } finally {
      await refresh().catch(() => setChanged(true));
      setSaving(false);
    }
  }
  function row(slot: ProjectSlot) {
    return (
      <div className="cp-project-slot" key={slot.taskId}>
        <div>
          <a href={taskLink(slot.taskId)}>
            <UserText>{slot.title}</UserText>
          </a>
          {projects && (
            <small>
              <UserText>{projects.find((project) => project.id === slot.projectId)?.title}</UserText>
            </small>
          )}
          <p>
            {slot.block
              ? suggestedTime(slot.block, zones.size > 1)
              : t(slot.blocked ? "copilot.projectAlert.blocked" : "copilot.projectAlert.noTime")}
          </p>
        </div>
        {slot.block && (
          <Button variant={projects ? "text" : "tonal"} disabled={saving} onClick={() => void schedule(slot)}>
            {t("copilot.projectAlert.schedule")}
          </Button>
        )}
      </div>
    );
  }
  const first = 2;
  return (
    <div className="cp-project-agenda">
      <div className="cp-project-heading">
        <strong>{t("copilot.projectAlert.agenda")}</strong>
        {zones.size === 1 && (
          <small className="cp-plan-note">
            <UserText>{zone}</UserText>
          </small>
        )}
      </div>
      <p className="cp-plan-note">{t("copilot.projectAlert.preview")}</p>
      {agenda.slice(0, first).map(row)}
      {agenda.length > first && (
        <details>
          <summary>{t("copilot.projectAlert.more", { count: agenda.length - first })}</summary>
          {agenda.slice(first).map(row)}
        </details>
      )}
      {changed && <p role="alert">{t("copilot.projectAlert.changed")}</p>}
    </div>
  );
}

/** Only server-resolved notices can offer workspace actions. */
export function NoticeCard({
  notice,
  refresh,
  review,
  reviews,
}: {
  notice: AgentNotice;
  refresh(): Promise<void>;
  review?: ReviewProject;
  reviews?: Project[];
}) {
  const t = useT();
  const ordered = orderedProjects(reviews ?? [], notice.agenda ?? []);
  const Icon =
    notice.highlight || notice.request
      ? Bell
      : notice.todo || notice.projects
        ? ListChecks
        : notice.report
          ? FileText
          : notice.minutes || notice.meetingRecap || notice.preparation
            ? CalendarDays
            : CircleCheck;
  return (
    <Card className="cp-notice-card">
      {!notice.followup && (
        <p className="cp-notice-title">
          <Icon size={20} aria-hidden />
          <UserText>{notice.title}</UserText>
        </p>
      )}
      {notice.todo && (
        <a href={`#/calendar/tasks/item/${encodeURIComponent(notice.todo.id)}`}>
          <UserText>{notice.todo.title}</UserText>
        </a>
      )}
      {notice.projects &&
        orderedProjects(notice.projects, notice.agenda ?? []).map((project, index) => (
          <section className="cp-project-risk" key={project.id}>
            <div className="cp-project-heading">
              <strong>
                <a href={`#/projects/p/${encodeURIComponent(project.id)}?section=progress`}>
                  <UserText>{project.title}</UserText>
                </a>
              </strong>
            </div>
            {project.routine && <p className="cp-plan-note">{t("copilot.next.routine", { task: project.routine })}</p>}
            {project.followUp && <p>{t("copilot.projectAlert.stillOpen")}</p>}
            <ul>
              {project.items.slice(0, 1).map((item) => (
                <ProjectRisk key={item.kind} item={item} />
              ))}
            </ul>
            {project.items.length > 1 && (
              <details>
                <summary>{t("copilot.projectAlert.more", { count: project.items.length - 1 })}</summary>
                <ul>
                  {project.items.slice(1).map((item) => (
                    <ProjectRisk key={item.kind} item={item} />
                  ))}
                </ul>
              </details>
            )}
            <NextSteps
              secondary={index > 0}
              source={{ id: notice.id, title: notice.title, project }}
              refresh={refresh}
              review={review ? () => review([project]) : undefined}
            />
          </section>
        ))}
      {notice.agenda && reviews && <ProjectAgenda agenda={notice.agenda} projects={reviews} refresh={refresh} />}
      {reviews && !reviews.some((project) => project.steps) && (
        <ReviewMaterials projects={ordered} agenda={notice.agenda ?? []} refresh={refresh} />
      )}
      {review && reviews && reviews.length > 1 && reviews.length <= CONTEXT_MAX_RESOURCES && (
        <Button variant="tonal" onClick={() => review(ordered)}>
          {t("copilot.projectAlert.compare")}
        </Button>
      )}
      {notice.report && (
        <a href={`#/file/${encodeURIComponent(notice.report.id)}`} target="_blank" rel="noopener noreferrer">
          <UserText>{notice.report.name}</UserText>
        </a>
      )}
      {notice.highlight && (
        <HighlightCard
          key={notice.highlightRevision}
          id={notice.id}
          items={notice.highlight}
          revision={notice.highlightRevision}
          outputs={notice.highlightOutputs}
          refresh={refresh}
        />
      )}
      {notice.followup && (
        <Followup
          key={`${notice.id}-${notice.followup.recipients.join(",")}`}
          notice={notice.id}
          mail={notice.followup}
        />
      )}
      {notice.preparation && <MeetingPreview preview={notice.preparation} />}
      {notice.minutes && <MinutesReview minutes={notice.minutes} />}
      {notice.meetingRecap && (
        <div className="cp-meeting-recap" data-testid="meeting-recap">
          {notice.meetingRecap.title && (
            <p className="cp-recap-title">
              <strong>
                <UserText>{notice.meetingRecap.title}</UserText>
              </strong>
            </p>
          )}
          {notice.meetingRecap.decisions.length > 0 && (
            <>
              <p className="cp-recap-heading">{t("copilot.private.recapDecisions")}</p>
              <ul>
                {notice.meetingRecap.decisions.map((decision, index) => (
                  <li key={index}>
                    <UserText>{decision}</UserText>
                  </li>
                ))}
              </ul>
            </>
          )}
          {notice.meetingRecap.actions.length > 0 && (
            <>
              <p className="cp-recap-heading">{t("copilot.private.recapActions")}</p>
              <ul>
                {notice.meetingRecap.actions.map((action, index) => (
                  <li key={action.todo ?? index}>
                    {action.todo ? (
                      <a href={`#/calendar/tasks/item/${encodeURIComponent(action.todo)}`}>
                        <UserText>{action.title}</UserText>
                      </a>
                    ) : (
                      <UserText>{action.title}</UserText>
                    )}
                    {action.dueDate && <small> · {action.dueDate}</small>}
                  </li>
                ))}
              </ul>
            </>
          )}
          {notice.meetingRecap.openQuestions && notice.meetingRecap.openQuestions.length > 0 && (
            <>
              <p className="cp-recap-heading">{t("copilot.private.recapQuestions")}</p>
              <ul>
                {notice.meetingRecap.openQuestions.map((question, index) => (
                  <li key={index}>
                    <UserText>{question}</UserText>
                  </li>
                ))}
              </ul>
            </>
          )}
          <Button variant="tonal" href={notice.meetingRecap.link}>
            {t("copilot.private.recapOpenMinutes")}
          </Button>
        </div>
      )}
      {(notice.minutes || notice.meetingRecap || notice.todo) && <NextSteps source={notice} refresh={refresh} />}
      {notice.request && (
        <Button variant="filled" href={requestPage(notice.request)}>
          {t("copilot.work.openRequest")}
        </Button>
      )}
    </Card>
  );
}
