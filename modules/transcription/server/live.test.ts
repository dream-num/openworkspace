import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import type { CallHearingSession } from "@open-workspace/server-core/call-agents";
import type { ModelService, StreamTranscribeInput, TranscribeInput } from "@open-workspace/server-core/models";
import { liveRecognition } from "./live.ts";

test("a delayed final preserves word order on its microphone without blocking other speakers", async (t) => {
  const shown: string[] = [];
  const errors: unknown[] = [];
  const models = {
    async hearing() {
      return { streams: true };
    },
    async streamTranscribe(input: StreamTranscribeInput) {
      async function* text() {
        let part = 0;
        for await (const frame of input.audio) part = frame[0];
        if (part === 1) await setImmediate();
        if (part === 2) yield { text: "when", final: false };
        yield { text: ["", "ninety minutes", "when does it end?", "another speaker"][part], final: true };
      }
      return { text: text(), done: Promise.resolve({ text: "" }) };
    },
  } as unknown as ModelService;
  await liveRecognition(models, (error) => errors.push(error)).run({
    workspace: "ws",
    call: { id: "call" } as CallHearingSession["call"],
    fence: 1,
    signal: t.signal,
    canHearPcm: true,
    async hearIn() {},
    async *heard() {
      for (const part of [1, 2, 3]) {
        const track = part === 3 ? { track: "b", participant: "bob" } : { track: "a", participant: "ada" };
        const payload = Buffer.alloc(640, part);
        yield { ...track, type: "audio", format: "pcm16", payload, timestamp: part * 20, voice: true };
        yield { ...track, type: "voice", speaking: false, at: part * 20 + 20 };
      }
    },
    async caption(caption) {
      shown.push(caption.text);
    },
    kept: () => undefined,
    timed() {},
  });
  assert.deepEqual(errors, []);
  assert.deepEqual(shown, ["when", "another speaker", "ninety minutes", "when does it end?"]);
});

test("a stalled final retries once after the microphone stops and cannot publish a late wake", async (t) => {
  let attempts = 0;
  const shown: string[] = [];
  const models = {
    async hearing() {
      return { streams: true };
    },
    async streamTranscribe(input: StreamTranscribeInput) {
      const attempt = ++attempts;
      async function* text() {
        let bytes = 0;
        for await (const frame of input.audio) bytes += frame.length;
        assert.equal(bytes, 640);
        if (attempt === 1) {
          yield { text: "Hey", final: false };
          await new Promise<void>((resolve) => {
            const timer = setTimeout(resolve, 1800);
            input.signal.addEventListener("abort", () => {
              clearTimeout(timer);
              resolve();
            });
          });
          // A provider can deliver a queued final even after cancellation.
          yield { text: "Old", final: true };
        } else {
          yield { text: "Hey Mochi", final: true };
        }
      }
      return { text: text(), done: Promise.resolve({ text: "Hey Mochi" }) };
    },
  } as unknown as ModelService;
  const errors: unknown[] = [];
  await liveRecognition(models, (error) => errors.push(error)).run({
    workspace: "ws",
    call: { id: "call" } as CallHearingSession["call"],
    fence: 1,
    signal: t.signal,
    canHearPcm: true,
    async hearIn() {},
    async *heard() {
      const track = { track: "mic", participant: "ada" };
      yield { ...track, type: "audio", format: "pcm16", payload: Buffer.alloc(640), timestamp: 0, voice: true };
      yield { ...track, type: "voice", speaking: false, at: 20 };
    },
    async caption(caption) {
      if (caption.final) shown.push(caption.text);
    },
    kept: () => undefined,
    timed() {},
  });
  assert.deepEqual(errors, []);
  assert.equal(attempts, 2);
  assert.deepEqual(shown, ["Hey Mochi"]);
});

test("only a single complete microphone turn under the same listening lease can accompany a caption", async (t) => {
  for (const scenario of ["single", "multi", "revoked", "whole", "noHost", "off", "retry", "late"] as const) {
    const lease = new AbortController();
    const seen: Array<[string, number]> = [];
    const models = {
      async hearing() {
        return { streams: scenario !== "whole" };
      },
      async supports() {
        return scenario !== "off";
      },
      async transcribe(input: TranscribeInput) {
        assert.ok("mediaType" in input.audio && input.audio.mediaType === "audio/L16");
        return { text: "Final" };
      },
      async streamTranscribe(input: StreamTranscribeInput) {
        async function* text() {
          for await (const _ of input.audio) yield { text: "Partial", final: false };
          if (scenario === "revoked") lease.abort();
          yield { text: "Final", final: true, segment: 0 };
          if (scenario === "retry") {
            yield { text: "Final", final: true, segment: 0 };
            yield { text: "Stale", final: false, segment: 0 };
          }
          if (scenario === "multi") yield { text: "Other", final: true, segment: 1 };
        }
        return { text: text(), done: Promise.resolve({ text: "Final" }) };
      },
    } as unknown as ModelService;
    const session: CallHearingSession = {
      workspace: "ws",
      call: { id: "call" } as CallHearingSession["call"],
      fence: 1,
      signal: t.signal,
      canHearPcm: true,
      liveVoice: () => (scenario === "noHost" ? undefined : lease.signal),
      async hearIn(format) {
        assert.equal(format, "pcm16");
      },
      async *heard() {
        const track = { track: "mic", participant: "bob" };
        yield { ...track, type: "audio", format: "pcm16", payload: Buffer.alloc(640), timestamp: 0, voice: true };
        yield { ...track, type: "voice", speaking: false, at: 20 };
      },
      async caption(caption, audio, uses) {
        if (audio) assert.equal(uses?.lease, lease.signal);
        seen.push([caption.text, audio?.length ?? 0]);
      },
      kept: () => ({
        call: "call",
        origin: { type: "meet.meeting", id: "m" },
        owner: "ada",
        delegation: "appointment",
        startedAt: scenario === "late" ? 101 : 100,
      }),
      timed() {},
    };
    const errors: unknown[] = [];
    const kept: string[] = [];
    await liveRecognition(
      models,
      (error) => errors.push(error),
      () => 100,
      {
        async append(_, __, segment) {
          kept.push(segment.text);
        },
      },
    ).run(session);
    assert.deepEqual(kept, scenario === "late" ? [] : scenario === "multi" ? ["Final", "Other"] : ["Final"], scenario);
    assert.deepEqual(errors, []);
    const expected: Array<[string, number]> = scenario === "whole" ? [] : [["Partial", 0]];
    expected.push(["Final", ["single", "whole", "late", "retry"].includes(scenario) ? 640 : 0]);
    if (scenario === "multi") expected.push(["Other", 0]);
    assert.deepEqual(seen, expected, scenario);
  }
});

test("what somebody said is read again once when the provider hangs up before it was told", async (t) => {
  let tries = 0;
  let heard = 0;
  const seen: string[] = [];
  const models = {
    async hearing() {
      return { streams: true };
    },
    async supports() {
      return true;
    },
    async streamTranscribe(input: StreamTranscribeInput) {
      const first = ++tries === 1;
      let failed: (error: Error) => void = () => undefined;
      const done = new Promise<{ text: string }>((resolve, reject) => {
        failed = reject;
        if (!first) resolve({ text: "All of it" });
      });
      done.catch(() => undefined);
      async function* text() {
        for await (const piece of input.audio) {
          heard += first ? 0 : piece.length;
          yield { text: "Partial", final: false };
          if (first) {
            const error = new Error("Live recognition ended before completing the turn");
            failed(error);
            throw error;
          }
        }
        yield { text: "All of it", final: true, segment: 0 };
      }
      return { text: text(), done };
    },
  } as unknown as ModelService;
  const session: CallHearingSession = {
    workspace: "ws",
    call: { id: "call" } as CallHearingSession["call"],
    fence: 1,
    signal: t.signal,
    canHearPcm: true,
    liveVoice: () => undefined,
    async hearIn() {},
    async *heard() {
      const track = { track: "mic", participant: "bob" };
      for (let at = 0; at < 3; at++)
        yield { ...track, type: "audio", format: "pcm16", payload: Buffer.alloc(640), timestamp: at * 20, voice: true };
      yield { ...track, type: "voice", speaking: false, at: 60 };
    },
    async caption(caption) {
      if (caption.final) seen.push(caption.text);
    },
    kept: () => undefined,
    timed() {},
  };
  await liveRecognition(models, () => undefined).run(session);
  assert.equal(tries, 2);
  assert.equal(heard, 3 * 640, "the second reading starts at the beginning");
  assert.deepEqual(seen, ["All of it"]);
});
