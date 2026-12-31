import { CALL_AGENT_BOUNDS, CALL_AGENT_DEFAULTS } from "@open-workspace/core/call-agent";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { AgentProvider } from "./agent.ts";
import { spokenQuestion } from "./shared-place.ts";
import type { SharedTurn } from "./shared-place.ts";
import { spokenReplyStream } from "./spoken-reply.ts";

function canonical(text: string) {
  return (
    text
      .trim()
      .normalize("NFC")
      // ASR often replaces a single spoken digit with its numeral on finalization.
      // Leave compound numbers, decimals and the rest of the utterance untouched.
      .replace(
        /(?<![\d.\u96f6\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\u5341\u767e\u5343\u4e07\u4ebf\u4e24\u70b9])[\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\u4e24](?=\u5c0f\u65f6|\u5206\u949f|\u79d2|\u5929|\u6298)/gu,
        (digit) =>
          digit === "\u4e24"
            ? "2"
            : String("\u96f6\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d".indexOf(digit)),
      )
      .replace(/[.?\u3002\uff1f]+$/u, "")
  );
}

/** Propose an ending, never an action. Only a matching final can confirm it. */
export function predictQuestion(request: string): string | undefined {
  const words = canonical(request);
  if (!words || words.length > CALL_AGENT_DEFAULTS.sayCharacters) return;
  if (
    /\b(?:send|find|open|show|invite|save|present|record|schedule|files?|slides?)\b|\u53d1\u9001|\u67e5|\u6253\u5f00|\u6587\u4ef6|\u8bb2\u89e3|\u5e7b\u706f|\u64ad\u653e|\u8bb0\u5f55|\u5b89\u6392|\u9080\u8bf7|\u63d0\u9192|\u6295\u7968|\u8bae\u7a0b|\u8d44\u6599|\u90ae\u4ef6|\u65e5\u5386|\u8bbe\u7f6e/iu.test(
      words,
    )
  )
    return;
  if (/^\d+\u5c0f\u65f6\u6709$/u.test(words)) return words + "\u591a\u5c11\u5206\u949f";
  if (/^\d+\u5206\u949f\u6709$/u.test(words)) return words + "\u591a\u5c11\u79d2";
  if (/\u5c0f\u65f6.{0,5}\u591a\u5c11\u5206?$/u.test(words))
    return words.replace(/\u591a\u5c11\u5206?$/u, "\u591a\u5c11\u5206\u949f");
  if (/\u5206\u949f.{0,5}\u591a\u5c11$/u.test(words)) return words + "\u79d2";
  if (/(?:\u6bd4\u4f8b|\u7387)(?:\u662f|\u4e3a)?$/u.test(words))
    return words.replace(/(?:\u662f|\u4e3a)?$/u, "\u662f\u591a\u5c11");
  if (/(?:\u4ef7|\u5143|\u6298).{0,9}\u591a\u5c11$/u.test(words)) return words + "\u94b1";
  if (
    /(?:\u591a\u5c11(?:\u5206\u949f|\u79d2|\u5c0f\u65f6|\u5929|\u4e2a|\u6b21|\u5143|\u4eba|\u94b1)?|\u591a\u4e45|\u51e0\u70b9(?:\u7ed3\u675f|\u5f00\u59cb)|\u767e\u5206\u4e4b\u51e0|[\u5417\u5462]|\u4ec0\u4e48\u662f.{2,}|\u4e3a\u4ec0\u4e48.{3,}|\u5982\u4f55.{3,}|\u600e\u4e48.{3,})$/u.test(
      words,
    ) ||
    /^(?:how|what|when|where|why|which|who)\b.+/iu.test(words)
  )
    return words;
}

export interface DraftInput {
  turn: SharedTurn;
  agent: { id: string; name: string };
  language: string;
  signal: AbortSignal;
  prepare(text: string): Promise<void>;
  allowed(): Promise<boolean>;
}

export interface SpokenDraft {
  take(turn: SharedTurn, system: string, signal: AbortSignal): Promise<string | undefined>;
}

/** A private, tool-free provider run. Neither its text nor its events are published. */
export function draftAnswer(
  provider: AgentProvider,
  input: DraftInput,
  context: ExecutionContext,
): SpokenDraft | undefined {
  const { turn, agent, language, signal } = input;
  const question = spokenQuestion(turn, agent, language);
  if (!question || signal.aborted) return;
  let preparing: Promise<void> | undefined;
  function opening(text: string) {
    if (preparing || signal.aborted || !text.trim()) return;
    preparing = input.prepare(text.trim()).catch(() => undefined);
  }
  const stream = spokenReplyStream(
    signal,
    async (_run, text) => opening(text),
    () => undefined,
  );
  const run = provider.start(
    { ...question, history: [], use: "copilot.callHost", draft: true, maxTurns: 1, context },
    [],
    {
      async before() {
        return { allow: false, outcome: "refused", reason: "No tools in a draft." };
      },
      async after() {},
      event(event) {
        if (event.type === "text.delta") stream.push("", event.delta);
      },
    },
  );
  const stop = () => run.abort();
  signal.addEventListener("abort", stop, { once: true });
  const finished = run.done
    .then(async (result) => {
      if (result.state !== "done" || !result.answer.trim() || signal.aborted) return;
      opening(result.answer);
      // Wait only for registration. Synthesis continues while the confirmed run
      // checks its audience, and playback waits for the first available chunk.
      await preparing;
      return result.answer;
    })
    .catch(() => undefined)
    .finally(() => signal.removeEventListener("abort", stop));
  let consumed = false;
  return {
    async take(actual, system, lifetime) {
      if (consumed || lifetime.aborted || signal.aborted || question.system !== system) return;
      consumed = true;
      const final = spokenQuestion(
        { ...actual, said: { ...actual.said, text: canonical(actual.said.text) } },
        agent,
        language,
      );
      if (
        final?.prompt !== question.prompt ||
        actual.place.id !== turn.place.id ||
        actual.place.workspace !== turn.place.workspace ||
        actual.said.by.id !== turn.said.by.id
      )
        return;
      // A stuck draft cannot indefinitely delay a confirmed request.
      const deadline = AbortSignal.any([signal, lifetime, AbortSignal.timeout(CALL_AGENT_BOUNDS.captionFinalMs)]);
      const answer = await Promise.race([
        finished.then(async (text) => (text && (await input.allowed()) ? text : undefined)),
        new Promise<undefined>((resolve) => {
          deadline.addEventListener("abort", () => resolve(undefined), { once: true });
        }),
      ]);
      if (answer && !deadline.aborted) return answer;
    },
  };
}
