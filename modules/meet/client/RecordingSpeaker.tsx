import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import type { RecordingTrack, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { recordedSpeaker, voiceKey } from "./recording-timeline";

export function RecordingSpeaker({
  segment,
  tracks,
  speakers,
}: {
  segment: TranscriptSegment;
  tracks?: RecordingTrack[];
  speakers: Map<string, number>;
}) {
  const t = useT();
  const locale = useLocale();
  const person = recordedSpeaker(segment, tracks ?? []);
  if (person) {
    const chip = <PersonChip {...person} size={20} defer={!!person.name} />;
    if (!segment.speaker.confirmedUserId) return chip;
    return (
      <span>
        {t("meet.transcript.confirmedSpeaker")} {chip}
      </span>
    );
  }
  const number = speakers.get(voiceKey(segment));
  return <span>{t("meet.transcript.endpoint", { endpoint: number?.toLocaleString(locale) ?? "" })}</span>;
}
