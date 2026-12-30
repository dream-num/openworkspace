import { useId } from "react";
import type { Ref, TextareaHTMLAttributes } from "react";
import { FieldError } from "./FieldError";

export interface TextAreaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  hint?: string;
  error?: string;
  errorSide?: "top" | "bottom";
  revealError?: boolean;
  textareaRef?: Ref<HTMLTextAreaElement>;
}

/** Shared multi-line text area (U7a), keeping native form semantics and accessible hint/error descriptions. */
export function TextArea({
  label,
  hint,
  error,
  errorSide,
  revealError,
  id,
  className = "",
  textareaRef,
  "aria-describedby": describedBy,
  ...rest
}: TextAreaProps) {
  const generated = useId();
  const fieldId = id ?? generated;
  const hintId = hint ? `${fieldId}-hint` : undefined;
  const errorId = error ? `${fieldId}-error` : undefined;
  const described = [describedBy, errorId, hintId].filter(Boolean).join(" ") || undefined;
  const area = (
    <textarea
      {...rest}
      id={fieldId}
      ref={textareaRef}
      className={`ow-ui-textarea ${className}`.trim()}
      aria-invalid={error ? true : rest["aria-invalid"]}
      aria-describedby={described}
    />
  );
  const feedback = error && <FieldError fieldId={fieldId} message={error} side={errorSide} reveal={revealError} />;
  if (!label && !hint)
    return (
      <>
        {area}
        {feedback}
      </>
    );
  return (
    <div className="ow-ui-field" data-ow-field-layer="">
      {label && (
        <label className="ow-ui-field-label" htmlFor={fieldId}>
          {label}
        </label>
      )}
      {area}
      {hint && (
        <span className="ow-ui-field-hint" id={hintId}>
          {hint}
        </span>
      )}
      {feedback}
    </div>
  );
}
