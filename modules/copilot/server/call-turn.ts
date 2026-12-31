import { CALL_AGENT_BOUNDS, CALL_AGENT_DEFAULTS } from "@open-workspace/core/call-agent";
import type { Caption } from "@open-workspace/core/call-agent";
import { lecturePhrases } from "@open-workspace/core/call-presentation";
import { addressedHost } from "@open-workspace/core/wake-name";

/*
 * Deterministic turn-taking for a hosting agent in a call (MA3; requirements-agent-host, AGH-027, AGH-121 to AGH-125;
 * docs/design/agent-host.md, section 5). Rules run before any model call (AGH-306): held agents, captions spoken by
 * an agent, partials, quiet-mode unaddressed speech and speaking-share caps are decided here in pure code.
 */

export type TurnDecision =
  | { action: "ignore"; reason: "held" | "agent" | "partial" | "empty" | "quiet" | "speaking_share" }
  | { action: "speak"; task: string; addressed: boolean }
  | { action: "ask_model"; text: string };

export interface TurnContext {
  agentName: string;
  caption: Caption;
  held: boolean;
  quiet: boolean;
  expectingReply: boolean;
  /** This speaker is completing a request that began with a separate wake name. */
  afterWake?: boolean;
  presenting: boolean;
  speakingShare: number;
  maxSpeakingShare: number;
}

/** Only skip turn classification for a clear question after a lecture has yielded. */
export function lectureQuestion(text: string): boolean {
  const words = text.trim();
  return (
    /[?\uff1f]$/u.test(words) ||
    /^(?:why|how|what|where|when|who|which)\b/iu.test(words) ||
    // Chinese keeps the asking word where the answer goes, and what is heard often comes without its mark.
    /^(?:\u8bf7\u95ee|\u5982\u4f55)|\u4e3a\u4ec0\u4e48|\u4ec0\u4e48|\u600e\u4e48|\u54ea|\u8c01|\u591a\u5c11|\u591a\u4e45|\u767e\u5206\u4e4b\u51e0|\u662f\u5426|\u662f\u4e0d\u662f|\u6709\u6ca1\u6709|\u80fd\u4e0d\u80fd|\u53ef\u4e0d\u53ef\u4ee5|\u51e0(?:\u4e2a|\u5929|\u70b9|\u53f7|\u65f6)/u.test(
      words,
    ) ||
    /[\u5417\u5462][\u3002!.\uff01]?$/u.test(words)
  );
}

/** The pause starts at the end of voice. A newer caption replaces the pending turn immediately. */
export function requestPauseMs(
  request: string | undefined,
  receivedAt: number,
  endedAt: number | undefined,
  { pauseMs, bargeInMs }: { pauseMs: number; bargeInMs: number },
): number {
  if (request === undefined || endedAt === undefined || pauseMs !== CALL_AGENT_DEFAULTS.turnPauseMs) return pauseMs;
  if (receivedAt < endedAt) {
    // Speech continued after the name or an earlier clause. A correction can still
    // be in recognition. Its final replaces this wait immediately, even on retry.
    if (endedAt - receivedAt >= bargeInMs) return 2 * CALL_AGENT_BOUNDS.captionFinalMs;
    return pauseMs;
  }
  return !request || completeQuestion(request) ? Math.min(pauseMs, bargeInMs) : pauseMs;
}

function completeQuestion(request: string): boolean {
  // A final ASR segment can be just an opener ("how many"). Only shorten a pause
  // for a question mark or a clear spoken ending when ASR omitted the mark.
  if (/[?\uff1f]$/u.test(request)) return true;
  const words = request.replace(/[\u3002.!\uff01]$/u, "");
  return (
    /(?:\u591a\u5c11(?:\u5206\u949f|\u5c0f\u65f6|\u4e2a\u5c0f\u65f6|\u5929|\u79d2)?|\u591a\u4e45|\u51e0\u70b9(?:\u5f00\u59cb|\u7ed3\u675f)?|\u767e\u5206\u4e4b\u51e0|[\u5417\u5462])$/u.test(
      words,
    ) ||
    (/^(?:\u4ec0\u4e48\u662f|\u4e3a\u4ec0\u4e48).{2,}$/u.test(words) && /[\u3002.!\uff01]$/u.test(request))
  );
}

// A host can also ask a plain question. Require explicit quantities and a request
// for a result before dropping the host tools. Leave lookups and actions alone.
export function spokenCalculation(text: string): boolean {
  const words = text.trim();
  if (
    /(?:\u67e5|\u627e|\u6587\u4ef6|\u8d44\u6599|\u65e5\u5386|\u5b89\u6392|\u8bbe\u7f6e|\u521b\u5efa|\u53d1\u9001|\u901a\u77e5|\u63d0\u9192|\u9080\u8bf7|\u8bb0\u5f55|\u6253\u5f00|\u5171\u4eab|\u64ad\u653e|\u8bae\u7a0b|\u6295\u7968)|\b(?:search|files?|folders?|schedule|calendar|send|record|invite|poll|agenda|remind)\b/iu.test(
      words,
    )
  )
    return false;
  if (
    !/(?:\d|[\u96f6\u4e00\u4e8c\u4e24\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\u5341\u767e\u5343\u4e07\u4ebf])\s*(?:\u4eba|\u5143|\u6b21|\u79d2|\u5206|\u5c0f\u65f6|\u70b9|\u5929|\u5468|\u5e74|%|seconds?|minutes?|hours?|days?|weeks?|people|dollars?)/iu.test(
      words,
    )
  )
    return false;
  return (
    /(?:\u591a\u5c11(?:\u5206\u949f|\u5c0f\u65f6|\u5929|\u79d2|\u4e2a\u5c0f\u65f6)?|\u767e\u5206\u4e4b\u51e0|\u591a\u4e45|\u51e0\u70b9(?:\u7ed3\u675f|\u5f00\u59cb)?|\u51e0[\u4e2a\u5929\u65f6])[\s?\uff1f\u3002.!\uff01]*$/u.test(
      words,
    ) || /^(?:how (?:many|much|long)|what (?:time|percentage))\b.+\?$/iu.test(words)
  );
}

/** Decides whether a caption triggers a spoken turn, needs the fast turn model, or is ignored by rule. */
export function decideTurn(input: TurnContext): TurnDecision {
  if (input.held) return { action: "ignore", reason: "held" };
  // An agent's own (or another agent's) caption is never a request to any agent (AGH-027).
  if (input.caption.byAgent) return { action: "ignore", reason: "agent" };
  if (!input.caption.final) return { action: "ignore", reason: "partial" };
  const text = input.caption.text.trim();
  if (!text) return { action: "ignore", reason: "empty" };

  // Addressing the agent by name always wins, even in quiet mode or above the speaking share cap.
  const addressed = addressedHost(input.agentName, text);
  if (addressed !== undefined) {
    return { action: "speak", task: addressed || text, addressed: true };
  }
  if (input.afterWake) return { action: "speak", task: text, addressed: true };

  // Quiet mode: speak only when addressed by name (AGH-125).
  if (input.quiet) return { action: "ignore", reason: "quiet" };
  if (input.expectingReply) return { action: "speak", task: text, addressed: false };

  // Outside presenting, keep to the configured share of speaking time (AGH-123).
  if (!input.presenting && input.speakingShare >= input.maxSpeakingShare) {
    return { action: "ignore", reason: "speaking_share" };
  }

  return { action: "ask_model", text };
}

/** Tracks agent vs. human speaking duration in a call to enforce the speaking-share rule (AGH-123). */
export class SpeakingTracker {
  private agentMs = 0;
  private humanMs = 0;

  recordAgent(ms: number) {
    if (ms > 0) this.agentMs += ms;
  }

  recordHuman(ms: number) {
    if (ms > 0) this.humanMs += ms;
  }

  /** Agent's share of total speaking time as a percentage (0 to 100). */
  share(): number {
    const total = this.agentMs + this.humanMs;
    if (total <= 0) return 0;
    return (this.agentMs / total) * 100;
  }
}

/** Splits spoken text into sentences across English and CJK punctuation boundaries. */
export function splitSentences(text: string): string[] {
  const trimmed = text.trim();
  if (!trimmed) return [];
  const parts = trimmed
    .split(/(?<=[.!?\u3002\uff01\uff1f])\s*/u)
    .map((part) => part.trim())
    .filter(Boolean);
  return parts.length ? parts : [trimmed];
}

/**
 * Deterministic spoken host commands and confirmation answers (MA8; AGH-171, AGH-175, AGH-302).
 * Parsed purely by rule before any model call so Take over, Resume, Stop and spoken Yes/No land immediately.
 * Callers MUST verify the speaker's track identity matches the appointer (or a host for hold/stop).
 */
export type SpokenHostCommand =
  | "hold"
  | "resume"
  | "stop"
  | "approve"
  | "decline"
  | "lecture"
  | "narrate"
  | "pauseLecture"
  | "resumeLecture"
  | "stopLecture";

const HOLD_PHRASES = new Set([
  "take over",
  "i'll take over",
  "i will take over",
  "let me take over",
  "i'll take it from here",
  "i will take it from here",
  "hold",
  "hold on",
  "hold on i'll take it from here",
  "hold on i'll take over",
  "pause",
  "pause hosting",
  "step back",
  "stand down",
  "\u6211\u6765\u63a5\u7ba1",
  "\u63a5\u7ba1",
  "\u6682\u505c\u4e3b\u6301",
  "\u6682\u505c",
]);
const RESUME_PHRASES = new Set([
  "resume",
  "resume hosting",
  "continue hosting",
  "you can continue",
  "take back over",
  "go back to hosting",
  "\u7ee7\u7eed\u4e3b\u6301",
  "\u6062\u590d\u4e3b\u6301",
  "\u6062\u590d",
]);
const STOP_PHRASES = new Set([
  "stop hosting",
  "stop agent",
  "leave the meeting",
  "leave the call",
  "end hosting",
  "dismiss",
  "you can leave",
  "\u505c\u6b62\u4e3b\u6301",
  "\u9000\u51fa\u4f1a\u8bae",
  "\u79bb\u5f00\u4f1a\u8bae",
]);
const ADDRESSED_STOP_PHRASES = new Set(["stop", "leave", "\u505c\u6b62", "\u9000\u51fa"]);
const APPROVE_PHRASES = new Set([
  "yes",
  "yeah",
  "yep",
  "yes please",
  "yes go ahead",
  "go ahead",
  "approve",
  "approved",
  "confirm",
  "confirmed",
  "do it",
  "yes do it",
  "ok",
  "okay",
  "sure",
  "\u786e\u8ba4",
  "\u540c\u610f",
  "\u597d\u7684",
  "\u597d\u7684 \u540c\u610f",
  "\u597d\u7684\u540c\u610f",
  "\u53ef\u4ee5",
  "\u662f\u7684",
  "\u6279\u51c6",
]);
const DECLINE_PHRASES = new Set([
  "no",
  "nope",
  "no thanks",
  "no cancel",
  "cancel",
  "deny",
  "decline",
  "don't",
  "do not",
  "don't do that",
  "do not do that",
  "never mind",
  "nevermind",
  "no don't",
  "\u53d6\u6d88",
  "\u62d2\u7edd",
  "\u4e0d\u8981",
  "\u4e0d\u540c\u610f",
  "\u4e0d\u884c",
]);

function normalizeLecture(raw: string): string {
  return raw
    .normalize("NFC")
    .replace(/\u2019/gu, "'")
    .replace(/[\u064b-\u0652]/gu, "")
    .replace(/\s+/gu, " ")
    .replace(/[.!\u3002\uff01]+$/u, "")
    .trim()
    .toLowerCase();
}

const lectureCommands = new Map<string, SpokenHostCommand>();
for (const phrases of Object.values(lecturePhrases)) {
  for (const action of ["lecture", "pauseLecture", "resumeLecture", "stopLecture"] as const) {
    lectureCommands.set(normalizeLecture(phrases[action]), action);
  }
}

function normalizeCommand(raw: string): string {
  return raw
    .trim()
    .replace(/[,.:;!?"\u3002\uff0c\uff01\uff1f\u3001]+/gu, " ")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

// Match the entire request. A file name, a condition or a question must not start a lecture.
function explainShown(raw: string): "narrate" | "lecture" | undefined {
  const text = normalizeLecture(raw);
  const english =
    /^(?:please )?(?:explain|walk (?:me|us) through) (?:this|the current) (slide|deck|presentation|ppt)$/u.exec(text);
  if (english) return english[1] === "slide" ? "narrate" : "lecture";
  const chinese =
    /^(?:[\u8bf7\u8acb])?(?:[\u5e2e\u5e6b]\u6211|[\u7ed9\u7d66]\u6211|[\u4e3a\u70ba]\u5927\u5bb6)?(?:[\u8bb2\u8b1b]\u89e3?|\u89e3[\u8bf4\u8aaa]|\u4ecb[\u7ecd\u7d39])(?:\u4e00?\u4e0b)?(?:[\u8fd9\u9019]|\u5f53\u524d|\u7576\u524d)(.+)$/u.exec(
      text.replace(/\s+/gu, ""),
    );
  if (!chinese) return;
  if (/^\u4e00?[\u9875\u9801](?:\u7684)?(?:\u5e7b[\u706f\u71c8]\u7247|ppt)?$/u.test(chinese[1]!)) return "narrate";
  if (
    /^[\u4e2a\u500b\u4efd\u5957]?(?:ppt|\u5e7b[\u706f\u71c8]\u7247|\u6f14\u793a\u6587\u7a3f|\u7c21\u5831)$/u.test(
      chinese[1]!,
    )
  )
    return "lecture";
}

export function parseSpokenHostCommand(
  text: string,
  agentName?: string,
  afterWake = false,
): SpokenHostCommand | undefined {
  const trimmed = text.trim();
  if (!trimmed) return undefined;
  const addressed = agentName ? addressedHost(agentName, trimmed) : undefined;
  const normalized = normalizeCommand(addressed ?? trimmed);
  if (!normalized) return undefined;
  // Only an address or the same speaker's immediate follow-up may disclose speaker notes.
  const request = addressed ?? (afterWake ? trimmed : undefined);
  if (request !== undefined && !/[?\uff1f\u061f]$/u.test(request)) {
    const explain = explainShown(request);
    if (explain) return explain;
    const lecture = lectureCommands.get(normalizeLecture(request));
    if (lecture) return lecture;
    if (/^(?:start (?:the |an )?(?:ai )?lecture|(?:\u8bf7)?\u5f00\u59cb\s*(?:ai\s*)?\u6f14\u8bb2)$/u.test(normalized))
      return "lecture";
    if (/^(?:pause (?:the )?lecture|\u6682\u505c\u6f14\u8bb2)$/u.test(normalized)) return "pauseLecture";
    if (
      /^(?:(?:resume|continue) (?:the )?lecture|(?:\u8bf7)?\u7ee7\u7eed(?:\u521a\u624d\u7684)?\u6f14\u8bb2)$/u.test(
        normalized,
      )
    )
      return "resumeLecture";
    if (/^(?:stop (?:the )?lecture|(?:\u505c\u6b62|\u7ed3\u675f)\u6f14\u8bb2)$/u.test(normalized)) return "stopLecture";
  }
  if (HOLD_PHRASES.has(normalized)) return "hold";
  if (RESUME_PHRASES.has(normalized)) return "resume";
  if (STOP_PHRASES.has(normalized) || (addressed !== undefined && ADDRESSED_STOP_PHRASES.has(normalized)))
    return "stop";
  if (APPROVE_PHRASES.has(normalized)) return "approve";
  if (DECLINE_PHRASES.has(normalized)) return "decline";
  return undefined;
}
