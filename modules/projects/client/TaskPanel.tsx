import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { useGridResize } from "@open-workspace/client-core/ui/DataGrid";
import { Columns2, Minimize } from "@open-workspace/client-core/ui/icons";
import { useId, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";

// Keep the table accessible while inspecting a task. Small screens and calendar
// layouts retain the workspace modal and its focus management.
export function TaskPanel({
  title,
  children,
  onClose,
  pending,
  panel,
  navigation,
  previous,
  next,
  dismiss,
}: {
  title: string;
  children: ReactNode;
  navigation: ReactNode;
  dismiss: ReactNode;
  onClose(): void;
  previous?(): void;
  next?(): void;
  pending: boolean;
  panel?: { width: number; set(width: number): void };
}) {
  const t = useT();
  const id = useId();
  const host = useRef<HTMLDialogElement>(null);
  const [half, expand] = useState(false);
  const [viewport, setViewport] = useState(innerWidth);
  useLayoutEffect(() => {
    const update = () => setViewport(innerWidth);
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  const docked = viewport >= 1100 && !!panel;
  const canExpand = docked && panel.width < Math.floor(viewport / 2);
  const expanded = canExpand && half;
  const action = t(expanded ? "projects.work.restorePanel" : "projects.work.halfPanel");
  const max = Math.min(760, Math.floor(viewport * 0.55));
  const resize = useGridResize(host, 400, Math.max(400, max), (_, width) => panel?.set(width), "start");
  useLayoutEffect(() => {
    const node = host.current;
    if (!node) return;
    const active = document.activeElement;
    node.focus({ preventScroll: true });
    return () => {
      if (active instanceof HTMLElement && active.isConnected) active.focus({ preventScroll: true });
    };
  }, [docked]);
  useLayoutEffect(() => {
    const node = host.current;
    if (!node || !pending) return;
    const background = Array.from(node.parentElement!.children).filter(
      (el): el is HTMLElement => el !== node && el instanceof HTMLElement && !el.inert,
    );
    for (const el of background) el.inert = true;
    return () => {
      for (const el of background) el.inert = false;
    };
  }, [pending, docked]);
  useLayoutEffect(() => {
    const parent = host.current?.parentElement;
    if (!parent || !resize.preview) return;
    parent.style.setProperty("--pw-panel-preview", resize.preview.width + "px");
    return () => {
      parent.style.removeProperty("--pw-panel-preview");
    };
  }, [resize.preview]);
  const content = (
    <>
      <div className="pw-nav pw-inline">
        {navigation}
        {canExpand && (
          <button
            type="button"
            aria-label={action}
            title={action}
            aria-pressed={expanded}
            onClick={() => expand(!expanded)}
          >
            {expanded ? <Minimize size={18} /> : <Columns2 size={18} />}
          </button>
        )}
        {dismiss}
      </div>
      {children}
    </>
  );
  const className = "psect-dialog pt-composer pw-drawer";
  if (!docked)
    return (
      <Dialog title={title} className={className} onClose={onClose}>
        {content}
      </Dialog>
    );
  return (
    <dialog
      open
      aria-labelledby={id}
      ref={host}
      data-expanded={expanded}
      className={"app-dialog pw-inspector " + className}
      onKeyDown={(e) => {
        if (e.defaultPrevented || e.nativeEvent.isComposing || !e.currentTarget.contains(e.target as Node)) return;
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          if (expanded) expand(false);
          else onClose();
          return;
        }
        if (pending || e.target !== e.currentTarget) return;
        if (e.key === "ArrowUp" && previous) {
          e.preventDefault();
          previous();
        }
        if (e.key === "ArrowDown" && next) {
          e.preventDefault();
          next();
        }
      }}
    >
      <h2 id={id}>{title}</h2>
      {content}
      {!expanded && (
        <div
          // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- This adjustable splitter handles pointer and keyboard input.
          role="separator"
          aria-label={t("projects.work.resizePanel")}
          aria-orientation="vertical"
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- A focusable splitter exposes keyboard resizing.
          tabIndex={0}
          aria-valuemin={400}
          aria-valuemax={max}
          aria-valuenow={resize.preview?.width ?? Math.min(panel.width, max)}
          className="pw-panel-resize"
          data-active={!!resize.preview}
          onPointerDown={(e) => resize.begin(e, "panel", host.current!.offsetWidth)}
          onKeyDown={(e) => resize.step(e, "panel", host.current!.offsetWidth)}
        />
      )}
    </dialog>
  );
}
