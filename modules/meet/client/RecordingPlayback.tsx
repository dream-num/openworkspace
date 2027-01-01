import { useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Button } from "@open-workspace/client-core/ui/Button";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { RecordingView, Transcript, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { lazy, Suspense, useMemo, useState } from "react";
import { hasMeetingNotes, meetingReplay, microphoneNumbers, passageTarget, voiceKey } from "./recording-timeline";
import type { ReplayMedia } from "./recording-timeline";
import { RecordingPlayer } from "./RecordingPlayer";
import type { RecordingPosition } from "./RecordingPlayer";
import { TranscriptPassages } from "./TranscriptPassages";

const RecordingTranscript = lazy(() =>
  import("./RecordingTranscript").then((module) => ({ default: module.RecordingTranscript })),
);
const RecordingMinutes = lazy(() =>
  import("./RecordingMinutes").then((module) => ({ default: module.RecordingMinutes })),
);
export interface CitedSpeech {
  transcript?: Transcript;
  passage: TranscriptSegment;
  startMs?: number;
  status?: "exact" | "moved" | "changed_readonly";
}
export interface CitedMinutes {
  transcript: Transcript;
  summary: string;
  item: number;
  revision?: number;
  segment?: string;
}

/** Meet details and the Drive reader share the same player and clock. A minutes or transcript anchor always opens its source. */
export function RecordingPlayback({
  recording,
  compact = false,
  target,
}: {
  recording: RecordingView;
  compact?: boolean;
  target?: CitedMinutes | CitedSpeech;
}) {
  const t = useT();
  const replay = useMemo(() => meetingReplay(recording), [recording]);
  const { clocks } = replay;
  const speech = target && "passage" in target ? target : undefined;
  const passage = speech?.passage;
  const original = useMemo(() => (passage ? passageTarget(clocks, passage) : undefined), [clocks, passage]);
  const hasSpeech = Boolean(speech && passage);
  const originalObject = original?.object;
  const originalSeconds = original?.seconds;
  const fallbackObject = replay.name ?? replay.file?.name;
  const targetStartMs = speech?.startMs ?? passage?.startMs;
  const initialAnchorPosition = useMemo<RecordingPosition | undefined>(() => {
    if (!hasSpeech) return undefined;
    if (originalObject !== undefined) return { object: originalObject, seconds: originalSeconds, autoplay: false };
    if (!fallbackObject) return undefined;
    return { object: fallbackObject, seconds: Math.max(0, (targetStartMs ?? 0) / 1000), autoplay: false };
  }, [hasSpeech, originalObject, originalSeconds, fallbackObject, targetStartMs]);

  const [segments, setSegments] = useState<TranscriptSegment[]>();
  const [active, setActive] = useState<string>();
  const [context, setContext] = useState(0);
  const [current, setCurrent] = useState<TranscriptSegment>();
  const speakers = useMemo(() => microphoneNumbers(segments ?? []), [segments]);
  const review = !compact && !target;
  const [position, setPosition] = useState<RecordingPosition | undefined>(() => initialAnchorPosition);
  const [media, setMedia] = useState<ReplayMedia | null>(null);

  const [anchorPosition, setAnchorPosition] = useState(initialAnchorPosition);
  if (anchorPosition !== initialAnchorPosition) {
    setAnchorPosition(initialAnchorPosition);
    if (initialAnchorPosition) setPosition(initialAnchorPosition);
  }

  function play(object: string, seconds?: number) {
    if (clocks.has(object)) setPosition({ object, seconds, autoplay: true });
  }
  const notes = hasMeetingNotes(recording);
  const playable = recording.objects.length > 0 && (recording.state === "ready" || recording.state === "partial");
  if (!playable && !target) return null;
  const startMs = speech ? (speech.startMs ?? speech.passage.startMs) : undefined;
  return (
    <div className="mr-replay" data-review={review || undefined} data-notes={notes || undefined}>
      <div className="mr-replay-player">
        <RecordingPlayer
          recording={recording}
          replay={replay}
          passages={target ? target.transcript?.segments : segments}
          position={position}
          onMedia={setMedia}
          preload={compact ? "none" : "metadata"}
        />
        {review && current && (
          <div className="mr-caption">
            <p lang={current.language}>
              <strong>
                {current.speaker.confirmedUserId ? (
                  <PersonChip id={current.speaker.confirmedUserId} />
                ) : (
                  ((current.speaker.label
                    ? undefined
                    : recording.tracks.find((track) => track.id === current.sourceTrack)?.user.name) ??
                  t("meet.transcript.endpoint", { endpoint: String(speakers.get(voiceKey(current)) ?? "") }))
                )}
              </strong>{" "}
              {current.text}
            </p>
            <Button
              onClick={() => {
                setActive("transcript");
                setContext((value) => value + 1);
              }}
            >
              {t("meet.transcript.context")}
            </Button>
          </div>
        )}
      </div>
      {speech && passage && (
        <section
          className="mr-transcript"
          aria-label={t("meet.transcript.title")}
          data-anchor-start-ms={String(startMs ?? 0)}
        >
          {speech.status === "moved" && (
            <p className="mr-anchor-notice" data-anchor-status="moved">
              <output>{t("meet.transcript.passageMoved")}</output>
            </p>
          )}
          {speech.status === "changed_readonly" && (
            <p className="mr-anchor-notice" data-anchor-status="changed_readonly">
              <output>{t("meet.transcript.passageChanged")}</output>
            </p>
          )}
          {speech.transcript ? (
            <TranscriptPassages
              key={speech.transcript.id + ":" + speech.transcript.revision + ":" + passage.segmentId}
              transcript={speech.transcript}
              tracks={recording.tracks}
              clocks={clocks}
              media={media}
              play={play}
              refresh={() => {}}
              highlightedSegmentId={passage.segmentId}
            />
          ) : (
            <div data-segment-id={passage.segmentId} data-anchor-highlight="true">
              <p lang={passage.language}>{passage.text}</p>
              <button
                type="button"
                disabled={!original}
                onClick={() => {
                  if (original) play(original.object, original.seconds);
                }}
              >
                {t("meet.transcript.playReplay")}
              </button>
            </div>
          )}
        </section>
      )}
      <Suspense fallback={<LoadingBar />}>
        {target && "summary" in target ? (
          <RecordingMinutes
            transcript={target.transcript}
            recording={recording}
            clocks={clocks}
            play={play}
            target={target}
          />
        ) : (
          !target && (
            <RecordingTranscript
              onPassages={setSegments}
              onCurrent={review ? setCurrent : undefined}
              active={active}
              onSelect={setActive}
              context={context}
              recording={recording}
              clocks={clocks}
              media={media}
              play={play}
              compact={compact}
            />
          )
        )}
      </Suspense>
    </div>
  );
}
