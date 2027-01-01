import { isMeetingMix } from "@open-workspace/core/recorder-service";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import type { RecordingRecord, RecordingRepository, StoredObject } from "./repository.ts";

/** A verified mix can cover a partial capture. Only complete recordings qualify for source cleanup. */
export function selectReplay(recording: RecordingRecord) {
  if (
    recording.origin.type !== "meet.meeting" ||
    (recording.state !== "ready" && recording.state !== "partial") ||
    !recording.durationMs
  )
    return;
  const video = recording.tracks.some((track) => track.kind === "video");
  const mix = recording.objects.find((item) => !item.track && isMeetingMix(item));
  if (mix) {
    if (!(mix.size > 0 && mix.durationMs > 0 && Math.abs(mix.durationMs - recording.durationMs) <= 120)) return;
    if (mix.mediaType.startsWith("video/")) return video ? mix : undefined;
    // A failed camera can leave a perfectly usable audio mix. Never hide a surviving video behind audio.
    if (!video) return mix;
    const keptVideo = recording.tracks.some(
      (track) => track.kind === "video" && (track.object || track.segments.some((part) => part.object)),
    );
    return recording.state === "partial" && !keptVideo ? mix : undefined;
  }
  // The native recorder can join a single microphone without re-encoding it.
  if (recording.state !== "ready" || video || recording.tracks.length !== 1) return;
  const [track] = recording.tracks;
  if (!track.segments.length || !track.segments.every((part, i) => !i || part.startMs === track.segments[i - 1].endMs))
    return;
  const length = track.segments.at(-1)!.endMs - track.segments[0].startMs;
  return recording.objects.find(
    (item) =>
      item.track === track.id &&
      item.name === track.object &&
      item.mediaType === "audio/ogg" &&
      item.size > 0 &&
      item.durationMs > 0 &&
      Math.abs(item.durationMs - length) <= 120 * track.segments.length,
  );
}

export function publicObjects(recording: RecordingRecord) {
  const replay = recording.objects.find((item) => item.playback);
  return replay ? [replay] : recording.objects.filter((item) => !item.speech);
}

export function expectsSpeech(recording: RecordingRecord) {
  if (!recording.tracks.some((track) => track.source === "microphone" && track.object)) return false;
  return (
    recording.transcription === "follows" ||
    recording.transcription === "queue_full" ||
    recording.marks.some((mark) => mark.kind === "notes" || mark.kind === "privateNotes")
  );
}

/** A durable delivery can be retried after any remove. Only delete private objects of this exact verified replay.
 * The public manifest and revision stay stable, so transcript and minutes citations remain valid. */
export function replayCleanup(
  repository: RecordingRepository,
  blobs: BlobStorage | undefined,
  windows: BlobStorage | undefined,
  waitsForFiling: boolean,
) {
  return async (workspace: string, id: string, revision: number, owner?: string) => {
    const row = await repository.get(workspace, id);
    if (
      !blobs ||
      !row ||
      row.deletedAt !== undefined ||
      row.revision !== revision ||
      row.state !== "ready" ||
      (waitsForFiling && !row.drive) ||
      row.objects.length < 2
    )
      return;
    const replay = row.objects.find((item) => item.playback);
    if (!replay) return;
    // A single delivery owns cleanup. When speech is pending, the recording event leaves all
    // originals in place so no concurrent update can reintroduce already removed private keys.
    if (expectsSpeech(row) && owner !== (row.drive?.owner ?? row.startedBy.id)) return;
    const saved = await blobs.stat(replay.key);
    if (!saved || saved.size !== replay.size) return;
    for (const item of row.objects) {
      if (item.key === replay.key) continue;
      const storage = item.speech?.historical ? windows : blobs;
      if (!storage) return;
      await storage.remove(item.key);
    }
    await repository.atomically(async (store) => {
      const current = await store.get(workspace, id);
      if (!current || current.deletedAt !== undefined || current.revision !== revision) return;
      const historical = current.objects.filter((item) => item.speech?.historical);
      if (historical.length && !(await store.publishSpeechWindows(workspace, id, revision, historical, []))) return;
      await store.put({ ...current, objects: [replay], tracks: replayTracks(current, replay) }, revision);
    });
  };
}

export function replayTracks(recording: RecordingRecord, replay: StoredObject) {
  return recording.tracks.map((track) => ({
    ...track,
    object: track.object === replay.name ? replay.name : undefined,
    segments: track.segments.map((part) => ({
      ...part,
      object: part.object === replay.name ? replay.name : undefined,
    })),
  }));
}
