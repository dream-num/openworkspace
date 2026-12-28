import assert from "node:assert/strict";
import { test } from "node:test";
import type { RecordingObject, RecordingTrack, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { currentPassages, meetingTime, microphoneNumbers, passageTarget, replayClocks } from "./recording-timeline.ts";

const part = (index: number, startMs: number, endMs: number, object?: string): RecordingTrack["segments"][number] => ({
  index,
  startMs,
  endMs,
  state: "valid",
  object,
});
function track(
  id: string,
  source: RecordingTrack["source"],
  segments: RecordingTrack["segments"],
  gaps: RecordingTrack["gaps"] = [],
): RecordingTrack {
  return {
    id,
    sourceTrack: id,
    source,
    kind: source === "screen" || source === "camera" ? "video" : "audio",
    participant: id,
    user: { id, name: id },
    endpoint: id,
    mediaEpoch: 1,
    state: "ended",
    segments,
    gaps,
    object: id + ".joined",
  };
}
const object = (track: string, name: string, durationMs: number): RecordingObject => ({
  track,
  name,
  durationMs,
  size: 64,
  sha256: "digest",
  mediaType: "audio/ogg",
});
const passage = (sourceTrack: string, startMs: number, endMs: number, sourceSegment?: number): TranscriptSegment => ({
  sourceTrack,
  startMs,
  endMs,
  sourceSegment,
  segmentId: sourceTrack + startMs,
  speaker: {},
  text: "",
  language: "en",
});

test("microphones keep their number across overlapping speech and a restarted track", () => {
  const first = passage("a", 1000, 3000);
  const second = passage("b", 1500, 4000);
  const restarted = passage("c", 5000, 6000);
  first.speaker.endpointId = restarted.speaker.endpointId = "room";
  const numbers = microphoneNumbers([first, second, restarted]);
  assert.deepEqual(
    [...numbers],
    [
      ["room", 1],
      ["b", 2],
    ],
  );
});

test("joined video and retained microphone parts use their own offsets and preserve cuts in both directions", () => {
  const mic = track("mic", "microphone", [part(0, 2000, 3000, "m0"), part(1, 12000, 13000, "m1")]);
  const video = track(
    "screen",
    "screen",
    [part(0, 1000, 3000), part(1, 11000, 14000)],
    [{ startMs: 13200, endMs: 13400 }],
  );
  const clocks = replayClocks({
    tracks: [mic, video],
    objects: [
      object("mic", "m0", 1000),
      object("mic", "m1", 1000),
      object("mic", "mic.joined", 2000),
      object("screen", "screen.joined", 5000),
    ],
    timeline: { startedAt: 0, gaps: [] },
  });
  const cue = passage("mic", 12200, 12800, 1);
  assert.equal(meetingTime(clocks.get("screen.joined"), 2), 11000);
  assert.deepEqual(passageTarget(clocks, cue, "screen.joined"), { object: "screen.joined", seconds: 3.2 });
  assert.deepEqual(passageTarget(clocks, cue), { object: "m1", seconds: 0.2 });
  assert.equal(meetingTime(clocks.get("m1"), 0.2), 12200);
  assert.equal(meetingTime(clocks.get("screen.joined"), 4.3), undefined);
  assert.equal(meetingTime(clocks.get("screen.joined"), 4.4), 13400);
  assert.equal(passageTarget(clocks, passage("mic", 2900, 11100), "screen.joined"), undefined);
  assert.equal(passageTarget(clocks, passage("mic", 13100, 13500), "screen.joined"), undefined);
  assert.equal(passageTarget(clocks, passage("mic", 12200, 12800, 0)), undefined);
});

test("simultaneous speakers stay distinct and a selected microphone excludes other voices, epochs and ended passages", () => {
  const a = track("a", "microphone", [part(0, 1000, 3000)]),
    b = track("b", "microphone", [part(0, 1000, 3000)]);
  const camera = track("c", "camera", [part(0, 1000, 3000)]);
  const clocks = replayClocks({
    tracks: [a, b, camera],
    objects: [a, b, camera].map((item) => object(item.id, item.object!, 2000)),
    timeline: { startedAt: 0, gaps: [] },
  });
  const cues = [passage("a", 1400, 1750), passage("b", 1550, 1900)];
  assert.deepEqual(currentPassages(clocks.get("c.joined"), 0.6, cues), cues);
  assert.deepEqual(currentPassages(clocks.get("a.joined"), 0.6, cues), [cues[0]]);
  assert.deepEqual(currentPassages(clocks.get("c.joined"), 0.75, cues), [cues[1]]);
  assert.deepEqual(currentPassages(clocks.get("c.joined"), 2, cues), []);
});

test("an overlapping or inconsistent joined clock does not invent a location, and the named original remains usable", () => {
  const mic = track("m", "microphone", [part(0, 500, 1700, "first"), part(1, 1650, 2700, "second")]);
  const clocks = replayClocks({
    tracks: [mic],
    objects: [object("m", "m.joined", 2250), object("m", "second", 1050)],
    timeline: { startedAt: 0, gaps: [] },
  });
  assert.equal(meetingTime(clocks.get("m.joined"), 1.2), undefined);
  assert.deepEqual(passageTarget(clocks, passage("m", 2000, 2100, 1)), { object: "second", seconds: 0.35 });
  const camera = track("c", "camera", [part(0, 500, 1500), part(1, 3000, 4000)]);
  const missing = replayClocks({
    tracks: [camera],
    objects: [object("c", "c.joined", 730)],
    timeline: { startedAt: 0, gaps: [] },
  });
  assert.deepEqual(missing.get("c.joined")?.spans, []);
});

for (const format of ["mp4", "webm"])
  test(`a selected ${format} mix follows every speaker at meeting time and respects gaps`, () => {
    const mic = track("a", "microphone", [part(0, 1000, 3000)]);
    const mix = { ...object("a", "meeting." + format, 5000), track: undefined, mediaType: "video/" + format };
    const clocks = replayClocks({
      tracks: [mic],
      objects: [mix, object("a", "a.joined", 2000)],
      timeline: { startedAt: 0, gaps: [{ startMs: 2000, endMs: 2200 }] },
    });
    const cues = [passage("a", 1400, 1750), passage("b", 1550, 1900)];
    assert.deepEqual(currentPassages(clocks.get(mix.name), 1.6, cues), cues);
    assert.deepEqual(passageTarget(clocks, cues[0], mix.name), { object: mix.name, seconds: 1.4 });
    assert.deepEqual(passageTarget(clocks, cues[0]), { object: "a.joined", seconds: 0.4 });
    assert.equal(meetingTime(clocks.get(mix.name), 2.1), undefined);
    assert.equal(meetingTime(clocks.get(mix.name), 2.5), 2500);
  });

test("citations use the only remaining replay at meeting time, respecting gaps and a late microphone", () => {
  const mic = track("a", "microphone", [part(0, 1000, 1500), part(1, 1500, 3000)]);
  const timeline = { startedAt: 0, gaps: [{ startMs: 2000, endMs: 2200 }] };
  const cue = passage("a", 1600, 1750, 1);
  for (const format of ["ogg", "mp4", "webm"]) {
    const mix = {
      ...object("a", "meeting." + format, 5000),
      track: undefined,
      mediaType: format === "ogg" ? "audio/ogg" : "video/" + format,
    };
    const clocks = replayClocks({ tracks: [mic], objects: [mix], timeline });
    assert.deepEqual(passageTarget(clocks, cue), { object: mix.name, seconds: 1.6 });
    assert.equal(passageTarget(clocks, passage("a", 1850, 2300)), undefined);
  }
  const clocks = replayClocks({ tracks: [mic], objects: [object("a", "a.joined", 2000)], timeline });
  assert.deepEqual(passageTarget(clocks, cue), { object: "a.joined", seconds: 0.6 });
});
