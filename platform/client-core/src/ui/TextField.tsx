import { useId, useMemo } from "react";
import type { InputHTMLAttributes, Ref } from "react";
import { useLocale, useT } from "../i18n";
import "./local-date.css";
import { useLocalizationPreferences } from "../localization";

export interface TextFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size"> {
  label?: string;
  hint?: string;
  error?: string;
  inputRef?: Ref<HTMLInputElement>;
}

/** Shared single-line text input (U7a), keeping native form semantics and accessible hint/error descriptions. */
export function TextField({
  label,
  hint,
  error,
  id,
  className = "",
  inputRef,
  "aria-describedby": describedBy,
  ...rest
}: TextFieldProps) {
  const generated = useId();
  const fieldId = id ?? generated;
  const hintId = hint ? `${fieldId}-hint` : undefined;
  const errorId = error ? `${fieldId}-error` : undefined;
  const described = [describedBy, errorId, hintId].filter(Boolean).join(" ") || undefined;
  const input = (
    <input
      {...rest}
      id={fieldId}
      ref={inputRef}
      className={`ow-ui-input ${className}`.trim()}
      aria-invalid={error ? true : rest["aria-invalid"]}
      aria-describedby={described}
    />
  );
  if (!label && !hint && !error) return input;
  return (
    <div className="ow-ui-field">
      {label && (
        <label className="ow-ui-field-label" htmlFor={fieldId}>
          {label}
        </label>
      )}
      {input}
      {hint && (
        <span className="ow-ui-field-hint" id={hintId}>
          {hint}
        </span>
      )}
      {error && (
        <span className="ow-ui-field-error" id={errorId} role="alert">
          {error}
        </span>
      )}
    </div>
  );
}

/** Preserve native picking and keyboard editing. Format wall-clock fields
 * without converting a date or local time through the device's time zone. */
export function LocalDateField(
  props: InputHTMLAttributes<HTMLInputElement> & {
    type: "date" | "datetime-local" | "time";
    value: string;
  },
) {
  const context = useLocalizationPreferences()?.context;
  const locale = useLocale();
  const t = useT();
  const { type, value } = props;
  const formatted = useMemo(() => {
    if (!value) return;
    const at = Date.parse((type === "time" ? "2000-01-01T" + value : type === "date" ? value + "T00:00" : value) + "Z");
    if (!Number.isFinite(at)) return;
    return new Intl.DateTimeFormat(context?.formatLocale ?? locale, {
      timeZone: "UTC",
      hourCycle: context?.hourCycle,
      numberingSystem: context?.numberingSystem,
      ...(type !== "time" && { year: "numeric", month: "2-digit", day: "2-digit" }),
      ...(type !== "date" && { hour: "2-digit", minute: "2-digit" }),
    }).format(at);
  }, [value, type, context, locale]);
  return (
    <span className="ow-local-date">
      <input {...props} lang={context?.formatLocale ?? locale} />
      <span aria-hidden="true" data-empty={!formatted}>
        {formatted || t(type === "time" ? "workspace.time.choose" : "workspace.date.choose")}
      </span>
    </span>
  );
}
