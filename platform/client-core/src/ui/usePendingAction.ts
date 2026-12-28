import { useRef, useState } from "react";
import "./pending-action.css";

/** Bind a native or shared button to an operation already tracked by the caller. */
export function pendingButton(loading: boolean, disabled = false, description?: string) {
  return {
    disabled: loading || disabled,
    "aria-busy": loading || undefined,
    "data-ow-pending": loading || undefined,
    ...(loading && description ? { "aria-description": description } : {}),
  };
}

/** One group of mutually exclusive actions. Only the button that started the request shows progress. */
export function usePendingAction() {
  const active = useRef(false);
  const [pending, setPending] = useState<string>();

  async function run<T>(key: string, operation: () => Promise<T>) {
    // A second activation can arrive before React commits the disabled state.
    if (active.current) return;
    active.current = true;
    setPending(key);
    try {
      return await operation();
    } finally {
      active.current = false;
      setPending(undefined);
    }
  }

  function button(key: string, disabled = false, description?: string) {
    return pendingButton(pending === key, disabled || pending !== undefined, description);
  }

  function click(key: string, operation: () => Promise<unknown>, disabled = false) {
    return { ...button(key, disabled), onClick: () => void run(key, operation) };
  }

  return { pending, run, button, click };
}

export type PendingAction = ReturnType<typeof usePendingAction>;
