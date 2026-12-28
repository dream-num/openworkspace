import { createElement, Suspense, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { sessionScope, useSession } from "./account";
import { appById, apps, turnedOff } from "./apps";
import type { MeetingRequest, MeetingSchedulerProps } from "./apps";
import { LoadingBar } from "./ui/LoadingBar";
import { Snackbar } from "./ui/Snackbar";

/** Keep the originating view and its unsent draft mounted during scheduling. */
export function useMeetingScheduler() {
  const session = useSession();
  const scope = sessionScope(session);
  const off = session?.servicesOff;
  const provider = apps().find((app) => app.meetingScheduler && app.state !== "planned" && !turnedOff(app, off));
  const contribution = provider?.meetingScheduler;
  const enabled =
    !!session?.principal &&
    session.principal.workspace?.role !== "guest" &&
    contribution?.requires.every((id) => {
      const app = appById(id);
      return !!app && app.state !== "planned" && !turnedOff(app, off);
    });
  const [draft, setDraft] = useState<{ scope: typeof scope; request: MeetingRequest }>();
  const [notice, setNotice] = useState<{ scope: typeof scope; result: Parameters<MeetingSchedulerProps["onSaved"]> }>();
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(undefined), 6000);
    return () => window.clearTimeout(timer);
  }, [notice]);
  const Dialog = enabled && contribution?.Dialog;
  function open(request: MeetingRequest = {}) {
    setNotice(undefined);
    setDraft({ scope, request });
  }
  const [message, action] = notice?.result ?? [];
  return {
    open: Dialog ? open : undefined,
    view:
      Dialog && draft && scope === draft.scope ? (
        <Suspense fallback={<LoadingBar placement="dialog" />}>
          {createElement(Dialog, {
            request: draft.request,
            onClose: () => setDraft(undefined),
            onSaved: (...result) => {
              setDraft(undefined);
              setNotice({ scope, result });
            },
          })}
        </Suspense>
      ) : (
        message &&
        notice?.scope === scope &&
        createPortal(
          <Snackbar
            className="toast"
            message={message}
            actionLabel={action?.label}
            onAction={() => {
              setNotice(undefined);
              action?.open();
            }}
          />,
          document.body,
        )
      ),
  };
}
