import { useSession } from "@open-workspace/client-core/account";
import { appById, turnedOff } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { FilePicker } from "@open-workspace/client-core/files/FilePicker";
import { useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { createFile } from "@open-workspace/client-core/storage";
import { DateRangeField } from "@open-workspace/client-core/ui/DateRangeField";
import { Bell, CalendarDays, ChevronDown, Lock, Paperclip, X } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { CALL_DEFAULTS } from "@open-workspace/core/call";
import { FILE_RESOURCE_TYPE } from "@open-workspace/core/files";
import {
  addLocal,
  createTimeService,
  epochMilliseconds,
  icalendarDstPolicy,
  isPlainDate,
  isPlainTime,
} from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { eventCapabilities } from "./api";
import type { CalendarView, EventView, Visibility } from "./api";
import { eventSlot, minuteOf, selection } from "./availability";
import type { EventSlot } from "./EventAvailability";

export function useEventServices(open: boolean) {
  const session = useSession();
  const [maxDuration, setMaxDuration] = useState<number>(CALL_DEFAULTS.maxDurationMinutes);
  const [ready, setReady] = useState<Awaited<ReturnType<typeof eventCapabilities>>>();
  useEffect(() => {
    if (!open) return;
    let active = true;
    void eventCapabilities().then((found) => {
      if (!active) return;
      setReady(found);
      if (found.meet && !session?.servicesOff?.includes("rtc")) {
        void callCapability<{ defaults: { maxDurationMinutes?: number } }>("rtc.service.get", {}).then(
          (result) => {
            if (active && result.defaults.maxDurationMinutes) setMaxDuration(result.defaults.maxDurationMinutes);
          },
          () => {},
        );
      }
    });
    return () => {
      active = false;
      setReady(undefined);
    };
  }, [open, session]);
  function enabled(id: string) {
    const app = appById(id);
    return Boolean(app && app.state !== "planned" && !turnedOff(app, session?.servicesOff));
  }
  const meetAvailable = enabled("meet") && !session?.servicesOff?.includes("rtc") && Boolean(ready?.meet);
  const drive = enabled("drive") && Boolean(ready?.drive);
  return {
    ready: !!ready,
    meetAvailable,
    maxDuration,
    canAddMeet: meetAvailable && Boolean(ready?.createMeeting) && session?.principal?.workspace?.role !== "guest",
    drive,
    docs: drive && enabled("doc") && Boolean(ready?.docs),
    canSuggest: !session?.servicesOff?.includes("models") && Boolean(ready?.suggest),
  };
}

export type EventServices = ReturnType<typeof useEventServices>;

export function eventTimeZones(zone: string) {
  const supported = Intl.supportedValuesOf?.("timeZone") ?? [];
  return [...new Set(["UTC", zone, ...supported])];
}

export function EventTimes({
  startDate,
  endDate,
  startTime,
  endTime,
  timeZone,
  allDay,
  task,
  required,
  setStartDate,
  setEndDate,
  setStartTime,
  setEndTime,
}: {
  startDate: string;
  endDate: string;
  startTime: string;
  endTime: string;
  timeZone: string;
  allDay: boolean;
  required?: boolean;
  task?: boolean;
  setStartDate: (date: string) => void;
  setEndDate: (date: string) => void;
  setStartTime: (time: string) => void;
  setEndTime: (time: string) => void;
}) {
  const t = useT();
  function summary(date: string, endDate: string) {
    const minutes = elapsedMinutes({ date, endDate, startTime, endTime, allDay }, timeZone);
    if (!minutes || minutes < 0) return;
    const hours = Math.floor(minutes / 60);
    if (!hours) return t("calendar.schedule.minutes", { count: minutes });
    if (minutes % 60 === 0) return t("calendar.schedule.hours", { count: hours });
    return t("calendar.range.duration", { hours, minutes: minutes % 60 });
  }
  const range = {
    start: startDate,
    end: endDate,
    timeZone,
    required,
    summary: task || allDay ? undefined : summary,
    onRange(first: string, last: string) {
      setStartDate(first);
      setEndDate(last);
    },
  };
  const span = selection({ date: startDate, endDate, startTime, endTime, allDay });
  function move(date: string, start: string) {
    setStartDate(date);
    setStartTime(start);
    if (span && isPlainDate(date) && (allDay || isPlainTime(start))) {
      const duration = span.end - span.start - (allDay ? 1440 : 0);
      const next = addLocal(date + "T" + (allDay ? "00:00" : start), duration * 60000);
      setEndDate(next.slice(0, 10));
      if (!allDay) setEndTime(next.slice(11, 16));
    } else if (endDate < date || startDate === endDate) setEndDate(date);
  }
  return (
    <div className="cal-fields cal-event-times">
      <span className="cal-time-label">{t("calendar.lanes.start")}</span>
      <DateRangeField
        {...range}
        edge="start"
        defaultMode={!task && startDate === endDate ? "single" : "range"}
        label={t("calendar.startDate")}
        onChange={(next) => move(next, startTime)}
      />
      {!allDay && (
        <LocalDateField
          type="time"
          aria-label={t("calendar.startTime")}
          value={startTime}
          required={required}
          onChange={(event) => move(startDate, event.target.value)}
        />
      )}
      <span className="cal-time-label">{t("calendar.lanes.end")}</span>
      <DateRangeField {...range} edge="end" label={t("calendar.endDate")} onChange={setEndDate} />
      {!allDay && (
        <LocalDateField
          type="time"
          aria-label={t("calendar.endTime")}
          value={endTime}
          required={required}
          onChange={(event) => setEndTime(event.target.value)}
        />
      )}
    </div>
  );
}

const time = createTimeService();
function elapsedMinutes(slot: EventSlot, zone: string) {
  if (slot.allDay || !selection(slot)) return;
  const start = time.toInstant(slot.date + "T" + slot.startTime, zone, icalendarDstPolicy).instant;
  const end = time.toInstant(slot.endDate + "T" + slot.endTime, zone, icalendarDstPolicy).instant;
  if (start && end) return (epochMilliseconds(end) - epochMilliseconds(start)) / 60_000;
}

export function invalidMeeting(slot: EventSlot, zone: string, limit: number) {
  const minutes = elapsedMinutes(slot, zone);
  return minutes === undefined || minutes <= 0 || minutes > limit;
}

export function MeetingLimit({
  slot,
  limit,
  select,
}: {
  slot: EventSlot;
  limit: number;
  select(slot: EventSlot): void;
}) {
  const t = useT();
  const duration = Math.min(limit, CALL_DEFAULTS.scheduledMinutes);
  const start = !slot.allDay && isPlainTime(slot.startTime) ? minuteOf(slot.startTime) : 540;
  return (
    <div className="ml-limit" role="alert">
      <span>{t("calendar.lanes.limit", { count: limit })}</span>
      {isPlainDate(slot.date) && (
        <button
          type="button"
          className="cal-text-button"
          onClick={() => select(eventSlot(slot.date, { start, end: start + duration }))}
        >
          {t("calendar.lanes.reset", { count: duration })}
        </button>
      )}
    </div>
  );
}

export interface EventOptions {
  busy?: boolean;
  visibility?: Visibility;
  reminderMinutes?: number | null;
  color?: string;
}

export function EventSettings({
  calendars,
  calendar,
  changeCalendar,
  locked,
  defaultBusy,
  reminders,
  options,
  change,
}: {
  calendars: CalendarView[];
  calendar: string;
  changeCalendar(value: string): void;
  locked?: boolean;
  defaultBusy: boolean;
  reminders: boolean;
  options: EventOptions;
  change(value: EventOptions): void;
}) {
  const t = useT();
  const selected = calendars.find((entry) => entry.id === calendar);
  const color = options.color ?? selected?.color;
  return (
    <>
      <div className="cal-row">
        <CalendarDays size={20} aria-hidden />
        <div className="cal-fields">
          <SelectControl
            aria-label={t("calendar.calendar")}
            value={calendar}
            onChange={(e) => changeCalendar(e.target.value)}
            disabled={locked}
          >
            {calendars.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.name}
              </option>
            ))}
          </SelectControl>
          <label className="cal-event-color" title={t("calendar.eventColor")}>
            <span className="cal-swatch-mini" style={{ backgroundColor: color }} aria-hidden />
            <ChevronDown size={16} aria-hidden />
            <input
              type="color"
              aria-label={t("calendar.eventColor")}
              value={color}
              onChange={(e) => change({ ...options, color: e.target.value })}
            />
          </label>
          {options.color && (
            <button
              type="button"
              className="cal-round small"
              aria-label={t("calendar.useCalendarColor")}
              title={t("calendar.useCalendarColor")}
              onClick={() => change({ ...options, color: undefined })}
            >
              <X size={16} />
            </button>
          )}
        </div>
      </div>
      <div className="cal-row">
        <Lock size={20} aria-hidden />
        <div className="cal-fields">
          <SelectControl
            aria-label={t("calendar.showAs")}
            value={(options.busy ?? defaultBusy) ? "busy" : "free"}
            onChange={(e) => change({ ...options, busy: e.target.value === "busy" })}
          >
            <option value="busy">{t("calendar.busy")}</option>
            <option value="free">{t("calendar.free")}</option>
          </SelectControl>
          <SelectControl
            aria-label={t("calendar.visibility")}
            value={options.visibility ?? "default"}
            onChange={(e) => change({ ...options, visibility: e.target.value as Visibility })}
          >
            {(["default", "public", "private"] as const).map((key) => (
              <option key={key} value={key}>
                {t(`calendar.visibility.${key}`)}
              </option>
            ))}
          </SelectControl>
        </div>
      </div>
      {reminders && (
        <div className="cal-row">
          <Bell size={20} aria-hidden />
          <ReminderField
            value={options.reminderMinutes ?? null}
            change={(reminderMinutes) => change({ ...options, reminderMinutes })}
          />
        </div>
      )}
    </>
  );
}

export interface EventFiles {
  attachments: EventView["attachments"];
  names: Record<string, string>;
}

export function AttachmentField({
  services,
  value,
  change,
  title,
}: {
  services: EventServices;
  value: EventFiles;
  change(files: EventFiles): void;
  title: string;
}) {
  const t = useT();
  const { docs, drive } = services;
  const [picking, setPicking] = useState(false);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState("");
  const files = value.attachments.filter((item) => item.type === FILE_RESOURCE_TYPE);
  if (!drive && !files.length) return null;
  function attach(added: { id: string; name: string }[]) {
    change({
      attachments: [...value.attachments, ...added.map(({ id }) => ({ type: FILE_RESOURCE_TYPE, id }))],
      names: { ...value.names, ...Object.fromEntries(added.map((file) => [file.id, file.name])) },
    });
  }
  async function createNotes() {
    setCreating(true);
    setError("");
    try {
      const file = await createFile("doc", null, {
        name: t("calendar.notesTitle", { title: title.trim() || t("calendar.noTitle") }),
      });
      attach([file]);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setCreating(false);
    }
  }
  return (
    <div className="cal-row cal-attachments">
      <Paperclip size={20} aria-hidden />
      <div className="cal-fields">
        {drive && docs && (
          <button type="button" className="cal-notes" disabled={creating} onClick={() => void createNotes()}>
            {t("calendar.meetingNotes")}
          </button>
        )}
        {drive && (
          <button type="button" className="cal-text-button" disabled={creating} onClick={() => setPicking(true)}>
            {t("calendar.attachFile")}
          </button>
        )}
        {files.map((file) => (
          <div key={file.id} className="cal-meet-attached">
            <a href={"#/file/" + encodeURIComponent(file.id)} target="_blank" rel="noopener noreferrer">
              {value.names[file.id] ?? t("calendar.openAttachment")}
            </a>
            <button
              type="button"
              className="cal-round small"
              aria-label={t("workspace.remove")}
              disabled={creating}
              onClick={() => change({ ...value, attachments: value.attachments.filter((item) => item !== file) })}
            >
              <X size={16} />
            </button>
          </div>
        ))}
        {picking && (
          <FilePicker
            multiple
            protectedFiles
            limit={49}
            already={files.map((file) => file.id)}
            onClose={() => setPicking(false)}
            onPick={({ files }) => {
              attach(files);
              setPicking(false);
            }}
          />
        )}
        {error && (
          <p role="alert" className="cal-problem">
            {error}
          </p>
        )}
      </div>
    </div>
  );
}

const leads = [0, 5, 10, 15, 30, 60, 1440, 10080];

export function ReminderField({ value, change }: { value: number | null; change(minutes: number | null): void }) {
  const t = useT();
  const [custom, setCustom] = useState(value !== null && !leads.includes(value));
  return (
    <div className="cal-fields">
      <label>
        {t("calendar.myReminder")}{" "}
        <SelectControl
          value={custom ? "custom" : (value ?? "off")}
          onChange={(event) => {
            const choice = event.target.value;
            setCustom(choice === "custom");
            change(choice === "off" ? null : choice === "custom" ? (value ?? 15) : Number(choice));
          }}
        >
          <option value="off">{t("calendar.reminder.off")}</option>
          {leads.map((minutes) => (
            <option key={minutes} value={minutes}>
              {t("calendar.reminder.lead", { minutes })}
            </option>
          ))}
          <option value="custom">{t("calendar.reminder.custom")}</option>
        </SelectControl>
      </label>
      {custom && (
        <label>
          {t("calendar.reminder.minutes")}{" "}
          <input
            type="number"
            min={0}
            max={10080}
            required
            defaultValue={value ?? 15}
            onChange={(event) => {
              if (event.target.validity.valid) change(event.target.valueAsNumber);
            }}
          />
        </label>
      )}
    </div>
  );
}

type Guest = { id: string; name?: string };

export function GuestList({ guests, remove }: { guests: Guest[]; remove(id: string): void }) {
  const t = useT();
  if (!guests.length) return null;
  return (
    <ul aria-label={t("calendar.guests")}>
      {guests.map(({ id, name }) => (
        <li key={id}>
          <PersonChip id={id} name={name} size={28} />
          <button
            type="button"
            className="cal-round small"
            aria-label={t("calendar.removeGuest", { name: name ?? id })}
            onClick={() => remove(id)}
          >
            <X size={16} />
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Add only missing guests. The editor remains a draft until its owner explicitly saves. */
export function InviteGroup({
  people,
  guests,
  change,
  conversation,
}: {
  conversation?: boolean;
  people?: Guest[];
  guests: Guest[];
  change(value: Guest[]): void;
}) {
  const t = useT();
  if (!people?.length) return null;
  const selected = new Set(guests.map((entry) => entry.id));
  const remaining = people.filter((entry) => !selected.has(entry.id));
  return (
    <button
      type="button"
      className="cal-text-button cal-invite-group"
      disabled={!remaining.length}
      onClick={() => change([...guests, ...remaining])}
    >
      {remaining.length
        ? t(conversation ? "calendar.booking.addMembers" : "calendar.project.invite", { count: remaining.length })
        : t(conversation ? "calendar.booking.membersIncluded" : "calendar.project.included")}
    </button>
  );
}
