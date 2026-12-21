import { useEffect, useState } from "react";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { serverStatus } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { Check, Pencil, Video } from "@open-workspace/client-core/ui/icons";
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

export function LobbyNotes({ meeting, onChange, refresh }: {
  meeting: MeetingView; onChange(next: MeetingView): void; refresh(): void;
}) {
  const t = useT();
  const [modules, setModules] = useState<Record<string, unknown>>();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  useEffect(() => { void serverStatus().then(server => setModules(server?.modules)); }, []);
  if (!modules || !("recording" in modules)) return null;
  const notes = Boolean(meeting.autoCapture?.notes && meeting.autoCapture.notesAudio);
  const video = Boolean(meeting.autoCapture?.recording);
  async function toggle(kind: "notes" | "video") {
    setBusy(true);
    setProblem(undefined);
    try {
      const autoCapture = kind === "notes" ? { notes: !notes, notesAudio: !notes } : { recording: !video };
      const result = await callCapability<{ meeting: MeetingView }>("meet.meeting.update", {
        meeting: meeting.id, expectedRevision: meeting.revision, autoCapture,
      });
      onChange(result.meeting);
    } catch (error) {
      setProblem(errorText(error));
      refresh();
    } finally {
      setBusy(false);
    }
  }
  function choice(kind: "notes" | "video", enabled: boolean, title: string, hint: string) {
    const Icon = kind === "notes" ? Pencil : Video;
    return <div className="mg-notes">
      <Icon size={20}/>
      <div><strong>{title}</strong><p>{hint}</p></div>
      <button type="button" disabled={busy} aria-label={title} aria-pressed={enabled} onClick={() => void toggle(kind)}>
        {enabled && <Check size={16}/>}{t(enabled ? "meet.green.notesOn" : "meet.green.notesStart")}
      </button>
    </div>;
  }
  return <>
    {"minutes" in modules && choice("notes", notes, t("meet.green.notes"), t(video ? "meet.green.notesVideo" : "meet.green.notesHint"))}
    {choice("video", video, t("meet.green.video"), t("meet.green.videoHint"))}
    {(notes || video) && <p>{t("meet.green.recordingAccess")}</p>}
    {problem && <p role="alert">{problem}</p>}
  </>;
}
