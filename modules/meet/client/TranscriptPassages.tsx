import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { Search, Volume2 } from "@open-workspace/client-core/ui/icons";
import { searchTranscript } from "@open-workspace/core/call-artifacts";
import type { Transcript, TranscriptMatches } from "@open-workspace/core/call-artifacts";
import { useEffect, useMemo, useRef, useState } from "react";
import { currentPassages, microphoneNumbers, passageTarget } from "./recording-timeline";
import type { ReplayClocks } from "./recording-timeline";
import { RecordingTime } from "./RecordingMinutes";
import { TranscriptPassage } from "./TranscriptPassage";

export function TranscriptPassages({
  transcript,
  clocks,
  media,
  play,
  refresh,
  highlightedSegmentId,
  singleReplay,
}: {
  transcript: Transcript;
  clocks: ReplayClocks;
  media: HTMLMediaElement | null;
  play(object: string, seconds: number): void;
  refresh(): void;
  highlightedSegmentId?: string;
  singleReplay?: boolean;
}) {
  const t = useT(),
    locale = useLocale();
  const [query, setQuery] = useState(""),
    [page, setPage] = useState<TranscriptMatches & { query: string }>();
  const [pending, setPending] = useState(false),
    [problem, setProblem] = useState<string>();
  const list = useRef<HTMLOListElement>(null);
  const [follow, setFollow] = useState(!highlightedSegmentId),
    [current, setCurrent] = useState<string[]>();
  const selected = media?.dataset.object;
  const microphones = useMemo(
    () => (singleReplay ? microphoneNumbers(transcript.segments) : undefined),
    [singleReplay, transcript.segments],
  );
  useEffect(() => {
    if (!highlightedSegmentId) return;
    const panel = list.current;
    const row = panel?.querySelector<HTMLElement>("[data-anchor-highlight='true']");
    if (!panel || !row) return;
    const box = panel.getBoundingClientRect(),
      item = row.getBoundingClientRect();
    if (item.top < box.top || item.bottom > box.bottom) panel.scrollTop += item.top - box.top - 4;
    if (typeof row.scrollIntoView === "function") row.scrollIntoView({ block: "nearest" });
  }, [highlightedSegmentId, transcript.id, transcript.revision]);
  useEffect(() => {
    // oxlint-disable-next-line react/set-state-in-effect -- Refresh the highlighted passages when attaching a different playback element or clock.
    setCurrent(undefined);
    if (!media || !selected) return;
    const clock = clocks.get(selected);
    function update() {
      const ids = currentPassages(clock, media!.currentTime, transcript.segments).map((passage) => passage.segmentId);
      setCurrent((previous) =>
        previous?.length === ids.length && previous.every((id, i) => id === ids[i]) ? previous : ids,
      );
    }
    if (!media.paused || media.currentTime > 0) update();
    const events = ["play", "timeupdate", "seeking", "seeked", "ended"];
    const clear = () => setCurrent(undefined);
    for (const event of events) media.addEventListener(event, update);
    media.addEventListener("error", clear);
    media.addEventListener("emptied", clear);
    return () => {
      for (const event of events) media.removeEventListener(event, update);
      media.removeEventListener("error", clear);
      media.removeEventListener("emptied", clear);
    };
  }, [clocks, media, selected, transcript.segments]);
  useEffect(() => {
    const panel = list.current,
      row = panel?.querySelector<HTMLElement>("[data-current='true']");
    if (!panel || !row || !follow || page) return;
    const box = panel.getBoundingClientRect(),
      item = row.getBoundingClientRect();
    // Scroll only the transcript. Keep the player, search field and keyboard focus where the reader left them.
    if (item.top < box.top || item.bottom > box.bottom) panel.scrollTop += item.top - box.top - 4;
  }, [current, follow, page]);
  async function find(words: string, cursor?: string) {
    if (!words.trim() || pending) return;
    setPending(true);
    setProblem(undefined);
    if (!cursor) setPage({ query: words, revision: transcript.revision, segments: [] });
    try {
      const next = await callCapability<TranscriptMatches>(searchTranscript.id, {
        transcript: transcript.id,
        revision: transcript.revision,
        query: words,
        cursor,
      });
      setPage({
        ...next,
        query: words,
        segments: cursor && page ? [...page.segments, ...next.segments] : next.segments,
      });
    } catch (error) {
      setPage({ query: words, revision: transcript.revision, segments: [] });
      setProblem(errorText(error));
      if (error instanceof CapabilityRefusal && ["forbidden", "not_found", "unauthenticated"].includes(error.code))
        refresh();
    } finally {
      setPending(false);
    }
  }
  const segments = page ? page.segments : transcript.segments;
  const rows = useMemo(
    () =>
      segments.map((segment) => ({
        segment,
        target: passageTarget(clocks, segment, selected),
        original: passageTarget(clocks, segment),
      })),
    [clocks, segments, selected],
  );
  return (
    <>
      {transcript.state === "ready" && (
        <search aria-label={t("meet.transcript.find")}>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void find(query);
            }}
          >
            <label>
              {t("meet.transcript.find")}{" "}
              <input
                type="search"
                maxLength={500}
                value={query}
                disabled={pending}
                onChange={(event) => setQuery(event.target.value)}
              />
            </label>
            <Button type="submit" icon={Search} variant="outlined" disabled={pending || !query.trim()}>
              {t("meet.transcript.search")}
            </Button>
            {page && (
              <Button
                disabled={pending}
                onClick={() => {
                  setPage(undefined);
                  setProblem(undefined);
                  setQuery("");
                  refresh();
                }}
              >
                {t("meet.transcript.clearSearch")}
              </Button>
            )}
          </form>
        </search>
      )}
      {problem && <p role="alert">{problem}</p>}
      {page && !pending && !problem && !segments.length && (
        <p>
          <output>{t("meet.transcript.noMatches")}</output>
        </p>
      )}
      {rows.length > 0 && (
        <>
          <div className="mr-follow">
            <label>
              <Checkbox
                checked={follow && !page}
                disabled={!!page}
                onChange={(event) => setFollow(event.target.checked)}
              />
              {t("meet.transcript.follow")}
            </label>
            <span aria-live="polite">
              {current?.length === 0
                ? t("meet.transcript.noPassage")
                : current && current.length > 1
                  ? t("meet.transcript.simultaneous", { count: current.length })
                  : ""}
            </span>
          </div>
          {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Navigation keys suspend automatic transcript scrolling while a passage control has focus. */}
          <ol
            ref={list}
            className="mr-passages"
            onWheel={() => setFollow(false)}
            onTouchMove={() => setFollow(false)}
            onPointerDown={(event) => {
              if (event.target === event.currentTarget) setFollow(false);
            }}
            onKeyDown={(event) => {
              if (["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"].includes(event.key)) setFollow(false);
            }}
            onFocusCapture={(event) => {
              if (event.target.matches("input,textarea,summary")) setFollow(false);
            }}
          >
            {rows.map(({ segment, target, original }) => {
              const input = segment.speaker.endpointId ?? segment.sourceTrack;
              const number = microphones?.get(input);
              const microphone =
                microphones?.size === 1
                  ? t("meet.green.microphone")
                  : t("meet.transcript.endpoint", { endpoint: number?.toLocaleString(locale) ?? input });
              const active = current?.includes(segment.segmentId);
              const highlighted = highlightedSegmentId === segment.segmentId;
              return (
                <li
                  key={segment.segmentId}
                  data-segment-id={segment.segmentId}
                  data-current={active || undefined}
                  data-anchor-highlight={highlighted ? "true" : undefined}
                  aria-current={active && current?.length === 1 ? "time" : undefined}
                >
                  <div className="mr-passage-head">
                    <RecordingTime segment={segment} target={target} play={play} />
                    <span title={number ? t("meet.transcript.endpoint", { endpoint: input }) : undefined}>
                      {microphone}
                    </span>
                    {active && <strong>{t("meet.transcript.current")}</strong>}
                  </div>
                  <TranscriptPassage
                    transcript={transcript.id}
                    revision={transcript.revision}
                    segment={segment}
                    writable={Boolean(transcript.you?.edit)}
                    refresh={refresh}
                    seek={target && (() => play(target.object, target.seconds))}
                  />
                  {!singleReplay && (!original || clocks.get(original.object)?.track) && (
                    <Button
                      icon={Volume2}
                      disabled={!original}
                      onClick={() => {
                        if (original) play(original.object, original.seconds);
                      }}
                    >
                      {t("meet.transcript.playOriginal")}
                    </Button>
                  )}
                </li>
              );
            })}
          </ol>
        </>
      )}
      {page?.nextCursor && (
        <Button disabled={pending} onClick={() => void find(page.query, page.nextCursor)}>
          {t("meet.transcript.moreMatches")}
        </Button>
      )}
    </>
  );
}
