import { useEffect, useState } from "react";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { serverStatus } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { Pencil, Video } from "@open-workspace/client-core/ui/icons";
import { Avatar, type MeetingView } from "./common";

export function LobbyPeople({ meeting }: { meeting: MeetingView }) {
  const t = useT(), locale = useLocale();
  const lobby = meeting.lobby;
  if (!lobby?.people.length) {
    return <p className="mg-here">{t(meeting.call && !lobby ? "meet.green.inProgress" : "meet.green.nobody")}</p>;
  }
  const remaining = lobby.count - lobby.people.length;
  const names = lobby.people.map(person => person.name);
  if (remaining > 0) names.push(t(remaining === 1 ? "meet.green.oneMore" : "meet.green.more", { count: remaining }));
  const list = new Intl.ListFormat(locale, { type: "conjunction" }).format(names);
  return <div className="mg-people">
    <div className="mg-avatars" aria-hidden="true">
      {lobby.people.map(person => <Avatar key={person.id} {...person} size={30}/>)}
      {remaining > 0 && <span className="mg-count">+{remaining}</span>}
    </div>
    <p className="mg-here">{t(lobby.count === 1 ? "meet.green.presentOne" : "meet.green.presentMany", { names: list })}</p>
  </div>;
}

export function notesEnabled(capture: MeetingView["autoCapture"]) {
  return !!(capture?.notes && capture.notesAudio);
}

export function IncludeVideo({ checked, disabled, onChange }: {
  checked: boolean; disabled?: boolean; onChange(checked: boolean): void;
}) {
  const t = useT();
  return <label className="mn-video">
    <Video size={18}/><strong>{t("meet.green.video")}</strong>
    <Switch checked={checked} disabled={disabled} data-testid="autocapture-recording" onCheckedChange={onChange} aria-label={t("meet.green.video")}/>
  </label>;
}

/** Both places edit one meeting preference. Changing the replay never drops the transcript. */
export function MeetingNotesOptions({ capture, disabled, onChange }: {
  capture: MeetingView["autoCapture"]; disabled: boolean; onChange(next: NonNullable<MeetingView["autoCapture"]>): void;
}) {
  const t = useT();
  const notes = notesEnabled(capture);
  const video = !!capture?.recording;
  function choose(enabled: boolean, includeVideo: boolean) {
    onChange({ notes: enabled, notesAudio: enabled, recording: enabled && includeVideo });
  }
  return <div className="mg-notes">
    <label className="mn-toggle">
      <Pencil size={20}/><strong>{t("meet.green.notes")}</strong>
      <Switch checked={notes} data-testid="autocapture-notes" disabled={disabled} aria-label={t("meet.green.notes")}
        onCheckedChange={enabled => choose(enabled, video)}/>
    </label>
    <p aria-live="polite">{t(video && notes ? "meet.green.notesVideo" : "meet.green.notesHint")}</p>
    {notes && <IncludeVideo checked={video} disabled={disabled} onChange={checked => choose(true, checked)}/>}
    {!notes && video && <div className="mn-existing">
      <p>{t("meet.green.legacyVideo")}</p>
      <button type="button" disabled={disabled} onClick={() => onChange({ recording: false })}>{t("meet.green.cancelVideo")}</button>
    </div>}
  </div>;
}

export function LobbyNotes({ meeting, onChange, refresh, saving, onSaving }: {
  meeting: MeetingView; onChange(next: MeetingView): void; refresh(): void; saving: boolean; onSaving(saving: boolean): void;
}) {
  const t = useT();
  const [modules, setModules] = useState<Record<string, unknown>>();
  const [problem, setProblem] = useState<string>();
  useEffect(() => { void serverStatus().then(server => setModules(server?.modules)); }, []);
  if (!modules || !("recording" in modules) || !("minutes" in modules) || !("transcription" in modules)) return null;
  async function save(autoCapture: NonNullable<MeetingView["autoCapture"]>) {
    onSaving(true);
    setProblem(undefined);
    try {
      const result = await callCapability<{ meeting: MeetingView }>("meet.meeting.update", {
        meeting: meeting.id, expectedRevision: meeting.revision, autoCapture,
      });
      onChange(result.meeting);
    } catch (error) {
      setProblem(errorText(error));
      refresh();
    } finally {
      onSaving(false);
    }
  }
  return <>
    <MeetingNotesOptions capture={meeting.autoCapture} disabled={saving} onChange={save}/>
    {(notesEnabled(meeting.autoCapture) || meeting.autoCapture?.recording) && <p className="mg-access-note">{t("meet.green.recordingAccess")}</p>}
    {problem && <p role="alert">{problem}</p>}
  </>;
}
