import { randomUUID } from "node:crypto";
import { namesAgent } from "@open-workspace/core/agent-delegation";
import type { AgentDelegation } from "@open-workspace/core/agent-delegation";
import { CALL_RESOURCE, callOver } from "@open-workspace/core/call";
import type { CallAnswerView, CallSourceCitation } from "@open-workspace/core/call-agent";
import { meetAssistantModes, meetAssistantReplySchema } from "@open-workspace/core/call-management";
import type { MeetAssistantMode, MeetAssistantReply } from "@open-workspace/core/call-management";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { FILE_RESOURCE_TYPE } from "@open-workspace/core/files";
import { detectLanguage } from "@open-workspace/intl/detect";
import { readableNow } from "@open-workspace/server-core/audiences";
import type { Audiences } from "@open-workspace/server-core/audiences";
import type { CallAgentAnswers, CallAgents } from "@open-workspace/server-core/call-agents";
import type { Calls } from "@open-workspace/server-core/calls";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Documents } from "@open-workspace/server-core/documents";
import type { Events } from "@open-workspace/server-core/events";
import { productLocalization } from "@open-workspace/server-core/localization";
import type { AgentAppointmentRecord, MeetingRecord, MeetRepository } from "./repository.ts";
import { MEETING_ORIGIN } from "./service.ts";
import { texts } from "./texts.ts";
import type { Text } from "./texts.ts";

/** Enough to know the place by: what it says is in the answer. */
const excerptOf = (text: string) => {
  const line = text.replace(/\s+/g, " ").trim();
  return line.length > 160 ? `${line.slice(0, 159)}\u2026` : line;
};

/** What is said where the meeting has nothing of it. */
const missing = {
  ask: "meet.assist.unknown",
  actions: "meet.assist.noActions",
  questions: "meet.assist.noQuestions",
  summary: "meet.assist.empty",
  catchup: "meet.assist.empty",
} as const;

/** How much of what was said a model is given: a long meeting's last hour or so, the newest kept. */
const SAID = { captions: 400, messages: 100, characters: 10_000 };

/*
 * In-call AI assistance & "Ask about the meeting in progress" (BP27; S9 parity).
 *
 * - Provides `meet.assistant.ask` over HTTP, MCP, CLI and automation.
 * - Supports five modes: `ask` (question about the meeting in progress), `summary`, `actions`, `questions`, and `catchup`.
 * - When a hosting agent is appointed and the caller asks a public question (`mode: "ask"`, `private: false`), delegates
 *   to MA6's `meet.agent.ask` so AX2 audience safety, Sources panel publishing and in-call chat stay unified.
 * - For private questions, summaries, action items, open questions, catch-up, or meetings without an appointed hosting
 *   agent, grounds strictly on what was said in the call (live captions, in-call messages), the meeting agenda,
 *   open questions, Q&A queue and meeting files the caller is permitted to read right now — never leaking private
 *   answers or unreadable files.
 * - A model reads that and answers in the reader's language. Without one the panel lists what the meeting noted.
 */

export interface MeetAssistantOptions {
  repository: MeetRepository;
  calls: Calls;
  agents(): CallAgents | undefined;
  audiences(): Audiences | undefined;
  documents(): Documents | undefined;
  events?: Pick<Events, "publish">;
  inForce(
    workspace: string,
    call: string,
  ): Promise<{ row: AgentAppointmentRecord; delegation: AgentDelegation; meeting?: MeetingRecord } | undefined>;
  delegatePublicAsk(
    context: ExecutionContext,
    input: { call: string; question: string; files?: string[] },
    signal?: AbortSignal,
  ): Promise<{ answer: CallAnswerView }>;
  /** Copilot's, which reads what was said with a model. */
  answers(): CallAgentAnswers | undefined;
  log(error: unknown, message: string): void;
  now?: () => number;
}

export interface AssistantAskInput {
  call: string;
  mode?: MeetAssistantMode;
  question?: string;
  private?: boolean;
  files?: string[];
}

interface GroundedItem {
  id: string;
  kind: CallSourceCitation["kind"];
  title: string;
  text: string;
  at?: number;
  href?: string;
  fileId?: string;
}

/** The words of a question. A script written without spaces is taken in pairs of characters. */
function tokenize(text: string): string[] {
  return text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s]+/gu, " ")
    .split(/\s+/)
    .flatMap((word) =>
      /[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Thai}]/u.test(word)
        ? [...word].slice(1).map((char, at) => [...word][at] + char)
        : [word],
    )
    .filter((word) => word.length >= 2);
}

/** The newest of what was said that a model is given at once. */
function newest(items: GroundedItem[]): GroundedItem[] {
  let left = SAID.characters;
  const from = items.findLastIndex((item) => (left -= item.title.length + item.text.length + 8) < 0);
  return items.slice(from + 1);
}

function scoreMatch(queryTokens: string[], text: string): number {
  if (!queryTokens.length) return 0;
  const hay = text.toLowerCase();
  let hits = 0;
  for (const token of queryTokens) {
    if (hay.includes(token)) hits++;
  }
  return hits / queryTokens.length;
}

export function createMeetAssistant(options: MeetAssistantOptions) {
  const { repository, calls, events, now = Date.now } = options;

  async function gatherContext(
    context: ExecutionContext,
    callId: string,
    meeting: MeetingRecord | undefined,
    extraFiles: string[],
    isPublic: boolean,
    t: Text,
  ): Promise<{
    spoken: GroundedItem[];
    agendaDecisions: string[];
    agendaActions: string[];
    openQuestions: GroundedItem[];
    files: GroundedItem[];
  }> {
    const [rawCaptions, rawMessages, agenda, openQs, qaQueue] = await Promise.all([
      options
        .agents()
        ?.callCaptions?.(context.workspace, callId, { limit: SAID.captions })
        .catch(() => []) ?? [],
      repository.messages(context.workspace, callId, SAID.messages),
      repository.agendaByCall(context.workspace, callId),
      repository.openQuestions(context.workspace, callId, 40),
      repository.questions(context.workspace, callId),
    ]);

    const spoken: GroundedItem[] = [];
    const participants = rawCaptions.length
      ? await calls.participants?.(context, callId).catch(() => undefined)
      : undefined;
    const names = new Map(participants?.map((each) => [each.id, each.user.name]));
    for (const cap of rawCaptions) {
      if (!cap.text.trim()) continue;
      spoken.push({
        id: `cap:${cap.id}`,
        kind: "transcript",
        title: names.get(cap.participant) ?? cap.participant,
        text: cap.text.trim(),
        at: cap.startAt,
      });
    }
    for (const msg of rawMessages) {
      if (!msg.text.trim()) continue;
      spoken.push({
        id: `msg:${msg.id}`,
        kind: "message",
        title: msg.authorName,
        text: msg.text.trim(),
        at: msg.at,
      });
    }
    spoken.sort((a, b) => (a.at ?? 0) - (b.at ?? 0));

    const agendaDecisions: string[] = [];
    const agendaActions: string[] = [];
    if (agenda) {
      for (const item of agenda.items) {
        for (const d of item.decisions) agendaDecisions.push(`${item.title}: ${d.text}`);
        for (const a of item.actions) {
          agendaActions.push(
            t("meet.assist.action", {
              text: a.text,
              owner: a.ownerName ?? a.owner ?? t("meet.assist.noOwner"),
              hasDue: a.dueDate ? "yes" : "no",
              due: a.dueDate ?? "",
            }),
          );
        }
      }
    }

    const openQuestions: GroundedItem[] = [
      ...openQs.map((q) => ({
        id: `oq:${q.id}`,
        kind: "message" as const,
        title: `Open question · ${q.askedByName}`,
        text: q.question,
        at: q.at,
      })),
      ...qaQueue
        .filter((q) => q.state === "open")
        .map((q) => ({
          id: `qa:${q.id}`,
          kind: "message" as const,
          title: `Q&A · ${q.authorName ?? "Anonymous"}`,
          text: q.text,
          at: q.createdAt,
        })),
    ];

    // Check attached meeting files strictly against caller's read access (and AX2 call audience when public).
    const fileIds = [...new Set([...(meeting?.files ?? []), ...extraFiles])].slice(0, 20);
    const files: GroundedItem[] = [];
    const docs = options.documents();
    const audiences = options.audiences();
    if (docs && fileIds.length) {
      const caller = callerOf(context);
      for (const fileId of fileIds) {
        const allowed = await docs.allowed(caller, fileId, "read").catch(() => false);
        if (!allowed) continue;
        if (isPublic) {
          if (!audiences) continue;
          const check = await readableNow(
            audiences,
            { workspace: context.workspace, type: CALL_RESOURCE, id: callId },
            [{ workspace: context.workspace, type: FILE_RESOURCE_TYPE, id: fileId }],
          ).catch(() => ({ all: false }));
          if (!check.all) continue;
        }
        const entry = await docs.find(caller, fileId).catch(() => undefined);
        if (!entry) continue;
        const snippet = entry.preview?.trim() || entry.name;
        files.push({
          id: `file:${fileId}`,
          kind: "file",
          title: entry.name,
          text: snippet,
          href: `#/file/${fileId}`,
          fileId,
        });
      }
    }

    return { spoken, agendaDecisions, agendaActions, openQuestions, files };
  }

  function toCitation(item: GroundedItem): CallSourceCitation {
    return {
      id: item.id,
      kind: item.kind,
      title: item.title,
      excerpt: excerptOf(item.text),
      ...(item.kind === "file" ? {} : { speaker: item.title }),
      ...(item.at !== undefined ? { at: item.at } : {}),
      ...(item.href ? { href: item.href } : {}),
    };
  }

  /** What the meeting itself noted, where no model is there to read what was said. */
  function note(
    mode: MeetAssistantMode,
    question: string | undefined,
    gathered: Awaited<ReturnType<typeof gatherContext>>,
    t: Text,
  ): { answer?: string; from: GroundedItem[] } {
    const list = (heading: Parameters<Text>[0], items: string[]) =>
      items.length ? [[t(heading), ...items.map((item) => `- ${item}`)].join("\n")] : [];
    const said = (item: GroundedItem) => `${item.title}: ${item.text}`;
    if (mode === "ask") {
      const tokens = tokenize(question ?? "");
      const from = [...gathered.spoken, ...gathered.openQuestions, ...gathered.files]
        .map((item) => ({ item, score: scoreMatch(tokens, `${item.title} ${item.text}`) }))
        .filter((entry) => entry.score > 0)
        .sort((a, b) => b.score - a.score || (b.item.at ?? 0) - (a.item.at ?? 0))
        .slice(0, 4)
        .map((entry) => entry.item);
      return { answer: list("meet.assist.found", from.map(said))[0], from };
    }
    if (mode === "actions") return { answer: list("meet.minutesPost.actions", gathered.agendaActions)[0], from: [] };
    if (mode === "questions") {
      const from = gathered.openQuestions.slice(-6);
      return { answer: list("meet.minutesPost.questions", from.map(said))[0], from };
    }
    const from = gathered.spoken.slice(-6);
    const parts = [
      ...list("meet.minutesPost.decisions", gathered.agendaDecisions),
      ...list("meet.minutesPost.actions", gathered.agendaActions),
      ...list(
        "meet.minutesPost.questions",
        gathered.openQuestions.slice(-3).map((item) => item.text),
      ),
      ...list("meet.assist.said", from.map(said)),
      ...list(
        "meet.assist.files",
        gathered.files.map((item) => item.title),
      ),
    ];
    return { answer: parts.join("\n") || undefined, from };
  }

  async function assist(
    context: ExecutionContext,
    input: AssistantAskInput,
    signal?: AbortSignal,
  ): Promise<{ reply: MeetAssistantReply }> {
    if (namesAgent(context)) {
      throw new WorkspaceError("forbidden", "Only human participants may use the in-call AI assistant.");
    }
    const mode: MeetAssistantMode = input.mode ?? "ask";
    const question = input.question?.trim();
    if (mode === "ask" && !question) {
      throw new WorkspaceError("invalid_input", "Enter a question about the meeting in progress.");
    }

    const call = await calls.get(context, input.call);
    const participant = call && (await calls.participant(context, input.call));
    if (
      !call ||
      !participant ||
      (participant.admission !== "admitted" && !(callOver(call.state) && participant.joinedAt !== undefined))
    ) {
      throw new WorkspaceError("not_found", "There is no such call, or you are not in it.");
    }

    const meeting =
      call.origin.type === MEETING_ORIGIN ? await repository.meeting(context.workspace, call.origin.id) : undefined;

    // Public question when a hosting agent is active: delegate to MA6 meet.agent.ask for full AX2 + Sources integration!
    const isPrivate = input.private !== undefined ? Boolean(input.private) : mode !== "ask";
    if (mode === "ask" && !isPrivate && !callOver(call.state)) {
      const active = await options.inForce(context.workspace, input.call);
      if (active) {
        const delegated = await options.delegatePublicAsk(
          context,
          {
            call: input.call,
            question: question!,
            ...(input.files?.length ? { files: input.files } : {}),
          },
          signal,
        );
        const reply: MeetAssistantReply = {
          id: delegated.answer.id,
          call: input.call,
          mode: "ask",
          visibility: "public",
          status: delegated.answer.status,
          question,
          answer: delegated.answer.answer,
          citations: delegated.answer.citations,
          at: delegated.answer.at,
        };
        await events?.publish(
          context,
          "meet.assistant.responded",
          { call: input.call, reply: reply.id, mode, visibility: reply.visibility },
          { subject: input.call },
        );
        return { reply };
      }
    }

    const visibility: "public" | "private" = isPrivate ? "private" : "public";
    const reader = context.localization ?? productLocalization;
    const t = await texts({ localization: reader });
    const gathered = await gatherContext(context, input.call, meeting, input.files ?? [], visibility === "public", t);

    // What a person asks is answered in the language they ask in, and all else in the one they read.
    const language = (question && detectLanguage(question)) ?? reader.uiLocale;
    const sources = [...gathered.files, ...newest(gathered.spoken)];
    const lines = [...gathered.agendaDecisions, ...gathered.agendaActions, ...gathered.openQuestions, ...sources];
    const read = lines.length
      ? await options
          .answers()
          ?.assist?.(
            {
              caller: context,
              mode,
              ...(question ? { question } : {}),
              decisions: gathered.agendaDecisions,
              actions: gathered.agendaActions,
              openQuestions: gathered.openQuestions.map((item) => item.text),
              sources: sources.map(({ kind, title, text }) => ({ kind, title, text })),
              language,
            },
            signal,
          )
          .catch((error: unknown) => {
            signal?.throwIfAborted();
            options.log(error, "Reading a meeting with a model failed; what it noted is listed instead");
            return undefined;
          })
      : undefined;
    const noted = read ? undefined : note(mode, question, gathered, t);
    const found = read ? read.answer : noted?.answer;
    const status: MeetAssistantReply["status"] = found ? "answered" : "unknown";
    const answer = found ?? t(missing[mode]);
    const citations = (read ? read.used.map((at) => sources[at]) : (noted?.from ?? []))
      .slice(0, mode === "ask" ? 6 : 3)
      .map(toCitation);

    const reply: MeetAssistantReply = {
      id: randomUUID(),
      call: input.call,
      mode,
      visibility,
      status,
      ...(question ? { question } : {}),
      answer,
      citations,
      at: now(),
    };
    await events?.publish(
      context,
      "meet.assistant.responded",
      { call: input.call, reply: reply.id, mode, visibility },
      { subject: input.call },
    );
    return { reply };
  }

  const askCap: Capability<AssistantAskInput> = {
    definition: {
      channels: ["http", "mcp", "cli", "automation"],
      requires: { scopes: ["read"] },
      openWorld: false,
      kind: "query",
      effect: "none",
      idempotent: true,
      execution: "inline",
      id: "meet.assistant.ask",
      module: "meet",
      version: 1,
      acts: [{ act: "read", resource: "rtc.call", target: "call" }],
      description:
        "Ask about a meeting in progress or request in-call AI assistance (summary, action items, open questions, or catch-up), grounded strictly in the live transcript, in-call messages, agenda and meeting files the caller is authorized to read.",
      input: {
        type: "object",
        required: ["call"],
        additionalProperties: false,
        properties: {
          call: { type: "string", minLength: 1, maxLength: 64, description: "The active call id." },
          mode: {
            enum: [...meetAssistantModes],
            description: "ask (default), summary, actions, questions, or catchup.",
          },
          question: {
            type: "string",
            minLength: 1,
            maxLength: 4000,
            description: "Question about the meeting in progress (required when mode is ask).",
          },
          private: {
            type: "boolean",
            description: "Keep the answer private to you (default true for assistance modes, optional for ask).",
          },
          files: {
            type: "array",
            maxItems: 20,
            items: { type: "string", minLength: 1, maxLength: 100 },
            description: "Optional Drive file ids to consider (still checked against caller/audience access).",
          },
        },
      },
      output: {
        type: "object",
        required: ["reply"],
        additionalProperties: false,
        properties: { reply: meetAssistantReplySchema },
      },
    },
    run: (input, context, signal) => assist(context, input, signal),
  };

  return { capabilities: [askCap] as unknown as Capability[] };
}
