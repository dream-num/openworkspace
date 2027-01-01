import type { TranscriptSegment } from "@open-workspace/core/call-artifacts";

function timestamp(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const clock = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  return clock.map((value) => String(value).padStart(2, "0")).join(":") + "." + String(ms % 1000).padStart(3, "0");
}

function literal(value: string) {
  // An empty line ends a cue. Speech and speaker labels must remain content in a WebVTT player.
  return value
    .replace(/[^\x20-\x7e\u0080-\u{10ffff}]+/gu, " ")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

/** Stable labels for saved copies, including speakers with no confirmed name. */
export function speakerLabels(segments: TranscriptSegment[]) {
  const voice = (segment: TranscriptSegment) =>
    JSON.stringify(
      segment.speaker.confirmedUserId
        ? [segment.speaker.confirmedUserId]
        : [segment.speaker.endpointId ?? segment.sourceTrack, segment.speaker.label],
    );
  const labels = new Map<string, string>();
  for (const segment of segments) {
    const key = voice(segment);
    if (!labels.has(key)) labels.set(key, `Speaker ${labels.size + 1}`);
  }
  return (segment: TranscriptSegment) => labels.get(voice(segment))!;
}

export function subtitles(segments: TranscriptSegment[]): string {
  const speaker = speakerLabels(segments);
  const cues = segments.map((segment) => {
    // JSON preserves even isolated UTF-16 units before URI encoding the cue identifier.
    const id = encodeURIComponent(JSON.stringify(segment.segmentId).slice(1, -1));
    const words = !segment.text.trim() && segment.evidence?.marks?.includes("inaudible") ? "[inaudible]" : segment.text;
    return [
      id,
      `${timestamp(segment.startMs)} --> ${timestamp(segment.endMs)}`,
      `<v ${speaker(segment)}>${literal(words)}</v>`,
    ].join("\n");
  });
  return ["WEBVTT", ...cues, ""].join("\n\n");
}
