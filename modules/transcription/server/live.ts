import { randomUUID } from "node:crypto";
import { CALL_AGENT_BOUNDS } from "@open-workspace/core/call-agent";
import type { Caption, LiveTranscriptSource } from "@open-workspace/core/call-agent";
import type { TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { SYSTEM_ACTOR } from "@open-workspace/core/context";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { writeOggOpus } from "@open-workspace/core/ogg-opus";
import { VOICE_LIMITS } from "@open-workspace/core/voice";
import { detectLanguage } from "@open-workspace/intl/detect";
import { LIVE_INTERPRETATION_USE, LIVE_VOICE_USE } from "@open-workspace/server-core/call-agents";
import type { CallHearing, CallHearingSession, Heard } from "@open-workspace/server-core/call-agents";
import type { ModelService, TranscriptStream } from "@open-workspace/server-core/models";

/*
 * Live recognition (MA2; AGH-112, AGH-303; docs/design/agent-host.md, sections 3, 4 and 7): what is heard in a call,
 * as captions, one utterance at a time on each person's microphone, through the use `transcription.live`.
 *
 * - Every text is a caption with its track's participant. Several people on one microphone stay that room, and
 *   nobody is guessed from a voice (AGH-112).
 * - Where the use's model gives words while audio arrives, a track is heard as 16-bit PCM and each utterance is a
 *   stream whose words are partial captions, then final ones. Where it answers at the end, a track is heard as the
 *   Opus it came as, wrapped in Ogg pages when the voice ends, and the caption comes final only. Nothing here decodes.
 * - An utterance is what the call voice service sends between a voice starting and ending on a track. Audio is in
 *   memory while it passes, and released when its utterance is recognized.
 * - It calls the model only with what was heard while the call was heard: the release of an utterance's file checks
 *   that again, and a stream ends with the hearing.
 */

export const LIVE_USE = "transcription.live";
/** The longest one utterance is before it is recognized and a new one begins: a provider's file limit is far above it. */
const UTTERANCE_MAX_MS = 30_000;
/** 16-bit PCM at 16 kHz, mono: what a streaming model is sent. */
const PCM = { mediaType: "audio/L16", sampleRate: 16_000, channels: 1 } as const;

/** The context recognition is asked in: the organization's own, for the call, metered as a workspace service. */
const systemContext = (workspace: string, call: string): ExecutionContext => ({
  workspace,
  actor: SYSTEM_ACTOR,
  scopes: [],
  channel: "page",
  requestId: randomUUID(),
  correlationId: `rtc.call:${call}`,
});

/** A queue of PCM pieces a streaming recognition reads as they come. */
function pieces() {
  const queue: Uint8Array[] = [];
  let wake: (() => void) | undefined,
    ended = false;
  return {
    push(piece: Uint8Array) {
      if (!ended) {
        queue.push(piece);
        wake?.();
      }
    },
    end() {
      ended = true;
      wake?.();
    },
    async *read() {
      for (;;) {
        const next = queue.shift();
        if (next) {
          yield next;
          continue;
        }
        if (ended) return;
        await new Promise<void>((resolve) => {
          wake = resolve;
        });
        wake = undefined;
      }
    },
  };
}

interface Utterance {
  id: string;
  participant: string;
  track: string;
  startAt: number;
  /** Original Opus packets or mono PCM for whole-utterance recognition. */
  packets: Uint8Array[];
  /** The PCM of an utterance streamed. */
  stream?: ReturnType<typeof pieces>;
  reading?: Promise<void>;
  /** Earlier finals from this microphone still waiting for delivery. */
  delivery?: Promise<void>;
  /** What was streamed so far, and whether anything final was made of it. */
  heard?: Uint8Array[];
  told?: boolean;
  rawPcm?: boolean;
  lease?: AbortSignal;
  pcm?: Uint8Array[];
  ended?: boolean;
  onEnd?: () => void;
}

/** Keeps final captions in the host's live transcript while the hosting agent takes notes (AGH-114). */
export interface LiveTranscriptKeeper {
  append(workspace: string, source: LiveTranscriptSource, segment: TranscriptSegment): Promise<void>;
}

export function liveRecognition(
  models: ModelService,
  log: (error: unknown, message: string) => void,
  now: () => number = Date.now,
  keeper?: LiveTranscriptKeeper,
): CallHearing {
  return {
    async ready(context, tracks) {
      const availability = await models.available(LIVE_USE, context);
      if (availability.state !== "ready")
        return {
          ready: false,
          reason: availability.reason ?? "Live captions are not turned on for this organization.",
        };
      if (!models.hearing) return { ready: false, reason: "This workspace's models module cannot hear a call." };
      let how: { streams: boolean; concurrency: number };
      try {
        how = await models.hearing(LIVE_USE, context);
      } catch (error) {
        return { ready: false, reason: error instanceof Error ? error.message : String(error) };
      }
      // Each microphone streamed holds a place on the connection while its person speaks: the call must fit (AGH-304).
      if (how.streams && tracks > how.concurrency) {
        return {
          ready: false,
          reason: `The speech model's connection takes ${how.concurrency} stream${how.concurrency === 1 ? "" : "s"} at once for this organization, and this call has ${tracks} microphones. An administrator raises its concurrency, or chooses another model.`,
        };
      }
      return { ready: true };
    },

    async run(session: CallHearingSession) {
      const { workspace, signal } = session;
      const call = session.call.id;
      const context = systemContext(workspace, call);
      if (!models.hearing)
        throw new WorkspaceError("unsupported", "This workspace's models module cannot hear a call.");
      const how = await models.hearing(LIVE_USE, context);
      const questions = session.canHearPcm && (await models.supports?.(LIVE_VOICE_USE, "live-voice", context));
      const interpret =
        session.canHearPcm && (await models.supports?.(LIVE_INTERPRETATION_USE, "live-interpretation", context));
      const live = questions || interpret;
      await session.hearIn(how.streams || live ? "pcm16" : "opus");
      const speaking = new Map<string, Utterance>();
      // A name in another language than the rest of a sentence is lost unless the model was told of it.
      let hints: string[] = [];
      const learnNames = async () => {
        const names = (await session.names?.().catch(() => undefined)) ?? hints;
        hints = names.slice(0, VOICE_LIMITS.hints);
      };
      await learnNames();
      const finishing = new Map<string, Promise<void>>();
      const publish = async (caption: Caption, track: string, pcm?: Uint8Array, lease?: AbortSignal) => {
        if (signal.aborted) return;
        try {
          await session.caption(caption, lease?.aborted ? undefined : pcm, {
            questions: !!questions,
            interpret: !!interpret,
            lease,
          });
        } catch (error) {
          log(error, "Showing a caption failed");
          return;
        }
        // Only final captions while a hosting agent is taking notes enter the kept live transcript (AGH-114, HAT-32).
        if (!caption.final || !keeper) return;
        const source = session.kept();
        // A late recognition can arrive after note-taking has been enabled again.
        if (!source || caption.startAt < source.startedAt) return;
        const startMs = caption.startAt - source.startedAt;
        const endMs = Math.max(startMs + 1, (caption.endAt ?? now()) - source.startedAt);
        const segment: TranscriptSegment = {
          segmentId: caption.id,
          sourceTrack: track,
          startMs,
          endMs,
          speaker: { endpointId: caption.participant },
          text: caption.text,
          language: caption.language?.trim() || "und",
        };
        await keeper
          .append(workspace, source, segment)
          .catch((error) => log(error, "Keeping a live transcript passage failed"));
      };

      function show(caption: Caption, utterance: Utterance, pcm?: Uint8Array, lease?: AbortSignal) {
        const { track } = utterance;
        const deliver = () => publish(caption, track, pcm, lease);
        if (!caption.final || !utterance.delivery) return deliver();
        // A retry can finish after the next clause. Order finals without holding a
        // model slot while we wait, and keep partial captions live.
        utterance.delivery = utterance.delivery.then(deliver);
        return undefined;
      }

      /** Recognizes an utterance sent whole, once its voice ended: one final caption. */
      async function whole(utterance: Utterance) {
        if (!utterance.packets.length) return;
        const pcm = utterance.rawPcm ? Buffer.concat(utterance.packets) : undefined;
        const { bytes, durationMs } = pcm
          ? { bytes: pcm, durationMs: pcm.length / 32 }
          : writeOggOpus(utterance.packets);
        utterance.packets = [];
        const result = await models.transcribe(
          {
            use: LIVE_USE,
            priority: "interactive",
            signal,
            hints,
            audio: {
              bytes,
              mediaType: pcm ? "audio/L16" : "audio/ogg",
              live: true,
              durationMs,
              async authorize() {
                if (signal.aborted) throw new WorkspaceError("forbidden", "The call is no longer heard.");
              },
            },
          },
          context,
        );
        const text = result.text.trim();
        const language = result.language ?? detectLanguage(text);
        if (text)
          await show(
            {
              id: utterance.id,
              participant: utterance.participant,
              text,
              final: true,
              startAt: utterance.startAt,
              endAt: now(),
              ...(language ? { language } : {}),
            },
            utterance,
            utterance.lease && !utterance.lease.aborted ? pcm : undefined,
            utterance.lease,
          );
      }
      /** Recognizes an utterance as it streams: partial captions of each segment, then final ones. */
      async function streamed(utterance: Utterance, stream: TranscriptStream, attempt: AbortSignal) {
        const shown = new Map<number, { text: string; final: boolean }>();
        let final: Caption | undefined;
        for await (const piece of stream.text) {
          attempt.throwIfAborted();
          const segment = piece.segment ?? 0,
            text = piece.text.trim();
          const last = shown.get(segment);
          // A retried final must not wake the agent twice or displace buffered audio.
          if (!text || (last?.final && !piece.final) || (last?.text === text && last.final === piece.final)) continue;
          shown.set(segment, { text, final: piece.final });
          // A final segment may cover only part of the microphone turn. Confirm it is the only
          // segment before attaching audio. Otherwise publish ordinary text captions throughout.
          if (final) {
            utterance.told = true;
            await show(final, utterance);
            final = undefined;
            utterance.pcm = undefined;
          }
          const language = piece.final ? detectLanguage(text) : undefined;
          const caption = {
            id: `${utterance.id}-${segment}`,
            participant: utterance.participant,
            text,
            final: piece.final,
            startAt: utterance.startAt,
            ...(piece.final ? { endAt: now() } : {}),
            ...(language ? { language } : {}),
          };
          if (piece.final && utterance.ended && segment === 0 && shown.size === 1 && utterance.pcm) final = caption;
          else {
            if (piece.final) {
              utterance.pcm = undefined;
              utterance.told = true;
            }
            await show(caption, utterance);
          }
        }
        await stream.done;
        attempt.throwIfAborted();
        if (final) {
          utterance.told = true;
          await show(
            final,
            utterance,
            utterance.pcm && !utterance.lease?.aborted ? Buffer.concat(utterance.pcm) : undefined,
            utterance.lease,
          );
        }
      }
      function begin(heard: Extract<Heard, { type: "audio" }>): Utterance {
        const utterance: Utterance = {
          id: randomUUID(),
          participant: heard.participant,
          track: heard.track,
          delivery: finishing.get(heard.track),
          startAt: now(),
          packets: [],
        };
        speaking.set(heard.track, utterance);
        void learnNames();
        if (heard.format === "pcm16" && live) {
          utterance.rawPcm = true;
          utterance.lease = session.liveVoice?.();
          if (utterance.lease && how.streams) utterance.pcm = [];
        }
        if (heard.format === "pcm16" && (how.streams || !live)) {
          const stream = pieces();
          const read = (audio: ReturnType<typeof pieces>, attempt: AbortSignal) => {
            utterance.stream = audio;
            return models
              .streamTranscribe({ use: LIVE_USE, format: PCM, audio: audio.read(), hints, signal: attempt }, context)
              .then((text) => streamed(utterance, text, attempt));
          };
          utterance.heard = [];
          // A connection can stay open without returning a final. Count from the end of speech, never
          // from the start of a long sentence. Reuse the disconnect retry and fence out late provider events.
          const first = new AbortController();
          let timer: ReturnType<typeof setTimeout> | undefined;
          utterance.onEnd = () => {
            if (!utterance.told)
              timer = setTimeout(() => {
                if (!utterance.told) first.abort();
              }, CALL_AGENT_BOUNDS.captionFinalMs);
          };
          utterance.reading = read(stream, AbortSignal.any([signal, first.signal]))
            .finally(() => {
              clearTimeout(timer);
              utterance.onEnd = undefined;
            })
            .catch((error) => {
              if (signal.aborted || utterance.told) throw error;
              // The provider hung up in the middle. Nobody says it twice: it is read again from its beginning.
              const again = pieces();
              for (const payload of utterance.heard ?? []) again.push(payload);
              if (utterance.ended) again.end();
              return read(again, signal);
            })
            .catch((error) => {
              if (!signal.aborted) log(error, "Recognizing an utterance failed");
            });
        }
        return utterance;
      }
      function end(track: string) {
        const utterance = speaking.get(track);
        if (!utterance) return;
        speaking.delete(track);
        utterance.ended = true;
        utterance.onEnd?.();
        const work = utterance.stream
          ? (utterance.stream.end(), utterance.reading!)
          : whole(utterance).catch((error) => {
              if (!signal.aborted) log(error, "Recognizing an utterance failed");
            });
        const finished = work.then(() => utterance.delivery);
        finishing.set(track, finished);
        void finished.finally(() => {
          if (finishing.get(track) === finished) finishing.delete(track);
        });
      }

      for await (const heard of session.heard()) {
        if (heard.type === "audio") {
          const utterance = speaking.get(heard.track) ?? begin(heard);
          if (utterance.stream) {
            if (utterance.lease?.aborted) utterance.pcm = undefined;
            utterance.pcm?.push(heard.payload.slice());
            utterance.heard?.push(heard.payload.slice());
            utterance.stream.push(heard.payload);
          } else utterance.packets.push(heard.payload.slice());
          if (now() - utterance.startAt >= UTTERANCE_MAX_MS) end(heard.track);
        } else if (heard.type === "voice") {
          if (!heard.speaking) end(heard.track);
        } else if (!heard.open) {
          end(heard.track);
        }
      }
      for (const track of Array.from(speaking.keys())) end(track);
      await Promise.all(finishing.values());
    },
  };
}
