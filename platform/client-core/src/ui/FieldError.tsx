import { Tooltip } from "@base-ui/react/tooltip";
import { useLayoutEffect, useRef, useState } from "react";
import { composing } from "../text";
import { CircleAlert } from "./icons";
import "./field-error.css";

/** The description stays accessible after dismissal. The visual copy never occupies a form row. */
export function FieldError({
  fieldId,
  message,
  side = "bottom",
  reveal = false,
}: {
  fieldId: string;
  message: string;
  side?: "top" | "bottom";
  reveal?: boolean;
}) {
  const description = useRef<HTMLSpanElement>(null);
  const [anchor, setAnchor] = useState<HTMLElement>();
  useLayoutEffect(() => {
    const doc = description.current?.ownerDocument;
    const field = doc?.getElementById(fieldId);
    if (!doc || !field) return;
    const show = () => setAnchor(field);
    const hide = () => setAnchor(undefined);
    const hover = () => {
      if (!doc.activeElement?.matches('[aria-invalid="true"]')) show();
    };
    const leave = () => {
      if (doc.activeElement !== field) hide();
    };
    // Validation can first fail while the user is already typing.
    if (doc.activeElement === field) show();
    // An asynchronous rejection may arrive after the action button took focus.
    else if (reveal || field.matches(":hover")) hover();
    field.addEventListener("focus", show);
    field.addEventListener("blur", hide);
    field.addEventListener("pointerenter", hover);
    field.addEventListener("pointerleave", leave);
    doc.addEventListener("focusin", leave);
    return () => {
      field.removeEventListener("focus", show);
      field.removeEventListener("blur", hide);
      field.removeEventListener("pointerenter", hover);
      field.removeEventListener("pointerleave", leave);
      doc.removeEventListener("focusin", leave);
    };
  }, [fieldId, reveal]);
  useLayoutEffect(() => {
    if (!anchor) return;
    const dismiss = (event: KeyboardEvent) => {
      if (composing(event) || event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      setAnchor(undefined);
    };
    const doc = anchor.ownerDocument;
    doc.addEventListener("keydown", dismiss, true);
    return () => doc.removeEventListener("keydown", dismiss, true);
  }, [anchor]);
  return (
    <>
      <span id={fieldId + "-error"} ref={description} hidden>
        {message}
      </span>
      {anchor && (
        <Tooltip.Root open>
          <Tooltip.Portal
            className="ow-field-error-portal"
            container={anchor.closest<HTMLElement>("[data-ow-field-layer], dialog[open]") ?? anchor.ownerDocument.body}
          >
            <Tooltip.Positioner
              anchor={anchor}
              positionMethod="fixed"
              className="ow-field-error-layer"
              side={side}
              align="end"
              sideOffset={6}
              collisionPadding={8}
            >
              <Tooltip.Popup className="ow-field-error-bubble" role="alert">
                <CircleAlert size={16} aria-hidden="true" />
                <span>{message}</span>
              </Tooltip.Popup>
            </Tooltip.Positioner>
          </Tooltip.Portal>
        </Tooltip.Root>
      )}
    </>
  );
}
