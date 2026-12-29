import { useState } from "react";
import type { FormEvent } from "react";

// For a newly opened editor or dialog whose initiating control handed focus to it.
export function focusOnMount(element: HTMLElement | null) {
  element?.focus();
}

/** Protect this opening after the first edit, including a cleared value. Never retain field contents. */
export function useDialogEdits(open = true) {
  const [edited, setEdited] = useState(false);
  if (!open && edited) setEdited(false);

  // Bubble so controlled fields can process the same edit before the dialog renders again.
  function onInput({ target, currentTarget }: FormEvent<HTMLElement>) {
    if (edited || !(target instanceof Element)) return;
    // React also delivers input from nested dialogs and portals. A picker's search is transient.
    if (target.closest('dialog, [role="dialog"]') !== currentTarget) return;
    if (target.matches('input[type="search"], [role="searchbox"]')) return;
    setEdited(true);
  }

  return { edited, onInput };
}

// Start a request only if the effect is still mounted after the current commit.
// An immediate cleanup (including Strict Mode's first pass) cancels it before it starts.
export function scheduleLoad(start: () => void | (() => void)): () => void {
  let active = true;
  let stop: void | (() => void);
  queueMicrotask(() => {
    if (active) stop = start();
  });
  return () => {
    active = false;
    stop?.();
  };
}

// A render-time reset can discard stale selection before React commits the new inputs.
export function useInputsChanged(...inputs: unknown[]): boolean {
  const [previous, setPrevious] = useState(inputs);
  const changed =
    previous.length !== inputs.length || inputs.some((value, index) => !Object.is(value, previous[index]));
  if (changed) setPrevious(inputs);
  return changed;
}
