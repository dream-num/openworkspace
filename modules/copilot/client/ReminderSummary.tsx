import { translateParts, useT } from "@open-workspace/client-core/i18n";
import { displayFormats } from "@open-workspace/client-core/localization";
import { UserText } from "@open-workspace/client-core/text";
import { Badge } from "@open-workspace/client-core/ui/Badge";
import type { BadgeTone } from "@open-workspace/client-core/ui/Badge";
import { CalendarDays } from "@open-workspace/client-core/ui/icons";
import type { ProjectAlert } from "@open-workspace/copilot-contracts";
import { focusOf } from "./next-steps";
import type { ReminderItem } from "./reminder-items";
import { suggestedTime } from "./ReviewMaterials";

const dates = {
  behind: "target",
  unplanned: "due",
  deadline: "due",
  approaching: "due",
  overdue: "due",
  conflict: "starts",
  overlap: "overlap",
  missed: "milestone",
  today: "milestone",
  milestone: "milestone",
} as const satisfies Record<ProjectAlert["kind"], string>;

function tone(kind?: ProjectAlert["kind"]): BadgeTone {
  if (kind === "overdue" || kind === "deadline" || kind === "missed") return "error";
  if (kind === "conflict" || kind === "overlap" || kind === "behind" || kind === "today") return "warning";
  return "primary";
}

function RiskSubject({ risk }: { risk: ProjectAlert }) {
  const subject = <UserText key="subject">{risk.title}</UserText>;
  if (risk.overlapWith)
    return translateParts("copilot.reminder.context.clash", {
      task: subject,
      other: (
        <strong key="other">
          <UserText>{risk.overlapWith.title}</UserText>
        </strong>
      ),
    });
  if (risk.prerequisite)
    return translateParts("copilot.reminder.context.before", {
      after: subject,
      before: (
        <strong key="before">
          <UserText>{risk.prerequisite.title}</UserText>
        </strong>
      ),
    });
  if (risk.openTask)
    return translateParts("copilot.reminder.context.open", {
      milestone: subject,
      task: (
        <strong key="task">
          <UserText>{risk.openTask.title}</UserText>
        </strong>
      ),
    });
  return subject;
}

/** One verified reason, one date. Keep names as literal text even when they contain markup. */
export function ReminderSummary({ row, heading, pending }: { row: ReminderItem; heading: string; pending: boolean }) {
  const t = useT();
  const { source, slot, preparation } = row;
  const risk = slot || pending ? undefined : source.project?.items[0];
  const status = pending
    ? "pending"
    : slot
      ? "slot"
      : preparation
        ? "meeting"
        : source.minutes || source.meetingRecap
          ? "recap"
          : risk?.kind;
  const focus = slot?.title ?? risk?.title ?? preparation?.points[0]?.text ?? focusOf(source);
  const date =
    risk && (displayFormats()?.plainDate(risk.date, { year: "numeric", month: "short", day: "numeric" }) ?? risk.date);
  return (
    <>
      <div className="cp-reminder-heading">
        <strong>
          <UserText>{heading}</UserText>
        </strong>
        {status && <Badge tone={tone(risk?.kind)}>{t(`copilot.reminder.status.${status}`)}</Badge>}
      </div>
      {focus && (focus !== heading || risk?.openTask || risk?.prerequisite || risk?.overlapWith) && (
        <div className="cp-reminder-subject">{risk ? <RiskSubject risk={risk} /> : <UserText>{focus}</UserText>}</div>
      )}
      {(slot?.block || risk) && (
        <div className="cp-reminder-date">
          <CalendarDays size={16} aria-hidden />
          <span>
            {slot?.block ? (
              <time dateTime={slot.block.startAt}>{suggestedTime(slot.block)}</time>
            ) : (
              risk &&
              translateParts(`copilot.reminder.context.${dates[risk.kind]}`, {
                date: (
                  <time key="date" dateTime={risk.date}>
                    {date}
                  </time>
                ),
              })
            )}
          </span>
        </div>
      )}
    </>
  );
}
