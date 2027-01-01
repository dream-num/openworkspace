import { currentSession, sessionScope, session as whoIsHere } from "@open-workspace/client-core/account";
import { callCapability, capabilityLabelKey, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { describeSurface, surfaceDraftTarget, surfaceGeneration } from "@open-workspace/client-core/surface";
import type { SurfaceDescription } from "@open-workspace/client-core/surface";
import {
  IDENTITY_CONTEXT,
  SETUP_CONTEXT,
  setupContext,
  runEventsRoute,
  documentPassage,
  inlineDocument,
  slideTextBox,
  slideTitle,
  surfaceAction,
} from "@open-workspace/copilot-contracts";
import type {
  SurfaceAction,
  DocumentPassage,
  PromptInput,
  DeviceStart,
  RunAsk,
  RunAttachment,
  RunSourceSelection,
  RunEvent,
  RunStep,
  RunView,
  SessionView,
} from "@open-workspace/copilot-contracts";
import { DEFAULT_WORKSPACE } from "@open-workspace/core/context";
import { PROJECT_RESOURCE_TYPE } from "@open-workspace/core/projects";
import { requestOperations } from "@open-workspace/core/request";
import { CONTEXT_PROTOCOL } from "@open-workspace/core/surface";
import type { ContextEnvelope } from "@open-workspace/core/surface";
import { useSyncExternalStore } from "react";
import type { PendingAttachment } from "./AttachmentCards";
import { capability } from "./availability";
import { historyBinding, matchesPage, rememberPin, summarySession } from "./conversation-context";
import type { Binding } from "./conversation-context";
import { answeringDevice, loadDevices } from "./device-store";
import type { PromptToken } from "./project-references";
import { answered, recheckSpokenSource, stopReading } from "./speech";
import { visibleAnswers } from "./visible-answers";

/*
 * The conversation the panel and the page show, kept outside any component so that it lives on while the person moves
 * between pages and closes and opens the panel (COP-01: one service behind every entry). A run is started and answered
 * through Copilot's capabilities, as a program would, and followed through the run's event stream from the last event
 * it had: a page that loses the stream picks it up again, and a page that goes away has not stopped the run (COP-12).
 */

/** What a turn shows, in the order it happened: text as it is written, and each call Copilot made. */
export type Part = { kind: "text"; message: string; text: string } | { kind: "step"; step: RunStep; labelKey?: string };
export interface Turn {
  box?: ReturnType<typeof slideTextBox>;
  /** The reworded paragraphs are applied as bullets (BP19). */ bullets?: boolean;
  summary?: ReturnType<typeof inlineDocument>;
  summaryDiscarded?: boolean;
  title?: ReturnType<typeof slideTitle>;
  passage?: DocumentPassage;
  proofreading?: "review" | "dismissed";
  draftTarget?: symbol;
  run: RunView;
  parts: Part[];
  /** A previous text block can stay on screen while the next tool or model call runs. */
  streaming?: string;
  /** Keep the displayed question stable when a program asks about concurrent operations. */
  asks: RunAsk[];
  seq: number;
}
export interface Conversation {
  session?: string;
  /** Explicit program and context choices last until a different conversation opens. */
  program?: string;
  omitChat?: boolean;
  turns: Turn[];
  binding?: Binding;
  opening?: boolean;
  error?: string;
  pending?: { prompt: string; attachments?: RunAttachment[] };
}

const ended = (run: RunView) => run.state === "done" || run.state === "failed" || run.state === "cancelled";
const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** What the person has open now, as the envelope the server checks. */
export async function captureContext(
  entry?: typeof SETUP_CONTEXT | typeof IDENTITY_CONTEXT,
  pinned?: SurfaceDescription,
): Promise<ContextEnvelope> {
  const workspaceId = (await whoIsHere())?.principal?.workspace?.id ?? DEFAULT_WORKSPACE;
  const base = {
    schemaVersion: CONTEXT_PROTOCOL,
    contextId: crypto.getRandomValues(new Uint32Array(4)).join("-"),
    workspaceId,
    capturedAt: Date.now(),
  } as const;
  if (entry) return { ...base, moduleId: "admin", surfaceId: "#/setup", providerId: entry, resources: [] };
  return { ...base, ...(pinned ?? describeSurface()) };
}

/** A turn as it was kept, for a conversation opened from the history: its calls, then its answer. */
function keptTurn(run: RunView): Turn {
  const parts: Part[] = run.steps.map((step) => ({ kind: "step", step }));
  if (run.answer) parts.push({ kind: "text", message: `${run.id}-answer`, text: run.answer });
  return { run, parts, asks: run.ask ? [run.ask] : [], seq: 0 };
}

/** Applies one of the run's events to its turn. */
function apply(turn: Turn, event: RunEvent): Turn {
  if (event.seq <= turn.seq) return turn;
  const next: Turn = { ...turn, seq: event.seq, run: { ...turn.run }, parts: [...turn.parts] };
  switch (event.type) {
    case "run.started":
      if (event.attachments?.length) next.run.attachments = event.attachments;
      break;
    case "text.delta":
    case "text.done": {
      if (event.type === "text.delta") next.streaming = event.message;
      else if (next.streaming === event.message) delete next.streaming;
      // After tool calls the reviewed answer can arrive in a single done event without any deltas.
      const at = next.parts.findIndex((part) => part.kind === "text" && part.message === event.message);
      const previous = next.parts[at];
      const text =
        event.type === "text.done" ? event.text : (previous?.kind === "text" ? previous.text : "") + event.delta;
      const part = { kind: "text" as const, message: event.message, text };
      if (at < 0) next.parts.push(part);
      else next.parts[at] = part;
      next.run.answer = next.parts
        .filter((part) => part.kind === "text")
        .map((part) => part.text)
        .join("\n\n");
      break;
    }
    case "tool.started":
      delete next.streaming;
      next.parts.push({
        kind: "step",
        labelKey: capabilityLabelKey(event.capability, event.input),
        step: {
          call: event.call,
          capability: event.capability,
          effect: event.effect,
          title: event.title,
          target: event.target,
          outcome: "running",
          at: event.at,
        },
      });
      break;
    case "tool.ended":
      next.parts = next.parts.map((part) =>
        part.kind === "step" && part.step.call === event.call
          ? {
              ...part,
              step: {
                ...part.step,
                outcome: event.outcome,
                endedAt: event.at,
                ...(event.issue && { issue: event.issue }),
                ...(event.retried && { retried: true }),
                ...(event.corrects && { corrects: event.corrects }),
                ...(event.reason ? { reason: event.reason } : {}),
                ...(event.outputFile && {
                  outputFile: event.outputFile,
                  ...(event.outputWorktree && { outputWorktree: event.outputWorktree }),
                }),
              },
            }
          : part,
      );
      break;
    case "ask":
      if (!next.asks.some((ask) => ask.id === event.ask.id)) next.asks = [...next.asks, event.ask];
      next.parts = next.parts.map((part) =>
        part.kind === "step" && part.step.call === event.ask.call
          ? { ...part, step: { ...part.step, outcome: "waiting" } }
          : part,
      );
      break;
    case "answered": {
      const decision = next.asks.find((ask) => ask.id === event.ask);
      if (!decision) break;
      next.asks = next.asks.filter((ask) => ask.id !== event.ask);
      if (event.allowed) {
        const { call } = decision;
        next.parts = next.parts.map((part) =>
          part.kind === "step" && part.step.call === call && part.step.outcome === "waiting"
            ? { ...part, step: { ...part.step, outcome: "running" } }
            : part,
        );
      }
      break;
    }
    case "state":
      next.run.state = event.state;
      break;
    case "run.finished":
      next.run.state = event.state;
      next.run.endedAt = event.at;
      if (event.searchSources) next.run.searchSources = true;
      if (event.error) next.run.error = event.error;
      if (event.flowDraft) next.run.flowDraft = event.flowDraft;
      if (event.adminReview) next.run.adminReview = event.adminReview;
      if (event.slideParagraphs && next.run.context)
        next.run.context = { ...next.run.context, slideParagraphs: event.slideParagraphs };
      if (event.identityProposal && next.run.context)
        next.run.context = { ...next.run.context, identityProposal: event.identityProposal };
      next.asks = [];
      break;
    default:
      break;
  }
  return next;
}

/** The run still going in this conversation, if one is. */
export const running = (conversation: Conversation) => conversation.turns.find((turn) => !ended(turn.run));

/** A setup conversation and the regular panel follow their own sessions, turns and decisions. */
export function createConversationStore(mode: "regular" | "setup" | "identity" | "private" | { memberTicket: string }) {
  const personal = typeof mode === "object" ? mode : undefined;
  const voiceOwner = Symbol(personal ? "personal" : String(mode));
  // Both views use the same conversation. Switching views must not silently restore a cleared scope.
  const exitedProject: { current?: string } = {};
  // The panel and full page take turns editing the same unsent question in this tab.
  const draft: {
    current?: {
      scope: string;
      text: string;
      tokens?: PromptToken[];
      dictated: boolean;
      selected: RunSourceSelection[];
      attachments?: PendingAttachment[];
    };
  } = {};
  let generation = 0;
  let state: Conversation = { turns: [] };
  // The id of the conversation the first message will begin, once a file was uploaded for it: both go to one place.
  let upcoming: string | undefined;
  const listeners = new Set<() => void>();
  const set = (next: Conversation) => {
    state = next;
    for (const listener of listeners) listener();
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  };
  const useConversation = () => useSyncExternalStore(subscribe, () => state);

  function update(runId: string, change: (turn: Turn) => Turn) {
    set({ ...state, turns: state.turns.map((turn) => (turn.run.id === runId ? change(turn) : turn)) });
  }

  const following = new Map<string, EventSource>();

  const checkedAnswers = visibleAnswers({
    readable: (id) => !document.hidden && state.turns.some((turn) => turn.run.id === id && ended(turn.run)),
    read: (id) => callCapability<{ run: RunView }>("copilot.run.read", { id }).then((answer) => answer.run),
    show(id, run, speak) {
      recheckSpokenSource(voiceOwner, id, run.answer);
      update(id, () => keptTurn(run));
      if (speak && run.state === "done") answered(run, voiceOwner);
    },
    hide(id) {
      recheckSpokenSource(voiceOwner, id);
      const turn = state.turns.find((turn) => turn.run.id === id);
      if (turn?.run.answer || turn?.run.sourceCitations?.length)
        update(id, (current) => ({
          ...current,
          run: { ...current.run, answer: "", sourceCitations: undefined },
          parts: current.parts.filter((part) => part.kind !== "text"),
        }));
    },
  });

  /** Follows a run's events from the last one the turn has, until it ends. */
  function follow(runId: string) {
    const turn = state.turns.find((each) => each.run.id === runId);
    if (!turn || following.has(runId) || (ended(turn.run) && turn.parts.length > 0)) return;
    const source = new EventSource(`${runEventsRoute(runId)}?after=${turn?.seq ?? 0}`);
    following.set(runId, source);
    const stop = () => {
      source.close();
      following.delete(runId);
    };
    source.onmessage = (message) => {
      const event = JSON.parse(message.data) as RunEvent;
      update(runId, (current) => apply(current, event));
      if (event.type !== "run.finished") return;
      stop();
      // An answer that arrived just now is read to a person who chose that, while they follow the conversation (V5).
      const finished = state.turns.find((each) => each.run.id === runId)?.run;
      if (finished?.sourceSelection?.length || finished?.searchSources) checkedAnswers.finished(runId);
      else if (finished && event.state === "done") answered(finished, voiceOwner);
    };
    source.onerror = () => {
      // The stream ended or broke: read the run as it is, and follow it again while it goes on.
      stop();
      const current = state.turns.find((turn) => turn.run.id === runId)?.run;
      if (current?.sourceSelection?.length || current?.searchSources) {
        void callCapability<SessionView>("copilot.session.read", {
          id: current.session,
          deferSourceAnswers: true,
        }).then(
          (view) => {
            const run = view.turns.find((turn) => turn.id === runId);
            if (!run) return;
            if (!ended(run)) return void setTimeout(() => follow(runId), 1000);
            update(runId, () => keptTurn(run));
            checkedAnswers.finished(runId);
          },
          () => undefined,
        );
        return;
      }
      void callCapability<{ run: RunView }>("copilot.run.read", { id: runId }).then(
        ({ run }) => {
          if (!ended(run)) return void setTimeout(() => follow(runId), 1000);
          update(runId, (current) => {
            return {
              ...current,
              asks: [],
              run: {
                ...current.run,
                state: run.state,
                endedAt: run.endedAt,
                ...(run.adminReview ? { adminReview: run.adminReview } : {}),
                ...(run.context ? { context: run.context } : {}),
                ...(run.attachments ? { attachments: run.attachments } : {}),
                ...(run.error ? { error: run.error } : {}),
                answer: run.answer || current.run.answer,
              },
              parts: current.parts.length ? current.parts : keptTurn(run).parts,
            };
          });
        },
        () => undefined,
      );
    };
  }

  /**
   * Says something to Copilot: a new turn with what is open now, or, while a turn is going, something it takes in at
   * its next step. A prompt that was said goes the same way as a typed one, with the same context (VOI-020, VOI-021);
   * `input` only tells the conversation to show it as spoken.
   */
  async function say(
    prompt: string,
    input: PromptInput = "text",
    action?: SurfaceAction,
    checkedGeneration?: number,
    options?: {
      documents?: string[];
      sourceSelection?: RunSourceSelection[];
      attachments?: RunAttachment[];
      summarizeAttachment?: boolean;
      refresh?: boolean;
      /** The person asked for the organization's model, for this message. */ organization?: boolean;
    },
  ) {
    const text = prompt.trim();
    const summaryRequest = options?.summarizeAttachment;
    if (state.opening && !summaryRequest) return;
    if (state.pending && (!summaryRequest || state.pending.attachments?.[0]?.id === options.attachments?.[0]?.id))
      return;
    const sourceSelection = options?.sourceSelection?.length ? options.sourceSelection : undefined;
    if (sourceSelection && (action || mode === "setup" || mode === "identity")) return;
    // An upload can finish after the user moved to a different room. Keep the unsent prompt in that case.
    const changedPage = () => (action || checkedGeneration !== undefined) && surfaceGeneration() !== checkedGeneration;
    if (!text || (mode === "private" && (!state.session || action)) || changedPage()) return;
    const chatSummary =
      action === "summarizeChat" || action === "summarizeChatWithDocuments" || action === "summarizeUnreadChat"
        ? action
        : undefined;
    const lookup = mode === "regular" && !options?.refresh && (summaryRequest || chatSummary);
    // A shortcut invoked by another page must not write that page's content into a pinned history.
    if (lookup || (action && !options?.refresh && state.binding && !matchesPage(state.binding, describeSurface())))
      startOver();
    const revision = generation;
    // A new prompt ends whatever answer is being read aloud, at once.
    stopReading();
    const current = running(state);
    const how = input === "voice" ? { input } : {};
    try {
      if (current) {
        if (action || sourceSelection || options?.attachments?.length) return;
        await callCapability("copilot.run.steer", { id: current.run.id, text, ...how });
        return;
      }
      const attachments = options?.attachments?.length ? options.attachments : undefined;
      set({ ...state, error: undefined, pending: { prompt: text, attachments } });
      const setup =
        setupContext(state.turns[0]?.run.context?.providerId) ??
        (mode === "identity" ? IDENTITY_CONTEXT : mode === "setup" ? SETUP_CONTEXT : undefined);
      // A shortcut of an app, chosen sources and the setup have instructions and checks that only the organization's model is given.
      const device =
        personal || setup || action || sourceSelection || summaryRequest || options?.organization
          ? undefined
          : (state.program ?? (await answeringDevice())?.id);
      const draftTarget = action === "draftChatReply" ? surfaceDraftTarget() : undefined;
      // A question limited to chosen sources must never include the open app.
      const fixed = !action || options?.refresh ? state.binding?.surface : undefined;
      const captured =
        personal ||
        mode === "private" ||
        sourceSelection ||
        summaryRequest ||
        (device && state.omitChat && !fixed && describeSurface().moduleId === "chat")
          ? undefined
          : await captureContext(setup, fixed);
      // A project is admitted through its checked source selection. Exiting that
      // scope must also stop the ambient surface from resending it.
      const context =
        !fixed &&
        captured?.moduleId === "projects" &&
        captured.resources.some((item) => item.type === PROJECT_RESOURCE_TYPE)
          ? undefined
          : captured;
      if (revision !== generation || changedPage()) return;
      let session = state.session ?? upcoming;
      if (lookup) {
        const source = summaryRequest ? attachments?.[0] : context;
        if (!source) return;
        session = await summarySession(source, chatSummary);
        if (!session || revision !== generation) return;
        try {
          const kept = await readSession(session);
          if (revision === generation) restore(kept);
          return;
        } catch (error) {
          // A failed history read should never silently spend a model call.
          if (!(error instanceof CapabilityRefusal) || error.code !== "not_found") throw error;
        }
        if (revision !== generation || (action && surfaceGeneration() !== checkedGeneration)) return;
      }
      if (action === "referenceDocuments" && options?.documents) {
        if (!context) return;
        const [open] = context.resources;
        if (!open) return;
        context.resources = [open, ...options.documents.map((id) => ({ ...open, id }))];
        delete context.contentRefs;
        delete context.selection;
        delete context.viewState;
      }
      const purpose = action && surfaceAction(action);
      const passage =
        action === "suggestRewrite" || action === "proofreadPassage" ? documentPassage(context) : undefined;
      const summary = action === "inlineDocumentSummary" ? inlineDocument(context) : undefined;
      const box = action === "reviseSlideText" || action === "bulletSlideText" ? slideTextBox(context) : undefined;
      const title = action === "suggestSlideTitle" ? slideTitle(context) : undefined;
      const shortcut = purpose ? { [purpose.field]: purpose.action } : {};
      const run = personal
        ? await callCapability<RunView>("copilot.personal.start", {
            prompt: text,
            memberTicket: personal.memberTicket,
            ...(session && { session }),
          })
        : device
          ? await callCapability<RunView>("copilot.device.start", {
              prompt: text,
              device,
              ...(session && { session }),
              ...(context && { context }),
              ...(attachments && { attachments: attachments.map((item) => item.id) }),
            } satisfies DeviceStart).catch((failure: unknown) => {
              // The computer went away or was refused since the page last heard of it.
              void loadDevices(true);
              throw failure;
            })
          : await callCapability<RunView>("copilot.run.start", {
              prompt: text,
              ...how,
              ...shortcut,
              ...(summaryRequest && { summarizeAttachment: true }),
              ...(sourceSelection && { sourceSelection }),
              ...(attachments ? { attachments: attachments.map((item) => item.id) } : {}),
              ...(session ? { session } : {}),
              ...(context && (state.binding || chatSummary) && { pinContext: true }),
              ...(context ? { context } : {}),
            });
      if (revision !== generation) return;
      upcoming = undefined;
      const startedRun: RunView = !run.attachments?.length && attachments ? { ...run, attachments } : run;
      if (mode === "regular" && !lookup) rememberPin(startedRun.session);
      const binding = lookup
        ? historyBinding({ id: startedRun.session, turns: [startedRun] }, workspace())
        : state.binding;
      if (!state.turns.some((turn) => turn.run.id === startedRun.id))
        set({
          session: startedRun.session,
          program: state.program,
          omitChat: state.omitChat,
          binding,
          turns: [
            ...state.turns,
            {
              run: startedRun,
              parts: [],
              asks: [],
              seq: 0,
              ...(draftTarget && { draftTarget }),
              ...(passage && { passage }),
              ...(box && action === "bulletSlideText" && { bullets: true }),
              ...(action === "proofreadPassage" && { proofreading: "review" as const }),
              ...(title && { title }),
              ...(box && { box }),
              ...(summary && { summary }),
            },
          ],
        });
      follow(startedRun.id);
      return true;
    } catch (error) {
      if (revision === generation) set({ ...state, error: messageOf(error) });
    } finally {
      if (revision === generation && state.pending) set({ ...state, pending: undefined });
    }
  }

  async function answer(turn: Turn, allow: boolean, holds = false) {
    const [ask] = turn.asks;
    if (!ask) return;
    try {
      // The same yes, kept for this command as long as the conversation goes on (decision 0152).
      if (allow && holds) return void (await callCapability("copilot.device.hold", { run: turn.run.id, ask: ask.id }));
      // The question is a request for the confirmation of that act (AP3): it is decided as any request is, by its person.
      await callCapability(requestOperations.decide.id, { id: ask.id, decision: allow ? "approve" : "decline" });
    } catch (error) {
      if (!(error instanceof CapabilityRefusal && error.code === "conflict"))
        set({ ...state, error: messageOf(error) });
    }
  }

  async function stop() {
    const current = running(state);
    if (!current) return;
    try {
      const run = await callCapability<RunView>("copilot.run.cancel", { id: current.run.id });
      update(run.id, (turn) => ({ ...turn, asks: [], run: { ...turn.run, state: run.state } }));
    } catch (error) {
      set({ ...state, error: messageOf(error) });
    }
  }

  /** The folder of the person's Drive that files uploaded to this conversation go to, `Copilot/<conversation>`. */
  async function uploadFolder(): Promise<string> {
    const conversation = state.session ?? (upcoming ??= crypto.randomUUID());
    const { folder } = await callCapability<{ folder: string }>(capability("copilot.upload.prepare"), { conversation });
    return folder;
  }

  /** A new conversation. A run still going goes on, and stays in the history. */
  function startOver() {
    generation++;
    draft.current = undefined;
    upcoming = undefined;
    if (mode === "private" || personal) {
      checkedAnswers.refresh("hidden");
      for (const stream of following.values()) stream.close();
      following.clear();
    }
    stopReading();
    set(mode === "private" ? { session: state.session, turns: [] } : { turns: [] });
  }

  const workspace = () => currentSession()?.principal?.workspace?.id ?? DEFAULT_WORKSPACE;
  const readSession = (id: string) =>
    callCapability<SessionView>("copilot.session.read", { id, deferSourceAnswers: true });

  function fromHistory(run: RunView): Turn {
    return ended(run) ? keptTurn(run) : { run, parts: [], asks: [], seq: 0 };
  }

  /** Another client continued the open conversation. Keep this tab's draft, program and source choices. */
  async function catchUp(session: string, run?: string): Promise<void> {
    if (mode !== "regular" || state.session !== session || state.opening) return;
    if (run && state.turns.some((turn) => turn.run.id === run)) return;
    const revision = generation;
    const scope = sessionScope(currentSession());
    if (!scope) return;
    // A start can arrive before our own send returns, or while it is losing a race to another client.
    if (state.pending) {
      const stop = subscribe(() => {
        if (state.pending) return;
        stop();
        if (revision === generation && scope === sessionScope(currentSession())) void catchUp(session, run);
      });
      return;
    }
    const kept = await readSession(session).catch(() => undefined);
    if (!kept || revision !== generation || scope !== sessionScope(currentSession())) return;
    if (state.session !== session || state.opening) return;
    if (state.pending) return catchUp(session, run);
    // Keep local streams and newer turns that the read hasn't seen yet, in server order where known.
    const current = new Map(state.turns.map((turn) => [turn.run.id, turn]));
    const added = kept.turns.filter((turn) => !current.has(turn.id));
    if (!added.length) return;
    const turns = kept.turns.map((turn) => current.get(turn.id) ?? fromHistory(turn));
    for (const turn of kept.turns) current.delete(turn.id);
    set({ ...state, program: restoredProgram(kept), turns: [...turns, ...current.values()] });
    for (const turn of added) if (!ended(turn)) follow(turn.id);
  }

  // A missing or unavailable program remains selected, so the normal device
  // checks block the send instead of silently routing it to another provider.
  function restoredProgram(kept: SessionView) {
    if (state.session === kept.id && state.program) return state.program;
    if (mode !== "regular" && mode !== "private") return;
    const provider = kept.turns.at(-1)?.provider;
    return provider?.startsWith("device:") ? provider.slice("device:".length) || undefined : undefined;
  }

  function restore(kept: SessionView, before = state.turns) {
    // A turn still going is replayed from its first event, so that its text is not shown twice.
    const turns = kept.turns.map((turn) => {
      const checked = turn.sourceSelection?.length || turn.searchSources;
      const current = mode === "private" || checked ? state.turns.find((each) => each.run.id === turn.id) : undefined;
      if (checked && ended(turn)) return current && ended(current.run) ? current : keptTurn(turn);
      if (current && (!ended(turn) || ended(current.run) || following.has(turn.id))) return current;
      // Reopening a run needs its earlier events, including a pending confirmation.
      following.get(turn.id)?.close();
      following.delete(turn.id);
      return fromHistory(turn);
    });
    // A typed or spoken turn may have been accepted while the private thread was reloading.
    if (mode === "private")
      turns.push(
        ...state.turns.filter((turn) => !before.includes(turn) && !turns.some((each) => each.run.id === turn.run.id)),
      );
    upcoming = undefined;
    set({
      session: kept.id,
      program: restoredProgram(kept),
      turns,
      ...(mode === "regular" && { binding: historyBinding(kept, workspace()) }),
      ...(mode === "private" && { pending: state.pending }),
      // The private thread reloads on reconnect and when another view starts a turn.
      ...(mode === "private" && state.session === kept.id && { omitChat: state.omitChat }),
    });
    for (const turn of kept.turns) if (!ended(turn)) follow(turn.id);
  }

  function pin(binding?: Binding) {
    if (mode !== "regular" || state.binding?.summary || state.pending || state.opening || running(state)) return;
    if (state.session) rememberPin(state.session, state.turns.at(-1)?.run.id, binding);
    set({ ...state, binding });
  }

  function refreshSummary(prompt: string) {
    const binding = state.binding;
    if (!binding?.summary || running(state) || state.pending) return;
    if (binding.summary === "file") {
      if (binding.file)
        return say(prompt, "text", undefined, undefined, {
          refresh: true,
          summarizeAttachment: true,
          attachments: [binding.file],
        });
      return;
    }
    return say(prompt, "text", binding.summary, surfaceGeneration(), { refresh: true });
  }

  /** Opens a conversation from the history, and follows its turn still going. */
  async function open(session: string) {
    if (mode !== "private") stopReading();
    if (mode === "regular") {
      generation++;
      draft.current = undefined;
      upcoming = undefined;
      // History closes immediately. Do not let a follow-up go to the previous conversation during the read.
      set({ turns: [], opening: true });
    }
    const revision = generation;
    const before = state.turns;
    try {
      const kept = await readSession(session);
      if (revision === generation) restore(kept, before);
    } catch (error) {
      if (revision === generation) set({ ...state, opening: false, error: messageOf(error) });
    }
  }

  async function remove(session: string) {
    await callCapability("copilot.session.remove", { id: session });
    rememberPin(session);
    if (state.session === session) startOver();
  }

  function discardSummary(runId: string) {
    update(runId, (turn) => (turn.summary ? { ...turn, summaryDiscarded: true } : turn));
  }

  function dismissCorrections(runId: string) {
    update(runId, (turn) => (turn.proofreading === "review" ? { ...turn, proofreading: "dismissed" } : turn));
  }
  const dismissError = () => set({ ...state, error: undefined });
  return {
    personal: !!personal,
    voiceOwner,
    get draft() {
      return draft.current;
    },
    saveDraft(value: typeof draft.current) {
      draft.current = value;
    },
    get exitedProject() {
      return exitedProject.current;
    },
    exitProject(after: string | undefined) {
      exitedProject.current = after;
    },
    get generation() {
      return generation;
    },
    useConversation,
    pickProgram(program: string) {
      set({ ...state, program });
    },
    includeChat(include: boolean) {
      set({ ...state, omitChat: !include });
    },
    say,
    stop,
    answer,
    startOver,
    open,
    catchUp,
    remove,
    pin,
    refreshSummary,
    uploadFolder,
    checkedAnswers,
    dismissError,
    dismissCorrections,
    discardSummary,
  };
}

export const conversationStore = createConversationStore("regular");
export const { useConversation, say, stop, answer, startOver, open, remove, dismissError } = conversationStore;
