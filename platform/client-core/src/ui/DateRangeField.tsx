import { useEffect, useId, useMemo, useRef, useState } from "react";
import { addDays, addMonths, calendarDays, weekDayOf } from "@open-workspace/intl/time";
import { useLocale, useT } from "../i18n";
import { displayNumber, displayTimeZone, useLocalizationPreferences } from "../localization";
import { composing } from "../text";
import { Button } from "./Button";
import { IconButton } from "./IconButton";
import { CalendarDays, ChevronLeft, ChevronRight } from "./icons";
import { Popover } from "./Popover";
import "./date-range-field.css";

interface RangeProps {
  edge: "start" | "end";
  start: string;
  end: string;
  timeZone?: string;
  onRange: (first: string, last: string) => void;
  onClear?: () => void;
}

interface FieldProps extends RangeProps {
  label: string;
  showLabel?: boolean;
  withTime?: boolean;
  required?: boolean;
  disabled?: boolean;
  onChange: (value: string) => void;
}

// Keep native segmented keyboard entry. The calendar works with civil days only,
// so a date choice never converts the caller's times through the device zone.
export function DateRangeField({ label, showLabel, withTime, required, disabled, onChange, ...range }: FieldProps) {
  const t = useT(), id = useId();
  const [open, setOpen] = useState(false);
  const start = range.edge === "start";
  return <div className="ow-range-field">
    {showLabel && <label htmlFor={id}>{label}</label>}
    <div className="ow-range-input">
      <input id={id} type={withTime ? "datetime-local" : "date"} aria-label={label} required={required} disabled={disabled}
        min={!start && !withTime ? range.start : undefined} value={start ? range.start : range.end}
        onChange={event => onChange(event.target.value)}/>
      {!disabled && <Popover open={open} onOpenChange={setOpen} align={start ? "start" : "end"} className="ow-range-popup"
        triggerClassName="ow-range-trigger" trigger={<CalendarDays size={18} aria-hidden/>}
        triggerLabel={t(start ? "workspace.range.start" : "workspace.range.end")}>
        {open && <RangeCalendar {...range} start={range.start.slice(0, 10)} end={range.end.slice(0, 10)} close={() => setOpen(false)}/>}
      </Popover>}
    </div>
  </div>;
}

function RangeCalendar({ edge, start, end, timeZone, onRange, onClear, close }: RangeProps & { close: () => void }) {
  const t = useT(), locale = useLocale();
  const firstDay = useLocalizationPreferences()?.context.firstDayOfWeek ?? 7;
  const [today] = useState(() => calendarDays(timeZone ?? displayTimeZone()).today);
  const [cursor, setCursor] = useState((edge === "end" && end) || start || today);
  const [anchor, setAnchor] = useState(edge === "end" ? start : "");
  const [hover, setHover] = useState("");
  const current = useRef<HTMLButtonElement>(null);
  useEffect(() => { current.current?.focus({ preventScroll: true }); }, [cursor]);
  const month = cursor.slice(0, 8) + "01";
  const grid = useMemo(() => {
    const first = addDays(month, -((weekDayOf(month) - firstDay + 7) % 7));
    const format = (options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" }).format;
    const weekday = format({ weekday: "narrow" }), full = format({ dateStyle: "full" });
    const date = (day: string) => Date.parse(day + "T12:00:00Z");
    const days = Array.from({ length: 42 }, (_, i) => {
      const day = addDays(first, i);
      return { day, label: full(date(day)), number: displayNumber(Number(day.slice(8))) };
    });
    return {
      month: format({ month: "long", year: "numeric" })(date(month)),
      headings: days.slice(0, 7).map(({ day }) => weekday(date(day))),
      days,
    };
  }, [month, firstDay, locale]);
  const from = anchor || start;
  const to = anchor ? hover || cursor : end;
  function move(day: string) {
    setHover("");
    setCursor(day);
  }
  function pick(day: string) {
    if (!anchor) {
      setAnchor(day);
      move(day);
      return;
    }
    if (day < anchor) onRange(day, anchor);
    else onRange(anchor, day);
    close();
  }
  return <div className="ow-range-calendar" onKeyDown={event => {
    if (composing(event)) return;
    const step: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };
    if (!step[event.key] && event.key !== "PageUp" && event.key !== "PageDown") return;
    event.preventDefault();
    event.stopPropagation();
    move(step[event.key] ? addDays(cursor, step[event.key]) : addMonths(cursor, event.key === "PageUp" ? -1 : 1));
  }}>
    <div className="ow-range-month">
      <strong aria-live="polite">{grid.month}</strong>
      <IconButton icon={ChevronLeft} size="sm" label={t("workspace.range.previous")} onClick={() => move(addMonths(cursor, -1))}/>
      <IconButton icon={ChevronRight} size="sm" label={t("workspace.range.next")} onClick={() => move(addMonths(cursor, 1))}/>
    </div>
    <div className="ow-range-days" onPointerLeave={() => setHover("")}>
      {grid.headings.map((name, index) => <span key={index}>{name}</span>)}
      {grid.days.map(({ day, label, number }) => <button key={day} type="button" ref={day === cursor ? current : undefined} tabIndex={day === cursor ? 0 : -1}
        aria-label={label} aria-current={day === today ? "date" : undefined} aria-pressed={day === from || day === to}
        data-date={day} data-outside={day.slice(0, 7) !== month.slice(0, 7) || undefined}
        data-between={from && to && ((from < day && day < to) || (to < day && day < from)) || undefined}
        onPointerEnter={() => { if (anchor) setHover(day); }} onClick={() => pick(day)}>
        {number}
      </button>)}
    </div>
    <div className="ow-range-footer">
      <span role="status">{t(anchor ? "workspace.range.end" : "workspace.range.start")}</span>
      {onClear && (start || end) && <Button size="sm" onClick={() => { onClear(); close(); }}>{t("workspace.range.clear")}</Button>}
    </div>
  </div>;
}
