import type { ReactNode } from "react";

export interface SnackbarProps {
  message: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
  className?: string;
}

/** Shared transient status toast (U7a) announced politely to assistive technology. */
export function Snackbar({ message, actionLabel, onAction, className = "" }: SnackbarProps) {
  return (
    <output className={`ow-ui-snackbar ${className}`.trim()}>
      <span className="ow-ui-snackbar-text">{message}</span>
      {actionLabel && onAction && (
        <button type="button" className="ow-ui-snackbar-action" onClick={onAction}>
          {actionLabel}
        </button>
      )}
    </output>
  );
}
