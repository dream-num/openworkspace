import { useSession } from "@open-workspace/client-core/account";
import { appById, turnedOff } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { displayFormats } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { SlidersHorizontal } from "@open-workspace/client-core/ui/icons";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { AgentStatus } from "@open-workspace/copilot-contracts";
import type { WeekDay } from "@open-workspace/core/localization";
import type { BusinessCalendarRules, WorkingHours as Period } from "@open-workspace/intl/business";
import { useEffect, useRef, useState } from "react";

interface Calendar {
  owner: { kind: string };
  version: number;
  rules: BusinessCalendarRules;
}

const week: WeekDay[] = [1, 2, 3, 4, 5, 6, 7];
type Draft = Omit<BusinessCalendarRules, "hours"> & { hours: (Period & { id: number })[] };

/** Calendar returns only the caller's personal rules alongside organization and resource calendars. */
export function WorkingHours({ hours, refresh }: { hours: AgentStatus["hours"]; refresh: () => Promise<void> }) {
  const t = useT();
  const session = useSession();
  const calendar = appById("calendar");
  const available = calendar && !turnedOff(calendar, session?.servicesOff);
  const actions = usePendingAction();
  const [draft, setDraft] = useState<{ version: number; rules: Draft }>();
  const [problem, setProblem] = useState("");
  const editButton = useRef<HTMLButtonElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const editing = !!draft;
  const wasEditing = useRef(false);
  useEffect(() => {
    if (actions.pending || wasEditing.current === editing) return;
    wasEditing.current = editing;
    // Never take focus back if the person moved elsewhere during the request.
    if (document.activeElement !== document.body) return;
    if (editing) form.current?.querySelector("input")?.focus();
    else editButton.current?.focus();
  }, [editing, actions.pending]);

  const formats = displayFormats();
  // 2024-01-01 was a Monday. These are plain dates in every zone.
  const weekday = (day: number) => formats?.plainDate(`2024-01-0${day}`, { weekday: "short" }) ?? String(day);
  const time = (value: string) => formats?.plainTime(value) ?? value;
  const periods = hours.hours.map(({ start, end }) => `${time(start)}–${time(end)}`).join(", ");
  const days = hours.workingDays.map(weekday).join(", ");
  const summary =
    hours.source === "default"
      ? t("copilot.work.hoursDefault", { hours: periods, zone: hours.timeZone })
      : t("copilot.work.hoursCalendar", {
          hours: days && periods ? `${days} · ${periods}` : t("copilot.work.hoursEmpty"),
          zone: hours.timeZone,
        });

  async function edit() {
    setProblem("");
    try {
      const calendars = await callCapability<Calendar[]>("calendar.businesscalendar.list");
      const own = calendars.find((item) => item.owner.kind === "person");
      const rules = own?.rules ?? {
        timeZone: hours.timeZone,
        workingDays: week.filter((day) => hours.workingDays.includes(day)),
        hours: hours.hours,
        holidays: [],
        exceptions: [],
      };
      setDraft({
        version: own?.version ?? 0,
        rules: { ...rules, hours: rules.hours.map(({ start, end }, id) => ({ start, end, id })) },
      });
    } catch (failure) {
      setProblem(errorText(failure));
    }
  }

  const rules = draft?.rules;
  const sorted = rules?.hours.map(({ start, end }) => [start.slice(0, 5), end.slice(0, 5)]);
  sorted?.sort(([left], [right]) => left.localeCompare(right));
  const valid =
    rules?.workingDays.length &&
    sorted?.length &&
    sorted.every(([start, end], index) => start && start < end && (!index || sorted[index - 1][1] <= start));
  function change(update: Partial<Draft>) {
    if (draft) setDraft({ ...draft, rules: { ...draft.rules, ...update } });
    setProblem("");
  }
  async function save() {
    if (!draft || !valid) return;
    setProblem("");
    try {
      // Keep exceptions, holidays and effective dates, and reject edits to an older version.
      const periodsToSave = draft.rules.hours.map(({ start, end }) => ({ start, end }));
      await callCapability("calendar.workinghours.save", {
        rules: { ...draft.rules, hours: periodsToSave },
        expectedVersion: draft.version,
      });
      setDraft(undefined);
      await refresh();
    } catch (failure) {
      setProblem(errorText(failure));
    }
  }

  return (
    <>
      <div className="ag-setting-row">
        <div>
          <h3 id="ag-settings">
            <SlidersHorizontal size={20} aria-hidden />
            {t("copilot.work.settingsTitle")}
          </h3>
          <p>{rules ? t("copilot.work.hoursHelp", { zone: rules.timeZone }) : summary}</p>
        </div>
        {available && !rules && (
          <Button ref={editButton} variant="outlined" {...actions.click("edit", edit)}>
            {t("copilot.work.hoursEdit")}
          </Button>
        )}
      </div>
      {rules && (
        <form
          ref={form}
          className="ag-hours"
          onSubmit={(event) => {
            event.preventDefault();
            void actions.run("save", save);
          }}
        >
          <fieldset className="ow-group ag-buttons" aria-label={t("copilot.work.hoursDays")}>
            {week.map((day) => (
              <label key={day} className="ag-check">
                <Checkbox
                  checked={rules.workingDays.includes(day)}
                  disabled={!!actions.pending}
                  onChange={(event) =>
                    change({
                      workingDays: week.filter((value) =>
                        value === day ? event.target.checked : rules.workingDays.includes(value),
                      ),
                    })
                  }
                />
                {weekday(day)}
              </label>
            ))}
          </fieldset>
          {rules.hours.map((slot) => (
            <div key={slot.id} className="ag-hours-slot">
              {(["start", "end"] as const).map((edge) => (
                <TextField
                  key={edge}
                  type="time"
                  required
                  disabled={!!actions.pending}
                  label={t(edge === "start" ? "copilot.work.hoursStart" : "copilot.work.hoursEnd")}
                  value={slot[edge].slice(0, 5)}
                  onChange={(event) =>
                    change({
                      hours: rules.hours.map((item) =>
                        item === slot ? { ...item, [edge]: event.target.value } : item,
                      ),
                    })
                  }
                />
              ))}
              {rules.hours.length > 1 && (
                <Button
                  type="button"
                  disabled={!!actions.pending}
                  onClick={() => change({ hours: rules.hours.filter((item) => item !== slot) })}
                >
                  {t("copilot.work.hoursRemove")}
                </Button>
              )}
            </div>
          ))}
          {!valid && (
            <p className="cp-error" role="alert">
              {t("copilot.work.hoursInvalid")}
            </p>
          )}
          <div className="ag-buttons">
            {rules.hours.length < 12 && (
              <Button
                type="button"
                disabled={!!actions.pending}
                onClick={() => {
                  const id = (rules.hours.at(-1)?.id ?? -1) + 1;
                  change({ hours: [...rules.hours, { id, start: "", end: "" }] });
                }}
              >
                {t("copilot.work.hoursAdd")}
              </Button>
            )}
            <Button
              type="button"
              disabled={!!actions.pending}
              onClick={() => {
                setDraft(undefined);
                setProblem("");
                // A rejected save may mean another client changed the schedule.
                if (problem) void refresh();
              }}
            >
              {t("copilot.bp29.common.cancel")}
            </Button>
            <Button type="submit" variant="outlined" {...actions.button("save", !valid)}>
              {t("copilot.profile.save")}
            </Button>
          </div>
        </form>
      )}
      {problem && (
        <p className="cp-error" role="alert">
          {problem}
        </p>
      )}
    </>
  );
}
