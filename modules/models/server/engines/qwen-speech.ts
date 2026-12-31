import { failureOf, httpFailure } from "../providers/failures.ts";
import { ProviderFailure } from "../providers/index.ts";
import type { Endpoint } from "../providers/index.ts";
import { bailian } from "./live-socket.ts";
import type { SynthesisStreamRequest, SynthesisStreamResult } from "./speak.ts";

/*
 * Bailian offers no `/audio/speech`. Its Qwen-Audio and CosyVoice models and the earlier Qwen3-TTS have an address
 * and a body of their own each. Both answer server-sent events that carry 24 kHz mono PCM in Base64.
 */

const RATE = 24_000;
/** A voice belongs to its model, and Bailian refuses a request without one. */
const voices: [RegExp, string][] = [
  [/^qwen3-tts-flash(?:-\d{4}-\d{2}-\d{2})?$/, "Cherry"],
  [/^qwen-audio-3\.0-tts-flash$/, "longanfengyue"],
  [/^qwen-audio-3\.0-tts-plus$/, "longanlingxin"],
  [/^qwen-audio-3\.\d+-tts-(?:flash|plus)$/, "longanhuan_v3.1"],
  [/^cosyvoice-v3-(?:flash|plus)$/, "longanyang"],
];
const named = new Intl.DisplayNames("en", { type: "language" });
const spoken = ["zh", "en", "de", "it", "pt", "es", "ja", "ko", "fr", "ru"];

// Bailian may pad the first chunk with very quiet PCM before the first syllable.
// Keep one 20 ms frame of attack and leave pauses, quiet clips and later chunks intact.
function withoutLeadingPadding(bytes: Buffer): Buffer {
  const frameBytes = (RATE / 50) * 2;
  for (let offset = 0; offset < bytes.length; offset += 2) {
    if (Math.abs(bytes.readInt16LE(offset)) > 8) return bytes.subarray(Math.max(0, offset - frameBytes));
  }
  return bytes;
}

async function* sound(response: Response, signal: AbortSignal): AsyncGenerator<Uint8Array> {
  const failed = () => new ProviderFailure("failed", "Qwen did not complete a valid audio stream.");
  const decoder = new TextDecoder();
  let buffer = "";
  let begun = false;
  try {
    if (!response.body) throw failed();
    for await (const piece of response.body) {
      signal.throwIfAborted();
      buffer += decoder.decode(piece, { stream: true });
      // A line that never ends must not bypass the model service's stream limit.
      if (buffer.length > 28 * 1024 * 1024) throw failed();
      const lines = buffer.split("\n");
      buffer = lines.pop()!;
      for (const line of lines) {
        if (!line.startsWith("data:")) continue;
        const event = JSON.parse(line.slice(5));
        if (event.code) throw failed();
        let bytes: Buffer = Buffer.from(event.output?.audio?.data ?? "", "base64");
        // Qwen3-TTS begins with the header of a WAV file whose length it does not know.
        if (!begun && bytes.toString("latin1", 0, 4) === "RIFF") bytes = bytes.subarray(bytes.indexOf("data") + 8);
        if (bytes.length % 2) throw failed();
        if (bytes.length) {
          if (!begun) bytes = withoutLeadingPadding(bytes);
          begun = true;
          yield bytes;
        }
        if (event.output?.finish_reason === "stop" && begun) return;
      }
    }
    // A connection that ends without the last event may have cut the sentence.
    throw failed();
  } catch (error) {
    throw failureOf(error, signal);
  }
}

export async function speakQwen(
  endpoint: Endpoint,
  request: SynthesisStreamRequest,
  send: typeof fetch,
): Promise<SynthesisStreamResult> {
  const voice = voices.find(([models]) => models.test(request.model))?.[1];
  if (!voice)
    throw new ProviderFailure(
      "refused",
      `The workspace cannot speak with "${request.model}": use a Qwen-Audio TTS model such as qwen-audio-3.1-tts-flash.`,
    );
  if (!request.formats.includes("pcm"))
    throw new ProviderFailure(
      "refused",
      `This model does not speak in any of the requested formats (${request.formats.join(", ")}).`,
    );
  const earlier = request.model.startsWith("qwen3-");
  const language = spoken.find((one) => one === request.language?.split("-")[0].toLowerCase());
  const input = {
    text: request.text,
    voice: request.voice ?? voice,
    ...(earlier
      ? language && { language_type: named.of(language) }
      : { format: "pcm", sample_rate: RATE, ...(language && { language_hints: [language] }) }),
  };
  const path = earlier ? "aigc/multimodal-generation/generation" : "audio/tts/SpeechSynthesizer";
  let response: Response;
  try {
    response = await send(`${bailian(endpoint.address)}/api/v1/services/${path}`, {
      method: "POST",
      redirect: "error",
      signal: request.signal,
      headers: {
        "content-type": "application/json",
        "X-DashScope-SSE": "enable",
        ...(endpoint.key && { authorization: `Bearer ${endpoint.key}` }),
      },
      body: JSON.stringify({ model: request.model, input }),
    });
  } catch (error) {
    throw failureOf(error, request.signal);
  }
  if (!response.ok) {
    await response.body?.cancel().catch(() => undefined);
    throw httpFailure(response);
  }
  return { format: "pcm", sampleRate: RATE, audio: sound(response, request.signal) };
}
