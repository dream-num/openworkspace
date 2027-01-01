import { meetingGuestPrefix } from "@open-workspace/core/call";
import type {
  RecordingObject,
  RecordingTrack,
  RecordingView,
  TranscriptSegment,
} from "@open-workspace/core/call-artifacts";
import { isMeetingMix } from "@open-workspace/core/recorder-service";

interface Span {
  startMs: number;
  endMs: number;
  fileStart: number;
}
export interface TrackClock {
  track?: RecordingTrack;
  sources?: Map<string, Span[]>;
  part?: number;
  spans: Span[];
}
export type ReplayClocks = Map<string, TrackClock>;
export interface ReplayMedia extends EventTarget {
  readonly dataset: { object?: string };
  readonly currentTime: number;
  readonly paused: boolean;
}
export interface ReplayTarget {
  object: string;
  seconds: number;
}

export function hasMeetingNotes(recording: RecordingView) {
  return recording.marks.some((mark) => mark.kind === "notes" || mark.kind === "privateNotes");
}

/** A correction takes precedence. Never attribute a separated voice on a shared device to its owner. */
export function recordedSpeaker(segment: TranscriptSegment, tracks: RecordingTrack[]) {
  const confirmed = segment.speaker.confirmedUserId;
  if (confirmed) return confirmed.startsWith(meetingGuestPrefix) ? undefined : { id: confirmed, name: undefined };
  if (segment.speaker.label) return;
  const track = tracks.find((entry) => entry.id === segment.sourceTrack && entry.source === "microphone");
  if (!track?.user.id || track.user.id.startsWith(meetingGuestPrefix) || track.state === "failed") return;
  if (segment.speaker.endpointId && track.endpoint !== segment.speaker.endpointId) return;
  return track.user;
}

// A shared microphone may carry several anonymous voices. Never display the model's raw label.
export function voiceKey(segment: TranscriptSegment) {
  return JSON.stringify([segment.speaker.endpointId ?? segment.sourceTrack, segment.speaker.label]);
}

/** Number inputs across the whole transcript so filtering passages never renumbers a microphone. */
export function microphoneNumbers(segments: TranscriptSegment[]) {
  const numbers = new Map<string, number>();
  for (const segment of segments) {
    const input = voiceKey(segment);
    if (!numbers.has(input)) numbers.set(input, numbers.size + 1);
  }
  return numbers;
}

/** A recording describes published media, not the room roster. Use only people
 * represented in the recording, and combine their microphones across devices. */
export function replayPeople(tracks: RecordingTrack[], ms: number, passages?: TranscriptSegment[]) {
  const users = new Map<string, RecordingTrack["user"]>();
  const active = new Set<string>();
  const current = passages?.filter((p) => p.startMs <= ms && ms < p.endMs);
  for (const track of tracks) {
    if (track.source !== "microphone" || !track.user.name || track.state === "failed") continue;
    const start = track.offsetMs ?? track.segments[0]?.startMs ?? 0;
    const end = track.endMs ?? track.segments.at(-1)?.endMs;
    // Reserve the opening seats while the initial microphones are being negotiated.
    if ((start > ms && start > 800) || (end !== undefined && ms >= end)) continue;
    users.set(track.user.id, track.user);
    if (
      current?.some((p) =>
        p.speaker.confirmedUserId
          ? p.speaker.confirmedUserId === track.user.id
          : !p.speaker.label && p.sourceTrack === track.id,
      )
    )
      active.add(track.user.id);
  }
  return [...users.values()].map(({ id, name }) => ({ id, name, active: active.has(id) }));
}

export function hasReplayPicture(tracks: RecordingTrack[], ms: number) {
  // Only cover the empty part of a known video timeline. Leave old movies with
  // missing timing metadata and uncertain cuts visible.
  const video = tracks.filter((track) => track.kind === "video" && track.state !== "failed");
  return (
    !video.length ||
    video.some(
      (track) =>
        !track.segments.length ||
        track.segments.some((part) => part.state !== "invalid" && part.startMs <= ms && ms < part.endMs),
    )
  );
}

export function recordingTimeLabel(locale: string, seconds: number) {
  const hours = Math.floor(seconds / 3600);
  const pair = (value: number) =>
    Math.floor(value).toLocaleString(locale, { minimumIntegerDigits: 2, useGrouping: false });
  const minutes = Math.floor(seconds / 60);
  const prefix = hours
    ? hours.toLocaleString(locale, { useGrouping: false }) + ":" + pair(minutes % 60)
    : minutes.toLocaleString(locale);
  return prefix + ":" + pair(seconds % 60);
}

function spansOf(track: RecordingTrack, object: RecordingObject, playable: boolean): { part?: number; spans: Span[] } {
  const parts = track.segments;
  const named = parts.filter((part) => part.object === object.name);
  if (named.length) {
    const [part] = named;
    if (
      named.length !== 1 ||
      (part.state !== "valid" && !(playable && part.state === "interrupted")) ||
      !Number.isSafeInteger(part.startMs) ||
      !Number.isSafeInteger(part.endMs) ||
      part.startMs < 0 ||
      part.endMs <= part.startMs
    )
      return { spans: [] };
    return {
      part: part.index,
      spans: [{ startMs: part.startMs, endMs: Math.min(part.endMs, part.startMs + object.durationMs), fileStart: 0 }],
    };
  }
  if (object.name !== track.object) return { spans: [] };
  const spans: Span[] = [];
  let offset = 0;
  for (const [i, part] of parts.entries()) {
    const previous = parts[i - 1];
    if (
      !Number.isSafeInteger(part.startMs) ||
      !Number.isSafeInteger(part.endMs) ||
      part.startMs < 0 ||
      part.endMs < part.startMs ||
      (previous && (part.index !== previous.index + 1 || part.startMs < previous.endMs))
    )
      return { spans: [] };
    // FFmpeg concatenates the playable parts. A cut with retained bytes consumes file time, but is not verified speech.
    if (part.state === "invalid") continue;
    if ((part.state === "valid" || playable) && offset < object.durationMs) {
      spans.push({
        startMs: part.startMs,
        endMs: Math.min(part.endMs, part.startMs + object.durationMs - offset),
        fileStart: offset,
      });
    }
    offset += part.endMs - part.startMs;
  }
  // Across multiple parts an inconsistent duration cannot tell us which interval went into the joined file.
  // One codec packet of padding is allowed per part, as in the recording speech source.
  if (parts.length > 1 && Math.abs(object.durationMs - offset) > 120 * parts.length) return { spans: [] };
  return { spans };
}

/** Only delivered objects have a clock. Keep media time in the original file separate from elapsed meeting time. */
export function replayClocks(
  recording: Pick<RecordingView, "tracks" | "objects" | "timeline">,
  playable = false,
): ReplayClocks {
  const clocks: ReplayClocks = new Map();
  for (const object of recording.objects) {
    const owners = recording.tracks.filter(
      (track) =>
        (object.track === undefined || object.track === track.id) &&
        (track.object === object.name || track.segments.some((part) => part.object === object.name)),
    );
    if (!Number.isFinite(object.durationMs) || object.durationMs <= 0) continue;
    const mix = !owners.length && !object.track && isMeetingMix(object);
    if (!mix && owners.length !== 1) continue;
    const [track] = owners;
    // A meeting mix includes silence and empty tiles before late arrivals, so its clock begins at zero.
    const clock = mix
      ? { spans: [{ startMs: 0, endMs: object.durationMs, fileStart: 0 }] }
      : spansOf(track, object, playable);
    let spans = clock.spans;
    for (const gap of playable ? [] : [...recording.timeline.gaps, ...(track?.gaps ?? [])]) {
      if (gap.endMs <= gap.startMs) continue;
      spans = spans.flatMap((span) => {
        if (gap.endMs <= span.startMs || gap.startMs >= span.endMs) return [span];
        const kept: Span[] = [];
        if (span.startMs < gap.startMs) kept.push({ ...span, endMs: gap.startMs });
        if (gap.endMs < span.endMs)
          kept.push({ ...span, startMs: gap.endMs, fileStart: span.fileStart + gap.endMs - span.startMs });
        return kept;
      });
    }
    clocks.set(object.name, { ...clock, track, spans });
  }
  return clocks;
}

export function meetingTime(clock: TrackClock | undefined, seconds: number) {
  const ms = seconds * 1000;
  const span = clock?.spans.find((span) => span.fileStart <= ms && ms < span.fileStart + span.endMs - span.startMs);
  return span && span.startMs + ms - span.fileStart;
}

function fileSeconds(clock: TrackClock | undefined, passage: TranscriptSegment) {
  if (!clock || passage.endMs <= passage.startMs) return;
  if (clock.sources) {
    const source = clock.sources.get(passage.sourceTrack);
    if (!source?.some((span) => span.startMs <= passage.startMs && passage.endMs <= span.endMs)) return;
  }
  const start = clock.spans.findIndex((span) => span.startMs <= passage.startMs && passage.startMs < span.endMs);
  if (start < 0) return;
  const first = clock.spans[start];
  // Word timestamps can include the final padded audio packet. A sentence starting in
  // the mix remains seekable if just its trailing padding crosses the final cut.
  if (!clock.track && start === clock.spans.length - 1 && passage.endMs - first.endMs <= 120)
    return (first.fileStart + passage.startMs - first.startMs) / 1000;
  let end = first.endMs;
  for (let i = start + 1; end < passage.endMs && i < clock.spans.length; i++) {
    const span = clock.spans[i];
    if (span.startMs !== end || span.fileStart !== first.fileStart + end - first.startMs) return;
    end = span.endMs;
  }
  if (end >= passage.endMs) return (first.fileStart + passage.startMs - first.startMs) / 1000;
}

export function passageTarget(
  clocks: ReplayClocks,
  passage: TranscriptSegment,
  selected?: string,
): ReplayTarget | undefined {
  if (selected) {
    const clock = clocks.get(selected);
    if (
      clock &&
      (!clock.track ||
        clock.track.kind === "video" ||
        clock.track.source === "screen-audio" ||
        (clock.track.id === passage.sourceTrack &&
          (clock.part === undefined || passage.sourceSegment === undefined || clock.part === passage.sourceSegment)))
    ) {
      const seconds = fileSeconds(clock, passage);
      if (seconds !== undefined) return { object: selected, seconds };
    }
  }
  for (const [object, clock] of clocks) {
    if (clock.track?.source !== "microphone" || clock.track.id !== passage.sourceTrack) continue;
    if (passage.sourceSegment === undefined ? object !== clock.track.object : clock.part !== passage.sourceSegment)
      continue;
    const seconds = fileSeconds(clock, passage);
    if (seconds !== undefined) return { object, seconds };
  }
  // After cleanup, citations retain the original source ids but use the replay's meeting clock.
  if (clocks.size === 1) {
    const [[object, clock]] = clocks;
    if (
      clock.track &&
      (clock.track.id !== passage.sourceTrack ||
        clock.part !== undefined ||
        !clock.track.segments.some(
          (part) =>
            part.index === passage.sourceSegment &&
            !part.object &&
            part.startMs <= passage.startMs &&
            passage.endMs <= part.endMs,
        ))
    )
      return;
    const seconds = fileSeconds(clock, passage);
    if (seconds !== undefined) return { object, seconds };
  }
}

export function currentPassages(clock: TrackClock | undefined, seconds: number, passages: TranscriptSegment[]) {
  const time = meetingTime(clock, seconds);
  if (time === undefined || !clock) return [];
  return passages.filter(
    (passage) =>
      passage.startMs <= time &&
      time < passage.endMs &&
      (!clock.sources ||
        clock.sources.get(passage.sourceTrack)?.some((span) => span.startMs <= time && time < span.endMs)) &&
      (clock.track?.source !== "microphone" ||
        (passage.sourceTrack === clock.track.id &&
          (clock.part === undefined || passage.sourceSegment === undefined || clock.part === passage.sourceSegment))),
  );
}

function meetingSpans(intervals: Span[]) {
  const spans: Span[] = [];
  for (const interval of intervals.sort((a, b) => a.startMs - b.startMs)) {
    const last = spans.at(-1);
    if (last && last.endMs >= interval.startMs) last.endMs = Math.max(last.endMs, interval.endMs);
    else spans.push({ ...interval, fileStart: interval.startMs });
  }
  return spans;
}

/** A legacy recording may only have the original files. Keep one playhead for all of them.
 * Never play a microphone twice when the recording also carries its individual parts. */
export function meetingReplay(recording: Pick<RecordingView, "tracks" | "objects" | "timeline">) {
  const clocks = replayClocks(recording);
  const mix = recording.objects.find(
    (file) =>
      !file.track &&
      isMeetingMix(file) &&
      file.size > 0 &&
      file.durationMs > 0 &&
      Math.abs((recording.timeline.durationMs ?? file.durationMs) - file.durationMs) <= 120 &&
      (file.mediaType.startsWith("video/") ||
        !recording.objects.some((other) => other.track && other.mediaType.startsWith("video/"))),
  );
  if (mix || recording.objects.length === 1) {
    const file = mix ?? recording.objects[0];
    const clock = clocks.get(file.name);
    return { file, clocks: new Map<string, TrackClock>(clock ? [[file.name, clock]] : []) };
  }
  // A cut may still have playable bytes. Only verified spans can support a citation.
  const media = replayClocks(recording, true);
  const parts = recording.tracks.flatMap((track) => {
    const individual = track.segments.flatMap((segment) => {
      const clock = segment.object && media.get(segment.object);
      return segment.object && clock && clock.spans.length ? [{ name: segment.object, ...clock, track }] : [];
    });
    const joined = track.object && media.get(track.object);
    if (!joined || joined.part !== undefined || !joined.spans.length) return individual;
    // Packet padding can mask a missing short segment at the end of a joined file.
    // Use the originals when they cover a later interval. Never play both copies.
    const end = joined.spans.at(-1)!.endMs;
    if (individual.some((part) => part.spans.some((span) => span.startMs >= end))) return individual;
    return [{ name: track.object!, ...joined, track }];
  });
  const end = parts.reduce((max, part) => Math.max(max, part.spans.at(-1)?.endMs ?? 0), 0);
  const durationMs = recording.timeline.durationMs || end;
  const name = "meeting";
  const sources = new Map<string, Span[]>();
  for (const part of parts) {
    const verified = clocks.get(part.name)?.spans ?? [];
    const previous = sources.get(part.track.id) ?? [];
    sources.set(part.track.id, previous.concat(verified));
  }
  // Recognition can cross a file boundary on one continuous microphone.
  // Merge its verified intervals independently before building the room clock.
  for (const [id, intervals] of sources) sources.set(id, meetingSpans(intervals));
  const spans = meetingSpans([...sources.values()].flat());
  return { parts, durationMs, name, clocks: new Map<string, TrackClock>([[name, { spans, sources }]]) };
}
