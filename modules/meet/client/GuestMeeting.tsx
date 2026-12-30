import { useFormFactor } from "@open-workspace/client-core/form-factor";
import { useT } from "@open-workspace/client-core/i18n";
import { Mic, MicOff, PhoneOff, Video, VideoOff } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad, focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { API } from "@open-workspace/core/api";
import { actionOfSource } from "@open-workspace/core/call";
import type { CallSnapshot, JoinAnswer } from "@open-workspace/core/call";
import { useLayoutEffect, useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { CSSProperties, FormEvent } from "react";
import { captureSource } from "./call/devices";
import { createLocalMedia } from "./call/local";
import { Track, useCallMedia } from "./CallMedia";
import { Avatar } from "./common";
import { RecordingPill } from "./Recording";
import type { RecordingNotice } from "./Recording";
import "./meet.css";

interface Seat {
  join: JoinAnswer;
  token: string;
}
interface Status {
  call: { recording?: RecordingNotice; listening?: { participant: string; notes?: boolean }[] };
  you: Pick<CallSnapshot["you"], "participant" | "actions">;
  participants: (Pick<CallSnapshot["participants"][number], "id" | "role" | "admission"> & {
    user: { name: string; picture?: string };
  })[];
}

async function request<T>(action: "join" | "resume" | "status" | "leave", body: object): Promise<T> {
  const response = await fetch(`${API}/meet-guests/${action}`, {
    method: "POST",
    credentials: "omit",
    cache: "no-store",
    referrerPolicy: "no-referrer",
    keepalive: action === "leave",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw response.status;
  return response.json();
}

export default function GuestMeeting({ route }: { route: string }) {
  return (
    <main className="meet mv-page">
      <Visitor key={route} route={route} />
    </main>
  );
}

function Visitor({ route }: { route: string }) {
  const t = useT();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [seat, setSeat] = useState<Seat>();
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [ended, setEnded] = useState<string>();
  const [, , code, invite, mode] = route.split("/");
  const passwordRequired = mode !== "approval" && mode !== "open";
  const canJoin = !pending && name.trim() !== "" && (!passwordRequired || password.trim() !== "");
  useEffect(() => {
    document.title = t("meet.guest.title");
  }, [t]);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!canJoin) return;
    setPending(true);
    setProblem(undefined);
    try {
      const result = await request<Seat>("join", {
        code,
        invite,
        name: name.trim(),
        ...(passwordRequired && { password: password.trim() }),
      });
      setPassword("");
      setSeat(result);
    } catch (error) {
      setProblem(
        error === 429 ? "meet.guest.limited" : passwordRequired ? "meet.guest.refused" : "meet.visitor.refused",
      );
    } finally {
      setPending(false);
    }
  };
  if (ended)
    return (
      <section className="me">
        <h1>{t(ended)}</h1>
        <button className="me-again" onClick={() => setEnded(undefined)}>
          {t("meet.ended.rejoin")}
        </button>
      </section>
    );
  if (seat)
    return (
      <GuestCall
        seat={seat}
        onAdmitted={setSeat}
        onEnd={(message) => {
          setSeat(undefined);
          setEnded(message);
        }}
      />
    );
  return (
    <section className="mg mg-visitor-lobby">
      <div className="mg-preview">
        <div className="mg-video">
          <div className="mg-off">{name.trim() ? <Avatar name={name.trim()} size={96} /> : <VideoOff size={48} />}</div>
          <div className="mg-name">{name.trim() || t("meet.role.guest")}</div>
        </div>
      </div>
      <form className="mg-side mg-visitor" onSubmit={submit}>
        <h1>{t("meet.guest.title")}</h1>
        <p className="mg-here">{t("meet.guest.hint")}</p>
        <label>
          {t("meet.guest.name")}
          <input
            type="text"
            required
            ref={focusOnMount}
            // oxlint-disable-next-line jsx-a11y/autocomplete-valid -- The HTML autofill token nickname is valid on text inputs.
            autoComplete="nickname"
            maxLength={80}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        {passwordRequired && (
          <label>
            {t("meet.guest.password")}
            <input
              required
              type="password"
              autoComplete="one-time-code"
              maxLength={64}
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </label>
        )}
        {problem && <p role="alert">{t(problem)}</p>}
        <button className="mg-join" disabled={!canJoin}>
          {t(pending ? "meet.room.joining" : mode === "approval" ? "meet.green.ask" : "meet.green.joinNow")}
        </button>
      </form>
    </section>
  );
}

function GuestCall({
  seat,
  onAdmitted,
  onEnd,
}: {
  seat: Seat;
  onAdmitted(seat: Seat): void;
  onEnd(message: string): void;
}) {
  const t = useT();
  const { token, join } = seat;
  const phone = useFormFactor() === "mobile";
  const [snapshot, setSnapshot] = useState<Status>();
  const [silenced, setSilenced] = useState(false);
  const [heard, setHeard] = useState(0);
  const waiting = join.admission.outcome === "wait";
  const busy = useRef(false);
  const finish = useRef(onEnd);
  useLayoutEffect(() => {
    finish.current = onEnd;
  });
  const refresh = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    try {
      const next = await request<Status>("status", { token });
      if (waiting && next.participants.some((p) => p.id === next.you.participant && p.admission === "admitted")) {
        onAdmitted(await request<Seat>("resume", { token }));
      }
      setSnapshot(next);
    } catch (error) {
      if (error === 403) finish.current("meet.ended.ended");
    } finally {
      busy.current = false;
    }
  }, [token, waiting, onAdmitted]);
  useEffect(
    () =>
      scheduleLoad(() => {
        void refresh();
        const timer = window.setInterval(refresh, 3000);
        return () => window.clearInterval(timer);
      }),
    [refresh],
  );
  const rejoin = async () => {
    const { join } = await request<Seat>("resume", { token });
    return join.grant ? { grant: join.grant, mediaEpoch: join.call.mediaEpoch } : undefined;
  };
  const media = useCallMedia(
    join,
    rejoin,
    refresh,
    () => {},
    "all",
    () => {},
    true,
  );
  const permissions = useRef(snapshot?.you.actions);
  useLayoutEffect(() => {
    permissions.current = snapshot?.you.actions;
  });
  // oxlint-disable-next-line react/refs -- The media engine checks the permission ref at capture time, after the guest joins.
  const [local] = useState(() =>
    createLocalMedia({
      capture: (source, choice) => captureSource(source, choice, phone),
      allowed: (source) => permissions.current?.includes(actionOfSource(source)),
    }),
  );
  const own = useSyncExternalStore(local.subscribe, local.state, local.state);
  useEffect(() => {
    local.attach(media.session);
  }, [local, media.session]);
  useEffect(() => {
    const stop = () => local.stop();
    window.addEventListener("pagehide", stop);
    return () => {
      window.removeEventListener("pagehide", stop);
      stop();
    };
  }, [local]);
  const leave = () => {
    void request("leave", { token }).catch(() => {});
    finish.current("meet.ended.left");
  };
  if (waiting)
    return (
      <section className="me">
        <h1>{t("meet.wait.asking")}</h1>
        <p>{t("meet.wait.text")}</p>
        <button className="me-again" onClick={leave}>
          {t("meet.control.leave")}
        </button>
      </section>
    );
  const state = media.state;
  const people = snapshot?.participants ?? [];
  const notice =
    join.media.state === "not_configured"
      ? "meet.call.mediaUnavailable"
      : join.media.state === "unavailable"
        ? "meet.call.mediaUnreachable"
        : !state || state.phase === "connecting"
          ? "meet.call.mediaConnecting"
          : state.phase === "live"
            ? undefined
            : `meet.call.media.${state.phase}`;
  const control = (source: "microphone" | "camera") => {
    const on = own[source] === "on";
    const label = t(
      source === "microphone"
        ? on
          ? "meet.control.micOff"
          : "meet.control.micOn"
        : on
          ? "meet.control.cameraOff"
          : "meet.control.cameraOn",
    );
    return (
      <button
        className={`mc-button ${on ? "" : "off"}`}
        aria-label={label}
        title={label}
        disabled={!!notice || !snapshot?.you.actions.includes(actionOfSource(source)) || own.busy.includes(source)}
        onClick={() => void local.toggle(source)}
      >
        {source === "microphone" ? (
          on ? (
            <Mic size={24} />
          ) : (
            <MicOff size={24} />
          )
        ) : on ? (
          <Video size={24} />
        ) : (
          <VideoOff size={24} />
        )}
      </button>
    );
  };
  return (
    <section className="mc">
      <RecordingPill recording={snapshot?.call.recording} />
      {notice && (
        <div className="mc-banner">
          <output>{t(notice)}</output>
        </div>
      )}
      {own.problem && (
        <div className="mc-banner" role="alert">
          {own.problem.id ? t(own.problem.id) : own.problem.text}
        </div>
      )}
      {snapshot?.call.listening?.map((agent) => (
        <div className="mc-banner" key={agent.participant}>
          {t(agent.notes ? "meet.hosting.listeningNotesDefault" : "meet.hosting.listeningDefault")}
        </div>
      ))}
      {silenced && (
        <div className="mc-banner">
          {t("meet.call.soundBlocked")}
          <button
            className="mc-sound"
            onClick={() => {
              setHeard(heard + 1);
              setSilenced(false);
            }}
          >
            {t("meet.call.soundOn")}
          </button>
        </div>
      )}
      {state?.remote
        .filter((entry) => entry.producer.kind === "audio" && entry.track)
        .map((entry) => (
          <Track
            key={entry.producer.id}
            kind="audio"
            track={entry.track!}
            attempt={heard}
            onBlocked={() => setSilenced(true)}
          />
        ))}
      <div className="mc-body">
        <div
          className="mc-grid mc-visitors"
          data-count={people.length}
          style={{ "--mc-columns": phone ? 1 : Math.max(1, Math.ceil(Math.sqrt(people.length))) } as CSSProperties}
        >
          {state?.remote
            .filter((entry) => entry.producer.source === "screen" && entry.track)
            .map((entry) => (
              <div className="mc-tile mc-screen" key={entry.producer.id}>
                <Track kind="video" track={entry.track!} />
              </div>
            ))}
          {people.map((person) => {
            const mine = person.id === join.participant;
            const camera = state?.remote.find(
              (entry) =>
                entry.producer.participant === person.id &&
                entry.producer.source === "camera" &&
                !entry.producer.paused,
            );
            const track = mine ? own.tracks.camera : camera?.track;
            return (
              <div className="mc-tile" key={person.id} data-testid="tile">
                {track ? (
                  <Track kind="video" track={track} mirror={mine} />
                ) : (
                  <Avatar name={person.user.name} picture={person.user.picture} size={phone ? 64 : 96} />
                )}
                <span className="mc-name">
                  {person.user.name}
                  {mine
                    ? ` · ${t("meet.call.you")}`
                    : person.role !== "participant" && ` · ${t(`meet.role.${person.role}`)}`}
                </span>
              </div>
            );
          })}
        </div>
      </div>
      <div className="mc-visitor-controls">
        {control("microphone")}
        {control("camera")}
        <button className="mc-leave" aria-label={t("meet.control.leave")} onClick={leave}>
          <PhoneOff size={24} />
        </button>
      </div>
    </section>
  );
}
