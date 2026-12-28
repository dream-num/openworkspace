import { addDays, addMonths, calendarDays, daysBetween, isPlainDate, weekDayOf } from "@open-workspace/intl/time";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useFormFactor } from "../formFactor";
import { useLocale, useT } from "../i18n";
import { displayNumber, displayTimeZone, useLocalizationPreferences } from "../localization";
import { composing } from "../text";
import { Button } from "./Button";
import { IconButton } from "./IconButton";
import { CalendarDays, ChevronLeft, ChevronRight } from "./icons";
import { Popover } from "./Popover";
import { LocalDateField } from "./TextField";
import "./date-range-field.css";

type Mode = "single" | "range";

interface RangeProps {
  edge: "start" | "end";
  start: string;
  end: string;
  timeZone?: string;
  defaultMode?: Mode;
  min?: string;
  max?: string;
  summary?: (first: string, last: string) => string | undefined;
  onRange: (first: string, last: string) => void;
  onClear?: () => void;
}

interface FieldProps extends RangeProps {
  label: string;
  className?: string;
  inputClassName?: string;
  name?: string;
  limitStart?: boolean;
  showLabel?: boolean;
  withTime?: boolean;
  required?: boolean;
  disabled?: boolean;
  onChange: (value: string) => void;
}

// Keep native segmented keyboard entry. The calendar works with civil days only,
// so a date choice never converts the caller's times through the device zone.
export function DateRangeField({
  label,
  showLabel,
  withTime,
  required,
  disabled,
  onChange,
  className,
  inputClassName,
  name,
  limitStart,
  ...range
}: FieldProps) {
  const t = useT(),
    id = useId();
  const [open, setOpen] = useState(false);
  const start = range.edge === "start";
  const first = range.start.slice(0, 10);
  const last = range.end.slice(0, 10);
  const minimum = !start && !withTime && first ? first : range.min;
  return (
    <div className={className ? "ow-range-field " + className : "ow-range-field"}>
      {showLabel && <label htmlFor={id}>{label}</label>}
      <div className="ow-range-input">
        <LocalDateField
          id={id}
          name={name}
          className={inputClassName}
          type={withTime ? "datetime-local" : "date"}
          aria-label={label}
          required={required}
          disabled={disabled}
          min={minimum}
          max={start && limitStart && last ? last : range.max}
          value={start ? range.start : range.end}
          onChange={(event) => onChange(event.target.value)}
        />
        {!disabled && (
          <Popover
            open={open}
            onOpenChange={setOpen}
            align={start ? "start" : "end"}
            className="ow-range-popup"
            triggerClassName="ow-range-trigger"
            trigger={<CalendarDays size={18} aria-hidden />}
            triggerLabel={t(start ? "workspace.range.start" : "workspace.range.end")}
          >
            {open && <RangeCalendar {...range} start={first} end={last} close={() => setOpen(false)} />}
          </Popover>
        )}
      </div>
    </div>
  );
}

/** A pair for forms with date-only bounds. Typing still allows an open-ended filter. */
export function DateRangeFields({
  startLabel,
  endLabel,
  startName,
  endName,
  startDisabled,
  endDisabled,
  onRange,
  ...props
}: Omit<FieldProps, "label" | "edge" | "onChange" | "withTime" | "name" | "disabled"> & {
  startLabel: string;
  endLabel: string;
  startName?: string;
  endName?: string;
  startDisabled?: boolean;
  endDisabled?: boolean;
}) {
  function change(first: string, last: string) {
    onRange(startDisabled ? props.start : first, endDisabled ? props.end : last);
  }
  return (
    <>
      <DateRangeField
        {...props}
        showLabel
        edge="start"
        name={startName}
        label={startLabel}
        disabled={startDisabled}
        onRange={change}
        onChange={(value) => change(value, props.end)}
      />
      <DateRangeField
        {...props}
        showLabel
        edge="end"
        name={endName}
        label={endLabel}
        disabled={endDisabled}
        onRange={change}
        onChange={(value) => change(props.start, value)}
      />
    </>
  );
}

const monthOf = (day: string) => day.slice(0, 8) + "01";
const noon = (day: string) => Date.parse(day + "T12:00:00Z");

function RangeCalendar({
  edge,
  start,
  end,
  defaultMode = "range",
  timeZone,
  min,
  max,
  summary,
  onRange,
  onClear,
  close,
}: RangeProps & { close(): void }) {
  const t = useT(),
    locale = useLocale();
  const context = useLocalizationPreferences()?.context;
  const formatLocale = context?.formatLocale ?? locale;
  const firstDay = context?.firstDayOfWeek ?? 7;
  const [today] = useState(() => calendarDays(timeZone ?? displayTimeZone()).today);
  const [mode, setMode] = useState<Mode>(edge === "end" && start ? "range" : defaultMode);
  const dual = useFormFactor() === "desktop" && mode === "range";
  const fixedStart = edge === "end" && !!start && mode === "range";
  const earliest = fixedStart ? start : min;
  const clamp = (date: string) => (earliest && date < earliest ? earliest : max && date > max ? max : date);
  const [cursor, setCursor] = useState(() => clamp((edge === "end" && end) || start || end || today));
  const [month, setMonth] = useState(() =>
    dual && fixedStart && monthOf(cursor) !== monthOf(start) ? addMonths(monthOf(cursor), -1) : monthOf(cursor),
  );
  const [anchor, setAnchor] = useState(fixedStart ? start : "");
  const [preview, setPreview] = useState("");
  const current = useRef<HTMLButtonElement>(null);
  const lastMonth = dual ? addMonths(month, 1) : month;
  const visible = (day: string) => monthOf(day) >= month && monthOf(day) <= lastMonth;
  // A resize can remove the second month. Keep the active day reachable by keyboard.
  const [cursorMonth, setCursorMonth] = useState([dual, cursor] as const);
  if (!Object.is(cursorMonth[0], dual) || !Object.is(cursorMonth[1], cursor)) {
    setCursorMonth([dual, cursor] as const);
    if (!dual) setMonth(monthOf(cursor));
  }
  useEffect(() => {
    current.current?.focus({ preventScroll: true });
  }, [cursor, dual]);

  const grids = useMemo(() => {
    const format = (options: Intl.DateTimeFormatOptions) =>
      new Intl.DateTimeFormat(formatLocale, { ...options, timeZone: "UTC" }).format;
    const weekday = format({ weekday: "narrow" }),
      full = format({ dateStyle: "full" });
    const title = format({ month: "long", year: "numeric" });
    return (dual ? [month, lastMonth] : [month]).map((firstOfMonth) => {
      const first = addDays(firstOfMonth, -((weekDayOf(firstOfMonth) - firstDay + 7) % 7));
      const days = Array.from({ length: 42 }, (_, i) => {
        const day = addDays(first, i);
        const outside = monthOf(day) !== firstOfMonth;
        // Adjacent grids must never expose two controls for the same date.
        if (outside && dual) return;
        return { day, outside, label: full(noon(day)), number: displayNumber(Number(day.slice(8))) };
      });
      return {
        title: title(noon(firstOfMonth)),
        days,
        headings: Array.from({ length: 7 }, (_, i) => weekday(noon(addDays(first, i)))),
      };
    });
  }, [month, lastMonth, dual, firstDay, formatLocale]);

  function changeMode(next: Mode) {
    if (mode === next) return;
    setMode(next);
    setAnchor(next === "range" && edge === "end" ? start : "");
    setPreview("");
    setMonth(monthOf(cursor));
  }
  function navigate(delta: number) {
    // Browsing a month is not a request to extend the selection to the focused day.
    const next = addMonths(month, delta);
    setPreview("");
    setMonth(next);
    setCursor(clamp(addMonths(cursor, delta)));
  }
  function pick(day: string) {
    if (mode === "single") onRange(day, day);
    else if (!anchor) {
      setAnchor(day);
      setPreview("");
      setCursor(day);
      return;
    } else if (day < anchor) onRange(day, anchor);
    else onRange(anchor, day);
    close();
  }
  const from = anchor || start;
  const to = mode === "single" ? from : anchor ? preview || (fixedStart ? end : "") : end;
  const [first, last] = to && to < from ? [to, from] : [from, to];
  const span = first && last && isPlainDate(first) && isPlainDate(last);
  const crossYear = first.slice(0, 4) !== (last || first).slice(0, 4);
  const dates = useMemo(
    () =>
      new Intl.DateTimeFormat(formatLocale, {
        month: "short",
        day: "numeric",
        timeZone: "UTC",
        year: crossYear ? "numeric" : undefined,
      }),
    [formatLocale, crossYear],
  );
  const status =
    mode === "single" ? t("workspace.range.choose") : anchor ? t("workspace.range.end") : t("workspace.range.start");
  return (
    <div className="ow-range-calendar" data-dual={dual}>
      <div className="ow-range-toolbar">
        <fieldset className="ow-group" aria-label={t("workspace.range.mode")}>
          <Button size="sm" aria-pressed={mode === "single"} onClick={() => changeMode("single")}>
            {t("workspace.range.single")}
          </Button>
          <Button size="sm" aria-pressed={mode === "range"} onClick={() => changeMode("range")}>
            {t("workspace.range.interval")}
          </Button>
        </fieldset>
        <span>
          <output>{status}</output>
        </span>
      </div>
      <div className="ow-range-month" aria-live="polite">
        <IconButton
          icon={ChevronLeft}
          size="sm"
          label={t("workspace.range.previous")}
          disabled={!!earliest && month <= monthOf(earliest)}
          onClick={() => navigate(-1)}
        />
        {grids.map((grid) => (
          <strong key={grid.title}>{grid.title}</strong>
        ))}
        <IconButton
          icon={ChevronRight}
          size="sm"
          label={t("workspace.range.next")}
          disabled={!!max && lastMonth >= monthOf(max)}
          onClick={() => navigate(1)}
        />
      </div>
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Arrow key navigation across day buttons is delegated to their shared container. */}
      <div
        className="ow-range-months"
        onPointerLeave={() => setPreview("")}
        onKeyDown={(event) => {
          if (composing(event)) return;
          const step: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };
          const page = event.key === "PageUp" ? -1 : event.key === "PageDown" ? 1 : 0;
          if (!step[event.key] && !page) return;
          event.preventDefault();
          event.stopPropagation();
          const next = clamp(page ? addMonths(cursor, page) : addDays(cursor, step[event.key]));
          if (!visible(next)) setMonth(dual && next > cursor ? addMonths(monthOf(next), -1) : monthOf(next));
          setCursor(next);
          setPreview(anchor && !page ? next : "");
        }}
      >
        {grids.map((grid) => (
          <fieldset key={grid.title} className="ow-group ow-range-days" aria-label={grid.title}>
            {grid.headings.map((name, index) => (
              <span key={index}>{name}</span>
            ))}
            {grid.days.map((cell, index) => {
              if (!cell) return <i key={index} aria-hidden />;
              const { day, label, outside, number } = cell;
              const disabled = clamp(day) !== day;
              return (
                <button
                  key={day}
                  type="button"
                  ref={day === cursor ? current : undefined}
                  tabIndex={day === cursor ? 0 : -1}
                  aria-label={label}
                  aria-current={day === today ? "date" : undefined}
                  aria-pressed={day === from || (day === to && !preview)}
                  disabled={disabled}
                  data-date={day}
                  data-outside={outside || undefined}
                  data-between={(first && last && first < day && day < last) || undefined}
                  data-preview={(day === preview && day !== anchor) || undefined}
                  data-edge={
                    first && last && first !== last
                      ? day === first
                        ? "first"
                        : day === last
                          ? "last"
                          : undefined
                      : undefined
                  }
                  onPointerMove={(event) => {
                    if (anchor && !disabled && event.pointerType !== "touch") setPreview(day);
                  }}
                  onClick={() => pick(day)}
                >
                  <b>{number}</b>
                </button>
              );
            })}
          </fieldset>
        ))}
      </div>
      <div className="ow-range-footer">
        <div>
          {first && <span>{span ? dates.formatRange(noon(first), noon(last)) : dates.format(noon(first))}</span>}
          {span && (
            <strong>
              {summary?.(first, last) ?? t("workspace.range.days", { count: daysBetween(first, last) + 1 })}
            </strong>
          )}
        </div>
        {onClear && (start || end) && (
          <Button
            size="sm"
            onClick={() => {
              onClear();
              close();
            }}
          >
            {t("workspace.range.clear")}
          </Button>
        )}
      </div>
    </div>
  );
}
