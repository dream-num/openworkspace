import { randomUUID } from "node:crypto";
import { personInPerson } from "@open-workspace/core/agent-delegation";
import type { AgentDelegation } from "@open-workspace/core/agent-delegation";
import { formatMeetingAnnouncement } from "@open-workspace/core/ai-disclosure";
import { CALL_RESOURCE } from "@open-workspace/core/call";
import { CALL_AGENT_BOUNDS, callAgentCapabilities, isAttendeeSpeechAllowed } from "@open-workspace/core/call-agent";
import type { CallAnswerStatus, CallSourceCitation } from "@open-workspace/core/call-agent";
import type { Availability } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { ResourceRef } from "@open-workspace/core/resource";
import { appointmentMark } from "@open-workspace/server-core/agent-delegations";
import type { AgentDelegations } from "@open-workspace/server-core/agent-delegations";
import type { AiDisclosurePort } from "@open-workspace/server-core/ai-disclosure";
import { readableNow } from "@open-workspace/server-core/audiences";
import type { Audiences } from "@open-workspace/server-core/audiences";
import {
  LIVE_VOICE_FALLBACK,
  LIVE_VOICE_USE,
  liveQuestionOf,
  speechDraftOf,
  spokenPrefixOf,
} from "@open-workspace/server-core/call-agents";
import type { CallAgents, CallWakeSpeech } from "@open-workspace/server-core/call-agents";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { messageLocalization } from "@open-workspace/server-core/localization";
import type { ModelService, SpeakStreamInput, SpokenStream } from "@open-workspace/server-core/models";
import type { AgentAppointmentRecord, CallAnswerRecord, MeetingRecord } from "./repository.ts";
import { texts } from "./texts.ts";

/*
 * Speech by a meeting's hosting agent (MA3; AGH-120, AGH-124, AGH-010, AGH-011; docs/design/agent-host.md,
 * sections 4, 6, 9 and 11). `meet.agent.say` is a capability like the agent's other acts, so appointment checks,
 * audience checks, model policies, budgets and audit apply to speech just as to muting or posting a message.
 *
 * - Only the appointed agent's own run or the person who appointed it may call it.
 * - Every named source is checked against everyone currently present in the call (AX2 `readableNow`) before
 *   synthesizing AND re-checked in `speakStream`'s `authorize` callback before bytes leave the workspace.
 * - Voice and language follow the appointment's settings and the meeting's language (AGH-124, HAT-37).
 */

/** The model use for synthesizing a hosting agent's speech into a call. */
export const MEET_AGENT_SPEECH_USE = "meet.agentSpeech";

export interface SayCapabilityInput {
  call: string;
  text: string;
  delegation?: string;
  passOn?: boolean;
  sources?: ResourceRef[];
  audience?: string;
  language?: string;
  interrupt?: boolean;
  answer?: {
    question: string;
    askedBy?: { id: string; name: string };
    status?: CallAnswerStatus;
    citations?: CallSourceCitation[];
    offeredOpenQuestion?: boolean;
  };
}

export interface SpeechCapabilityOptions {
  agents(): CallAgents | undefined;
  models(): ModelService | undefined;
  audiences(): Audiences | undefined;
  delegations?(): AgentDelegations | undefined;
  disclosure?(): AiDisclosurePort | undefined;
  inForce(
    workspace: string,
    call: string,
  ): Promise<{ row: AgentAppointmentRecord; delegation: AgentDelegation; meeting?: MeetingRecord } | undefined>;
  attendeeUpdate?(
    workspace: string,
    call: string,
    person: string,
  ): Promise<{ update?: string; personName?: string } | undefined>;
  onAttendeeSpoke?(workspace: string, call: string, person: string, spokenText: string): Promise<void>;
  recordAnswer?(context: ExecutionContext, record: CallAnswerRecord): Promise<CallAnswerRecord>;
  now?: () => number;
}

// Drain the provider once. A turn can begin while the introduction is still arriving.
// Each playback starts at the first sample and can stop without cancelling the next one.
function bufferGreeting(stream: SpokenStream, started: () => void): SpokenStream {
  const chunks: Uint8Array[] = [];
  const readers = new Set<() => void>();
  let ended = false;
  function notify() {
    for (const resume of readers) resume();
    readers.clear();
  }
  const done = (async () => {
    try {
      for await (const chunk of stream.audio) {
        if (!chunks.length) started();
        chunks.push(chunk);
        notify();
      }
      return await stream.done;
    } finally {
      ended = true;
      notify();
    }
  })();
  return {
    ...stream,
    done,
    audio: {
      async *[Symbol.asyncIterator]() {
        let index = 0;
        for (;;) {
          while (index < chunks.length) yield Uint8Array.from(chunks[index++]);
          if (ended) {
            await done;
            return;
          }
          await new Promise<void>((resolve) => readers.add(resolve));
        }
      },
    },
  };
}

// A stalled provider can leave an answered question silent for the whole model timeout.
// Retry once through the metered, authorized path, only before any audio reaches RTC.
async function startReply(
  signal: AbortSignal,
  render: (signal: AbortSignal) => Promise<SpokenStream>,
): Promise<SpokenStream> {
  const start = new AbortController();
  const timer = setTimeout(() => start.abort(), CALL_AGENT_BOUNDS.turnP95Ms);
  try {
    const stream = await render(AbortSignal.any([signal, start.signal]));
    const chunks = stream.audio[Symbol.asyncIterator]();
    const first = await chunks.next();
    if (first.done) throw new WorkspaceError("unavailable", "Speech ended before the first sample.");
    // RTC can refuse playback before reading the stream. Release the model slot even then.
    const abandon = () => void chunks.return?.().catch(() => undefined);
    if (signal.aborted) {
      abandon();
      signal.throwIfAborted();
    }
    signal.addEventListener("abort", abandon, { once: true });
    async function* audio() {
      signal.removeEventListener("abort", abandon);
      try {
        signal.throwIfAborted();
        yield first.value;
        for (let part = await chunks.next(); !part.done; part = await chunks.next()) yield part.value;
      } finally {
        await chunks.return?.();
      }
    }
    return { ...stream, audio: audio() };
  } catch (error) {
    if (!start.signal.aborted || signal.aborted) throw error;
    return render(signal);
  } finally {
    clearTimeout(timer);
  }
}

export function speechCapabilities(options: SpeechCapabilityOptions): {
  capabilities: Capability[];
  prepare: CallWakeSpeech["prepare"];
  forgetCall(workspace: string, call: string): void;
} {
  const now = options.now ?? Date.now;
  // Tracks which (workspace, call, delegation) voice agent has already spoken its mandatory first-speech AI self-announcement (W.1).
  const announced = new Set<string>();
  // At most one fixed phrase per appointment, never a microphone turn, answer or meeting excerpt.
  const greetings = new Map<string, { key: string; profile: string; clip: Promise<SpokenStream | undefined> }>();
  // Unlike a reusable greeting, the draft belongs to one in-memory turn and can only be consumed once.
  const drafts = new WeakMap<AbortSignal, { key: string; clip: Promise<SpokenStream | undefined> }>();
  async function prepareGreeting(
    appointment: string,
    key: string,
    profile: string,
    lifetime: AbortSignal,
    render: (signal: AbortSignal) => Promise<SpokenStream>,
  ) {
    // A slow start should fall back to ordinary synthesis. Once the first sample arrives,
    // give the provider its normal timeout to finish the entire AI introduction.
    const start = new AbortController();
    const timer = setTimeout(() => start.abort(), CALL_AGENT_BOUNDS.turnP95Ms);
    const clip = render(AbortSignal.any([lifetime, start.signal]))
      .then((stream) => bufferGreeting(stream, () => clearTimeout(timer)))
      .catch(() => undefined);
    const entry = { key, profile, clip };
    greetings.set(appointment, entry);
    const discard = () => {
      if (greetings.get(appointment) === entry) greetings.delete(appointment);
    };
    lifetime.addEventListener("abort", discard, { once: true });
    const stream = await clip;
    if (!stream || !(await stream.done.catch(() => undefined))?.complete) discard();
    clearTimeout(timer);
  }

  const forgetCall = (workspace: string, call: string) => {
    const prefix = `${workspace}:${call}:`;
    for (const key of greetings.keys()) {
      if (key.startsWith(prefix)) greetings.delete(key);
    }
    for (const key of announced) {
      if (key.startsWith(prefix)) announced.delete(key);
    }
  };

  async function availability(context: ExecutionContext): Promise<Availability> {
    const agents = options.agents();
    if (!agents)
      return { state: "not_configured", reason: "Calls are not installed, so an agent cannot speak into a call." };
    const speaking = await agents.speakingAvailable?.(context);
    if (speaking && speaking.state !== "ready") return speaking;
    const models = options.models();
    if (!models) return { state: "not_configured", reason: "Speaking into a call needs the models module." };
    return models.available(MEET_AGENT_SPEECH_USE, context);
  }

  async function executeSay(
    context: ExecutionContext,
    input: SayCapabilityInput,
    signal?: AbortSignal,
    prepareOnly = false,
  ): Promise<{
    utterance: string;
    answerId?: string;
    playedMs?: number;
    announced?: boolean;
    spokenText?: string;
    interrupted?: "voice" | "held" | "stopped" | "replaced";
  }> {
    const agents = options.agents();
    if (!agents)
      throw new WorkspaceError("not_configured", "Calls are not installed, so an agent cannot speak into a call.");
    const models = options.models();
    if (!models) throw new WorkspaceError("not_configured", "Speaking into a call needs the models module.");
    const current = await options.inForce(context.workspace, input.call);
    let delegation: AgentDelegation;
    let row: AgentAppointmentRecord | undefined;
    let meeting: MeetingRecord | undefined;
    const requestedDelegation = input.delegation ?? appointmentMark(context);
    const isAttendeeTurn = Boolean(requestedDelegation && requestedDelegation !== current?.delegation.id);
    if (isAttendeeTurn) {
      const inForceAll =
        (await options.delegations?.()?.inForce(context.workspace, { type: CALL_RESOURCE, id: input.call })) ?? [];
      const found = inForceAll.find((d) => d.id === requestedDelegation && d.role === "attendee");
      if (!found)
        throw new WorkspaceError(
          "not_found",
          "There is no active attending agent appointment with that id in this call.",
        );
      delegation = found;
      meeting = current?.meeting;
    } else {
      if (!current) throw new WorkspaceError("not_found", "No agent is appointed to this call.");
      row = current.row;
      delegation = current.delegation;
      meeting = current.meeting;
    }

    // Only the appointed agent's own marked run or the appointer acting in person may speak for it (AGH-002, AGH-013).
    const isAppointedAgent =
      appointmentMark(context) === delegation.id &&
      context.actor.agent?.id === delegation.agent.id &&
      context.actor.id === delegation.appointedBy;
    const isAppointer = personInPerson(context) && context.actor.id === delegation.appointedBy;
    if (!isAppointedAgent && !isAppointer) {
      throw new WorkspaceError(
        "forbidden",
        "Only the appointed agent or the person who appointed it may speak for it.",
      );
    }

    const place = await agents.get(context.workspace, input.call, delegation.id);
    if (!place) throw new WorkspaceError("not_found", "This agent is not in the call.");
    if (place.held)
      throw new WorkspaceError("conflict", "A host took over from the agent, so it is held and cannot speak.");
    // An attending agent speaks ONLY when explicitly given the floor (AGH-025), and strictly ONLY its person's
    // prepared update verbatim or the fixed pass-on response for a question (AGH-192, HAT-66).
    let attendeeSpeechKind: "update" | "pass_on" | undefined;
    if (delegation.role === "attendee") {
      const activeFloor = await agents.floor?.(context.workspace, input.call);
      if (!activeFloor || activeFloor.delegation !== delegation.id) {
        throw new WorkspaceError(
          "forbidden",
          "Only the hosting agent speaks on its own; an attending agent may speak only when given the floor (AGH-025).",
        );
      }
      if (input.answer) {
        throw new WorkspaceError(
          "forbidden",
          "An attending agent cannot publish answers to the call's Sources panel (AGH-192).",
        );
      }
      const plan = await options.attendeeUpdate?.(context.workspace, input.call, delegation.appointedBy);
      // Enforce strict verbatim prepared-update or safe pass-on invariant whenever the attending agent itself speaks,
      // OR whenever a prepared update is configured for this attending session (AGH-192, HAT-66).
      if (isAppointedAgent || plan?.update !== undefined || input.passOn) {
        const verdict = isAttendeeSpeechAllowed(input.text, {
          preparedUpdate: plan?.update,
          personName: plan?.personName ?? place.participant.agent?.forName ?? context.actor.name,
          language: input.language,
          passOn: input.passOn,
        });
        if (!verdict.allowed) {
          throw new WorkspaceError(
            "forbidden",
            "An attending agent may only read aloud its person's prepared update verbatim or state that it will pass a question on (AGH-192).",
          );
        }
        attendeeSpeechKind = verdict.kind;
      }
    }

    // Include every citation's backing resource and sourceResource (deduplicated) in the AX2 check so nothing unreadable
    // can be spoken or cited (AGH-010, AGH-011).
    const seenSources = new Set<string>();
    const allSources: ResourceRef[] = [];
    const addSource = (ref: ResourceRef | undefined) => {
      if (!ref) return;
      const key = `${ref.workspace}:${ref.type}:${ref.id}`;
      if (seenSources.has(key)) return;
      seenSources.add(key);
      allSources.push(ref);
    };
    for (const ref of input.sources ?? []) addSource(ref);
    for (const c of input.answer?.citations ?? []) {
      addSource(c.resource);
      addSource(c.sourceResource);
    }

    const callRef: ResourceRef = { workspace: context.workspace, type: CALL_RESOURCE, id: input.call };
    const checkAudience = async () => {
      const audiences = options.audiences();
      if (allSources.length) {
        if (!audiences)
          throw new WorkspaceError(
            "forbidden",
            "The audience service is unavailable, so sources cannot be checked for everyone in the call.",
          );
        const check = await readableNow(audiences, callRef, allSources);
        if (!check.all)
          throw new WorkspaceError("forbidden", "Not everyone present in this call may read all named sources.");
      } else if (input.audience !== undefined && audiences) {
        const currentAudience = await audiences.of(callRef);
        if (!currentAudience) throw new WorkspaceError("forbidden", "The call has no active audience.");
      }
    };
    const authorize = async () => {
      if (delegation.role === "attendee") {
        const [inForceAll, activeFloor, livePlace] = await Promise.all([
          options.delegations?.()?.inForce(context.workspace, { type: CALL_RESOURCE, id: input.call }) ??
            Promise.resolve([]),
          agents.floor?.(context.workspace, input.call),
          agents.get(context.workspace, input.call, delegation.id),
          checkAudience(),
        ]);
        if (!inForceAll.some((d) => d.id === delegation.id)) {
          throw new WorkspaceError("forbidden", "The attending agent's appointment has ended.");
        }
        if (!activeFloor || activeFloor.delegation !== delegation.id) {
          throw new WorkspaceError("forbidden", "This attending agent no longer holds the speaking floor (AGH-025).");
        }
        if (!livePlace) throw new WorkspaceError("not_found", "This agent is no longer in the call.");
        if (livePlace.held)
          throw new WorkspaceError("conflict", "A host took over from the agent, so it is held and cannot speak.");
      } else {
        const [still, livePlace] = await Promise.all([
          options.inForce(context.workspace, input.call),
          agents.get(context.workspace, input.call, delegation.id),
          checkAudience(),
        ]);
        if (!still || still.delegation.id !== delegation.id) {
          throw new WorkspaceError("forbidden", "The agent's appointment has ended.");
        }
        if (!livePlace) throw new WorkspaceError("not_found", "This agent is no longer in the call.");
        if (livePlace.held)
          throw new WorkspaceError("conflict", "A host took over from the agent, so it is held and cannot speak.");
      }
    };

    // Check audience before spending model quota or sending bytes outside (AGH-011); standing & hold were just verified above
    // and `authorize` re-checks all three in parallel right before `models.speakStream` dispatches to the provider.
    await checkAudience();

    const synthesize = models.speakStream?.bind(models);
    if (!synthesize) {
      throw new WorkspaceError(
        "unsupported",
        "This workspace's speech model service does not support streaming speech synthesis.",
      );
    }
    const voice = row?.settings.voice;
    const language =
      input.language ?? row?.settings.language ?? meeting?.languages?.caption ?? meeting?.languages?.transcription;
    const utteranceId = randomUUID();
    const disclosurePort = options.disclosure?.();
    const disclosurePolicy = await disclosurePort?.effectivePolicy(context.workspace).catch(() => undefined);
    const interactionEnabled = disclosurePolicy?.interactionEnabled ?? true;
    const announceKey = `${context.workspace}:${input.call}:${delegation.id}`;
    // AGH-121 applies to hosting turns even when optional interaction labels are off.
    const hosting = isAppointedAgent && delegation.role === "host";
    const prefix = hosting ? spokenPrefixOf(context) : undefined;
    const first = !prefix && (hosting || interactionEnabled) && !announced.has(announceKey);
    const localization = messageLocalization(language, context.localization);
    const announcement = hosting
      ? (await texts({ localization }))("meet.speech.introduction", {
          name: delegation.agent.name,
          owner: place.participant.agent?.forName ?? context.actor.name,
        })
      : formatMeetingAnnouncement(place.participant.user.name, localization.uiLocale);
    const shouldAnnounce = first && !input.text.trimStart().startsWith(announcement);
    const live = liveQuestionOf(context);
    if (live && (!hosting || first || prefix || input.sources?.length || !input.answer)) {
      throw new WorkspaceError("unavailable", LIVE_VOICE_FALLBACK);
    }
    const pcm = live?.read();
    if (live && !pcm) throw new WorkspaceError("forbidden", "Live hearing has ended.");
    let spokenText = shouldAnnounce ? `${announcement} ${input.text}` : input.text;

    const playback = new AbortController();
    const cancelAudio = () => playback.abort();
    // Once it is known that the question needs more than was heard, the voice is not waited for.
    let beyond = false;
    void live?.beyond?.then(
      (needs) => {
        beyond = needs;
        if (needs) cancelAudio();
      },
      () => undefined,
    );
    const synthStart = performance.now();
    const speech: SpeakStreamInput = {
      use: live ? LIVE_VOICE_USE : MEET_AGENT_SPEECH_USE,
      ...(pcm ? { liveQuestion: pcm, ...(live?.heard ? { liveHeard: live.heard } : {}) } : {}),
      text: spokenText,
      ...(voice ? { voice } : {}),
      ...(language ? { language } : {}),
      formats: ["opus", "pcm"],
      priority: prepareOnly ? "batch" : "interactive",
      signal: signal ? AbortSignal.any([signal, playback.signal]) : playback.signal,
      authorize: async () => {
        await authorize();
        if (live && !live.read()) throw new WorkspaceError("forbidden", "Live hearing has ended.");
      },
    };
    const cached = greetings.get(announceKey);
    let prepared: SpokenStream | undefined;
    const draft = speechDraftOf(context);
    if (draft && !draft.aborted && hosting && !first && !prefix && !live && !input.sources?.length) {
      const profile = await models.speechProfile?.(speech.use, context);
      const key = JSON.stringify([announceKey, profile, spokenText, language, voice]);
      if (prepareOnly && profile && !draft.aborted) {
        const stop = new AbortController();
        const timer = setTimeout(() => stop.abort(), CALL_AGENT_BOUNDS.captionFinalMs);
        const clip = (async () => {
          const stream = await synthesize({ ...speech, signal: AbortSignal.any([draft, stop.signal]) }, context);
          // Consume the provider immediately so a discarded turn never holds a model slot.
          let resolveClip!: (clip?: SpokenStream) => void;
          const ready = new Promise<SpokenStream | undefined>((resolve) => {
            resolveClip = resolve;
          });
          const buffered = bufferGreeting(stream, () => resolveClip(buffered));
          void buffered.done.then(
            () => resolveClip(),
            () => {
              drafts.delete(draft);
              resolveClip();
            },
          );
          return ready;
        })()
          .catch(() => undefined)
          .finally(() => clearTimeout(timer));
        drafts.set(draft, { key, clip });
        draft.addEventListener(
          "abort",
          () => {
            drafts.delete(draft);
            stop.abort();
          },
          { once: true },
        );
      } else if (!prepareOnly && profile) {
        const entry = drafts.get(draft);
        drafts.delete(draft);
        if (entry?.key === key) {
          const clip = await entry.clip;
          if (clip && !draft.aborted) prepared = clip;
        }
      }
    }
    if (draft && prepareOnly) return { utterance: utteranceId };
    if (
      !prepared &&
      (prepareOnly || cached) &&
      hosting &&
      !prefix &&
      !live &&
      !input.answer &&
      !input.sources?.length
    ) {
      const key = JSON.stringify([spokenText, language, voice]);
      if (prepareOnly && signal) {
        const profile = await models.speechProfile?.(speech.use, context);
        if (profile && !signal.aborted)
          await prepareGreeting(announceKey, key, profile, signal, (attempt) =>
            synthesize({ ...speech, signal: attempt }, context),
          );
      } else if (cached?.key === key && cached.profile === (await models.speechProfile?.(speech.use, context))) {
        const clip = await cached.clip;
        if (clip && cached === greetings.get(announceKey)) {
          await authorize();
          prepared = clip;
        }
      }
    }
    if (prepareOnly) return { utterance: utteranceId };
    signal?.throwIfAborted();
    const render = async () => {
      // Only a single stable synthesis profile can be restarted without changing voices.
      if (hosting && !live && !prefix && (await models.speechProfile?.(speech.use, context)))
        return startReply(speech.signal!, (attempt) => synthesize({ ...speech, signal: attempt }, context));
      return synthesize(speech, context);
    };
    const synth =
      prepared ??
      (await render().catch((error) => {
        if (
          live &&
          (beyond ||
            (error instanceof WorkspaceError && ["unavailable", "not_enabled", "not_configured"].includes(error.code)))
        ) {
          throw new WorkspaceError("unavailable", LIVE_VOICE_FALLBACK);
        }
        throw error;
      }));
    const synthMs = Math.max(0, performance.now() - synthStart);

    // With one synthesis ahead, allow the HTTP body to apply backpressure.
    // Never speak out of order or across a hold, interruption or lost appointment.
    try {
      if (await live?.beyond) throw new WorkspaceError("unavailable", LIVE_VOICE_FALLBACK);
      if (prefix && !(await prefix.completed))
        throw new WorkspaceError("conflict", "The preceding phrase was interrupted.");
      // Membership or source access can change while the first sample or preceding phrase is pending.
      if (hosting) await authorize();
      signal?.throwIfAborted();
    } catch (error) {
      cancelAudio();
      throw error;
    }
    const format = synth.format === "opus" ? "opus" : "pcm16";
    const spoken = await agents
      .say(context.workspace, input.call, delegation.id, {
        id: utteranceId,
        format,
        ...(synth.sampleRate !== undefined ? { sampleRate: synth.sampleRate } : {}),
        audio: synth.audio,
        cancelAudio,
        interrupt: input.interrupt,
        ...(live ? { transcript: synth.transcript } : { text: spokenText }),
        ...(language ? { language } : {}),
        synthMs,
      })
      .finally(cancelAudio);
    if (live) spokenText = synth.transcript?.() ?? "";
    // A cancelled utterance that played no audio cannot count as a disclosure.
    const disclosed = first && spoken.playedMs > 0;
    if (disclosed) {
      if (announced.size > 10_000) announced.clear();
      announced.add(announceKey);
    }
    if (disclosed && interactionEnabled) {
      await disclosurePort
        ?.recordDisclosure({
          workspace: context.workspace,
          resourceType: "rtc.call",
          resourceId: input.call,
          contentKind: "interaction",
          modelUse: MEET_AGENT_SPEECH_USE,
          sourceOrigin: "generated",
          explicitLabel: announcement,
        })
        .catch(() => undefined);
    }

    if (delegation.role === "attendee" && attendeeSpeechKind === "update" && options.onAttendeeSpoke) {
      await options
        .onAttendeeSpoke(context.workspace, input.call, delegation.appointedBy, input.text)
        .catch(() => undefined);
    }

    // Publish structured citations to the call's public Sources panel after speech is authorized and queued (MA6; AGH-151).
    let answerId: string | undefined;
    if (spokenText && input.answer && options.recordAnswer && !spoken.interrupted && !signal?.aborted) {
      const status = input.answer.status ?? "answered";
      const record: CallAnswerRecord = {
        id: randomUUID(),
        workspace: context.workspace,
        call: input.call,
        visibility: "public",
        channel: "voice",
        status,
        askedBy: input.answer.askedBy?.id ?? context.actor.id,
        askedByName: input.answer.askedBy?.name ?? context.actor.name,
        agentId: delegation.agent.id,
        agentName: place.participant.user.name,
        question: input.answer.question,
        answer: live ? spokenText : (prefix?.text ?? "") + input.text,
        citations: status === "answered" ? (input.answer.citations ?? []) : [],
        ...(input.answer.offeredOpenQuestion ? { offeredOpenQuestion: true } : {}),
        utteranceId,
        at: now(),
      };
      await options.recordAnswer(context, record);
      answerId = record.id;
    }

    return {
      utterance: utteranceId,
      ...(answerId ? { answerId } : {}),
      playedMs: spoken.playedMs,
      ...(disclosed && shouldAnnounce ? { announced: true } : {}),
      spokenText,
      ...(spoken.interrupted ? { interrupted: spoken.interrupted } : {}),
    };
  }

  const say: Capability<
    SayCapabilityInput,
    {
      utterance: string;
      answerId?: string;
      playedMs?: number;
      announced?: boolean;
      spokenText?: string;
      interrupted?: "voice" | "held" | "stopped" | "replaced";
    }
  > = {
    definition: callAgentCapabilities.say,
    availability,
    run: (input, context, signal) => executeSay(context, input, signal),
  };

  return {
    capabilities: [say as unknown as Capability],
    forgetCall,
    async prepare(context, input, lifetime) {
      await executeSay(context, input, lifetime, true);
    },
  };
}
