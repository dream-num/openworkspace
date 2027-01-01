import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { serverStatus } from "@open-workspace/client-core/server";
import { download, errorText, ShareDialog } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Download, FileText, Users } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Tabs } from "@open-workspace/client-core/ui/Tabs";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { RecordingView, Transcript } from "@open-workspace/core/call-artifacts";
import { finished } from "@open-workspace/core/task";
import type { TaskView } from "@open-workspace/core/task";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { SessionMessages } from "./Attendance";
import { useRecordingResult } from "./recording-result";
import { hasMeetingNotes } from "./recording-timeline";
import type { ReplayClocks, ReplayMedia } from "./recording-timeline";
import { RecordingMinutes } from "./RecordingMinutes";
import { TranscriptPassages } from "./TranscriptPassages";

const CallMessages = lazy(() => import("./CallMessages"));

function TranscriptStatus({ id, state }: { id: string; state: Transcript["state"] }) {
  const t = useT();
  const [task, setTask] = useState<Pick<TaskView, "state" | "position" | "runAfter" | "error">>();
  useEffect(() => {
    let live = true,
      timer: ReturnType<typeof setTimeout>;
    async function read() {
      try {
        // Transcription uses the same ID for its artifact and its private workspace task.
        const task = await callCapability<TaskView>("workspace.task.get", { id });
        if (!live) return;
        // A decision wait can be woken early; its expiration is not a speech retry deadline.
        const timedRetry =
          task.state === "retrying" || task.error?.code === "rate_limited" || task.error?.code === "unavailable";
        setTask({
          state: task.state,
          error: task.error,
          position: task.position,
          runAfter: timedRetry ? task.runAfter : undefined,
        });
        if (finished(task.state)) return;
      } catch (error) {
        if (!live) return;
        setTask(undefined);
        if (
          error instanceof CapabilityRefusal &&
          ["forbidden", "unauthenticated", "not_found", "not_enabled"].includes(error.code)
        )
          return;
      }
      timer = setTimeout(() => void read(), 1000);
    }
    void read();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [id]);
  const detail = task?.error?.detail;
  if (task?.state === "failed" && detail && typeof detail === "object") {
    if (detail.reason === "historical_microphone_incomplete") return t("meet.transcript.historicalIncomplete");
    if (detail.reason === "historical_microphone_recorder") return t("meet.transcript.historicalRecorder");
  }
  if (task?.state === "queued" && task.position !== undefined)
    return t("meet.transcript.queuePosition", { count: task.position });
  if ((task?.state === "waiting" || task?.state === "retrying") && task.runAfter !== undefined) {
    return t("meet.transcript.retryTime", { time: task.runAfter });
  }
  return t(`meet.transcript.state.${task?.state === "running" ? "running" : state}`);
}

export function RecordingTranscript({
  recording,
  clocks,
  media,
  play,
  compact,
  onPassages,
  onCurrent,
  active,
  onSelect,
  context,
}: {
  recording: RecordingView;
  clocks: ReplayClocks;
  media: ReplayMedia | null;
  compact?: boolean;
  active?: string;
  onSelect(tab: string): void;
  context: number;
  onCurrent?(segment?: Transcript["segments"][number]): void;
  onPassages(passages: Transcript["segments"] | undefined): void;
  play(object: string, seconds: number): void;
}) {
  const t = useT();
  const notes = hasMeetingNotes(recording);
  const [expanded, setExpanded] = useState(!compact || notes);
  const owner = recording.you.role === "owner";
  const hasMicrophone = recording.tracks.some((track) => track.source === "microphone");
  const waiting =
    owner &&
    hasMicrophone &&
    (recording.transcription === "follows" || notes) &&
    recording.transcription !== "queue_full" &&
    recording.transcription !== "not_for_partial";
  // Partial captures retain their original microphone files even when only the mix is public.
  const replayOnly = !recording.tracks.some(
    (track) =>
      track.source === "microphone" &&
      (track.object ||
        track.segments.some(
          (part) => part.object || (owner && recording.state === "partial" && part.state === "valid"),
        )),
  );
  const [installed, setInstalled] = useState(false),
    [loaded, setLoaded] = useState(false);
  const [id, setId] = useState<string>();
  const [revision, setRevision] = useState<number>();
  const {
    result,
    problem: readProblem,
    refresh,
  } = useRecordingResult<Transcript>("transcription.transcript.get", "transcript", id, revision);
  useEffect(() => {
    onPassages(result?.segments);
    return () => onPassages(undefined);
  }, [result?.segments, onPassages]);
  const [problem, setProblem] = useState<string>(),
    [operation, setOperation] = useState<string>();
  const pending = !!operation;
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    let live = true,
      timer: ReturnType<typeof setTimeout>;
    async function find(attempt: number) {
      const found = await callCapability<{ transcript?: string }>("transcription.transcript.find", {
        recording: recording.id,
        sourceRevision: recording.revision,
      });
      if (!live) return;
      if (!found.transcript && waiting && attempt < 15)
        timer = setTimeout(() => void find(attempt + 1).catch(() => setLoaded(true)), 2000);
      else {
        setId(found.transcript);
        setLoaded(true);
      }
    }
    void serverStatus()
      .then(async (status) => {
        if (!live || !status?.modules || !("transcription" in status.modules)) return;
        setInstalled(true);
        await find(0);
      })
      .catch(() => {
        if (live) setInstalled(false);
      });
    return () => {
      live = mounted.current = false;
      clearTimeout(timer);
    };
  }, [recording.id, recording.revision, waiting]);
  async function request() {
    setOperation("request");
    setProblem(undefined);
    try {
      const created = await callCapability<{ transcript: string }>("transcription.transcript.create", {
        recording: recording.id,
      });
      if (mounted.current) setId(created.transcript);
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) setOperation(undefined);
    }
  }
  const [driveLink, setDriveLink] = useState<{ file: string; name: string }>();
  const [sharingFile, setSharingFile] = useState<WorkspaceFile>();
  const filedId = driveLink?.file ?? result?.driveFile?.file;
  async function shareDocument() {
    if (!filedId) return;
    try {
      const file = await fileAsNow(filedId);
      if (!mounted.current) return;
      if (file) setSharingFile(file);
      else setProblem(t("meet.transcript.fileUnavailable"));
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    }
  }
  async function fileInDrive() {
    if (!result?.you?.export) return;
    setOperation("file");
    setProblem(undefined);
    try {
      const filed = await callCapability<{ file: string; name: string }>("transcription.transcript.file", {
        transcript: result.id,
        expectedRevision: result.revision,
        shareWithInvitees: false,
      });
      if (mounted.current) {
        setDriveLink({ file: filed.file, name: filed.name });
        refresh();
      }
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) setOperation(undefined);
    }
  }
  async function exportSubtitles() {
    if (!result?.you?.export) return;
    setOperation("export");
    setProblem(undefined);
    try {
      const file = await callCapability<{ webvtt: string }>("transcription.transcript.export", {
        transcript: result.id,
        expectedRevision: result.revision,
      });
      if (mounted.current)
        download(new Blob([file.webvtt], { type: "text/vtt;charset=utf-8" }), "meeting-transcript.vtt");
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) setOperation(undefined);
    }
  }
  // Reopening chat checks session permissions again. Only its reading position survives the visit.
  const chatScroll = useRef(0);
  const archiveRef = useCallback((panel: HTMLDivElement | null) => {
    if (!panel) return;
    panel.scrollTop = chatScroll.current;
    return () => {
      chatScroll.current = panel.scrollTop;
    };
  }, []);
  const messages = !compact && <SessionMessages call={recording.callId} />;
  if (!installed) return messages;
  if (!loaded)
    return (
      <>
        {waiting && (
          <p>
            <output>{t("meet.recording.preparingNotes")}</output>
          </p>
        )}
        {messages}
      </>
    );
  if (!id && !["owner", "manager", "editor"].includes(recording.you.role ?? "")) return messages;
  if (!id && !hasMicrophone)
    return (
      <>
        {owner && notes && (
          <p>
            <output>{t("meet.recording.noMicrophone")}</output>
          </p>
        )}
        {messages}
      </>
    );
  if (!id && replayOnly && (!owner || (!waiting && recording.transcription !== "queue_full"))) return messages;
  const trigger = compact && (
    <Button expanded={expanded} onClick={() => setExpanded(!expanded)}>
      {t("meet.transcript.title")}
    </Button>
  );
  if (!expanded) return trigger;
  function review(minutes?: ReactNode, hasSummary = false) {
    const selected =
      active === "chat" || active === "transcript" || (active === "minutes" && minutes)
        ? active
        : hasSummary
          ? "minutes"
          : "transcript";
    const transcript = (
      <section aria-label={t("meet.transcript.title")} className="mr-transcript">
        <h2>{t("meet.transcript.title")}</h2>
        {!id && (
          <>
            {recording.transcription === "queue_full" && recording.you.role === "owner" && (
              <p>
                <output>{t("meet.transcript.queueFull")}</output>
              </p>
            )}
            <p>{t("meet.transcript.destination")}</p>
            <Button variant="tonal" {...pendingButton(operation === "request", pending)} onClick={() => void request()}>
              {t("meet.transcript.generate")}
            </Button>
          </>
        )}
        {(problem || readProblem) && <p role="alert">{problem || readProblem}</p>}
        {result && (
          <>
            <p>
              <output>
                {["queued", "running", "failed", "partial"].includes(result.state) ? (
                  <TranscriptStatus key={result.id} id={result.id} state={result.state} />
                ) : (
                  t(`meet.transcript.state.${result.state}`)
                )}
              </output>
            </p>
            {result.state === "ready" &&
              result.originalRevision !== undefined &&
              result.latestRevision !== undefined && (
                <>
                  <p>
                    {result.revision === result.originalRevision
                      ? t("meet.transcript.original")
                      : t("meet.transcript.version", { revision: result.revision })}
                    {result.edited && (
                      <>
                        {" "}
                        · {t("meet.transcript.editedBy")} <PersonChip id={result.edited.by} />
                      </>
                    )}
                  </p>
                  {result.revision < result.latestRevision && (
                    <p>
                      <output>{t("meet.transcript.older")}</output>
                    </p>
                  )}
                  {result.revision > result.originalRevision && (
                    <Button disabled={pending} onClick={() => setRevision(result.revision - 1)}>
                      {t("meet.transcript.previous")}
                    </Button>
                  )}
                  {result.revision < result.latestRevision && (
                    <Button
                      disabled={pending}
                      onClick={() =>
                        setRevision(result.revision + 1 === result.latestRevision ? undefined : result.revision + 1)
                      }
                    >
                      {t("meet.transcript.next")}
                    </Button>
                  )}
                </>
              )}
            {result.segments.length > 0 && (
              <TranscriptPassages
                key={result.id + ":" + result.revision}
                transcript={result}
                clocks={clocks}
                media={media}
                tracks={recording.tracks}
                play={play}
                refresh={refresh}
                visible={!!compact || selected === "transcript"}
                onCurrent={onCurrent}
                context={context}
              />
            )}
            {result.state === "ready" && (result.driveFile || driveLink) && (
              <p className="mr-transcript-drive">
                <a
                  data-testid="transcript-drive-link"
                  href={`#/file/${(driveLink ?? result.driveFile)!.file}`}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {t("meet.transcript.openInDrive", { name: (driveLink ?? result.driveFile)!.name })}
                </a>
              </p>
            )}
            {result.state === "ready" && result.you?.export && (
              <div className="mr-transcript-actions">
                <Button
                  data-testid="transcript-file-drive"
                  variant="tonal"
                  icon={FileText}
                  {...pendingButton(operation === "file", pending)}
                  onClick={() => void fileInDrive()}
                >
                  {t(result.driveFile || driveLink ? "meet.transcript.updateDrive" : "meet.transcript.saveToDrive")}
                </Button>
                {filedId && (
                  <Button variant="outlined" icon={Users} onClick={() => void shareDocument()}>
                    {t("meet.transcript.shareDocument")}
                  </Button>
                )}
                <Button
                  variant="outlined"
                  icon={Download}
                  {...pendingButton(operation === "export", pending)}
                  onClick={() => void exportSubtitles()}
                >
                  {t("meet.transcript.download")}
                </Button>
              </div>
            )}
            {result.state === "ready" && result.you?.export && (
              <p className="mr-note">{t("meet.transcript.saveAudience")}</p>
            )}
            {sharingFile && (
              <ShareDialog
                initialRole="viewer"
                file={sharingFile}
                files={[sharingFile]}
                onClose={() => setSharingFile(undefined)}
              />
            )}
            {result.state === "ready" && !result.segments.length && <p>{t("meet.transcript.silence")}</p>}
          </>
        )}
      </section>
    );
    if (compact)
      return (
        <>
          {trigger}
          {minutes}
          {transcript}
        </>
      );
    return (
      <Tabs
        aria-label={t("meet.recording.review")}
        className="mr-reader"
        keepMounted
        value={selected}
        onValueChange={onSelect}
        items={[
          ...(minutes ? [{ value: "minutes", label: t("meet.minutes.title"), panel: minutes }] : []),
          { value: "transcript", label: t("meet.transcript.title"), panel: transcript },
          {
            value: "chat",
            label: t("meet.recording.chatFiles"),
            panel: selected === "chat" && (
              <Suspense fallback={<LoadingBar />}>
                <CallMessages key={recording.callId} call={recording.callId} archiveRef={archiveRef} />
              </Suspense>
            ),
          },
        ]}
      />
    );
  }
  if (result?.state !== "ready") return review();
  return (
    <RecordingMinutes
      key={result.id + ":" + result.revision}
      transcript={result}
      recording={recording}
      clocks={clocks}
      play={play}
    >
      {review}
    </RecordingMinutes>
  );
}
