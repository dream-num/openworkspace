import { recordImplicitFeedbackSignal } from "@open-workspace/client-core/ai-feedback";
import { AiFeedbackControls } from "@open-workspace/client-core/AiFeedbackControls";
import { AiFeedbackRequestBar } from "@open-workspace/client-core/AiFeedbackRequestBar";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { serverStatus } from "@open-workspace/client-core/server";
import { download, errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Pencil, Play } from "@open-workspace/client-core/ui/icons";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { minutesDocumentCommand, proposeMinutesTodos } from "@open-workspace/core/call-artifacts";
import type { MeetingSummary, RecordingView, Transcript, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { MeetingDocument } from "./MeetingDocument";
import { useRecordingResult } from "./recording-result";
import {
  hasMeetingNotes,
  microphoneNumbers,
  passageTarget,
  recordedSpeaker,
  recordingTimeLabel,
} from "./recording-timeline";
import type { ReplayClocks, ReplayTarget } from "./recording-timeline";
import { RecordingSpeaker } from "./RecordingSpeaker";

function jump(heading: HTMLElement | null) {
  heading?.focus({ preventScroll: true });
  heading?.scrollIntoView({ block: "start" });
}

export function RecordingTime({
  segment,
  target,
  play,
}: {
  segment: TranscriptSegment;
  target?: ReplayTarget;
  play(object: string, seconds: number): void;
}) {
  const locale = useLocale();
  return (
    <Button
      icon={Play}
      disabled={!target}
      onClick={() => {
        if (target) play(target.object, target.seconds);
      }}
    >
      {recordingTimeLabel(locale, segment.startMs / 1000)}
    </Button>
  );
}

function reviewPassages(minutes: MeetingSummary, transcript: Transcript) {
  const byId = new Map(transcript.segments.map((segment) => [segment.segmentId, segment]));
  const resolve = (item: Pick<MeetingSummary["structuredResult"][number], "evidence">) =>
    item.evidence.flatMap((cite) => {
      const segment = byId.get(cite.segmentId);
      return segment &&
        cite.transcriptRevision === transcript.revision &&
        segment.startMs === cite.startMs &&
        segment.endMs === cite.endMs
        ? [segment]
        : [];
    });
  const cited = minutes.structuredResult.map(resolve);
  const overview = minutes.overview ? resolve(minutes.overview) : [];
  const covered = new Set([...overview, ...cited.flat()]);
  return {
    cited,
    overview,
    uncited: transcript.segments.filter((segment) => segment.text.trim() && !covered.has(segment)),
  };
}

function EvidenceAccess({ minutes, onClose }: { minutes: MeetingSummary; onClose(): void }) {
  const t = useT();
  const [person, setPerson] = useState<{ id: string; name: string }>();
  const [busy, setBusy] = useState(false),
    [problem, setProblem] = useState(""),
    [notice, setNotice] = useState("");
  async function change(shared: boolean) {
    if (!person || busy) return;
    setBusy(true);
    setProblem("");
    setNotice("");
    try {
      await callCapability("minutes.summary.share", {
        summary: minutes.id,
        expectedRevision: minutes.revision,
        user: person.id,
        shared,
      });
      setNotice(t(shared ? "meet.minutes.evidenceGranted" : "meet.minutes.evidenceRemoved", { name: person.name }));
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Dialog className="mr-share-dialog" title={t("meet.minutes.evidenceAccess")} onClose={onClose}>
      <p>{t("meet.minutes.evidenceScope")}</p>
      <PeoplePicker
        kinds={["person"]}
        disabled={busy}
        label={t("meet.minutes.evidenceEmployee")}
        placeholder={t("meet.minutes.evidenceEmployee")}
        floating
        searchOnFocus={false}
        onValueChange={() => {
          setPerson(undefined);
          setNotice("");
          setProblem("");
        }}
        onPick={(entry) => {
          setPerson(entry);
          setNotice("");
          setProblem("");
        }}
      />
      {person && (
        <div className="mr-share-person">
          <PersonChip id={person.id} name={person.name} />
          <Button variant="text" disabled={busy} onClick={() => void change(false)}>
            {t("meet.minutes.unshareEvidence", { name: person.name })}
          </Button>
        </div>
      )}
      {problem && <p role="alert">{problem}</p>}
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      <div className="mr-share-buttons">
        <Button variant="text" onClick={onClose}>
          {t("meet.close")}
        </Button>
        {person && (
          <Button variant="filled" disabled={busy} onClick={() => void change(true)}>
            {t("meet.minutes.shareEvidence", { name: person.name })}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

export function RecordingMinutes({
  transcript,
  recording,
  clocks,
  play,
  target,
  children,
}: {
  children?(panel?: ReactNode, hasSummary?: boolean): ReactNode;
  transcript: Transcript;
  recording: RecordingView;
  clocks: ReplayClocks;
  play(object: string, seconds: number): void;
  target?: { summary: string; item: number; revision?: number; segment?: string };
}) {
  const t = useT(),
    mounted = useRef(false);
  const requested = recording.you.role === "owner" && !transcript.edited && hasMeetingNotes(recording);
  const [available, setAvailable] = useState(!!target),
    [id, setId] = useState(target?.summary);
  const linkedItem = useRef<HTMLLIElement>(null),
    linkedSegment = useRef<HTMLSpanElement>(null);
  const decisionHeading = useRef<HTMLHeadingElement>(null),
    actionHeading = useRef<HTMLHeadingElement>(null),
    discussionPanel = useRef<HTMLDetailsElement>(null);
  const [sharing, setSharing] = useState<string>();
  const [proposed, setProposed] = useState<number>();
  const [nativeEditor, setNativeEditor] = useState(false),
    [showUncited, setShowUncited] = useState(false);
  const [operation, setOperation] = useState<string>(),
    [problem, setProblem] = useState<string>();
  const pending = !!operation;
  const [draft, setDraft] = useState<{
    item: number;
    revision: number;
    text: string;
    assigneeId?: string | null;
    dueDate?: string | null;
  }>();
  const read = useRecordingResult<MeetingSummary>("minutes.summary.get", "summary", id);
  useEffect(() => {
    let live = true,
      timer: ReturnType<typeof setTimeout>;
    mounted.current = true;
    void serverStatus()
      .then(async (status) => {
        if (!live || !status?.modules || !("minutes" in status.modules)) return;
        setNativeEditor("exchange" in status.modules);
        if (target) return;
        async function find(attempt: number) {
          const found = await callCapability<{ summary?: string; canGenerate?: boolean }>("minutes.summary.find", {
            transcript: transcript.id,
            revision: transcript.revision,
          });
          if (!live) return;
          if (!found.summary && requested && attempt < 15)
            timer = setTimeout(() => void find(attempt + 1).catch(() => setAvailable(false)), 2000);
          else {
            setId(found.summary);
            setAvailable(Boolean(found.summary || found.canGenerate));
          }
        }
        await find(0);
      })
      .catch(() => {
        /* An unavailable optional module contributes no reader. */
      });
    return () => {
      live = mounted.current = false;
      clearTimeout(timer);
    };
  }, [transcript.id, transcript.revision, target, requested]);
  useEffect(() => {
    if (read.result?.state === "ready" && target) (linkedSegment.current ?? linkedItem.current)?.focus();
  }, [read.result?.id, read.result?.state, target]);
  useLiveEvents(
    read.result?.state === "ready" ? ["todos.item.*", "minutes.summary.edited"] : [],
    (event) => {
      if (
        event.subject === id ||
        read.result?.structuredResult.some((item) => item.todo && event.subject === item.todo)
      )
        read.refresh();
    },
    read.refresh,
  );
  async function propose(items: number[]) {
    if (!read.result?.you?.proposeTodos || pending) return;
    setOperation("propose");
    setProblem(undefined);
    try {
      const result = await callCapability<{ actions: number }>(proposeMinutesTodos.id, {
        summary: read.result.id,
        expectedRevision: read.result.revision,
        items,
      });
      if (mounted.current) setProposed(result.actions);
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) {
        setOperation(undefined);
        read.refresh();
      }
    }
  }
  async function generate() {
    setOperation("generate");
    setProblem(undefined);
    try {
      const created = await callCapability<{ summary: string }>("minutes.summary.generate", {
        transcript: transcript.id,
        expectedRevision: transcript.revision,
      });
      if (mounted.current) setId(created.summary);
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) setOperation(undefined);
    }
  }
  async function save(change = draft) {
    if (!id || !change || pending) return;
    setOperation("save");
    setProblem(undefined);
    try {
      await callCapability("minutes.summary.edit", {
        summary: id,
        expectedRevision: change.revision,
        item: change.item,
        text: change.text,
        assigneeId: change.assigneeId,
        dueDate: change.dueDate,
      });
      if (mounted.current) setDraft(undefined);
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) {
        setOperation(undefined);
        read.refresh();
      }
    }
  }
  async function createDocument(source: MeetingSummary) {
    const { file } = await callCapability<{ file: string }>(minutesDocumentCommand.id, {
      summary: source.id,
      expectedRevision: source.revision,
    });
    void recordImplicitFeedbackSignal(source.id, "inserted", "meeting_minutes");
    if (mounted.current) read.refresh();
    return file;
  }
  async function exportText() {
    if (!id || pending) return;
    setOperation("export");
    setProblem(undefined);
    try {
      const file = await callCapability<{ markdown: string }>("minutes.summary.export", { summary: id });
      void recordImplicitFeedbackSignal(id, "copied", "meeting_minutes");
      if (mounted.current)
        download(new Blob([file.markdown], { type: "text/markdown;charset=utf-8" }), "meeting-minutes.md");
    } catch (error) {
      if (mounted.current) setProblem(errorText(error));
    } finally {
      if (mounted.current) setOperation(undefined);
    }
  }
  if (!available) return children ? children() : null;
  const found = read.result;
  if (found && target?.revision !== undefined && target.revision !== found.revision)
    return <p role="alert">{t("meet.minutes.unavailable")}</p>;
  const minutes =
    (!transcript.recordingRef || found?.transcriptRef.workspace === transcript.recordingRef.workspace) &&
    found?.transcriptRef.id === transcript.id &&
    found.sourceRevision === transcript.revision
      ? found
      : undefined;
  const speakers = microphoneNumbers(transcript.segments);
  const passages = minutes?.state === "ready" ? reviewPassages(minutes, transcript) : undefined;
  const points =
    minutes?.structuredResult.map((item, index) => {
      // An optional standalone first paragraph is a headline. Keep the original text for editing and links.
      const split = item.kind === "action" ? -1 : item.text.indexOf("\n\n");
      const headline = split > 0 ? item.text.slice(0, split).trim() : "";
      const body = headline ? item.text.slice(split + 2).trim() : "";
      const pledge =
        item.commitmentSegment && passages?.cited[index].find((s) => s.segmentId === item.commitmentSegment);
      const speaker = pledge ? recordedSpeaker(pledge, recording.tracks) : undefined;
      return { item, index, headline: body && headline, body: body || item.text, speaker };
    }) ?? [];
  const narrative = points.some(({ headline }) => headline);
  const subjects = points.filter(({ item }) => item.kind !== "action");
  const actions = points.filter(({ item }) => item.kind === "action");
  const ready = actions.filter(({ item }) => item.assigneeId && !item.todo).map(({ index }) => index);
  const decisions = narrative ? [] : subjects.filter(({ item }) => item.kind === "decision");
  const discussion = narrative
    ? []
    : subjects
        .filter(({ item }) => item.kind === "topic" || item.kind === "disagreement")
        .sort((a, b) => (a.item.evidence[0]?.startMs ?? 0) - (b.item.evidence[0]?.startMs ?? 0));
  function list(entries: typeof points) {
    if (!minutes) return null;
    return (
      <ol className="mr-minutes-list">
        {entries.map(({ item, index, headline, body, speaker }) => (
          <li
            key={index}
            ref={target?.item === index ? linkedItem : undefined}
            tabIndex={target?.item === index ? -1 : undefined}
          >
            {headline ? (
              <h3>{headline}</h3>
            ) : (
              (narrative ? item.kind !== "action" : item.kind === "topic" || item.kind === "disagreement") && (
                <strong>{t(`meet.minutes.kind.${item.kind}`)}</strong>
              )
            )}
            <p>{body}</p>
            {item.edited && <span>{t("meet.minutes.edited")}</span>}
            {item.kind === "action" && (
              <div className="mr-action-details">
                <p>
                  {item.assigneeId ? (
                    <>
                      {t("meet.minutes.owner")} <PersonChip id={item.assigneeId} />
                    </>
                  ) : item.suggestedOwner?.user ? (
                    <>
                      {t("meet.minutes.proposedOwner")} <PersonChip id={item.suggestedOwner.user} />
                    </>
                  ) : speaker ? (
                    <>
                      {t("meet.minutes.speakerHint")} <PersonChip {...speaker} />
                    </>
                  ) : (
                    t("meet.minutes.noOwner")
                  )}
                </p>
                {item.todoState && <strong>{t(`meet.minutes.task.${item.todoState}`)}</strong>}
                {item.todo && (
                  <a href={`#/calendar/tasks/item/${encodeURIComponent(item.todo)}`}>{t("meet.minutes.openTask")}</a>
                )}
                {(item.dueDate ||
                  !item.suggestedDue ||
                  item.suggestedDue.date ||
                  !item.text.includes(item.suggestedDue.phrase)) && (
                  <p>
                    {item.dueDate ? (
                      <>
                        {t("meet.minutes.dueDate")} <time dateTime={item.dueDate}>{item.dueDate}</time>
                      </>
                    ) : item.suggestedDue ? (
                      <>
                        {t("meet.minutes.quotedDate", { phrase: item.suggestedDue.phrase })}{" "}
                        {item.suggestedDue.date && (
                          <time dateTime={item.suggestedDue.date}>{item.suggestedDue.date}</time>
                        )}
                      </>
                    ) : (
                      t("meet.minutes.noDate")
                    )}
                  </p>
                )}
              </div>
            )}
            {passages && passages.cited[index].length > 0 && (
              <div className="mr-citations">
                <span>{t("meet.minutes.sourcePassages")}</span>
                {passages.cited[index].map((segment) => (
                  <span
                    key={segment.segmentId}
                    ref={target?.item === index && target.segment === segment.segmentId ? linkedSegment : undefined}
                    tabIndex={target?.item === index && target.segment === segment.segmentId ? -1 : undefined}
                  >
                    <RecordingTime segment={segment} target={passageTarget(clocks, segment)} play={play} />
                    {target?.item === index && (
                      <>
                        <RecordingSpeaker segment={segment} tracks={recording.tracks} speakers={speakers} />{" "}
                        <q lang={segment.language}>{segment.text}</q>
                      </>
                    )}
                  </span>
                ))}
              </div>
            )}
            {item.kind === "action" &&
              minutes.you?.edit &&
              !item.assigneeId &&
              (!item.todo || item.todoState === "pending") &&
              (speaker || item.suggestedOwner?.user) && (
                <Button
                  variant="tonal"
                  disabled={pending || !!draft}
                  onClick={() =>
                    void save({
                      item: index,
                      text: item.text,
                      revision: minutes.revision,
                      assigneeId: speaker?.id ?? item.suggestedOwner?.user,
                    })
                  }
                >
                  {t("meet.minutes.confirmOwner")}
                </Button>
              )}
            {item.kind === "action" &&
              minutes.you?.proposeTodos &&
              item.assigneeId &&
              (!item.todo || item.todoNeedsUpdate) && (
                <Button variant="tonal" disabled={pending || !!draft} onClick={() => void propose([index])}>
                  {t(item.todo ? "meet.minutes.updateTask" : "meet.minutes.sendTask")}
                </Button>
              )}
            {minutes.you?.edit &&
              (draft?.item === index ? (
                <div>
                  <label>
                    {t("meet.minutes.editText")}
                    <textarea
                      value={draft.text}
                      disabled={pending}
                      onChange={(event) => setDraft({ ...draft, text: event.target.value })}
                    />
                  </label>
                  {item.kind === "action" && (
                    <>
                      <PeoplePicker
                        kinds={["person"]}
                        disabled={pending}
                        label={t("meet.minutes.chooseOwner")}
                        onPick={(person) => setDraft({ ...draft, assigneeId: person.id })}
                      />
                      {(draft.assigneeId === undefined
                        ? (item.assigneeId ?? item.suggestedOwner?.user)
                        : draft.assigneeId) && (
                        <>
                          <PersonChip id={(draft.assigneeId ?? item.assigneeId ?? item.suggestedOwner?.user)!} />
                          <Button disabled={pending} onClick={() => setDraft({ ...draft, assigneeId: null })}>
                            {t("meet.minutes.clearOwner")}
                          </Button>
                        </>
                      )}
                      <label>
                        {t("meet.minutes.dueDate")}
                        <input
                          type="date"
                          disabled={pending}
                          value={(draft.dueDate === undefined ? item.dueDate : draft.dueDate) ?? ""}
                          onChange={(event) => setDraft({ ...draft, dueDate: event.target.value || null })}
                        />
                      </label>
                      {item.suggestedDue?.date && (
                        <Button
                          disabled={pending}
                          onClick={() => setDraft({ ...draft, dueDate: item.suggestedDue!.date })}
                        >
                          {t("meet.minutes.useDate")}
                        </Button>
                      )}
                    </>
                  )}
                  <Button
                    variant="tonal"
                    {...pendingButton(
                      operation === "save",
                      pending || !draft.text.trim() || draft.revision !== minutes.revision,
                    )}
                    onClick={() => void save()}
                  >
                    {t("meet.minutes.save")}
                  </Button>
                  <Button
                    disabled={pending}
                    onClick={() => {
                      setDraft(undefined);
                      setProblem(undefined);
                    }}
                  >
                    {t("meet.minutes.cancel")}
                  </Button>
                </div>
              ) : (
                <Button
                  icon={Pencil}
                  disabled={pending || !!draft}
                  onClick={() => setDraft({ item: index, text: item.text, revision: minutes.revision })}
                >
                  {t(
                    item.kind === "action" && !item.assigneeId && !item.suggestedOwner?.user
                      ? "meet.minutes.chooseOwner"
                      : "meet.minutes.edit",
                  )}
                </Button>
              ))}
          </li>
        ))}
      </ol>
    );
  }
  const overviewSources = (
    <div className="mr-citations">
      {passages?.overview.map((segment) => (
        <RecordingTime key={segment.segmentId} segment={segment} target={passageTarget(clocks, segment)} play={play} />
      ))}
    </div>
  );
  const panel = (
    <section aria-label={t("meet.minutes.title")} className="mr-transcript mr-minutes">
      <h2>{t("meet.minutes.title")}</h2>
      {!id && (
        <>
          <p>{t("meet.minutes.destination")}</p>
          <Button variant="tonal" {...pendingButton(operation === "generate", pending)} onClick={() => void generate()}>
            {t("meet.minutes.generate")}
          </Button>
        </>
      )}
      {(problem || read.problem) && <p role="alert">{problem || read.problem}</p>}
      {minutes && (
        <>
          <p>
            <output>
              {t(minutes.modelAccessDenied ? "meet.minutes.modelDenied" : `meet.minutes.state.${minutes.state}`)}
            </output>
          </p>
          {minutes.state === "ready" && (
            <>
              <MeetingDocument
                key={minutes.id + ":" + minutes.revision}
                kind="minutes"
                file={nativeEditor ? minutes.documentRef?.id : undefined}
                create={nativeEditor && minutes.you?.createDocument ? () => createDocument(minutes) : undefined}
                disabled={pending || !!draft}
                onShareMeeting={minutes.you?.shareEvidence ? () => setSharing(minutes.id) : undefined}
                onDownload={minutes.you?.export ? () => void exportText() : undefined}
              />
              {points.length > 6 &&
                (narrative
                  ? actions.length > 0
                  : [decisions, actions, discussion].filter((group) => group.length).length > 1) && (
                  <nav className="mr-minutes-links" aria-label={t("meet.minutes.title")}>
                    {decisions.length > 0 && (
                      <Button onClick={() => jump(decisionHeading.current)}>
                        {t("meet.minutes.decisions")} ({decisions.length})
                      </Button>
                    )}
                    {actions.length > 0 && (
                      <Button onClick={() => jump(actionHeading.current)}>
                        {t("meet.minutes.actions")} ({actions.length})
                      </Button>
                    )}
                    {discussion.length > 0 && (
                      <Button
                        onClick={() => {
                          const panel = discussionPanel.current;
                          if (!panel) return;
                          panel.open = true;
                          jump(panel.querySelector("summary"));
                        }}
                      >
                        {t("meet.minutes.discussion", { count: discussion.length })}
                      </Button>
                    )}
                  </nav>
                )}
              {minutes.overview && !!passages?.overview.length && (
                <section className="mr-overview">
                  <h3>{t("meet.minutes.overview")}</h3>
                  <p>{minutes.overview.text}</p>
                  {passages.overview.length > 3 ? (
                    <details>
                      <summary>
                        {t("meet.minutes.sourcePassages")} ({passages.overview.length})
                      </summary>
                      {overviewSources}
                    </details>
                  ) : (
                    overviewSources
                  )}
                </section>
              )}
              {narrative && list(subjects)}
              {decisions.length > 0 && (
                <>
                  <h3 ref={decisionHeading} tabIndex={-1}>
                    {t("meet.minutes.decisions")}
                  </h3>
                  {list(decisions)}
                </>
              )}
              {actions.length > 0 && (
                <>
                  <h3 ref={actionHeading} tabIndex={-1}>
                    {t("meet.minutes.actions")}
                  </h3>
                  {minutes.you?.proposeTodos && ready.length > 1 && (
                    <Button variant="tonal" disabled={pending || !!draft} onClick={() => void propose(ready)}>
                      {t("meet.minutes.proposeTasks")} ({ready.length})
                    </Button>
                  )}
                  {proposed !== undefined && (
                    <p>
                      <output>{t("meet.minutes.tasksProposed", { count: proposed })}</output>
                    </p>
                  )}
                  {list(actions)}
                </>
              )}
              {discussion.length > 0 && (
                <details
                  ref={discussionPanel}
                  className="mr-discussion"
                  open={
                    discussion.length <= 3 ||
                    discussion.some(({ index }) => index === target?.item) ||
                    (!decisions.length && !actions.length)
                  }
                >
                  <summary>{t("meet.minutes.discussion", { count: discussion.length })}</summary>
                  {list(discussion)}
                </details>
              )}
              {!points.length && !minutes.overview && <p>{t("meet.minutes.empty")}</p>}
            </>
          )}
          {!!passages?.uncited.length && (
            <details onToggle={(event) => setShowUncited(event.currentTarget.open)}>
              <summary>{t("meet.minutes.uncited", { count: passages.uncited.length })}</summary>
              {showUncited && (
                <ol>
                  {passages.uncited.map((segment) => (
                    <li key={segment.segmentId}>
                      <RecordingTime segment={segment} target={passageTarget(clocks, segment)} play={play} />{" "}
                      <RecordingSpeaker segment={segment} tracks={recording.tracks} speakers={speakers} />
                      <p lang={segment.language}>{segment.text}</p>
                    </li>
                  ))}
                </ol>
              )}
            </details>
          )}
          {minutes.you?.shareEvidence && sharing === minutes.id && (
            <EvidenceAccess minutes={minutes} onClose={() => setSharing(undefined)} />
          )}
          {minutes.state === "ready" && (
            <>
              <AiFeedbackControls outputId={minutes.id} outputKind="meeting_minutes" />
              <AiFeedbackRequestBar outputId={minutes.id} outputKind="meeting_minutes" featureId="minutes" />
            </>
          )}
        </>
      )}
    </section>
  );
  return children ? children(panel, !!id) : panel;
}
