import { useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Modal } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { DateRangeField } from "@open-workspace/client-core/ui/DateRangeField";
import { CalendarDays, Check, ChevronDown, X } from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { addDays, addLocal, createTimeService, localMilliseconds } from "@open-workspace/intl/time";
import { useId, useRef, useState } from "react";
import { projectApi } from "./project-api";
import { projectPeople } from "./project-groups";
import { createProjectTask } from "./project-sources";
import type { ProjectItem } from "./project-sources";
import { TaskExtras, invalidExtras, saveExtras, taskExtras } from "./TaskExtras";

export type Draft = { title: string; first?: string; last?: string };
const hour = 3_600_000;
const shift = (value: string, ms: number) => addLocal(value, ms).slice(0, 16);

export function useProjectMeetings() {
  const session = useSession();
  return (
    !!appById("meet") &&
    session?.principal?.workspace?.role !== "guest" &&
    !session?.servicesOff?.includes("meet") &&
    !session?.servicesOff?.includes("rtc")
  );
}

export function useTaskTimes(initialStart: string, initialEnd: string, defaultHours: number) {
  const [start, setStart] = useState(initialStart);
  const [end, setEnd] = useState(initialEnd);
  const [initial, setInitial] = useState({ start: initialStart, end: initialEnd });
  // The task was planned elsewhere meanwhile. What was not touched here follows it.
  if (initial.start !== initialStart || initial.end !== initialEnd) {
    setInitial({ start: initialStart, end: initialEnd });
    if (start === initial.start && end === initial.end) {
      setStart(initialStart);
      setEnd(initialEnd);
    }
  }
  const duration = start && end > start ? localMilliseconds(end) - localMilliseconds(start) : 0;
  // Moving just the start keeps the duration. Choosing two days keeps both wall times.
  function move(value: string) {
    setStart(value);
    setEnd(value ? shift(value, duration || defaultHours * hour) : "");
  }
  function onRange(first: string, last: string) {
    const next = first + (start.slice(10) || "T09:00");
    setStart(next);
    setEnd(last + (end || shift(next, defaultHours * hour)).slice(10));
  }
  return { start, end, invalid: !!(start || end) && !duration, move, setEnd, onRange };
}

export function TaskTimes({
  times,
  zone,
  disabled,
}: {
  times: ReturnType<typeof useTaskTimes>;
  zone: string;
  disabled: boolean;
}) {
  const t = useT();
  const { start, end, onRange, move, setEnd } = times;
  const range = {
    start: start.slice(0, 10),
    end: end.slice(0, 10),
    onRange,
    timeZone: zone,
    disabled,
    onClear: () => move(""),
  };
  return (
    <div className="pt-times pt-schedule-fields">
      <span>{t("projects.plan.from")}</span>
      <DateRangeField
        {...range}
        edge="start"
        label={t("projects.plan.startDate")}
        required={!!end}
        onChange={(date) => move(date ? date + (start.slice(10) || "T09:00") : "")}
      />
      <LocalDateField
        type="time"
        aria-label={t("projects.plan.start")}
        disabled={disabled || !start}
        value={start.slice(11)}
        onChange={(e) => move(e.target.value ? range.start + "T" + e.target.value : "")}
      />
      <span>{t("projects.plan.to")}</span>
      <DateRangeField
        {...range}
        edge="end"
        label={t("projects.plan.endDate")}
        required={!!start}
        onChange={(date) => setEnd(date ? date + (end.slice(10) || "T18:00") : "")}
      />
      <LocalDateField
        type="time"
        aria-label={t("projects.plan.end")}
        disabled={disabled || !end}
        value={end.slice(11)}
        onChange={(e) => setEnd(e.target.value ? range.end + "T" + e.target.value : "")}
      />
    </div>
  );
}

export function ProjectComposer({
  draft,
  goal,
  busy,
  problem,
  close,
  create,
}: {
  draft: Draft;
  goal: ProjectRecord;
  busy: boolean;
  problem: string;
  close(): void;
  create(work: () => Promise<ProjectItem>): void;
}) {
  const t = useT();
  const heading = useId();
  const session = useSession();
  const zone = displayTimeZone();
  const [now] = useState(() => {
    const time = createTimeService();
    return time.toLocal(time.now(), zone);
  });
  const today = now.slice(0, 10);
  const [title, setTitle] = useState(draft.title);
  const [due, setDue] = useState("");
  const times = useTaskTimes(draft.first ? draft.first + "T09:00" : "", draft.last ? draft.last + "T18:00" : "", 9);
  const { start, end, invalid, move } = times;
  const others = projectPeople(goal).filter((person) => person.userId !== session?.principal?.user.id);
  const [extras, setExtras] = useState(() => taskExtras());
  const [assignee, setAssignee] = useState("");
  const [choosing, setChoosing] = useState(false);
  const ownerButton = useRef<HTMLButtonElement>(null);
  const ownerList = useId();
  const self = session?.principal?.user;
  const people = [
    { value: "", id: self?.id, name: self?.name ?? t("projects.plan.me") },
    ...others.map((person) => ({
      value: person.userId,
      id: person.userId,
      name: person.name || person.email || person.userId,
    })),
  ];
  const owner = people.find((person) => person.value === assignee) ?? people[0];
  const [occupied, setOccupied] = useState(false);
  const [created, setCreated] = useState<ProjectItem>();
  const submit = t("projects.panel.createTask");
  const name = title.trim();
  return (
    <Modal
      className="psect-dialog pt-composer"
      labelledBy={heading}
      onClose={() => {
        if (!busy) close();
      }}
    >
      <div className="psect-header">
        <h2 id={heading}>{submit}</h2>
        <button type="button" disabled={busy} aria-label={t("projects.panel.close")} onClick={close}>
          <X size={18} />
        </button>
      </div>
      <form
        className="psect-stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!name || invalid || busy) return;
          if (invalidExtras(extras)) return;
          create(async () => {
            const item =
              created ??
              (await createProjectTask(
                name,
                goal.scheduleId,
                assignee,
                occupied,
                due,
                start ? { start, end, timeZone: zone } : undefined,
              ));
            setCreated(item);
            if (extras.start || extras.before.length || extras.title.trim() || extras.marks.length) {
              // Creating the task already attached it and advanced the project version.
              await saveExtras(await projectApi.getGoal(goal.id), item.id, extras);
            }
            return item;
          });
        }}
      >
        <fieldset disabled={busy || !!created} className="pt-fields">
          <label>
            {t("projects.panel.taskTitle")}
            <input
              ref={focusOnMount}
              required
              maxLength={1024}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
          <div className="pt-choices pt-presets">
            {[today, addDays(today, 1)].map((date, i) => (
              <button
                type="button"
                key={date}
                aria-pressed={start.startsWith(date)}
                onClick={() => move(date + "T09:00")}
              >
                {t(i ? "projects.plan.tomorrow" : "projects.month.today")}
              </button>
            ))}
            <button type="button" aria-pressed={!start && !end} onClick={() => move("")}>
              {t("projects.plan.noBlock")}
            </button>
          </div>
          <TaskTimes times={times} zone={zone} disabled={busy || !!created} />
          {invalid && <p className="pp-alert">{t("projects.plan.rangeError")}</p>}
          <div className="pt-times">
            {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Escape from an owner choice restores focus to the picker button. */}
            <div
              className="pt-owner"
              onKeyDown={(event) => {
                if (!choosing || event.key !== "Escape") return;
                event.stopPropagation();
                setChoosing(false);
                ownerButton.current?.focus();
              }}
              onBlur={(event) => {
                if (!event.currentTarget.contains(event.relatedTarget)) setChoosing(false);
              }}
            >
              {t("projects.team.owner")}
              <div>
                <PersonChip id={owner.id} name={owner.name} />
                <button
                  type="button"
                  ref={ownerButton}
                  aria-expanded={choosing}
                  aria-controls={choosing ? ownerList : undefined}
                  aria-label={t("projects.team.owner")}
                  onClick={() => setChoosing(!choosing)}
                >
                  <ChevronDown size={16} />
                </button>
              </div>
              {choosing && (
                <section className="pt-owner-list" id={ownerList} aria-label={t("projects.team.owner")}>
                  {people.map((person) => (
                    <div key={person.value}>
                      <PersonChip id={person.id} name={person.name} avatarOnly />
                      <button
                        type="button"
                        aria-pressed={person.value === assignee}
                        onClick={() => {
                          setAssignee(person.value);
                          setChoosing(false);
                          ownerButton.current?.focus();
                        }}
                      >
                        <bdi>{person.name}</bdi>
                        {person.value === assignee && <Check size={16} />}
                      </button>
                    </div>
                  ))}
                </section>
              )}
            </div>
            <label>
              {t("projects.panel.taskDue")}
              <LocalDateField type="date" value={due} onChange={(e) => setDue(e.target.value)} />
            </label>
          </div>
          {!!start && (
            <label className="pt-busy">
              <Checkbox checked={occupied} onChange={(e) => setOccupied(e.target.checked)} />
              {t("projects.plan.occupied")}
            </label>
          )}
        </fieldset>
        <TaskExtras goal={goal} value={extras} change={setExtras} first={start.slice(0, 10)} last={end.slice(0, 10)} />
        {created && !busy && <p>{t("projects.plan.created")}</p>}
        {problem && <p role="alert">{problem}</p>}
        <div className="psect-header pt-submit">
          <small>
            <CalendarDays size={16} />
            <bdi>{goal.title}</bdi> · {zone}
          </small>
          <button className="psect-primary" disabled={busy || !name || invalid || invalidExtras(extras)}>
            {created ? t("projects.save") : submit}
          </button>
        </div>
      </form>
    </Modal>
  );
}
