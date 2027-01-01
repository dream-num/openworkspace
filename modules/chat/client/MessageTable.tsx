import { useT } from "@open-workspace/client-core/i18n";
import { Maximize, X } from "@open-workspace/client-core/ui/icons";
import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";

// The preview gets its own scroll position. Never move or clone the live DOM:
// the same safe Markdown renderer supplies the cells in both places.
export function MessageTable({ children }: { children: ReactNode }) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const [overflow, setOverflow] = useState(false);
  const [open, setOpen] = useState(false);
  useLayoutEffect(() => {
    const viewport = box.current!;
    const measure = () =>
      setOverflow(viewport.scrollWidth > viewport.clientWidth || viewport.scrollHeight > viewport.clientHeight);
    const observer = new ResizeObserver(measure);
    observer.observe(viewport);
    observer.observe(viewport.firstElementChild!);
    measure();
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (!open) return;
    const preview = dialog.current!;
    preview.showModal();
    return () => preview.close();
  }, [open]);
  function dismiss() {
    dialog.current?.close();
    setOpen(false);
    trigger.current?.focus({ preventScroll: true });
  }
  return (
    <div className="ch-message-table">
      {(overflow || open) && (
        <div className="ch-table-tools">
          <button
            ref={trigger}
            type="button"
            aria-label={t("chat.expandTable")}
            title={t("chat.expandTable")}
            aria-haspopup="dialog"
            onClick={(event) => {
              event.stopPropagation();
              setOpen(true);
            }}
          >
            <Maximize size={18} aria-hidden="true" />
          </button>
        </div>
      )}
      <div className="ch-table" ref={box}>
        <table>{children}</table>
      </div>
      {open &&
        createPortal(
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- Escape uses the native cancel event. Only a backdrop click dismisses the dialog.
          <dialog
            ref={dialog}
            className="ch-table-preview"
            aria-label={t("chat.tablePreview")}
            onCancel={(event) => {
              event.preventDefault();
              dismiss();
            }}
            onClick={(event) => {
              event.stopPropagation();
              if (event.target === event.currentTarget) dismiss();
            }}
          >
            <div>
              <header>
                <strong>{t("chat.tablePreview")}</strong>
                <button type="button" aria-label={t("chat.close")} title={t("chat.close")} onClick={dismiss}>
                  <X size={20} aria-hidden="true" />
                </button>
              </header>
              <div className="ch-table ch-text">
                <table>{children}</table>
              </div>
            </div>
          </dialog>,
          document.body,
        )}
    </div>
  );
}
