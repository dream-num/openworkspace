import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { errorText } from "@open-workspace/client-core/shell";
import { directoryChanged } from "@open-workspace/core/directory-admin";
import type { DirectoryChange } from "@open-workspace/core/directory-admin";
import type { Member } from "@open-workspace/core/organization";
import { useCallback, useEffect, useRef, useState } from "react";

/** Keep the choices of an open form current without reloading its draft or changing the selected IDs. */
export function useAdminMembers(enabled = true) {
  const [members, setMembers] = useState<Member[]>();
  const [failure, setFailure] = useState("");
  const frame = useRef<number>(undefined);
  const request = useRef<AbortController>(undefined);
  const reload = useCallback(() => {
    if (!enabled || document.hidden || frame.current !== undefined) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = undefined;
      request.current?.abort();
      const controller = new AbortController();
      request.current = controller;
      const { signal } = controller;
      setFailure("");
      void callCapability<Member[]>("organization.member.list", {}, { signal }).then(
        (list) => {
          if (!signal.aborted) setMembers(list);
        },
        (error) => {
          if (!signal.aborted) setFailure(errorText(error));
        },
      );
    });
  }, [enabled]);
  useLiveEvents(
    enabled ? [directoryChanged.type] : [],
    (event) => {
      if ((event.data as DirectoryChange).lists.includes("members")) reload();
    },
    (reason) => {
      if (reason !== "subscribed") reload();
    },
  );
  useEffect(() => {
    if (!enabled) return;
    reload();
    document.addEventListener("visibilitychange", reload);
    window.addEventListener("focus", reload);
    return () => {
      document.removeEventListener("visibilitychange", reload);
      window.removeEventListener("focus", reload);
      if (frame.current !== undefined) cancelAnimationFrame(frame.current);
      frame.current = undefined;
      request.current?.abort();
    };
  }, [enabled, reload]);
  return { members, failure, reload };
}
