import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { serverStatus } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { recordingNotesCommand, recordingQualities } from "@open-workspace/core/call-artifacts";
import type { CallRecordingStatus, RecordingQuality, RecordingView } from "@open-workspace/core/call-artifacts";
import { useCallback, useEffect, useState } from "react";
import { IncludeVideo } from "./LobbyDetails";
import { RecordingPlayback } from "./RecordingPlayback";

/*
 * Recording in a call, as Google Meet shows it (docs/ui/meet.md, "Recording"; R5; RTC-037, RTC-041): a pill at the
 * top for everyone while a call is recorded, a Recording panel where a host starts and stops it, each behind a
 * dialog, and the meeting's recordings in its details, each playable only by whoever may read it. The recording
 * module's capabilities are reached by their ids; where the module is not installed, none of this is shown.
 */

const recordingStates = new Set(["requested", "starting", "recording"]);
/** How often the call's recording state is read again while in the call, in milliseconds. */
const POLL_MS = 3000;

/** The call's recording state, read now and every few seconds; `undefined` where recording is not installed. */
export function useCallRecording(call: string | undefined) {
  const [status, setStatus] = useState<CallRecordingStatus>();
  const [modules, setModules] = useState<Record<string, unknown>>();
  const installed = !!modules && "recording" in modules;
  // Whether the server has the recording module at all: without it, nothing of recording is shown or asked.
  useEffect(() => {
    void serverStatus().then((server) => setModules(server?.modules));
  }, []);
  const read = useCallback(async () => {
    if (!call || !installed) return;
    try {
      setStatus(await callCapability<CallRecordingStatus>("recording.call.get", { call }));
    } catch {
      /* Read again on the next beat. */
    }
  }, [call, installed]);
  useEffect(
    () =>
      scheduleLoad(() => {
        void read();
        const timer = setInterval(() => void read(), POLL_MS);
        return () => clearInterval(timer);
      }),
    [read],
  );
  return { status: installed ? status : undefined, refresh: read, modules };
}

/** What everyone in the call sees while it is recorded, whatever their right on the recording (RTC-037). */
export type RecordingNotice = Pick<NonNullable<CallRecordingStatus["recording"]>, "state" | "mode" | "notes">;
export function RecordingPill({ recording }: { recording?: RecordingNotice }) {
  const t = useT();
  if (!recording || !recordingStates.has(recording.state)) return null;
  const label = recording.notes
    ? recording.mode === "tracks"
      ? "meet.recording.videoNotesPill"
      : "meet.recording.notesPill"
    : "meet.recording.pill";
  return (
    <output className="mr-pill">
      <span className="mr-dot" aria-hidden="true" />
      {t(label)}
    </output>
  );
}

export function RecordingPanel({
  status,
  refresh,
  meeting,
  modules,
  organizer,
  requested,
  onRequest,
  defaultQuality = "standard",
  onQualityChange,
}: {
  status: CallRecordingStatus;
  refresh(): Promise<void>;
  meeting: boolean;
  modules?: Record<string, unknown>;
  organizer: boolean;
  requested?: string;
  onRequest(recording: string): void;
  defaultQuality?: RecordingQuality;
  onQualityChange?(quality: RecordingQuality): void;
}) {
  const t = useT();
  // With Drive, a recording is saved in the organizer's Drive as Google Meet saves one (R5); without it, it stays its starter's.
  const drive = modules && "files" in modules;
  const minutes = modules && "minutes" in modules && "transcription" in modules;
  const [includeVideo, setIncludeVideo] = useState(false);
  const [quality, setQuality] = useState<RecordingQuality>(defaultQuality);
  const [requestedQuality, setRequestedQuality] = useState(defaultQuality);
  if (requestedQuality !== defaultQuality) {
    setRequestedQuality(defaultQuality);
    setQuality(defaultQuality);
  }
  const [asking, setAsking] = useState<"start" | "upgrade" | "stop">();
  const [upgradeId, setUpgradeId] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const on = !!status.recording && recordingStates.has(status.recording.state);
  const act = async (what: NonNullable<typeof asking>) => {
    setBusy(true);
    setProblem(undefined);
    try {
      if (what === "stop") await callCapability("recording.recording.stop", { call: status.call });
      else {
        if (what === "upgrade" && (!upgradeId || upgradeId !== running)) return;
        await callCapability("recording.recording.start", {
          call: status.call,
          mode: what === "upgrade" || !meeting || includeVideo ? "tracks" : "audio",
          quality,
          ...(what === "start" && meeting && { notes: true }),
          ...(what === "upgrade" && { upgradeRecording: upgradeId }),
        });
      }
      setAsking(undefined);
      await refresh();
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  };
  const requestNotes = async (recording: string) => {
    setBusy(true);
    setProblem(undefined);
    try {
      await callCapability(recordingNotesCommand.id, { call: status.call, recording });
      onRequest(recording);
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  };
  const running = status.recording?.state === "recording" ? status.recording.id : undefined;

  if (asking === "upgrade" && upgradeId !== running) setAsking(undefined);
  if (asking === "start" && on) setAsking(undefined);

  const withNotes = status.recording?.notes || (running && requested === running);
  const video = status.recording?.mode === "tracks";
  const canStart = status.start.allowed && (!meeting || minutes);
  const offerVideo = !!running && !video && status.stop.allowed && (!meeting || withNotes);
  const stopLabel = t(withNotes ? "meet.recording.stopNotes" : "meet.recording.stop");
  const stopTitle = t(withNotes ? "meet.recording.stopNotesTitle" : "meet.recording.stopTitle");
  const startHint = meeting ? "meet.green.notesHint" : "meet.recording.tracks";
  const notesHint = video ? "meet.green.notesVideo" : "meet.green.notesHint";
  const captureHint = video ? "meet.recording.videoTracks" : "meet.recording.audioActive";
  const activeHint = withNotes ? notesHint : captureHint;
  const stopText = withNotes ? "meet.recording.stopNotesText" : "meet.recording.stopText";
  return (
    <div className="mrec">
      <h3 className="mr-title">{t(meeting ? "meet.recording.notesTitle" : "meet.recording.title")}</h3>
      <p>{t(on ? activeHint : startHint)}</p>
      {on && video && status.recording?.quality && (
        <p className="mr-quality-badge" data-testid="recording-active-quality">
          {t("meet.recording.qualityLabel")}: {t(`meet.recording.quality.${status.recording.quality}`)}
        </p>
      )}
      {offerVideo && (
        <button
          type="button"
          className="mr-action"
          disabled={busy}
          onClick={() => {
            setUpgradeId(running);
            setAsking("upgrade");
          }}
        >
          {t("meet.recording.addVideo")}
        </button>
      )}
      {organizer && minutes && running && !withNotes && (
        <>
          <p>{t("meet.recording.notesScope")}</p>
          <button type="button" className="mr-action" disabled={busy} onClick={() => void requestNotes(running)}>
            {t("meet.recording.requestNotes")}
          </button>
        </>
      )}
      {organizer && withNotes && requested === running && running && (
        <p>
          <output>{t("meet.recording.notesRequested")}</output>
        </p>
      )}
      {status.recording?.state === "finalizing" && (
        <p>
          <output>{t("meet.recording.saving")}</output>
        </p>
      )}
      {!asking && problem && (
        <p role="alert" className="mr-problem">
          {problem}
        </p>
      )}
      {on ? (
        <button
          type="button"
          className="mr-action"
          disabled={!status.stop.allowed || busy}
          title={status.stop.reason}
          onClick={() => setAsking("stop")}
        >
          {stopLabel}
        </button>
      ) : (
        <button
          type="button"
          className="mr-action"
          disabled={!canStart || busy}
          title={status.start.reason}
          onClick={() => {
            setIncludeVideo(false);
            setAsking("start");
          }}
        >
          {t(meeting ? "meet.recording.startNotes" : "meet.recording.start")}
        </button>
      )}
      {!on && !status.start.allowed && status.start.reason && <p className="mr-note">{status.start.reason}</p>}
      {!on && meeting && !minutes && <p className="mr-note">{t("meet.recording.notesUnavailable")}</p>}
      <p className="mr-note">{t(drive ? "meet.recording.drive" : "meet.recording.private")}</p>
      <p className="mr-note">{t("meet.recording.encryption")}</p>
      {asking && (
        <div
          className="mr-dialog"
          // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The confirmation panel is embedded in the recording controls and shares their focus scope.
          role="dialog"
          aria-modal="true"
          aria-label={asking === "stop" ? stopTitle : t("meet.recording.confirmTitle")}
        >
          <h2>{asking === "stop" ? stopTitle : t("meet.recording.confirmTitle")}</h2>
          <p>{t(asking === "stop" ? stopText : "meet.recording.confirmText")}</p>
          {asking === "start" && meeting && (
            <>
              <IncludeVideo checked={includeVideo} disabled={busy} onChange={setIncludeVideo} />
              <p aria-live="polite">{t(includeVideo ? "meet.green.notesVideo" : "meet.green.notesHint")}</p>
            </>
          )}
          {asking === "upgrade" && <p>{t("meet.recording.upgradeHint")}</p>}
          {asking === "start" && (!meeting || includeVideo) && (
            <label className="mr-quality">
              <span>{t("meet.recording.qualityLabel")}</span>
              <SelectControl
                data-testid="recording-quality-select"
                aria-label={t("meet.recording.qualityLabel")}
                value={quality}
                onChange={(event) => {
                  const next = event.target.value as RecordingQuality;
                  setQuality(next);
                  onQualityChange?.(next);
                }}
              >
                {recordingQualities.map((option) => (
                  <option key={option} value={option}>
                    {t(`meet.recording.quality.${option}`)}
                  </option>
                ))}
              </SelectControl>
            </label>
          )}
          {problem && (
            <p role="alert" className="mr-problem">
              {problem}
            </p>
          )}
          <div className="mr-buttons">
            <button type="button" disabled={busy} onClick={() => setAsking(undefined)}>
              {t("meet.recording.cancel")}
            </button>
            <button type="button" className="mr-confirm" disabled={busy} onClick={() => void act(asking)}>
              {asking === "stop" ? stopLabel : t("meet.recording.confirmStart")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

/** The recordings of a meeting, or of one call, that the reader may read: each with its own state, playable here (RTC-014, RTC-041). */
export function MeetingRecordings({ origin, call }: { origin: { type: string; id: string }; call: string }) {
  const t = useT();
  const locale = useLocale();
  const [found, setFound] = useState<RecordingView[]>();
  useEffect(() => {
    let live = true;
    // Every call held from the same origin, so that a meeting shows the recordings of each time it was held.
    void callCapability<{ recordings: RecordingView[] }>("recording.recording.list", {
      origin: { type: origin.type, id: origin.id },
    }).then(
      (answer) => {
        if (live) setFound(answer.recordings);
      },
      () => {
        if (live) setFound(undefined);
      },
    );
    return () => {
      live = false;
    };
  }, [origin.type, origin.id, call]);
  if (!found) return null;
  return (
    <section className="mr-list" aria-label={t("meet.recording.list")}>
      <h3>{t("meet.recording.list")}</h3>
      {!found.length && <p className="mr-note">{t("meet.recording.none")}</p>}
      {found.map((recording) => (
        <article key={recording.id} className="mr-item">
          <p className="mr-when">{displayDateTime(recording.timeline.startedAt, locale)}</p>
          <p className={`mr-state mr-state-${recording.state}`}>
            {t(`meet.recording.state.${recording.state}`)}
            {recording.quality ? ` · ${t(`meet.recording.quality.${recording.quality}`)}` : ""}
          </p>
          {recording.state === "partial" && <p className="mr-note">{t("meet.recording.partial")}</p>}
          <RecordingPlayback key={recording.id + ":" + recording.revision} recording={recording} compact />
        </article>
      ))}
    </section>
  );
}
