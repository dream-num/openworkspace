import assert from "node:assert/strict";
import { test } from "node:test";
import type { RemoteTrack } from "./session.ts";
import { speakerTracker } from "./speaker.ts";

function voice(participant: string, paused = false): RemoteTrack {
  return {
    producer: { id: participant, endpoint: participant, participant, source: "microphone", kind: "audio", paused },
    level: () => 0.12,
  };
}

test("speaker layout ignores muted and brief spikes, waits out pauses and keeps the last speaker in silence", () => {
  const leading = speakerTracker();
  const ada = voice("ada");
  const grace = voice("grace");
  assert.equal(leading(0, [ada]), undefined);
  assert.equal(leading(800, [voice("ada", true)]), undefined);
  assert.equal(leading(1000, [grace]), undefined);
  assert.equal(leading(1800, [grace, ada]), "grace");
  assert.equal(leading(2600, [ada]), "grace");
  assert.equal(leading(2800, [ada]), "ada");
  assert.equal(leading(5000, []), "ada");
});
