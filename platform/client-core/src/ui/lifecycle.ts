import { useState } from "react";

const focusedOnce = new WeakSet<HTMLElement>();

// For a newly opened editor or dialog whose initiating control handed focus to it.
// Track mounted nodes so React <Activity> hidden->visible transitions never re-steal focus.
export function focusOnMount(element: HTMLElement | null) {
  if (!element || focusedOnce.has(element)) return;
  focusedOnce.add(element);
  element.focus();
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
