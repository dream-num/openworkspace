import { useLiveEvents } from "@open-workspace/client-core/live";
import { useEffect, useRef, useState } from "react";

const requestEvents = ["approvals.request.*"];
const hubEvents = [...requestEvents, "drive.approval.*", "workspace.request.*", "automation.decision.*"];

/** A decision and the following assignment or completion can arrive together. Read the committed view once. */
export function useApprovalRevision(enabled: boolean, requestId?: string) {
  const [revision, setRevision] = useState(0);
  const frame = useRef<number>(undefined);
  function refresh() {
    if (frame.current !== undefined) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = undefined;
      setRevision((value) => value + 1);
    });
  }
  useLiveEvents(
    enabled ? (requestId ? requestEvents : hubEvents) : [],
    (event) => {
      if (!requestId || event.subject === requestId) refresh();
    },
    refresh,
  );
  useEffect(() => {
    return () => {
      if (frame.current !== undefined) cancelAnimationFrame(frame.current);
      frame.current = undefined;
    };
  }, [enabled, requestId]);
  return revision;
}
