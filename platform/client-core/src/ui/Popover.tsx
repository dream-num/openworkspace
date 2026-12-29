import { Popover as BasePopover } from "@base-ui/react/popover";
import type { ComponentPropsWithRef, ReactNode } from "react";

export interface PopoverProps {
  /** For controls rendered in a document picture-in-picture window. */
  ownerDocument?: Document;
  trigger: ReactNode;
  triggerLabel?: string;
  triggerClassName?: string;
  triggerProps?: Pick<ComponentPropsWithRef<"button">, "autoFocus" | "disabled" | "ref">;
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Only editors that stage a value until Save need to resist outside dismissal. */
  hasUnsavedChanges?: boolean;
  side?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  sideOffset?: number;
  className?: string;
  children: ReactNode;
}

/** Shared anchored popover (U7a) built on Base UI `Popover`, with automatic viewport collision avoidance. */
export function Popover({
  ownerDocument = typeof document === "undefined" ? undefined : document,
  trigger,
  triggerLabel,
  triggerClassName = "",
  triggerProps,
  open,
  defaultOpen,
  onOpenChange,
  hasUnsavedChanges,
  side = "bottom",
  align = "end",
  sideOffset = 6,
  className = "",
  children,
}: PopoverProps) {
  return (
    <BasePopover.Root
      open={open}
      defaultOpen={defaultOpen}
      onOpenChange={(next, details) => {
        if (!next && hasUnsavedChanges && (details.reason === "outside-press" || details.reason === "focus-out")) {
          details.cancel();
          return;
        }
        onOpenChange?.(next);
      }}
    >
      <BasePopover.Trigger
        {...triggerProps}
        className={`ow-ui-popover-trigger ${triggerClassName}`.trim()}
        aria-label={triggerLabel}
      >
        {trigger}
      </BasePopover.Trigger>
      <BasePopover.Portal container={ownerDocument?.body}>
        <BasePopover.Positioner
          className="ow-ui-popover-positioner"
          positionMethod="fixed"
          side={side}
          align={align}
          sideOffset={sideOffset}
          collisionBoundary={
            ownerDocument && typeof document !== "undefined" && ownerDocument !== document
              ? ownerDocument.documentElement
              : undefined
          }
          collisionPadding={8}
          collisionAvoidance={{ side: "flip", align: "shift", fallbackAxisSide: "none" }}
        >
          <BasePopover.Popup className={`ow-ui-popover ${className}`.trim()} aria-label={triggerLabel}>
            {children}
          </BasePopover.Popup>
        </BasePopover.Positioner>
      </BasePopover.Portal>
    </BasePopover.Root>
  );
}
