import { openMicrophone } from "@open-workspace/client-core/voice/capture";
import type { AudioFrame, Microphone } from "@open-workspace/client-core/voice/capture";
import { COPILOT_VOICE_USE, VOICE_AUDIO, VOICE_TRANSCRIPTIONS_ROUTE } from "@open-workspace/core/voice";
import type { WakeDependencies } from "./wake-name.ts";

/** As on desktop, keep just half a second of quiet before the first word. A silent
 * microphone must never reserve a speech connection that a reply might need. */
export function microphoneTurn(
  track: MediaStreamTrack,
  name: string,
  maxSeconds: number,
  events: Parameters<WakeDependencies["capture"]>[0],
  open = openMicrophone,
  send = fetch,
) {
  const lifetime = new AbortController();
  const { signal } = lifetime;
  let microphone: Microphone | undefined;
  const frames: ArrayBuffer[] = [];
  let bytes = 0;
  let speaking = false;
  let ending = false;

  function cancel() {
    lifetime.abort();
    frames.length = 0;
  }
  function fail() {
    if (signal.aborted) return;
    cancel();
    events.failed("unavailable", "");
  }
  function frame({ pcm, level }: AudioFrame) {
    if (signal.aborted || ending) return;
    if (level > 0.018) speaking = true;
    frames.push(pcm);
    bytes += pcm.byteLength;
    if (!speaking) {
      while (bytes > VOICE_AUDIO.bytesPerSecond / 2) bytes -= frames.shift()!.byteLength;
      return;
    }
    const seconds = bytes / VOICE_AUDIO.bytesPerSecond;
    if (seconds >= maxSeconds) {
      cancel();
      events.result("", "review", undefined, true);
      return;
    }
    events.meter(seconds, level);
  }
  async function transcribe() {
    if (ending || signal.aborted || !speaking) return;
    ending = true;
    microphone?.cancel();
    events.phase("transcribing");
    const params = new URLSearchParams({ use: COPILOT_VOICE_USE, hints: name, ending: "send" });
    const response = await send(`${VOICE_TRANSCRIPTIONS_ROUTE}?${params}`, {
      method: "POST",
      body: new Blob(frames, { type: `audio/L16;rate=${VOICE_AUDIO.sampleRate}` }),
      signal,
    });
    frames.length = 0;
    if (signal.aborted) return;
    if (!response.ok) return fail();
    const result: { text: string } = await response.json();
    if (!signal.aborted) events.result(result.text, "send");
  }
  void open(signal, frame, fail, track).then((input) => {
    if (signal.aborted || ending) return input.cancel();
    microphone = input;
    return events.phase("listening");
  }, fail);
  return { stop: () => void transcribe().catch(fail), cancel };
}
