import { appById } from "@open-workspace/client-core/apps";
import type { FileViewProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { PageSurface } from "@open-workspace/client-core/frames/PageSurface";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { ArrowLeft } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Tabs } from "@open-workspace/client-core/ui/Tabs";
import type { MeetingBrief } from "@open-workspace/core/call-after-meeting";
import type { MeetingSummary, RecordingView, Transcript } from "@open-workspace/core/call-artifacts";
import type { ReactNode } from "react";
import { useEffect, useMemo, useState } from "react";
import { SessionMessages } from "./Attendance";
import type { MeetingView } from "./common";
import { loadTranscriptSegmentAnchor, parseRecordingFileAnchorQuery } from "./knowledge-navigation";
import type { ResolvedTranscriptSegment, TranscriptAnchorRouteTarget } from "./knowledge-navigation";
import { MeetingShareTarget } from "./MeetingAccess";
import { BriefContent } from "./MeetingMinutes";
import { useRecordingResult } from "./recording-result";
import { RecordingMinutes } from "./RecordingMinutes";
import { RecordingPlayback } from "./RecordingPlayback";
import type { CitedMinutes, CitedSpeech } from "./RecordingPlayback";
import { TranscriptPassages } from "./TranscriptPassages";
import "./meet.css";

/*
 * A meeting's recording opened from Drive (R5): the file Google Meet saves in its organizer's Meet Recordings folder.
 * The Drive file holds no bytes; its id is the recording's, so the page asks the recording module, which asks the
 * Drive file who may play and download it. A reader without access is told so and nothing more.
 */

function anchorTargetKey(target: TranscriptAnchorRouteTarget | undefined): string {
  if (!target) return "";
  return JSON.stringify([
    target.transcriptId ?? "",
    target.callId ?? "",
    target.revision ?? "",
    target.segmentId ?? "",
    target.startMs ?? "",
    target.endMs ?? "",
    target.passageId ?? "",
    target.quote?.exact ?? "",
    target.quote?.prefix ?? "",
    target.quote?.suffix ?? "",
  ]);
}

export default function RecordingFile({ file, back }: FileViewProps) {
  const [hash, setHash] = useState(() => (typeof location !== "undefined" ? location.hash : ""));
  useEffect(() => {
    if (typeof window === "undefined") return;
    const sync = () => setHash(location.hash);
    window.addEventListener("hashchange", sync);
    return () => window.removeEventListener("hashchange", sync);
  }, []);
  const anchorQuery = useMemo(() => parseRecordingFileAnchorQuery(hash), [hash]);
  return <RecordingReader file={file} back={back} anchorQuery={anchorQuery} />;
}

export function MinutesSource({
  summary,
  item,
  revision,
  evidence,
}: {
  summary: string;
  item?: number;
  revision?: number;
  evidence?: number;
}) {
  const t = useT();
  const notes = useRecordingResult<MeetingSummary>("minutes.summary.get", "summary", summary);
  const source = useRecordingResult<Transcript>(
    "transcription.transcript.get",
    "transcript",
    notes.result?.transcriptRef.id,
    notes.result?.sourceRevision,
  );
  if (notes.problem && item === undefined) return <SharedBrief key={summary} summary={summary} />;
  if (notes.problem || source.problem) return <p role="alert">{t("meet.minutes.unavailable")}</p>;
  if (!notes.result || !source.result) return <LoadingBar label={t("meet.recordingFile.loading")} />;
  if (!source.result.recordingRef)
    return (
      <LiveMinutes
        key={summary}
        summary={summary}
        transcript={source.result}
        item={item}
        revision={revision}
        refresh={source.refresh}
      />
    );
  if (item === undefined)
    return (
      <RecordingReader
        file={{ id: source.result.recordingRef.id, name: t("meet.minutes.title") }}
        back="#/meet"
        target={{ summary, transcript: source.result }}
      />
    );

  const point = notes.result.structuredResult[item];
  const segment = evidence === undefined ? undefined : point?.evidence[evidence]?.segmentId;
  if (!point || (evidence !== undefined && !segment) || (revision !== undefined && notes.result.revision !== revision))
    return <p role="alert">{t("meet.minutes.unavailable")}</p>;
  return (
    <RecordingReader
      file={{ id: source.result.recordingRef.id, name: t("meet.minutes.title") }}
      back={
        point.todo
          ? `#/calendar/tasks/item/${encodeURIComponent(point.todo)}`
          : point.kind === "action"
            ? "#/calendar/tasks"
            : "#/meet"
      }
      target={{ transcript: source.result, summary, item, revision, segment }}
    />
  );
}

function useMeetingTitle(origin?: { type: string; id: string }) {
  const meeting = origin?.type === "meet.meeting" ? origin.id : undefined;
  const [current, setCurrent] = useState<MeetingView>();
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!meeting) return;
        let active = true;
        void callCapability<{ meeting: MeetingView }>("meet.meeting.get", { meeting }).then(
          (answer) => {
            if (active) setCurrent(answer.meeting);
          },
          () => {},
        );
        return () => {
          active = false;
        };
      }),
    [meeting],
  );
  return current?.id === meeting ? current?.title : undefined;
}

function MinutesPage({ children, title }: { children: ReactNode; title?: string }) {
  const t = useT();
  const name = title || t("meet.minutes.title");
  const [heading, setHeading] = useState<HTMLDivElement | null>(null);
  return (
    <PageSurface mode="file" app={appById("meet")!} title={name} className="ph mr-file">
      <main className="mr-file-body">
        <div className="mr-file-head">
          <a className="mr-file-back" href="#/meet" aria-label={t("meet.recordingFile.back")}>
            <ArrowLeft size={20} />
          </a>
          <h1>{name}</h1>
          <div className="mr-file-share" ref={setHeading} />
        </div>
        <MeetingShareTarget.Provider value={heading}>{children}</MeetingShareTarget.Provider>
      </main>
    </PageSurface>
  );
}

function SharedBrief({ summary }: { summary: string }) {
  const t = useT();
  const [result, setResult] = useState<MeetingBrief | null>();
  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        void callCapability<MeetingBrief>("minutes.brief.get", { summary }).then(
          (brief) => {
            if (active) setResult(brief);
          },
          () => {
            if (active) setResult(null);
          },
        );
        return () => {
          active = false;
        };
      }),
    [summary],
  );
  return (
    <MinutesPage>
      {result ? (
        <BriefContent brief={result} />
      ) : result === null ? (
        <p role="alert">{t("meet.minutes.unavailable")}</p>
      ) : (
        <LoadingBar />
      )}
    </MinutesPage>
  );
}

function LiveMinutes({
  summary,
  item,
  revision,
  transcript,
  refresh,
}: {
  summary: string;
  item?: number;
  revision?: number;
  transcript: Transcript;
  refresh(): void;
}) {
  const t = useT();
  const clocks = new Map();
  const title = useMeetingTitle(transcript.liveSource?.origin);
  const [selected, setSelected] = useState("minutes");
  const [passage, setPassage] = useState<string>();
  const [citation, setCitation] = useState(0);
  return (
    <MinutesPage title={title}>
      <RecordingMinutes
        transcript={transcript}
        target={{ summary, item, revision }}
        clocks={clocks}
        play={() => {}}
        openPassage={(id) => {
          setPassage(id);
          setCitation((current) => current + 1);
          setSelected("transcript");
        }}
      >
        {(panel) => (
          <Tabs
            aria-label={t("meet.recording.review")}
            className="mr-reader"
            keepMounted
            value={selected}
            onValueChange={(tab) => {
              setPassage(undefined);
              setSelected(tab);
            }}
            items={[
              { value: "minutes", label: t("meet.minutes.title"), panel },
              {
                value: "transcript",
                label: t("meet.transcript.title"),
                panel: (
                  <section className="mr-transcript" aria-label={t("meet.transcript.title")}>
                    <TranscriptPassages
                      context={citation}
                      highlightedSegmentId={passage}
                      transcript={transcript}
                      clocks={clocks}
                      media={null}
                      play={() => {}}
                      refresh={refresh}
                    />
                  </section>
                ),
              },
            ]}
          />
        )}
      </RecordingMinutes>
    </MinutesPage>
  );
}

export function TranscriptSource({ target }: { target: TranscriptAnchorRouteTarget }) {
  const t = useT();
  const targetKey = anchorTargetKey(target);
  const [resolved, setResolved] = useState<ResolvedTranscriptSegment>();
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setResolved(undefined);
        void loadTranscriptSegmentAnchor(target).then((result) => {
          if (live) setResolved(result);
        });
        return () => {
          live = false;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
      }),
    [targetKey],
  );

  if (!resolved) return <LoadingBar label={t("meet.recordingFile.loading")} />;
  if (resolved.status === "unavailable") {
    return (
      <p role="alert" data-anchor-status="unavailable">
        {t("meet.transcript.citationUnavailable")}
      </p>
    );
  }
  const speechTarget: CitedSpeech = {
    transcript: resolved.transcript,
    passage: resolved.segment,
    startMs: resolved.startMs,
    status: resolved.status,
  };
  if (resolved.transcript.recordingRef) {
    return (
      <RecordingReader
        file={{ id: resolved.transcript.recordingRef.id, name: t("meet.transcript.title") }}
        back="#/meet"
        initialRecording={resolved.recording}
        target={speechTarget}
      />
    );
  }
  const emptyClocks = new Map();
  return (
    <PageSurface mode="file" app={appById("meet")!} title={t("meet.transcript.title")} className="ph mr-file">
      <main className="mr-file-body">
        <div className="mr-file-head">
          <a
            className="mr-file-back"
            href="#/meet"
            aria-label={t("meet.recordingFile.back")}
            title={t("meet.recordingFile.back")}
          >
            <ArrowLeft size={20} />
          </a>
          <h1>{t("meet.transcript.title")}</h1>
        </div>
        <section
          className="mr-transcript"
          aria-label={t("meet.transcript.title")}
          data-anchor-start-ms={String(resolved.startMs)}
        >
          {resolved.status === "moved" && (
            <p className="mr-anchor-notice" data-anchor-status="moved">
              <output>{t("meet.transcript.passageMoved")}</output>
            </p>
          )}
          {resolved.status === "changed_readonly" && (
            <p className="mr-anchor-notice" data-anchor-status="changed_readonly">
              <output>{t("meet.transcript.passageChanged")}</output>
            </p>
          )}
          <TranscriptPassages
            transcript={resolved.transcript}
            clocks={emptyClocks}
            media={null}
            play={() => {}}
            refresh={() => {}}
            highlightedSegmentId={resolved.segment.segmentId}
          />
        </section>
      </main>
    </PageSurface>
  );
}

function RecordingReader({
  file,
  back,
  target,
  initialRecording,
  anchorQuery,
}: {
  file: { id: string; name: string };
  back: string;
  target?: CitedMinutes | CitedSpeech;
  initialRecording?: RecordingView;
  anchorQuery?: TranscriptAnchorRouteTarget;
}) {
  const t = useT();
  const locale = useLocale();
  const [found, setFound] = useState<{ recording?: RecordingView; problem?: string } | undefined>(
    initialRecording && initialRecording.id === file.id ? { recording: initialRecording } : undefined,
  );
  const [queryTarget, setQueryTarget] = useState<CitedSpeech>();
  const [queryUnavailable, setQueryUnavailable] = useState(false);

  useEffect(
    () =>
      scheduleLoad(() => {
        if (initialRecording && initialRecording.id === file.id) {
          setFound({ recording: initialRecording });
          return;
        }
        let live = true;
        void callCapability<RecordingView>("recording.recording.get", { recording: file.id }).then(
          (recording) => {
            if (live) setFound({ recording });
          },
          (error: unknown) => {
            if (live) setFound({ problem: errorText(error) });
          },
        );
        return () => {
          live = false;
        };
      }),
    [file.id, initialRecording],
  );

  const recording = found?.recording?.id === file.id ? found.recording : undefined;
  const anchorQueryKey = anchorTargetKey(anchorQuery);
  const hasExplicitTarget = Boolean(target);

  useEffect(
    () =>
      scheduleLoad(() => {
        if (!anchorQuery || hasExplicitTarget || !recording) {
          setQueryTarget(undefined);
          setQueryUnavailable(false);
          return;
        }
        let live = true;
        setQueryTarget(undefined);
        setQueryUnavailable(false);
        void (async () => {
          let resolved: ResolvedTranscriptSegment | undefined;
          if (anchorQuery.transcriptId || anchorQuery.passageId || anchorQuery.callId) {
            resolved = await loadTranscriptSegmentAnchor(anchorQuery);
          } else {
            const located = await callCapability<{ transcript?: string }>("transcription.transcript.find", {
              recording: recording.id,
              sourceRevision: recording.revision,
            }).catch(() => ({ transcript: undefined }));
            if (located.transcript) {
              resolved = await loadTranscriptSegmentAnchor({
                ...anchorQuery,
                transcriptId: located.transcript,
                callId: recording.callId,
              });
            }
          }
          if (!live) return;
          if (!resolved || resolved.status === "unavailable" || resolved.transcript.recordingRef?.id !== recording.id) {
            setQueryTarget(undefined);
            setQueryUnavailable(true);
            return;
          }
          setQueryTarget({
            transcript: resolved.transcript,
            passage: resolved.segment,
            startMs: resolved.startMs,
            status: resolved.status,
          });
        })();
        return () => {
          live = false;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
      }),
    [anchorQueryKey, hasExplicitTarget, recording?.id, recording?.revision, recording?.callId],
  );

  const [shareTarget, setShareTarget] = useState<HTMLDivElement | null>(null);
  const activeTarget = target ?? queryTarget;
  const meetingTitle = useMeetingTitle(!recording?.title && target ? recording?.origin : undefined);
  return (
    <PageSurface mode="file" app={appById("meet")!} title={file.name} className="ph mr-file">
      <main className="mr-file-body">
        <div className="mr-file-head">
          <a
            className="mr-file-back"
            href={back}
            aria-label={t("meet.recordingFile.back")}
            title={t("meet.recordingFile.back")}
          >
            <ArrowLeft size={20} />
          </a>
          <h1>{recording?.title || meetingTitle || file.name}</h1>
          <div className="mr-file-share" ref={setShareTarget} />
        </div>
        {!found && <LoadingBar label={t("meet.recordingFile.loading")} />}
        {found?.problem && (
          <p role="alert" className="mr-problem">
            {found.problem}
          </p>
        )}
        {queryUnavailable && (
          <p role="alert" className="mr-problem" data-anchor-status="unavailable">
            {t("meet.transcript.citationUnavailable")}
          </p>
        )}
        {recording && (
          <>
            <div className="mr-review">
              <p className="mr-when">{displayDateTime(recording.timeline.startedAt, locale)}</p>
              {recording.state !== "ready" && (
                <p className={`mr-state mr-state-${recording.state}`}>{t(`meet.recording.state.${recording.state}`)}</p>
              )}
              {((activeTarget && (!("summary" in activeTarget) || activeTarget.item !== undefined)) ||
                !recording.objects.length ||
                !["ready", "partial"].includes(recording.state)) && <SessionMessages call={recording.callId} />}
            </div>
            {recording.state === "partial" && <p className="mr-note">{t("meet.recording.partial")}</p>}
            <MeetingShareTarget.Provider value={shareTarget}>
              <RecordingPlayback
                key={recording.id + ":" + recording.revision}
                recording={recording}
                target={activeTarget}
              />
            </MeetingShareTarget.Provider>
          </>
        )}
      </main>
    </PageSurface>
  );
}
