import { randomUUID } from "node:crypto";
import { ProviderFailure } from "../providers/index.ts";
import type { Endpoint } from "../providers/index.ts";
import type { SpeechEvent, SpeechRequest, SpeechStream } from "./index.ts";
import { liveSocket } from "./live-socket.ts";
import { qwenHints } from "./qwen-asr.ts";

/**
 * One manual activity per stream. RTC already decides where the speaker paused.
 * Never share a transcript or a provider session between microphones. Only the
 * final verbatim text can start an agent turn, even if a partial contained a name.
 */
export async function liveTranscription(
  endpoint: Endpoint,
  request: SpeechRequest,
  protocol: "gemini" | "scribe" | "qwen",
): Promise<SpeechStream> {
  request.signal.throwIfAborted();
  const socket = liveSocket(endpoint, request.model, protocol === "qwen" ? "inference" : "realtime");
  const task = randomUUID();
  const tells = (action: string, payload: object) =>
    socket.send(JSON.stringify({ header: { action, task_id: task, streaming: "duplex" }, payload }));
  let ready = false,
    ended = false,
    closed = false;
  let committed = "";
  let pending: SpeechEvent | undefined;
  let failure: ProviderFailure | undefined;
  let wake: (() => void) | undefined;
  const wait = () =>
    new Promise<void>((resolve) => {
      wake = resolve;
    });
  function finish(error?: ProviderFailure) {
    if (closed) return;
    closed = true;
    failure = error;
    if (error) pending = undefined;
    request.signal.removeEventListener("abort", cancel);
    socket.close();
    wake?.();
  }
  const cancel = () => finish(new ProviderFailure("aborted", "Live recognition stopped."));
  const failed = (_event?: unknown, code?: string) =>
    finish(
      new ProviderFailure(
        "failed",
        `Live recognition ended before completing the turn${code ? ` (${code.slice(0, 80)})` : ""}.`,
        { temporary: true },
      ),
    );
  request.signal.addEventListener("abort", cancel, { once: true });
  socket.onerror = failed;
  socket.onclose = failed;
  socket.onopen = () => {
    if (closed || protocol === "scribe") return;
    if (protocol === "qwen") {
      const language = request.language?.split("-")[0].toLowerCase();
      return tells("run-task", {
        task_group: "audio",
        task: "asr",
        function: "recognition",
        model: request.model,
        parameters: { format: "pcm", sample_rate: 16000, ...(language && { language_hints: [language] }) },
        input: { messages: qwenHints(request.hints) },
      });
    }
    socket.send(
      JSON.stringify({
        setup: {
          model: "models/" + request.model,
          generationConfig: { responseModalities: ["TEXT"] },
          realtimeInputConfig: { automaticActivityDetection: { disabled: true } },
          inputAudioTranscription: { mode: "VERBATIM", languageCodes: request.language ? [request.language] : [] },
        },
      }),
    );
  };
  socket.onmessage = ({ data }) => {
    if (closed) return;
    try {
      const event = JSON.parse(typeof data === "string" ? data : Buffer.from(data).toString("utf8"));
      if (event.error || event.goAway) return failed();
      if (protocol === "qwen") {
        const sentence = event.payload?.output?.sentence;
        if (!ready) {
          if (event.header?.event !== "task-started") return failed();
          ready = true;
          wake?.();
        } else if (event.header?.event === "result-generated") {
          if (typeof sentence?.text !== "string" || sentence.heartbeat) return;
          // One utterance may hold several sentences, each of them recognized by itself.
          const text = committed + sentence.text;
          if (sentence.sentence_end) committed = text;
          if (!text.trim()) return;
          pending = { type: "partial", segment: 0, text };
          wake?.();
        } else if (event.header?.event === "task-finished" && ended) {
          pending = committed.trim() ? { type: "final", segment: 0, text: committed.trim() } : undefined;
          finish();
        } else {
          failed(event, event.header?.error_code);
        }
        return;
      }
      if (protocol === "scribe") {
        if (!ready) {
          if (event.message_type !== "session_started") return failed();
          ready = true;
          wake?.();
        } else if (event.message_type === "partial_transcript" && typeof event.text === "string") {
          pending = { type: "partial", segment: 0, text: event.text };
          wake?.();
        } else if (event.message_type === "committed_transcript" && ended && typeof event.text === "string") {
          pending = event.text.trim() ? { type: "final", segment: 0, text: event.text } : undefined;
          finish();
        } else {
          failed();
        }
        return;
      }
      if (!ready) {
        if (!event.setupComplete) return failed();
        ready = true;
        socket.send(JSON.stringify({ realtimeInput: { activityStart: {} } }));
        wake?.();
        return;
      }
      const content = event.serverContent;
      if (!content) return;
      if (content.interrupted) return failed();
      const final = content.inputTranscription?.text ?? "";
      const interim = content.interimInputTranscription?.text ?? "";
      if (typeof final !== "string" || typeof interim !== "string") return failed();
      committed += final;
      if (content.turnComplete || content.generationComplete) {
        if (!ended) return failed();
        pending = committed.trim() ? { type: "final", segment: 0, text: committed } : undefined;
        finish();
      } else if (final || interim) {
        pending = { type: "partial", segment: 0, text: committed + interim };
        wake?.();
      }
    } catch {
      failed();
    }
  };
  // The caller can still try its next admitted model here. No audio has been consumed.
  const timer = request.setupTimeoutMs === undefined ? undefined : setTimeout(failed, request.setupTimeoutMs);
  try {
    await wait();
  } finally {
    clearTimeout(timer);
  }
  if (failure) throw failure;
  async function* events(): AsyncGenerator<SpeechEvent> {
    try {
      while (!closed || pending) {
        if (!pending) {
          await wait();
          continue;
        }
        const event = pending;
        pending = undefined;
        yield event;
      }
      if (failure) throw failure;
    } finally {
      finish();
    }
  }
  // Scribe commits on the last real audio chunk. Hold one chunk so that
  // finishing the turn neither repeats speech nor appends synthetic silence.
  let tail: string | undefined;
  function sendChunk(audio: string, commit: boolean) {
    socket.send(
      JSON.stringify({ message_type: "input_audio_chunk", audio_base_64: audio, sample_rate: 16000, commit }),
    );
  }
  return {
    write(pcm) {
      if (ended || closed || !pcm.byteLength) return;
      if (protocol === "qwen") return socket.send(pcm);
      const data = Buffer.from(pcm).toString("base64");
      if (protocol === "scribe") {
        if (tail) sendChunk(tail, false);
        tail = data;
        return;
      }
      const audio = { data, mimeType: "audio/pcm;rate=16000" };
      socket.send(JSON.stringify({ realtimeInput: { audio } }));
    },
    end() {
      if (ended || closed) return;
      ended = true;
      if (protocol === "qwen") return tells("finish-task", { input: {} });
      if (protocol === "scribe") {
        if (tail) sendChunk(tail, true);
        else finish();
        tail = undefined;
        return;
      }
      socket.send(JSON.stringify({ realtimeInput: { activityEnd: {} } }));
    },
    events: events(),
  };
}
