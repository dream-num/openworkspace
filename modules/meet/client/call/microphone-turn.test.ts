import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import type { AudioFrame } from "@open-workspace/client-core/voice/capture";
import { VOICE_AUDIO } from "@open-workspace/core/voice";
import { microphoneTurn } from "./microphone-turn.ts";
import { listenForWakeName } from "./wake-name.ts";

test("private listening reserves no idle speech slot and discards the pending turn when stopped", async () => {
  const track = { id: "meeting" } as MediaStreamTrack;
  const requests: RequestInit[] = [];
  const prompts: string[] = [];
  let frame!: (input: AudioFrame) => void;
  const stop = listenForWakeName({
    name: "Robin",
    id: () => String(requests.length),
    now: () => 0,
    phase() {},
    waiting() {},
    failed: assert.fail,
    capture(events) {
      return microphoneTurn(
        track,
        "Robin",
        30,
        events,
        async (_signal, deliver, _error, borrowed) => {
          assert.equal(borrowed, track);
          frame = deliver;
          return { cancel() {}, async finish() {} };
        },
        async (_url, init) => {
          requests.push(init!);
          return Response.json({ text: "Robin, read the agenda" });
        },
      );
    },
    async submit(_id, prompt) {
      prompts.push(prompt);
    },
  });
  const feed = (tenths: number, level: number) => {
    for (let i = 0; i < tenths; i++) frame({ pcm: Buffer.alloc(VOICE_AUDIO.bytesPerSecond / 10).buffer, level });
  };
  await Promise.resolve();
  feed(500, 0);
  assert.equal(requests.length, 0);
  feed(5, 0.1);
  feed(21, 0);
  await nextTurn();
  assert.equal((requests[0].body as Blob).size, 3 * VOICE_AUDIO.bytesPerSecond);
  assert.deepEqual(prompts, ["read the agenda"]);
  feed(500, 0);
  assert.equal(requests.length, 1);
  feed(5, 0.1);
  feed(21, 0);
  stop();
  assert.equal(requests[1].signal?.aborted, true);
  await nextTurn();
  assert.deepEqual(prompts, ["read the agenda"]);
});
