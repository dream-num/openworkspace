import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { Pause, Play } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import type { RecordingView, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { useCallback, useEffect, useRef, useState } from "react";
import type { SyntheticEvent } from "react";
import { Avatar } from "./common";
import { hasReplayPicture, meetingTime, recordingTimeLabel, replayPeople } from "./recording-timeline";
import type { meetingReplay, ReplayClocks, ReplayMedia } from "./recording-timeline";

const playback = (id: string, name: string, download = false) =>
  `/workspace-api/recording/recordings/${encodeURIComponent(id)}/objects/${encodeURIComponent(name)}${download ? "?download=1" : ""}`;

export interface RecordingPosition {
  object: string;
  seconds?: number;
  autoplay?: boolean;
}

type Replay = ReturnType<typeof meetingReplay>;

function ReplayPeople({
  recording,
  ms,
  passages,
}: {
  recording: RecordingView;
  ms: number;
  passages?: TranscriptSegment[];
}) {
  const people = replayPeople(recording.tracks, ms, passages);
  if (!people.length) return null;
  const many = people.length > 6;
  if (many) people.sort((a, b) => Number(b.active) - Number(a.active));
  const shown = many ? people.slice(0, 5) : people;
  return (
    <div className="mr-people" data-rows={shown.length > 3 ? 2 : 1}>
      {shown.map(({ id, name, active }) => (
        <div className="mr-person" key={id} data-active={active || undefined}>
          <Avatar id={id} name={name} size={88} showProfile={false} />
          <span className="mr-person-name" dir="auto">
            {name}
          </span>
        </div>
      ))}
      {many && <span className="mr-person">+{people.length - shown.length}</span>}
    </div>
  );
}

export function RecordingPlayer({
  recording,
  replay,
  position,
  passages,
  onMedia,
  preload,
}: {
  recording: RecordingView;
  replay: Replay;
  position?: RecordingPosition;
  passages?: TranscriptSegment[];
  onMedia(element: ReplayMedia | null): void;
  preload: "metadata" | "none";
}) {
  if (recording.state !== "ready" && recording.state !== "partial") return null;
  if (replay.parts)
    return (
      <RecoveredReplay
        recording={recording}
        passages={passages}
        replay={replay}
        position={position}
        onMedia={onMedia}
      />
    );
  return (
    <SavedReplay
      recording={recording}
      object={replay.file}
      clocks={replay.clocks}
      passages={passages}
      position={position}
      onMedia={onMedia}
      preload={preload}
    />
  );
}

function SavedReplay({
  recording,
  object,
  clocks,
  position,
  passages,
  onMedia,
  preload,
}: {
  recording: RecordingView;
  object: RecordingView["objects"][number];
  clocks: ReplayClocks;
  position?: RecordingPosition;
  passages?: TranscriptSegment[];
  onMedia(element: ReplayMedia | null): void;
  preload: "metadata" | "none";
}) {
  const t = useT(),
    locale = useLocale();
  const [at, setAt] = useState<number>();
  const media = useRef<HTMLMediaElement | null>(null);
  const attach = useCallback(
    (element: HTMLMediaElement | null) => {
      media.current = element;
      onMedia?.(element);
    },
    [onMedia],
  );
  useEffect(() => {
    const element = media.current,
      seconds = position?.seconds;
    if (!element || position?.object !== object?.name || seconds === undefined) return;
    const seek = () => {
      element.currentTime = seconds;
      if (position?.autoplay !== false) void element.play().catch(() => {});
    };
    if (element.readyState >= 1) seek();
    else {
      element.addEventListener("loadedmetadata", seek, { once: true });
      if (element.preload === "none") element.load();
    }
    return () => element.removeEventListener("loadedmetadata", seek);
  }, [position, object?.name]);
  if (!object || (recording.state !== "ready" && recording.state !== "partial")) return null;
  function showClock(event: SyntheticEvent<HTMLMediaElement>) {
    const name = event.currentTarget.dataset.object;
    const ms = name && meetingTime(clocks.get(name), event.currentTarget.currentTime);
    if (!name || typeof ms !== "number") {
      setAt(undefined);
      return;
    }
    setAt(ms);
  }
  const ms = at ?? 0;
  const people = <ReplayPeople recording={recording} ms={ms} passages={passages} />;
  const player = {
    ref: attach,
    className: "mr-player",
    controls: true,
    preload,
    src: playback(recording.id, object.name),
    "data-object": object.name,
    "data-anchor-seconds": position?.seconds !== undefined ? String(position.seconds) : undefined,
    "aria-label": t("meet.recording.play"),
    onTimeUpdate: showClock,
    onSeeking: showClock,
    onSeeked: showClock,
    onLoadedMetadata: showClock,
    onError: () => setAt(undefined),
  };
  return (
    <>
      {object.mediaType.startsWith("video/") ? (
        <div className="mr-stage">
          {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- Recording playback exposes the synchronized transcript separately. */}
          <video key={object.name} {...player} playsInline />
          {!object.track && !hasReplayPicture(recording.tracks, ms) && people}
        </div>
      ) : (
        <>
          {people}
          {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- The audio replay shares the synchronized transcript and has no embedded caption track. */}
          <audio key={object.name} {...player} />
        </>
      )}
      {at !== undefined && (
        <div className="mr-meeting-time">
          {t("meet.recording.meetingTime", { time: recordingTimeLabel(locale, at / 1000) })}
        </div>
      )}
      {recording.you.export && (
        <a className="mr-action" href={playback(recording.id, object.name, true)} download>
          {t("meet.recordingFile.download")}
        </a>
      )}
    </>
  );
}

/** Fallback for captures made before there was a combined replay, or after a failed export.
 * Decode only the files active at the playhead. The clock continues across missing intervals. */
function RecoveredReplay({
  recording,
  replay,
  position,
  passages,
  onMedia,
}: {
  recording: RecordingView;
  replay: Extract<Replay, { parts: unknown }>;
  position?: RecordingPosition;
  passages?: TranscriptSegment[];
  onMedia(element: ReplayMedia | null): void;
}) {
  const t = useT(),
    locale = useLocale();
  const { id } = recording;
  const { parts, durationMs } = replay;
  const clock = useRef<(EventTarget & { currentTime: number; paused: boolean; dataset: { object: string } }) | null>(
    null,
  );
  if (clock.current === null)
    clock.current = Object.assign(new EventTarget(), {
      currentTime: 0,
      paused: true,
      dataset: { object: replay.name },
    });
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [missing, setMissing] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const origin = useRef(0);
  const sync = useCallback(
    (ms: number, run: boolean, seek = false) => {
      const at = Math.min(durationMs, Math.max(0, ms));
      const active = run && at < durationMs;
      if (seek) origin.current = performance.now() - at;
      const current = clock.current!;
      current.paused = !active;
      current.currentTime = at / 1000;
      setTime(at);
      setPlaying(active);
      const elements = root.current?.querySelectorAll<HTMLMediaElement>("audio,video");
      elements?.forEach((el, i) => {
        const span = parts[i].spans.find((s) => s.startMs <= at && at < s.endMs);
        const entering = el.hidden;
        el.hidden = !span;
        if (!span || el.error) {
          el.pause();
          return;
        }
        const seconds = (span.fileStart + at - span.startMs) / 1000;
        if (seek || entering || Math.abs(el.currentTime - seconds) > 0.25) el.currentTime = seconds;
        if (!active) el.pause();
        else if (el.paused && !el.ended)
          void el.play().catch((error) => {
            if (error.name !== "AbortError") setMissing(true);
          });
      });
      current.dispatchEvent(new Event(seek ? "seeked" : "timeupdate"));
    },
    [durationMs, parts],
  );
  useEffect(() => {
    onMedia(clock.current);
    return () => onMedia(null);
  }, [onMedia]);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (position?.seconds !== undefined) sync(position.seconds * 1000, position.autoplay !== false, true);
      }),
    [position, sync],
  );
  useEffect(() => {
    if (!playing) return;
    const timer = setInterval(() => sync(performance.now() - origin.current, true), 80);
    return () => clearInterval(timer);
  }, [playing, sync]);
  if (!parts.length) return <p className="mr-note">{t("meet.recording.state.failed")}</p>;
  return (
    <div className="mr-recovered">
      {!parts.some(
        (part) => part.track.kind === "video" && part.spans.some((span) => span.startMs <= time && time < span.endMs),
      ) && <ReplayPeople recording={recording} ms={time} passages={passages} />}
      <div ref={root} className="mr-scenes">
        {parts.map(({ name, track }) => {
          const props = { src: playback(id, name), preload: "none", hidden: true, onError: () => setMissing(true) };
          return track.kind === "audio" ? (
            // oxlint-disable-next-line jsx-a11y/media-has-caption -- All sources use the meeting transcript.
            <audio key={name} {...props} />
          ) : (
            // oxlint-disable-next-line jsx-a11y/media-has-caption -- The adjacent transcript follows this same playhead.
            <video key={name} {...props} data-screen={track.source === "screen" || undefined} muted playsInline />
          );
        })}
      </div>
      <div className="mr-controls">
        <button
          type="button"
          aria-label={t("meet.recording.play")}
          aria-pressed={playing}
          onClick={() => sync(time >= durationMs ? 0 : time, !playing, true)}
        >
          {playing ? <Pause size={20} /> : <Play size={20} />}
        </button>
        <input
          type="range"
          min={0}
          max={durationMs}
          step={1}
          value={Math.round(time)}
          aria-label={t("meet.recording.meetingTime", { time: recordingTimeLabel(locale, time / 1000) })}
          onChange={(e) => sync(e.currentTarget.valueAsNumber, playing, true)}
        />
        <span>
          {recordingTimeLabel(locale, time / 1000)} / {recordingTimeLabel(locale, durationMs / 1000)}
        </span>
      </div>
      {missing && <output>{t("meet.recording.partial")}</output>}
    </div>
  );
}
