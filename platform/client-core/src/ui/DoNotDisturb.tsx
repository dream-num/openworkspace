import { createTimeService, epochMilliseconds } from "@open-workspace/intl/time";
import { useEffect, useId, useState } from "react";
import type { FormEvent } from "react";
import { useLocale, useT } from "../i18n";
import { displayFormats, displayNumber, displayTimeZone } from "../localization";
import { displayDate } from "../model";
import { errorText } from "../shell";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { ChevronRight, Moon } from "./icons";
import { Radio } from "./Radio";
import { LocalDateField } from "./TextField";
import "./DoNotDisturb.css";

const time = createTimeService();
const minute = 60_000;

function customDeadline(end: string, zone: string) {
  try {
    const result = time.resolve(end, zone);
    return result.kind === "exact" ? epochMilliseconds(result.instant) : undefined;
  } catch {
    // An incomplete date or a zone offset beyond the supported instant range has no deadline.
    return undefined;
  }
}

// Only the open menu or dialog needs minute ticks. The session listens for the actual expiry.
function useMinuteClock() {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const tick = () => setNow(Date.now());
    const timer = window.setInterval(tick, minute);
    window.addEventListener("focus", tick);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", tick);
    };
  }, []);
  return now;
}

function Remaining({ until }: { until: number }) {
  const t = useT();
  const now = useMinuteClock();
  const total = Math.ceil((until - now) / minute);
  if (total <= 0) return null;
  const hours = displayNumber(Math.floor(total / 60));
  const minutes = displayNumber(total % 60);
  if (total < 60) return t("workspace.quiet.minutesLeft", { minutes });
  if (total % 60 === 0) return t("workspace.quiet.hoursLeft", { hours });
  return t("workspace.quiet.hoursMinutesLeft", { hours, minutes });
}

export function DoNotDisturbEntry({ until, onOpen }: { until: number | null; onOpen?(): void }) {
  const t = useT();
  return (
    <div className="account-card ow-ui-quiet-menu">
      <button
        type="button"
        className="account-row"
        aria-haspopup="dialog"
        aria-busy={!onOpen}
        disabled={!onOpen}
        onClick={onOpen}
      >
        <Moon size={20} filled={!!until} />
        <span className="account-row-label">{t(until ? "workspace.doNotDisturbOn" : "workspace.doNotDisturb")}</span>
        {until && (
          <small>
            <Remaining until={until} />
          </small>
        )}
        <ChevronRight size={16} className="account-chevron ow-mirror" />
      </button>
    </div>
  );
}

export function DoNotDisturbDialog({
  until,
  focusUntil,
  durations,
  onClose,
  onSave,
}: {
  until: number | null;
  durations: readonly number[];
  focusUntil?: number;
  onClose(): void;
  onSave(until: number | null): Promise<void>;
}) {
  const t = useT();
  const locale = useLocale();
  const zone = displayTimeZone();
  const now = useMinuteClock();
  const group = useId();
  const [duration, setDuration] = useState<number | "custom" | undefined>(until ? undefined : durations[0]);
  const [end, setEnd] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<{ message: string; invalid?: boolean }>();
  const day = displayFormats()?.day;
  const resumeTime = (at: number) =>
    displayDate(
      at,
      locale,
      day && day(at) === day(now)
        ? { hour: "numeric", minute: "2-digit" }
        : { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" },
    );

  async function save(pausedUntil: number | null) {
    if (busy) return;
    setError(undefined);
    setBusy(true);
    try {
      await onSave(pausedUntil);
      onClose();
    } catch (failure) {
      setError({ message: errorText(failure) });
      setBusy(false);
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (duration === undefined) return;
    const now = Date.now();
    const deadline = duration === "custom" ? customDeadline(end, zone) : now + duration * minute;
    if (deadline === undefined || deadline <= now) {
      setError({ message: t("workspace.quiet.invalid"), invalid: true });
      return;
    }
    void save(deadline);
  }

  return (
    <Dialog
      open
      className="ow-ui-quiet-dialog"
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
      title={
        <>
          <Moon size={24} filled={!!until || !!focusUntil} />
          {t("workspace.doNotDisturb")}
        </>
      }
      closeLabel={t("workspace.close")}
      actions={
        <>
          {until && (
            <Button className="ow-ui-quiet-resume" disabled={busy} onClick={() => void save(null)}>
              {t(focusUntil ? "workspace.quiet.endManual" : "workspace.resumeNotifications")}
            </Button>
          )}
          <Button disabled={busy} onClick={onClose}>
            {t("workspace.cancel")}
          </Button>
          <Button type="submit" form={group} variant="filled" disabled={busy || duration === undefined}>
            {t(until ? "workspace.quiet.update" : "workspace.quiet.start")}
          </Button>
        </>
      }
    >
      {until ? (
        <p>{t(focusUntil ? "workspace.quiet.manual" : "workspace.quiet.active", { time: resumeTime(until) })}</p>
      ) : (
        !focusUntil && <p>{t("workspace.quiet.hint")}</p>
      )}
      {focusUntil && <p>{t("workspace.quiet.focus", { time: resumeTime(focusUntil) })}</p>}
      <form id={group} onSubmit={submit} noValidate onChange={() => setError(undefined)}>
        <fieldset disabled={busy} aria-label={t("workspace.doNotDisturb")}>
          {durations.map((value) => {
            const label =
              value % 60 === 0
                ? t("workspace.pauseDurationHours", { count: value / 60 })
                : t("workspace.pauseMinutes", { count: value });
            return (
              <label key={value} className="ow-ui-quiet-option">
                <Radio name={group} checked={duration === value} onChange={() => setDuration(value)} />
                <span>{label}</span>
                <small>{t("workspace.quiet.until", { time: resumeTime(now + value * minute) })}</small>
              </label>
            );
          })}
          <label className="ow-ui-quiet-option">
            <Radio name={group} checked={duration === "custom"} onChange={() => setDuration("custom")} />
            <span>{t("workspace.quiet.custom")}</span>
          </label>
          {duration === "custom" && (
            <div className="ow-ui-quiet-end">
              <label className="ow-ui-field-label" htmlFor={`${group}-end`}>
                {t("workspace.quiet.end", { zone })}
              </label>
              <LocalDateField
                id={`${group}-end`}
                className="ow-ui-input"
                type="datetime-local"
                value={end}
                aria-invalid={error?.invalid}
                aria-describedby={error?.invalid ? `${group}-error` : undefined}
                onChange={(event) => setEnd(event.target.value)}
              />
            </div>
          )}
        </fieldset>
        {error && (
          <p id={`${group}-error`} role="alert">
            {error.message}
          </p>
        )}
      </form>
    </Dialog>
  );
}
