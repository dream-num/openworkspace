import { appointmentMeetingType } from "@open-workspace/calendar-contracts/booking";
import { useSession } from "@open-workspace/client-core/account";
import { availabilityCard } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { Modal } from "@open-workspace/client-core/shell";
import { composing } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  AlignLeft,
  Building,
  CalendarDays,
  ChevronDown,
  Clock3,
  ListChecks,
  Users,
  Video,
  X,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { CALL_DEFAULTS } from "@open-workspace/core/call";
import type { PlainDate, TimeZoneId } from "@open-workspace/core/localization";
import { addDays } from "@open-workspace/intl/time";
import { Suspense, useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { FormEvent, PointerEvent as ReactPointerEvent } from "react";
import { calendarApi } from "./api";
import type { CalendarView, EventKind, TimeInput } from "./api";
import { clock, minuteOf } from "./availability";
import { createEventMeeting } from "./event-meeting";
import type { EventSlot } from "./EventAvailability";
import { EventAvailability } from "./EventAvailability";
import type { Draft } from "./EventDialog";
import {
  EventTimes,
  GuestList,
  InviteGroup,
  invalidMeeting,
  MeetingLimit,
  AttachmentField,
  EventSettings,
  eventTimeZones,
} from "./EventFields";
import type { EventServices, EventFiles, EventOptions } from "./EventFields";
import { datesText, dateText, wallClockText } from "./format";
import { anchoredPopoverPosition, quickCreateWidth, repeatChoices } from "./layout";
import type { AnchorRect } from "./layout";
import { AvailabilitySummary, useAvailability } from "./MeetingLanes";
import { todosApi } from "./todos";
import type { TodoList } from "./todos";

/*
 * Floating Google Calendar quick-create popover anchored next to the dragged time slot or multi-day selection
 * (docs/ui/calendar.md). Time grids also offer working location and appointment scheduling.
 */

function movedPosition(node: HTMLElement, left: number, top: number) {
  return {
    left: Math.max(0, Math.min(left, window.innerWidth - node.offsetWidth)),
    top: Math.max(0, Math.min(top, window.innerHeight - node.offsetHeight)),
    moved: true,
  };
}

export function QuickCreatePopover({
  people,
  services,
  draft,
  anchor,
  calendars,
  todoLists,
  tasksEnabled,
  todosOff,
  zone,
  onClose,
  onSaved,
  onTitleChange,
  onUndock,
  onMoreOptions,
  onWorkLocation,
  onAppointmentSchedule,
}: {
  draft: Draft;
  anchor: AnchorRect;
  people?: { id: string; name: string }[];
  services: EventServices;
  calendars: CalendarView[];
  todoLists: TodoList[];
  tasksEnabled: boolean;
  todosOff?: string;
  zone: TimeZoneId;
  onClose: () => void;
  onSaved: (message: string, created?: string) => void;
  onTitleChange: (title: string) => void;
  onUndock: (draft: Draft) => void;
  onMoreOptions: (draft: Draft) => void;
  onWorkLocation?: (date: PlainDate) => void;
  onAppointmentSchedule?: (date: PlainDate) => void;
}) {
  const t = useT();
  const locale = useFormatLocale();
  const session = useSession();
  const heading = useId();
  const popoverRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number; moved?: boolean }>();
  const drag = useRef<{ pointerId: number; x: number; y: number }>(undefined);

  const writable = calendars.filter((calendar) => calendar.access === "write" || calendar.access === "manage");
  const { canAddMeet } = services;

  const startMinutes = draft.minutes ?? 9 * 60;
  const endMinutes = draft.endMinutes ?? startMinutes + (draft.addMeeting ? CALL_DEFAULTS.scheduledMinutes : 60);

  const [mode, setMode] = useState<"event" | "task">("event");
  const taskUnavailable = mode === "task" && !tasksEnabled;
  useEffect(() => {
    if (taskUnavailable) onClose();
  }, [taskUnavailable, onClose]);
  const [eventKind, setEventKind] = useState<EventKind>(draft.eventKind ?? "default");
  const title = draft.title ?? "";
  const [allDay, setAllDay] = useState(Boolean(draft.allDay));
  const [startDate, setStartDate] = useState<string>(draft.date);
  const [endDate, setEndDate] = useState<string>(
    endMinutes >= 1440 ? addDays(draft.date, 1) : (draft.endDate ?? draft.date),
  );
  const [startTime, setStartTime] = useState(clock(startMinutes));
  const [endTime, setEndTime] = useState(clock(endMinutes));
  const [rule, setRule] = useState<string | null>(draft.recurrence ?? null);
  const [location, setLocation] = useState(draft.location ?? "");
  const [description, setDescription] = useState(draft.description ?? "");
  const [calendarChoice, setCalendar] = useState(draft.calendar);
  const calendar = calendarChoice || writable.find((entry) => entry.primary)?.id || writable[0]?.id || "";
  const [taskList, setTaskList] = useState(
    todoLists.find((entry) => entry.id === draft.calendar && entry.access !== "read")?.id ??
      todoLists.find((entry) => entry.primary)?.id ??
      todoLists[0]?.id ??
      "",
  );
  const [guests, setGuests] = useState(draft.attendees ?? []);
  const [meetingChoice, setAddMeeting] = useState(draft.addMeeting);
  const [timeZone, setTimeZone] = useState(zone);
  const slot: EventSlot = { date: startDate, endDate, startTime, endTime, allDay };
  const autoMeeting =
    !allDay &&
    guests.length > 0 &&
    calendars.some((entry) => entry.defaultConferencing) &&
    !invalidMeeting(slot, timeZone, services.maxDuration);
  const addMeeting = canAddMeet && (meetingChoice ?? autoMeeting);
  const meeting = mode === "event" && addMeeting;
  const [docked, setDocked] = useState(false);
  const Card = mode === "event" && (meeting || guests.length > 0) && availabilityCard(session?.servicesOff);
  const availability = useAvailability(slot, timeZone, guests, !!Card && !docked && guests.length > 0);
  const overLimit = meeting && invalidMeeting(slot, timeZone, services.maxDuration);
  function selectSlot(next: EventSlot) {
    setStartDate(next.date);
    setEndDate(next.endDate);
    setStartTime(next.startTime);
    setEndTime(next.endTime);
    setAllDay(next.allDay);
  }
  const createdMeeting = useRef<string>(undefined);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string>();

  const [expanded, setExpanded] = useState(false);
  const [options, setOptions] = useState<EventOptions>(() => ({
    reminderMinutes: writable.find((entry) => entry.id === calendar)?.defaultReminderMinutes,
  }));
  const [files, setFiles] = useState<EventFiles>({ attachments: [], names: {} });
  const [autoDecline, setAutoDecline] = useState(true);
  // The same draft moves between the grid, the sidebar and the phone dialog. Some edits come from
  // buttons or a date picker, and moving the form or expanding its fields is not an edit.
  const fields = [
    mode,
    eventKind,
    title,
    allDay,
    startDate,
    endDate,
    startTime,
    endTime,
    timeZone,
    rule,
    location,
    description,
    calendarChoice,
    taskList,
    guests,
    meetingChoice,
    options,
    files,
    autoDecline,
  ];
  const [initial] = useState(fields);
  const edited = saving || fields.some((value, index) => value !== initial[index]);
  const titleField = useRef<HTMLInputElement>(null);
  const [desktop, setDesktop] = useState(() => window.innerWidth >= 768);
  useEffect(() => {
    const query = window.matchMedia("(min-width: 768px)");
    const resize = () => {
      setDesktop(query.matches);
      if (!query.matches) setDocked(false);
    };
    query.addEventListener("change", resize);
    return () => query.removeEventListener("change", resize);
  }, []);
  const floating = desktop && !docked;
  const zones = useMemo(() => eventTimeZones(zone), [zone]);

  const closing = useRef<Animation | null>(null);
  useEffect(() => () => closing.current?.cancel(), []);
  const dismiss = useCallback(() => {
    const node = popoverRef.current;
    if (!node || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      onClose();
      return;
    }
    if (closing.current) return;
    closing.current = node.animate([{ opacity: 1 }, { opacity: 0, transform: "scale(.98)" }], {
      duration: 100,
      fill: "forwards",
    });
    closing.current.onfinish = onClose;
  }, [onClose]);

  useLayoutEffect(() => {
    if (!floating) return;
    const node = popoverRef.current;
    if (!node) return;
    // Expanding the date fields or switching tabs must not re-anchor a form the user moved.
    const position = () =>
      setPos((current) =>
        current?.moved
          ? movedPosition(node, current.left, current.top)
          : anchoredPopoverPosition(anchor, node.offsetWidth, node.offsetHeight, {
              width: window.innerWidth,
              height: window.innerHeight,
            }),
      );
    position();
    const observer = new ResizeObserver(position);
    observer.observe(node);
    window.addEventListener("resize", position);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", position);
    };
  }, [floating, anchor]);

  useLayoutEffect(() => {
    if (floating) titleField.current?.focus();
  }, [floating]);
  const startDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    const node = popoverRef.current;
    if (!node || event.button !== 0 || !event.isPrimary || event.target !== event.currentTarget) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      pointerId: event.pointerId,
      x: event.clientX - node.offsetLeft,
      y: event.clientY - node.offsetTop,
    };
  };

  const moveDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    const node = popoverRef.current;
    const start = drag.current;
    if (!node || start?.pointerId !== event.pointerId) return;
    setPos(movedPosition(node, event.clientX - start.x, event.clientY - start.y));
  };

  useEffect(() => {
    if (!floating) return;
    const onPointerDown = (ev: PointerEvent) => {
      if (
        edited ||
        popoverRef.current?.contains(ev.target as Node) ||
        (ev.target instanceof Element && ev.target.closest(".ow-range-popup"))
      )
        return;
      onClose();
    };
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape" && !ev.defaultPrevented && !composing(ev)) {
        ev.preventDefault();
        dismiss();
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [floating, edited, onClose, dismiss]);

  const buildDraftForFull = (): Draft => {
    const startMin = minuteOf(startTime);
    const endMin = minuteOf(endTime);
    return {
      date,
      endDate: lastDate,
      minutes: startMin,
      endMinutes: endDate > startDate || endMin > startMin ? endMin : Math.min(startMin + 60, 24 * 60 - 1),
      allDay,
      title,
      location,
      description,
      eventKind,
      calendar,
      recurrence: rule,
      attendees: guests,
      addMeeting: meetingChoice,
      timeZone,
      options,
      files,
      autoDecline,
    };
  };

  const submit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (saving || overLimit || taskUnavailable) return;
    setSaving(true);
    setProblem(undefined);
    try {
      if (mode === "task") {
        const cleanTitle = title.trim();
        if (!cleanTitle) {
          setProblem(t("calendar.tasks.needsTitle"));
          setSaving(false);
          return;
        }
        // Selecting a time reserves the block. Only a date-only task needs a due mark.
        const planned =
          !allDay && startDate
            ? { start: `${startDate}T${startTime}:00`, end: `${endDate || startDate}T${endTime}:00`, timeZone }
            : undefined;
        await todosApi.create({
          title: cleanTitle,
          notes: description.trim() || undefined,
          list: taskList || undefined,
          due: allDay && startDate ? startDate : undefined,
          planned,
        });
        onSaved(t("calendar.tasks.created"));
        return;
      }
      const timeInput: TimeInput = allDay
        ? { kind: "allDay", start: startDate, end: addDays(endDate < startDate ? startDate : endDate, 1) }
        : {
            kind: "zoned",
            start: `${startDate}T${startTime}:00`,
            end: `${endDate < startDate ? startDate : endDate}T${endTime}:00`,
            timeZone,
          };
      const attendees = guests.map((entry) => entry.id).filter((id) => id !== session?.principal?.user.id);
      if (addMeeting && !createdMeeting.current)
        createdMeeting.current = await createEventMeeting(timeInput, timeZone, title, rule, attendees);
      const attachments = [...files.attachments];
      if (addMeeting && createdMeeting.current)
        attachments.push({ type: appointmentMeetingType, id: createdMeeting.current });
      const created = await calendarApi.create({
        ...options,
        ...(attendees.length ? { attendees } : {}),
        calendar: calendar || undefined,
        title: title.trim(),
        time: timeInput,
        ...(rule ? { recurrence: rule } : {}),
        location: location.trim() || undefined,
        description: description.trim() || undefined,
        eventKind,
        ...(eventKind !== "default" && { autoDecline }),
        ...(attachments.length && { attachments }),
      });
      onSaved(t("calendar.saved"), created.id);
    } catch (failure) {
      setProblem(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setSaving(false);
    }
  };

  const repeats = repeatChoices((startDate || draft.date) as PlainDate, !allDay);
  const selectedCalendar = writable.find((entry) => entry.id === calendar);
  const date = (startDate || draft.date) as PlainDate;
  const lastDate = (endDate || date) as PlainDate;
  const summaryDate = datesText(date, lastDate, locale, {
    weekday: date === lastDate ? "long" : "short",
    month: "short",
    day: "numeric",
  });
  const weekday = dateText(date, locale, { weekday: "long" });
  const selectedRepeat = repeats.find((choice) => choice.rule === rule);
  const timeRange = allDay
    ? t("calendar.allDay")
    : [startTime, endTime]
        .filter(Boolean)
        .map((value) => wallClockText(value, locale))
        .join(" – ");

  const defaultBusy = !allDay || eventKind !== "default";
  const dockLabel = t(docked ? "calendar.undock" : "calendar.dock");
  const content = (
    <form className="cal-quick-form" onSubmit={(ev) => void submit(ev)}>
      <div
        className="cal-dialog-head"
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onLostPointerCapture={() => {
          drag.current = undefined;
        }}
      >
        <h2 id={heading} className="cal-visually-hidden">
          {t(mode === "task" ? "calendar.tasks.newTask" : "calendar.newEvent")}
        </h2>
        {desktop && (
          <button
            type="button"
            className="cal-round cal-dock-button"
            aria-label={dockLabel}
            title={dockLabel}
            onClick={() => {
              if (docked) onUndock(buildDraftForFull());
              setDocked(!docked);
            }}
          />
        )}
        <button
          type="button"
          className="cal-round"
          aria-label={t("calendar.close")}
          title={t("calendar.close")}
          onClick={dismiss}
        >
          <X size={20} />
        </button>
      </div>
      <div className="cal-quick-body">
        <input
          ref={titleField}
          className="cal-title-field"
          aria-label={t("calendar.addTitle")}
          placeholder={t("calendar.addTitle")}

          value={title}
          onChange={(ev) => onTitleChange(ev.target.value)}
        />
        {!docked && (
          <div className="cal-kind-tabs" role="tablist" aria-label={t("calendar.eventKind.label")}>
            <Button
              role="tab"
              aria-selected={mode === "event" && eventKind === "default"}
              className={`cal-kind-tab ${mode === "event" && eventKind === "default" ? "chosen" : ""}`}
              onClick={() => {
                setMode("event");
                setEventKind("default");
              }}
            >
              {t("calendar.createEvent")}
            </Button>
            {!todosOff && (!people || !!taskList) && (
              <Button
                role="tab"
                aria-selected={mode === "task"}
                className={`cal-kind-tab ${mode === "task" ? "chosen" : ""}`}
                onClick={() => setMode("task")}
              >
                {t("calendar.createTask")}
              </Button>
            )}
            {!people && (
              <>
                <Button
                  role="tab"
                  aria-selected={mode === "event" && eventKind === "outOfOffice"}
                  className={`cal-kind-tab ${mode === "event" && eventKind === "outOfOffice" ? "chosen" : ""}`}
                  onClick={() => {
                    setMode("event");
                    setEventKind("outOfOffice");
                  }}
                >
                  {t("calendar.eventKind.outOfOffice")}
                </Button>
                <Button
                  role="tab"
                  aria-selected={mode === "event" && eventKind === "focusTime"}
                  className={`cal-kind-tab ${mode === "event" && eventKind === "focusTime" ? "chosen" : ""}`}
                  onClick={() => {
                    setMode("event");
                    setEventKind("focusTime");
                  }}
                >
                  {t("calendar.eventKind.focusTime")}
                </Button>
              </>
            )}
            {onWorkLocation && (
              <Button role="tab" aria-selected={false} className="cal-kind-tab" onClick={() => onWorkLocation(date)}>
                {t("calendar.workloc.title")}
              </Button>
            )}
            {onAppointmentSchedule && (
              <Button
                role="tab"
                aria-selected={false}
                className="cal-kind-tab"
                onClick={() => onAppointmentSchedule(date)}
              >
                {t("calendar.schedule.new")}
              </Button>
            )}
          </div>
        )}
        {mode === "event" && eventKind !== "default" && (
          <label className="cal-check cal-kind-option">
            <Checkbox checked={autoDecline} onChange={(e) => setAutoDecline(e.target.checked)} />
            {t("calendar.eventKind.autoDecline")}
          </label>
        )}

        <div className="cal-row cal-time-row">
          <Clock3 size={20} aria-hidden />
          <details className="cal-quick-time">
            <summary>
              <ChevronDown size={16} aria-hidden />
              <span>
                {summaryDate} · {timeRange}
              </span>
              <small>
                {timeZone}
                {mode === "event" &&
                  selectedRepeat &&
                  ` · ${t(`calendar.repeat.${selectedRepeat.id}`, { day: weekday })}`}
              </small>
            </summary>
            <EventTimes
              startDate={startDate}
              endDate={endDate}
              startTime={startTime}
              endTime={endTime}
              timeZone={timeZone}
              allDay={allDay}
              task={mode === "task"}
              setStartDate={setStartDate}
              setEndDate={setEndDate}
              setStartTime={setStartTime}
              setEndTime={setEndTime}
            />
            <div className="cal-quick-time-opts">
              <label className="cal-check">
                <Checkbox checked={allDay} onChange={(ev) => setAllDay(ev.target.checked)} />
                {t("calendar.allDay")}
              </label>
              {!allDay && (
                <SelectControl
                  aria-label={t("calendar.timeZone")}
                  value={timeZone}
                  onChange={(e) => setTimeZone(e.target.value)}
                >
                  {zones.map((entry) => (
                    <option key={entry} value={entry}>
                      {entry}
                    </option>
                  ))}
                </SelectControl>
              )}
              {mode === "event" && (
                <SelectControl
                  aria-label={t("calendar.repeat")}
                  value={rule ?? ""}
                  onChange={(ev) => setRule(ev.target.value || null)}
                >
                  {repeats.map((choice) => (
                    <option key={choice.id} value={choice.rule ?? ""}>
                      {t(`calendar.repeat.${choice.id}`, { day: weekday })}
                    </option>
                  ))}
                </SelectControl>
              )}
            </div>
          </details>
        </div>

        {overLimit && <MeetingLimit slot={slot} limit={services.maxDuration} select={selectSlot} />}
        {mode === "event" && (
          <div className="cal-row">
            <Users size={20} aria-hidden />
            <div className="cal-fields cal-guests">
              <PeoplePicker
                searchOnFocus={false}
                label={t("calendar.addGuests")}
                placeholder={t("calendar.addGuests")}
                kinds={["person", "agent"]}
                exclude={[session?.principal?.user.id ?? "", ...guests.map((entry) => entry.id)]}
                onPick={(entry) => setGuests((current) => [...current, { id: entry.id, name: entry.name }])}
              />
              {!docked && (
                <div className="ml-brief">
                  <Button
                    onClick={() =>
                      desktop ? setDocked(true) : onMoreOptions({ ...buildDraftForFull(), findTime: true })
                    }
                  >
                    {t("calendar.findTime")}
                  </Button>
                  {Card && guests.length > 0 && <AvailabilitySummary data={availability} />}
                </div>
              )}
              <InviteGroup people={people} guests={guests} change={setGuests} />
              <GuestList
                guests={guests}
                remove={(id) => setGuests((current) => current.filter((guest) => guest.id !== id))}
              />
            </div>
          </div>
        )}

        {mode === "event" && canAddMeet && (
          <div className="cal-row cal-meet-row">
            <Video size={20} aria-hidden />
            {addMeeting ? (
              <div className="cal-meet-attached">
                <span>{t("calendar.meet.pending")}</span>
                <button
                  type="button"
                  className="cal-round tiny"
                  aria-label={t("calendar.meet.remove")}
                  onClick={() => setAddMeeting(false)}
                >
                  <X size={14} />
                </button>
              </div>
            ) : (
              <Button variant="text" onClick={() => setAddMeeting(true)}>
                {t("calendar.meet.add")}
              </Button>
            )}
          </div>
        )}

        {mode === "event" && (
          <div className="cal-row">
            <Building size={20} aria-hidden />
            <input
              aria-label={t("calendar.addLocation")}
              placeholder={t("calendar.addLocation")}
              value={location}
              onChange={(ev) => setLocation(ev.target.value)}
            />
          </div>
        )}

        <div className="cal-row">
          <AlignLeft size={20} aria-hidden />
          <textarea
            rows={docked ? 2 : 1}
            aria-label={t(mode === "task" ? "calendar.tasks.addDetails" : "calendar.addDescription")}
            placeholder={t(mode === "task" ? "calendar.tasks.addDetails" : "calendar.addDescription")}
            value={description}
            onChange={(ev) => setDescription(ev.target.value)}
          />
        </div>

        {mode === "event" && (docked || files.attachments.length > 0) && (
          <AttachmentField services={services} value={files} change={setFiles} title={title} />
        )}
        {mode === "event" && writable.length > 0 && (
          <>
            {!docked && (
              <div className="cal-row">
                <CalendarDays size={20} aria-hidden />
                <button
                  type="button"
                  className="cal-options-summary"
                  aria-expanded={expanded}
                  onClick={() => setExpanded(!expanded)}
                >
                  {selectedCalendar?.name}{" "}
                  <span
                    className="cal-swatch-mini"
                    style={{ background: options.color ?? selectedCalendar?.color }}
                    aria-hidden
                  />
                  <small>
                    {[
                      (options.busy ?? defaultBusy) ? t("calendar.busy") : t("calendar.free"),
                      t(`calendar.visibility.${options.visibility ?? "default"}`),
                      options.reminderMinutes != null &&
                        t("calendar.reminder.lead", { minutes: options.reminderMinutes }),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </button>
              </div>
            )}
            {(expanded || docked) && (
              <EventSettings
                locked={!!people}
                calendars={writable}
                calendar={calendar}
                changeCalendar={setCalendar}
                defaultBusy={defaultBusy}
                reminders={Boolean(selectedCalendar?.remindersAvailable)}
                options={options}
                change={setOptions}
              />
            )}
          </>
        )}

        {mode === "task" && todoLists.length > 0 && (
          <div className="cal-row">
            <ListChecks size={20} aria-hidden />
            <SelectControl
              aria-label={t("calendar.tasks.list")}
              value={taskList}
              onChange={(ev) => setTaskList(ev.target.value)}
            >
              {todoLists
                .filter((entry) => entry.access !== "read")
                .map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    {entry.primary && entry.title === "My tasks" ? t("calendar.tasks.myTasks") : entry.title}
                  </option>
                ))}
            </SelectControl>
          </div>
        )}

        {problem && (
          <p className="cal-problem" role="alert">
            {problem}
          </p>
        )}
      </div>
      <div className="cal-quick-actions">
        {mode === "event" && (
          <Button className="cal-text-button" onClick={() => onMoreOptions(buildDraftForFull())}>
            {t("calendar.moreOptions")}
          </Button>
        )}
        <Button type="submit" variant="filled" className="cal-filled" disabled={saving || overLimit}>
          {people && mode === "event" && guests.length
            ? t("calendar.project.send", { count: guests.length })
            : t("calendar.save")}
        </Button>
      </div>
    </form>
  );

  if (docked)
    return (
      <Modal
        className="cal-docked"
        labelledBy={heading}
        onClose={onClose}
        focus={titleField}
        hasUnsavedChanges={edited}
      >
        <div className="cal-event-dialog cal-quick-popover">{content}</div>
        {Card ? (
          <Suspense fallback={<LoadingBar />}>
            {/* oxlint-disable-next-line react/static-components -- The availability registry returns the existing module component. */}
            <Card slot={slot} zone={timeZone} guests={guests} select={selectSlot} />
          </Suspense>
        ) : (
          <EventAvailability
            slot={{ ...slot, date, endDate: lastDate }}
            zone={timeZone}
            calendar={calendar}
            guests={guests}
            select={selectSlot}
          />
        )}
      </Modal>
    );
  if (floating) {
    const width = quickCreateWidth(anchor, window.innerWidth, Boolean(onWorkLocation || onAppointmentSchedule));
    const place =
      pos ?? anchoredPopoverPosition(anchor, width, 460, { width: window.innerWidth, height: window.innerHeight });
    return (
      <div
        ref={popoverRef}
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The calendar positions and drags this popover relative to its time slot.
        role="dialog"
        aria-labelledby={heading}
        className="cal-floating-popover cal-event-dialog cal-quick-popover"
        style={{
          width,
          left: place.left,
          top: place.top,
          transformOrigin: place.left >= anchor.right ? "left top" : "right top",
        }}
      >
        {content}
      </div>
    );
  }
  return (
    <Modal
      className="cal-event-dialog cal-quick-popover"
      labelledBy={heading}
      onClose={onClose}
      focus={titleField}
      hasUnsavedChanges={edited}
    >
      {content}
    </Modal>
  );
}
