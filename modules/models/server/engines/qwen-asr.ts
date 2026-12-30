import type { TranscriptResult } from "@open-workspace/server-core/models";
import { httpFailure, ProviderFailure } from "../providers/failures.ts";
import type { Endpoint } from "../providers/index.ts";
import type { SpeechRequest } from "./index.ts";
import { bailian } from "./live-socket.ts";

/**
 * Bailian reads names and terms from a message before the sound. A field of its own for them is ignored. Without
 * the first sentence a foreign name that begins a sentence, as when somebody is called, is still lost.
 */
export const qwenHints = (hints?: string[]) =>
  hints?.length
    ? [
        {
          role: "system",
          content: [
            {
              type: "text",
              text: `People often begin a sentence by calling somebody by name. Names and terms in this conversation: ${hints.join(", ")}.`,
            },
          ],
        },
      ]
    : [];

// Bailian accepts a complete utterance as input_audio, including the original Opus
// from the call voice service. Preserve the connection's route and cancellation.
// Only Qwen3-ASR answers at the compatible address. What came after it has Bailian's own.
export async function transcribeQwen(
  endpoint: Endpoint,
  request: SpeechRequest,
  audio: Uint8Array,
  language?: string,
): Promise<TranscriptResult> {
  const bytes = Buffer.from(audio.buffer, audio.byteOffset, audio.byteLength);
  const type = { RIFF: "wav", OggS: "ogg", fLaC: "flac" }[bytes.toString("ascii", 0, 4)];
  if (!type) throw new ProviderFailure("refused", "Qwen recognition needs WAV, Ogg or FLAC audio.");
  const data = `data:audio/${type};base64,${bytes.toString("base64")}`;
  const compatible = request.model.startsWith("qwen3-");
  const messages = [
    ...qwenHints(request.hints),
    { role: "user", content: [{ type: "input_audio", input_audio: { data } }] },
  ];
  const response = await (endpoint.transport?.send ?? fetch)(
    compatible
      ? `${endpoint.address.replace(/\/+$/, "")}/chat/completions`
      : `${bailian(endpoint.address)}/api/v1/services/aigc/multimodal-generation/generation`,
    {
      method: "POST",
      signal: request.signal,
      headers: { "Content-Type": "application/json", ...(endpoint.key && { Authorization: `Bearer ${endpoint.key}` }) },
      body: JSON.stringify(
        compatible
          ? { model: request.model, messages, ...(language && { asr_options: { language } }) }
          : {
              // The one that hears live takes no recording. Its sibling is the same recognizer for whole ones.
              model: request.model.replace(/-streaming$/, ""),
              input: { messages },
              parameters: { format: type, ...(language && { language_hints: [language] }) },
            },
      ),
    },
  );
  if (!response.ok) {
    // A recording in which nobody speaks is answered as an error.
    const problem = await response.text().catch(() => "");
    if (response.status === 400 && problem.includes("ASR_RESPONSE_HAVE_NO_WORDS")) return { text: "" };
    throw httpFailure(response);
  }
  const body = (await response.json()) as {
    output?: { text?: unknown };
    choices?: { message?: { content?: unknown; annotations?: { language?: string }[] } }[];
  };
  if (!compatible && typeof body?.output?.text === "string") return { text: body.output.text.trim() };
  const message = body?.choices?.[0]?.message;
  if (typeof message?.content !== "string") throw new ProviderFailure("invalid_output", "Qwen returned no transcript.");
  const detected = message.annotations?.[0]?.language;
  return { text: message.content.trim(), ...(typeof detected === "string" && { language: detected }) };
}
