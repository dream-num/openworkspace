import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import type { ReactNode, RefObject } from "react";
import { X } from "./icons";
import { useDialogEdits } from "./lifecycle";

export interface DialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title?: ReactNode;
  description?: ReactNode;
  actions?: ReactNode;
  closeLabel?: string;
  initialFocus?: RefObject<HTMLElement | null>;
  className?: string;
  children: ReactNode;
}

/** Shared modal dialog (U7a) with focus return and backdrop dismissal until the first edit. */
export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  actions,
  closeLabel,
  initialFocus,
  className = "",
  children,
}: DialogProps) {
  const { edited, onInput } = useDialogEdits(open);
  return (
    <BaseDialog.Root open={open} disablePointerDismissal={edited} onOpenChange={(next) => onOpenChange(next)}>
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className="ow-ui-dialog-backdrop" />
        <BaseDialog.Popup className={`ow-ui-dialog ${className}`.trim()} initialFocus={initialFocus} onInput={onInput}>
          {(title || closeLabel) && (
            <div className="ow-ui-dialog-head">
              {title && <BaseDialog.Title className="ow-ui-dialog-title">{title}</BaseDialog.Title>}
              {closeLabel && (
                <BaseDialog.Close className="ow-ui-icon-btn" aria-label={closeLabel} title={closeLabel}>
                  <X size={20} aria-hidden />
                </BaseDialog.Close>
              )}
            </div>
          )}
          {description && <BaseDialog.Description className="ow-ui-dialog-desc">{description}</BaseDialog.Description>}
          <div className="ow-ui-dialog-body">{children}</div>
          {actions && <div className="ow-ui-dialog-actions">{actions}</div>}
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
