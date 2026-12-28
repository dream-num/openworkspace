import { useLayoutEffect, useRef } from "react";
import type { ReactNode, RefObject } from "react";

/** Keep the list in the combobox's focus scope, above any scrolling or translated dialog. */
export function PeoplePopup({ anchor, children }: { anchor: RefObject<HTMLElement | null>; children: ReactNode }) {
  const popup = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const field = anchor.current;
    const panel = popup.current;
    if (!field || !panel?.showPopover) return;
    panel.showPopover();
    const viewport = window.visualViewport;
    const rtl = getComputedStyle(field).direction === "rtl";
    const gap = 4;
    const edge = 8;
    const position = () => {
      const rect = field.getBoundingClientRect();
      const left = (viewport?.offsetLeft ?? 0) + edge;
      const top = (viewport?.offsetTop ?? 0) + edge;
      const width = (viewport?.width ?? window.innerWidth) - 2 * edge;
      const height = (viewport?.height ?? window.innerHeight) - 2 * edge;
      const above = rect.top - gap - top;
      const below = top + height - rect.bottom - gap;
      // Choose a side independently of the result count, including while the request is pending.
      const up = below < 240 && above > below;
      const size = Math.min(rect.width, width);
      const x = rtl ? rect.right - size : rect.left;
      const style = panel.style;
      style.width = `${size}px`;
      style.left = `${Math.max(left, Math.min(x, left + width - size))}px`;
      style.top = up ? "auto" : `${rect.bottom + gap}px`;
      style.bottom = up ? `${window.innerHeight - rect.top + gap}px` : "auto";
      style.setProperty("--pp-space", `${Math.max(0, up ? above : below)}px`);
    };
    position();
    const resize = new ResizeObserver(position);
    resize.observe(field);
    const dialog = field.closest('[role="dialog"]');
    if (dialog) resize.observe(dialog);
    // A scrollable form can move the field out of sight without blurring it.
    const visibility = new IntersectionObserver(([entry]) => {
      panel.style.visibility = entry.isIntersecting ? "" : "hidden";
    });
    visibility.observe(field);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    viewport?.addEventListener("resize", position);
    viewport?.addEventListener("scroll", position);
    return () => {
      resize.disconnect();
      visibility.disconnect();
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
      viewport?.removeEventListener("resize", position);
      viewport?.removeEventListener("scroll", position);
      panel.hidePopover();
    };
  }, [anchor]);
  return (
    <div ref={popup} popover="manual" className="pp-popup">
      {children}
    </div>
  );
}
