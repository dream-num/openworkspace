import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import { withAppointment } from "@open-workspace/server-core/agent-delegations";
import type { AiDisclosurePort } from "@open-workspace/server-core/ai-disclosure";
import { withSpeechDraft } from "@open-workspace/server-core/call-agents";
import type { CallAgents } from "@open-workspace/server-core/call-agents";
import type { ModelService } from "@open-workspace/server-core/models";
import { speechCapabilities } from "./speech.ts";

/*
 * BP65 Scenario 2: Meeting voice agent self-announces as an AI assistant on its first spoken turn in a call,
 * omits the repeated prefix on subsequent turns in the same call, resets cleanly via `forgetCall` when the
 * call ends, and records a privacy-safe disclosure entry (zero userId).
 */

test("BP65 Scenario 2: Meet voice agent self-announces as AI on first speech only and resets on call end", async () => {
  const spokenInputs: string[] = [];
  const recordedDisclosures: unknown[] = [];

  const delegation = {
    id: "del-1",
    workspace: "default",
    place: { type: "rtc.call", id: "call-1" },
    appointedBy: "ada",
    agent: { id: "agent-ada", name: "Ada's Assistant" },
    role: "host" as const,
    status: "active" as const,
    createdAt: 1,
    updatedAt: 1,
  };

  let playedMs = 1200;
  let pendingSignal: AbortSignal | undefined;
  const agents = {
    async get() {
      return {
        delegation: delegation.id,
        held: false,
        participant: { id: "p-agent", user: { id: "agent-ada", name: "Ada's Assistant" } },
      };
    },
    async say(_w: string, _c: string, _d: string, utterance: { cancelAudio?(): void }) {
      if (!playedMs) {
        assert.equal(pendingSignal?.aborted, false);
        utterance.cancelAudio?.();
        assert.equal(pendingSignal?.aborted, true);
      }
      return { playedMs };
    },
  } as unknown as CallAgents;

  const models = {
    async available() {
      return { state: "ready" as const };
    },
    async speakStream(input: { text: string; signal: AbortSignal }) {
      pendingSignal = input.signal;
      spokenInputs.push(input.text);
      return {
        chunks: (async function* () {
          yield new Uint8Array([1, 2, 3]);
        })(),
        mediaType: "audio/mpeg",
      };
    },
  } as unknown as ModelService;

  const disclosure = {
    async effectivePolicy() {
      return {
        workspace: "default",
        explicitEnabled: true,
        implicitEnabled: true,
        interactionEnabled: true,
        styles: {
          media: { style: "corner", placement: "bottom-right" },
          audio: { style: "spoken_prefix", placement: "inline" },
          text: { style: "inline_chip", placement: "inline" },
          published: { style: "banner", placement: "top-banner" },
          interaction: { style: "badge", placement: "inline" },
        },
        updatedAt: 1,
        jurisdiction: {
          regime: "CN",
          regionId: "cn-east",
          label: "China",
          citation: "GB 45438-2025",
          explicitMandatory: true,
          implicitMandatory: true,
          interactionMandatory: true,
          publishedTextAndMediaExplicitMandatory: true,
          serviceProviderCodeRequired: true,
          mandatoryStandards: ["c2pa", "gb45438"],
        },
        locks: {
          explicitLocked: true,
          implicitLocked: true,
          interactionLocked: true,
          publishedExplicitLocked: true,
          serviceProviderCodeRequired: true,
        },
      };
    },
    async recordDisclosure(entry: unknown) {
      recordedDisclosures.push(entry);
      return entry as never;
    },
  } as unknown as AiDisclosurePort;

  const { capabilities, forgetCall } = speechCapabilities({
    agents: () => agents,
    models: () => models,
    audiences: () => undefined,
    disclosure: () => disclosure,
    async inForce() {
      return {
        row: {
          workspace: "default",
          call: "call-1",
          delegation: "del-1",
          settings: { voice: "alloy", language: "en-US" },
        } as never,
        delegation: delegation as never,
        meeting: undefined,
      };
    },
  });

  const say = capabilities[0];
  const ctx: ExecutionContext = {
    workspace: "default",
    actor: { id: "ada", name: "Ada", kind: "person" },
    scopes: ["read", "write"],
    channel: "page",
    requestId: "req-1",
  };

  // First speech turn: MUST prepend AI self-announcement!
  const first = (await say.run({ call: "call-1", text: "Here is today's agenda." }, ctx)) as {
    announced?: boolean;
    spokenText?: string;
  };
  assert.equal(first.announced, true);
  assert.match(first.spokenText ?? "", /AI assistant/i);
  assert.match(first.spokenText ?? "", /Here is today's agenda\./);
  assert.equal(spokenInputs[0], first.spokenText);
  assert.equal(recordedDisclosures.length, 1);

  // Second speech turn in same call: MUST NOT repeat the announcement!
  const second = (await say.run({ call: "call-1", text: "Next item is Q4 budget." }, ctx)) as {
    announced?: boolean;
    spokenText?: string;
  };
  assert.equal(second.announced, undefined);
  assert.equal(second.spokenText, "Next item is Q4 budget.");
  assert.equal(spokenInputs[1], "Next item is Q4 budget.");

  // After call ends (`forgetCall`), a new turn announces again — even when the utterance discusses "AI assistant" in passing!
  forgetCall("default", "call-1");
  const third = (await say.run({ call: "call-1", text: "Let's discuss our AI assistant roadmap for Q3." }, ctx)) as {
    announced?: boolean;
    spokenText?: string;
  };
  assert.equal(third.announced, true);
  assert.match(third.spokenText ?? "", /^Hello, I am Ada's Assistant, an AI assistant in this meeting\./);
  assert.match(third.spokenText ?? "", /AI assistant roadmap for Q3/);

  // Explicit self-introduction prefix at the start of turn 1 does not double-announce.
  forgetCall("default", "call-1");
  const fourth = (await say.run(
    { call: "call-1", text: "Hello, I am Ada's Assistant, an AI assistant in this meeting. Ready to begin." },
    ctx,
  )) as {
    announced?: boolean;
    spokenText?: string;
  };
  assert.equal(fourth.announced, undefined);
  await say.run({ call: "call-1", text: "Let's begin." }, ctx);
  assert.equal(spokenInputs[4], "Let's begin.");
  assert.equal(recordedDisclosures.length, 3);

  const host = withAppointment(
    {
      ...ctx,
      actor: { ...ctx.actor, agent: { id: delegation.agent.id, name: "Mochi", onItsOwn: true } },
    },
    { id: delegation.id },
  );
  delegation.agent.name = "Mochi";
  forgetCall("default", "call-1");
  playedMs = 0;
  await say.run({ call: "call-1", text: "Interrupted." }, host);
  assert.equal(recordedDisclosures.length, 3);
  playedMs = 1200;
  for (const [language, label] of [
    ["en", "I'm Mochi, Ada's AI assistant."],
    ["ja", "私はAdaのAIアシスタント、Mochiです。"],
    ["fr-CA", "Je suis Mochi, l’assistant IA qui accompagne Ada."],
    ["zh-HK", "我是Ada的 AI 助理Mochi。"],
    ["zh-CN", "\u6211\u662fAda\u7684 AI \u52a9\u624bMochi\u3002"],
  ]) {
    await say.run({ call: "call-1", language, text: "5" }, host);
    await say.run({ call: "call-1", language, text: "6" }, host);
    assert.deepEqual(spokenInputs.slice(-2), [`${label} 5`, "6"]);
    assert.equal((recordedDisclosures.at(-1) as { explicitLabel: string }).explicitLabel, label);
    forgetCall("default", "call-1");
  }
  assert.equal(fourth.spokenText, "Hello, I am Ada's Assistant, an AI assistant in this meeting. Ready to begin.");
});

test("a prepared greeting never speaks by itself and is checked again for each playback", async (t) => {
  const delegation = {
    id: "del-1",
    role: "host",
    appointedBy: "ada",
    agent: { id: "agent-ada", name: "Mochi" },
  };
  const host = withAppointment(
    {
      workspace: "default",
      actor: { id: "ada", name: "Ada", kind: "person", agent: { ...delegation.agent, onItsOwn: true } },
      scopes: ["read", "write"],
      channel: "page",
      requestId: "request",
    },
    delegation,
  );
  const rendered: string[] = [];
  const played: number[] = [];
  let held = false;
  let voice = "one";
  let profile = "current";
  let complete = true;
  let stall = false;
  let refuse = false;
  let released = false;
  let readable = true;
  let revoke = false;
  const speech = speechCapabilities({
    models: () =>
      ({
        speechProfile: async () => profile,
        async speakStream(input) {
          await input.authorize?.();
          const id = rendered.push(input.text);
          const stalled = stall;
          stall = false;
          return {
            format: "pcm",
            sampleRate: 24000,
            audio: (async function* () {
              if (stalled) {
                await new Promise<void>((resolve) =>
                  input.signal!.addEventListener("abort", () => resolve(), { once: true }),
                );
                input.signal!.throwIfAborted();
              }
              try {
                if (revoke) readable = false;
                yield Buffer.of(id, 0);
              } finally {
                if (refuse) released = true;
              }
              if (id === 1) {
                // The first sound must reach RTC before the provider has finished the introduction.
                await t.waitFor(() => assert.equal(played[0], 1));
                yield Buffer.of(9, 0);
              }
            })(),
            done: Promise.resolve({ characters: input.text.length, complete }),
          };
        },
      }) satisfies Pick<ModelService, "speakStream" | "speechProfile"> as unknown as ModelService,
    agents: () =>
      ({
        async get() {
          return { held, state: "listening", participant: { user: delegation.agent } as never };
        },
        async say(_workspace, _call, _delegation, utterance) {
          if (refuse) throw new Error("Playback refused");
          for await (const chunk of utterance.audio) {
            played.push(chunk[0]);
            chunk[0] = 0;
          }
          return { utterance: utterance.id, playedMs: 100 };
        },
      }) satisfies Pick<CallAgents, "get" | "say"> as unknown as CallAgents,
    audiences: () =>
      ({
        of: async () => ({ revision: "room" }),
        readable: async () => [{ readable }],
      }) as never,
    async inForce() {
      return { delegation: delegation as never, row: { settings: { voice } } as never, meeting: undefined };
    },
  });
  const input = { call: "call", language: "en", text: "How can I help?" };
  const say = () => speech.capabilities[0].run(input, host);
  const preparation = speech.prepare(host, input, t.signal);
  await t.waitFor(() => assert.equal(rendered.length, 1));
  assert.deepEqual(played, []);
  assert.match(rendered[0], /AI assistant/);
  await say();
  await preparation;
  assert.deepEqual(played, [1, 9]);
  await speech.prepare(host, input, t.signal);
  assert.equal(rendered[1], input.text);
  await say();
  await say();
  held = true;
  await assert.rejects(async () => say(), /held/);
  held = false;
  assert.deepEqual(played, [1, 9, 2, 2]);
  voice = "two";
  await say();
  voice = "one";
  profile = "changed";
  await say();
  assert.deepEqual(played, [1, 9, 2, 2, 3, 4]);
  complete = false;
  await speech.prepare(host, input, t.signal);
  complete = true;
  await say();
  assert.equal(played.at(-1), 6);
  await speech.prepare(host, input, t.signal);
  speech.forgetCall(host.workspace, input.call);
  await say();
  assert.equal(played.at(-1), 8);
  assert.match(rendered.at(-1)!, /AI assistant/);

  // No sample from the stalled attempt is replayed, even if speech never arrived after the headers.
  stall = true;
  await say();
  assert.deepEqual(played.slice(-2), [8, 10]);
  assert.equal(rendered[8], rendered[9]);
  refuse = true;
  await assert.rejects(async () => say(), /Playback refused/);
  await t.waitFor(() => assert.ok(released));
  assert.equal(rendered.length, 11);
  refuse = false;
  revoke = true;
  await assert.rejects(
    async () =>
      speech.capabilities[0].run(
        { ...input, sources: [{ workspace: "default", type: "drive.file", id: "plan" }] },
        host,
      ),
    /Not everyone present/,
  );
  assert.equal(readable, false);
  assert.equal(played.at(-1), 10);

  // No prepared answer can play without the confirming lifetime, even for identical text.
  revoke = false;
  const reply = { ...input, text: "Five." };
  const turn = withSpeechDraft(host, t.signal);
  const before = played.length;
  await speech.prepare(turn, reply, t.signal);
  await t.waitFor(() => assert.equal(rendered.at(-1), reply.text));
  const prepared = rendered.length;
  assert.equal(played.length, before);
  await speech.capabilities[0].run(reply, host);
  assert.equal(played.at(-1), prepared + 1);
  await speech.capabilities[0].run(reply, turn);
  assert.equal(played.at(-1), prepared);
  await speech.capabilities[0].run(reply, turn);
  assert.equal(played.at(-1), prepared + 2);
  await speech.prepare(turn, reply, t.signal);
  voice = "changed";
  await speech.capabilities[0].run(reply, turn);
  assert.equal(played.at(-1), prepared + 4);
});
