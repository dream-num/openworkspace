import { useSession } from "@open-workspace/client-core/account";
import type { MeetingRequest, MeetingSchedulerProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { calendarApi } from "./api";
import { nextAppointment } from "./availability";
import { EventDialog } from "./EventDialog";
import type { Draft } from "./EventDialog";
import { useEventServices } from "./EventFields";
import "./calendar.css";
import "./booking.css";

const time = createTimeService();

async function prepare(request: MeetingRequest, me: string, zone: string) {
  const [available, members, project] = await Promise.all([
    calendarApi.calendars(),
    request.members?.(),
    request.projectId
      ? callCapability<ProjectRecord>(PROJECT_CAPABILITIES.goalGet, { projectId: request.projectId })
      : undefined,
  ]);
  // Never silently redirect a project invitation to a personal calendar.
  if (project?.state === "archived") return "calendar.booking.projectArchived" as const;
  if (project?.state === "cancelled") return "calendar.booking.projectCancelled" as const;
  if (project && !project.canEdit) return "calendar.booking.projectReadOnly" as const;
  const calendars = available.filter((item) => !project || item.id === project.scheduleId);
  const destination = calendars.find(
    (item) => (item.access === "write" || item.access === "manage") && (project || item.primary),
  );
  if (!destination) return "calendar.booking.cannotSchedule" as const;
  const stakeholders = project && new Map(project.participants.map((p) => [p.userId, p.name || p.email || p.userId]));
  if (project && !stakeholders?.has(project.ownerId)) stakeholders?.set(project.ownerId, project.ownerId);
  stakeholders?.delete(me);
  const draft: Draft = {
    ...nextAppointment(request.date ?? time.today(zone), zone),
    addMeeting: true,
    findTime: true,
    calendar: destination.id,
    title: (project?.title ?? request.title)?.slice(0, 200),
    attendees: request.guests,
  };
  return {
    calendars,
    draft,
    members,
    people: stakeholders && [...stakeholders].map(([id, name]) => ({ id, name })),
    deadline: project?.deadlineAt && time.toLocal(project.deadlineAt, zone).slice(0, 10),
  };
}

/** A host opens just the editor. Calendar still owns scheduling, recurrence and invitation delivery. */
export default function MeetingScheduler({ request, onClose, onSaved }: MeetingSchedulerProps) {
  const t = useT();
  const session = useSession();
  const me = session?.principal?.user.id ?? "";
  const callsOff = session?.servicesOff?.includes("rtc");
  const [zone] = useState(displayTimeZone);
  const [attempt, setAttempt] = useState(0);
  const services = useEventServices(true);
  const [result, setResult] = useState<Awaited<ReturnType<typeof prepare>>>();
  const [problem, setProblem] = useState<string>();
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setProblem(undefined);
        void prepare(request, me, zone).then(
          (answer) => {
            if (live) setResult(answer);
          },
          (reason) => {
            if (live) setProblem(errorText(reason));
          },
        );
        return () => {
          live = false;
        };
      }),
    [request, me, zone, attempt],
  );
  const unavailable = services.ready && !services.canAddMeet && !callsOff;
  if (problem || unavailable || typeof result === "string")
    return (
      <Dialog
        open
        onOpenChange={(open) => {
          if (!open) onClose();
        }}
        title={t("calendar.booking.schedule")}
        closeLabel={t("calendar.close")}
        actions={problem && <Button onClick={() => setAttempt((n) => n + 1)}>{t("calendar.booking.reload")}</Button>}
      >
        <p role="alert">{problem || t(typeof result === "string" ? result : "calendar.booking.cannotSchedule")}</p>
      </Dialog>
    );
  if (!result || !services.ready) return <LoadingBar placement="dialog" />;
  return (
    <EventDialog
      {...result}
      draft={{ ...result.draft, addMeeting: !callsOff }}
      booking
      services={services}
      me={me}
      zone={zone}
      onClose={onClose}
      onSaved={(message, id, date) => {
        if (date) request.onScheduled?.(date);
        onSaved(
          message,
          id && date
            ? {
                label: t("calendar.project.open"),
                open() {
                  location.hash = "#/calendar/day/" + date + "?event=" + encodeURIComponent(id);
                },
              }
            : undefined,
        );
      }}
    />
  );
}
