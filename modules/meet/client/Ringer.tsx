import { sessionScope, useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { inCall, watchInCall } from "@open-workspace/client-core/capture/call-presence";
import { inDesktop } from "@open-workspace/client-core/desktop";
import { useT } from "@open-workspace/client-core/i18n";
import { useKept } from "@open-workspace/client-core/kept";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { errorText } from "@open-workspace/client-core/shell";
import { startWorkspaceSoundLoop, warmSoundEngine } from "@open-workspace/client-core/sound";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Phone, SupportAgent, Video } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { Snackbar } from "@open-workspace/client-core/ui/Snackbar";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { InvitationView } from "@open-workspace/core/call";
import type { EventEnvelope } from "@open-workspace/core/event";
import { lazy, Suspense, useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { CALL_SLOT, roomKey } from "./call/kept";
import { dismissCardError, mountPhone, usePhone } from "./call/phone";
import { answerInWindow } from "./CallWindow";
import { Avatar, CALLS_SERVICE } from "./common";
import "./ringer.css";

interface AttendingAvailability {
  available: boolean;
  adminEnabled: boolean;
  modelConfigured: boolean;
  agentName?: string;
  reason?: string;
}

const PhoneOverlay = lazy(() => import("./PhoneCall").then((module) => ({ default: module.PhoneOverlay })));

function PhonePresence() {
  const t = useT();
  const scope = sessionScope(useSession());
  const { call, cardError, dialing } = usePhone();
  useEffect(() => (scope ? mountPhone(scope) : undefined), [scope]);
  useEffect(() => {
    if (!cardError) return;
    const timer = setTimeout(dismissCardError, 6000);
    return () => clearTimeout(timer);
  }, [cardError]);
  if (call)
    return (
      <Suspense fallback={null}>
        <PhoneOverlay />
      </Suspense>
    );
  if (cardError || dialing)
    return (
      <Snackbar
        className="meet-phone-notice"
        message={t(cardError ? `meet.phone.${cardError}` : "meet.phone.calling")}
      />
    );
  return null;
}

// The desktop client rings itself: a page inside it would ring a second time.
export default function Ringer() {
  const session = useSession();
  if (!session?.principal || session.servicesOff?.includes(CALLS_SERVICE)) return null;
  return (
    <>
      {!inDesktop() && <IncomingCalls />}
      <PhonePresence key={sessionScope(session)} />
    </>
  );
}

function IncomingCalls() {
  const t = useT();
  const [ringing, setRinging] = useState<InvitationView[]>([]);
  const [problem, setProblem] = useState("");
  const [agentBusy, setAgentBusy] = useState(false);
  const [agentAvail, setAgentAvail] = useState<AttendingAvailability>();
  const alreadyInCall = useSyncExternalStore(watchInCall, inCall, inCall);
  const read = useCallback(() => {
    void callCapability<{ invitations: InvitationView[] }>("rtc.call.ringing", {}).then(
      (answer) => setRinging(answer.invitations),
      () => undefined,
    );
  }, []);
  useEffect(read, [read]);
  useLiveEvents(
    ["rtc.invitation.*", "rtc.call.ended"],
    useCallback((_event: EventEnvelope) => read(), [read]),
    read,
  );
  // A ringing call stops by itself when its time runs out, even if no event says so.
  useEffect(() => {
    if (!ringing.length) return;
    const next = Math.min(...ringing.map((entry) => entry.expiresAt)) - Date.now();
    const timer = setTimeout(read, Math.max(0, next) + 500);
    return () => clearTimeout(timer);
  }, [ringing, read]);
  const held = useKept(CALL_SLOT);
  const current = ringing.find(
    (entry) =>
      held !== roomKey("call", entry.call) &&
      entry.call !== location.hash.split("?")[0].match(/^#\/meet\/call\/([^/]+)$/)?.[1],
  );
  const currentCall = current?.call;
  useEffect(() => {
    if (currentCall) return startWorkspaceSoundLoop("call-ring");
  }, [currentCall]);
  useEffect(
    () =>
      scheduleLoad(() => {
        setProblem("");
        setAgentBusy(false);
        if (currentCall && "vibrate" in navigator) navigator.vibrate?.([400, 200, 400]);
        if (!currentCall) {
          setAgentAvail(undefined);
          return;
        }
        let active = true;
        // Check strict dual gate (admin feature enabled + AI model configured + active personal agent).
        void callCapability<AttendingAvailability>("meet.attendee.agent.availability", {})
          .then((res) => {
            if (active) setAgentAvail(res);
          })
          .catch(() => {
            if (active) setAgentAvail(undefined);
          });
        return () => {
          active = false;
        };
      }),
    [currentCall],
  );
  if (!current) return null;
  const answer = async (accept: boolean) => {
    if (accept) {
      warmSoundEngine("meet");
      if (!answerInWindow(current.call)) location.hash = `#/meet/call/${encodeURIComponent(current.call)}?answer=1`;
      setRinging([]);
      return;
    }
    try {
      await callCapability("rtc.call.answer", { call: current.call, accept: false });
    } catch (error) {
      setProblem(errorText(error));
    }
    read();
  };
  const sendAgent = async () => {
    setAgentBusy(true);
    setProblem("");
    try {
      await callCapability("meet.call.answer.agent", { call: current.call });
      setRinging((prev) => prev.filter((item) => item.call !== current.call));
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setAgentBusy(false);
      read();
    }
  };
  const name = current.invitedByName || t("meet.ring.incoming");
  const canSendAgent = Boolean(agentAvail?.available && agentAvail.agentName);
  return (
    <div className="meet-incoming" role="alertdialog" aria-labelledby="mr-title" aria-describedby="mr-text">
      <Avatar id={current.invitedBy} name={name} picture={current.invitedByPicture} size={64} />
      <div>
        <h2 id="mr-title">{name}</h2>
        <p id="mr-text">{t("meet.ring.incoming")}</p>
        {canSendAgent && alreadyInCall && (
          <p
            data-testid="meet-ring-in-call-hint"
            style={{
              fontSize: "var(--ow-font-size-12)",
              color: "var(--ow-color-on-surface-variant)",
              marginTop: "4px",
            }}
          >
            {t("meet.ring.inCallAgentHint", { agent: agentAvail!.agentName! })}
          </p>
        )}
      </div>
      {problem && <p role="alert">{problem}</p>}
      <div className="meet-incoming-actions">
        <Button variant="outlined" icon={Phone} disabled={agentBusy} onClick={() => void answer(false)}>
          {t("meet.ring.decline")}
        </Button>
        {canSendAgent && (
          <Button
            variant="outlined"
            icon={SupportAgent}
            {...pendingButton(agentBusy)}
            data-testid="meet-ring-send-agent"
            onClick={() => void sendAgent()}
          >
            {t("meet.ring.sendAgent", { agent: agentAvail!.agentName! })}
          </Button>
        )}
        <Button variant="tonal" icon={Video} disabled={agentBusy} onClick={() => void answer(true)}>
          {t("meet.ring.accept")}
        </Button>
      </div>
    </div>
  );
}
