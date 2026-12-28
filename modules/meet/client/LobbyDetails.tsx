import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { serverStatus } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { Pencil, Video } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { recordingQualities } from "@open-workspace/core/call-artifacts";
import type { RecordingQuality } from "@open-workspace/core/call-artifacts";
import { useEffect, useState } from "react";
import { Avatar } from "./common";
import type { MeetingView } from "./common";

export function LobbyPeople({ meeting }: { meeting: MeetingView }) {
  const t = useT(),
    locale = useLocale();
  const lobby = meeting.lobby;
  if (!lobby?.people.length) {
    return <p className="mg-here">{t(meeting.call && !lobby ? "meet.green.inProgress" : "meet.green.nobody")}</p>;
  }
  const remaining = lobby.count - lobby.people.length;
  const names = lobby.people.map((person) => person.name);
  if (remaining > 0) names.push(t(remaining === 1 ? "meet.green.oneMore" : "meet.green.more", { count: remaining }));
  const list = new Intl.ListFormat(locale, { type: "conjunction" }).format(names);
  return (
    <div className="mg-people">
      <div className="mg-avatars" aria-hidden="true">
        {lobby.people.map((person) => (
          <Avatar key={person.id} {...person} size={30} />
        ))}
        {remaining > 0 && <span className="mg-count">+{remaining}</span>}
      </div>
      <p className="mg-here">
        {t(lobby.count === 1 ? "meet.green.presentOne" : "meet.green.presentMany", { names: list })}
      </p>
    </div>
  );
}

export function notesEnabled(capture: MeetingView["autoCapture"]) {
  return !!(capture?.notes && capture.notesAudio);
}

export function IncludeVideo({
  checked,
  disabled,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  onChange(checked: boolean): void;
}) {
  const t = useT();
  return (
    <label className="mn-video">
      <Video size={18} />
      <strong>{t("meet.green.video")}</strong>
      <Switch
        checked={checked}
        disabled={disabled}
        data-testid="autocapture-recording"
        onCheckedChange={onChange}
        aria-label={t("meet.green.video")}
      />
    </label>
  );
}

/** The lobby and Host controls must save the same consent against the revision the host saw. */
export function ScheduledNotes({
  meeting,
  onChange,
  refresh,
  saving,
  onSaving,
  inCall,
}: {
  meeting: MeetingView;
  onChange(next: MeetingView): void;
  refresh(): void | Promise<void>;
  saving: boolean;
  onSaving(saving: boolean): void;
  inCall?: boolean;
}) {
  const t = useT();
  const [modules, setModules] = useState<Record<string, unknown>>();
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    void serverStatus().then((server) => setModules(server?.modules));
  }, []);
  if (!modules || !("recording" in modules)) return null;
  const capture = meeting.autoCapture;
  const notes = notesEnabled(capture);
  const video = !!capture?.recording;
  const available = "minutes" in modules && "transcription" in modules;
  if (!available && !notes && !video) return null;
  async function save(autoCapture: NonNullable<MeetingView["autoCapture"]>) {
    onSaving(true);
    setProblem(undefined);
    try {
      const result = await callCapability<{ meeting: MeetingView }>("meet.meeting.update", {
        meeting: meeting.id,
        expectedRevision: meeting.revision,
        autoCapture,
      });
      onChange(result.meeting);
    } catch (error) {
      setProblem(errorText(error));
      await refresh();
    } finally {
      onSaving(false);
    }
  }
  const controls = (
    <>
      <div className="mg-notes">
        {available && (
          <>
            <label className="mn-toggle">
              <Pencil size={20} />
              <strong>{t("meet.green.notes")}</strong>
              <Switch
                checked={notes}
                data-testid="autocapture-notes"
                disabled={saving}
                aria-label={t("meet.green.notes")}
                onCheckedChange={(enabled) =>
                  void save({ notes: enabled, notesAudio: enabled, recording: enabled && video })
                }
              />
            </label>
            <p aria-live="polite">{t(video && notes ? "meet.green.notesVideo" : "meet.green.notesHint")}</p>
            {notes && (
              <IncludeVideo checked={video} disabled={saving} onChange={(recording) => void save({ recording })} />
            )}
          </>
        )}
        {!available && (
          <p>
            <output>{t(video ? "meet.green.scheduledVideo" : "meet.green.scheduledAudio")}</output>
          </p>
        )}
        {(!available || (!notes && video)) && (
          <div className="mn-existing">
            {available && <p>{t("meet.green.legacyVideo")}</p>}
            <button
              type="button"
              disabled={saving}
              onClick={() =>
                void save(notes ? { recording: false, notes: false, notesAudio: false } : { recording: false })
              }
            >
              {t("meet.green.cancelVideo")}
            </button>
          </div>
        )}
      </div>
      {problem && <p role="alert">{problem}</p>}
    </>
  );
  if (!inCall)
    return (
      <>
        {controls}
        {available && (notes || video) && <p className="mg-access-note">{t("meet.green.recordingAccess")}</p>}
      </>
    );
  return (
    <section className="mhc-autocapture" data-testid="host-autocapture">
      <h3>{t("meet.host.autoCapture.title")}</h3>
      {controls}
      {available && notes && video && (
        <label className="mhc-select">
          <span>{t("meet.recording.qualityLabel")}</span>
          <SelectControl
            data-testid="autocapture-quality"
            disabled={saving}
            aria-label={t("meet.recording.qualityLabel")}
            value={capture?.quality ?? "standard"}
            onChange={(event) => void save({ quality: event.target.value as RecordingQuality })}
          >
            {recordingQualities.map((option) => (
              <option key={option} value={option}>
                {t(`meet.recording.quality.${option}`)}
              </option>
            ))}
          </SelectControl>
        </label>
      )}
    </section>
  );
}
