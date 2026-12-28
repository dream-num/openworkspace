import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import type { ResourceCardBodyProps } from "@open-workspace/client-core/resource-card-slot";
import { Button } from "@open-workspace/client-core/ui/Button";
import { CalendarDays, CircleCheckBig } from "@open-workspace/client-core/ui/icons";
import { MeetingAttachment } from "./MeetingAttachment";

// A task link uses the same reader-specific resolution as an event. File history does not apply to tasks.
export function TaskCard({ card, href, onOpen }: ResourceCardBodyProps) {
  const t = useT();
  if (card.state !== "ok") return null;
  return (
    <div className="ow-rc-actions">
      <Button variant="outlined" icon={CircleCheckBig} href={href} onClick={onOpen}>
        {t("calendar.todoDesk.open")}
      </Button>
    </div>
  );
}

export function ScheduleCard({ card, href, onOpen }: ResourceCardBodyProps) {
  const t = useT();
  const locale = useFormatLocale();
  if (card.state !== "ok") return null;
  const details = card.details;
  const at = details?.firstAt;
  const meetingId = details?.meetingId;
  return (
    <>
      {typeof at === "number" && Number.isFinite(at) && (
        <time className="ow-rc-activity" dateTime={new Date(at).toISOString()}>
          {details?.allDay
            ? new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(at)
            : displayDate(at, locale, { dateStyle: "medium", timeStyle: "short" })}
        </time>
      )}
      <div className="ow-rc-actions">
        <Button variant="outlined" icon={CalendarDays} href={href} onClick={onOpen}>
          {t("calendar.card.open")}
        </Button>
        {typeof meetingId === "string" && <MeetingAttachment id={meetingId} compact />}
      </div>
    </>
  );
}
