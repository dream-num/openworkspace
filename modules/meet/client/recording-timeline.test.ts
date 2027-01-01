import assert from "node:assert/strict";
import { test } from "node:test";
import type { RecordingObject, RecordingTrack, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import {
  currentPassages,
  recordedSpeaker,
  hasReplayPicture,
  meetingReplay,
  meetingTime,
  microphoneNumbers,
  passageTarget,
  recordingTimeLabel,
  replayClocks,
  replayPeople,
  voiceKey,
} from "./recording-timeline.ts";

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

test("a legacy citation may cross a verified boundary on its own microphone but never a cut", () => {
  const tracks = [
    track("a", "microphone", [part(0, 0, 5000), part(1, 5000, 10000)]),
    track("b", "microphone", [part(0, 0, 4900), part(1, 5100, 10200)]),
  ];
  const replay = meetingReplay({
    tracks,
    objects: tracks.map((mic) => object(mic.id, mic.object!, 10000)),
    timeline: { startedAt: 0, durationMs: 10200, gaps: [] },
  });
  assert.deepEqual(passageTarget(replay.clocks, passage("a", 4750, 5250)), { object: "meeting", seconds: 4.75 });
  assert.equal(passageTarget(replay.clocks, passage("b", 4750, 5250)), undefined);
});

test("retained cuts remain audible but cannot support citations even alongside another microphone", () => {
  const mic = track(
    "voice",
    "microphone",
    [{ ...part(0, 0, 5000, "cut.ogg"), state: "interrupted" }, part(1, 6000, 11000, "next.ogg")],
    [{ startMs: 0, endMs: 6000 }],
  );
  const other = track("other", "microphone", [part(0, 0, 11000)]);
  for (const joined of [false, true]) {
    const objects = [
      object("voice", "cut.ogg", 5000),
      object("voice", "next.ogg", 5000),
      object("other", "other.joined", 11000),
    ];
    if (joined) objects.push(object("voice", "voice.joined", 10000));
    const replay = meetingReplay({
      tracks: [mic, other],
      objects,
      timeline: { startedAt: 0, durationMs: 11000, gaps: [] },
    });
    assert.equal(replay.parts?.[0].name, joined ? "voice.joined" : "cut.ogg");
    assert.deepEqual(replay.parts?.[0].spans[0], { startMs: 0, endMs: 5000, fileStart: 0 });
    assert.equal(passageTarget(replay.clocks, passage("voice", 200, 500)), undefined);
    assert.equal(passageTarget(replay.clocks, passage("voice", 6200, 6400))?.seconds, 6.2);
    assert.deepEqual(currentPassages(replay.clocks.get("meeting"), 0.3, [passage("voice", 200, 500)]), []);
  }
});

test("a truncated joined file cannot hide a short late utterance", () => {
  const mic = track("voice", "microphone", [part(0, 1000, 1120, "first"), part(1, 2400000, 2400120, "last")]);
  const replay = meetingReplay({
    tracks: [mic],
    objects: ["first", "last", "voice.joined"].map((name) => object("voice", name, 120)),
    timeline: { startedAt: 0, durationMs: 2400120, gaps: [] },
  });
  assert.deepEqual(
    replay.parts?.map((item) => item.name),
    ["first", "last"],
  );
  assert.equal(passageTarget(replay.clocks, passage("voice", 2400010, 2400080, 1))?.seconds, 2400.01);
});

test("microphones keep their number across overlapping speech and a restarted track", () => {
  const first = passage("a", 1000, 3000);
  const second = passage("b", 1500, 4000);
  const restarted = passage("c", 5000, 6000);
  first.speaker.endpointId = restarted.speaker.endpointId = "room";
  const another = passage("c", 6500, 7000);
  another.speaker = { endpointId: "room", label: "other" };
  const inputs = [first, second, restarted, another];
  const numbers = microphoneNumbers(inputs);
  assert.deepEqual(
    inputs.map((s) => numbers.get(voiceKey(s))),
    [1, 2, 1, 3],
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

test("a single meeting clock covers late arrivals and a cut, and does not play a joined microphone twice", () => {
  const mic = track("a", "microphone", [part(0, 1000, 3000, "a.ogg")]);
  const cam = track("b", "camera", [part(0, 2000, 4000), part(1, 4800, 6000)]);
  const objects = [object("a", "a.joined", 2000), object("a", "a.ogg", 2000), object("b", "b.joined", 3200)];
  const view = { tracks: [mic, cam], objects, timeline: { startedAt: 0, durationMs: 6100, gaps: [] } };
  const replay = meetingReplay(view);
  assert.deepEqual(
    replay.parts?.map((part) => part.name),
    ["a.joined", "b.joined"],
  );
  assert.equal(meetingTime(replay.clocks.get("meeting"), 4.6), undefined);
  assert.deepEqual(passageTarget(replay.clocks, passage("a", 1600, 1950)), { object: "meeting", seconds: 1.6 });
  const mix = { ...object("a", "meeting.webm", 6100), track: undefined, mediaType: "video/webm" };
  const saved = meetingReplay({
    ...view,
    objects: [...objects, mix],
    timeline: { ...view.timeline, gaps: [{ startMs: 6000, endMs: 6100 }] },
  });
  assert.equal(saved.file?.name, mix.name);
  assert.equal(saved.clocks.size, 1);
  assert.deepEqual(passageTarget(saved.clocks, passage("a", 5300, 6016)), { object: mix.name, seconds: 5.3 });
  assert.equal(passageTarget(saved.clocks, passage("a", 6000, 6016)), undefined);
});

test("voice-only replay groups microphones and follows simultaneous passages, corrections and departures", () => {
  const first = track("Ada", "microphone", [part(0, 170, 5000)]);
  const other = track("Bob", "microphone", [part(0, 310, 8500)]);
  const next = track("Grace", "microphone", [part(0, 6200, 8500)]);
  const inputs = [first, other, next, { ...first, id: "phone" }, track("audio", "screen-audio", [part(0, 0, 9000)])];
  const sentence = passage("phone", 2000, 4000);
  const reply = passage("Bob", 3000, 5000);
  const people = (ms: number) => replayPeople(inputs, ms, [sentence, reply]).map((p) => [p.name, p.active]);
  assert.deepEqual(people(0), [
    ["Ada", false],
    ["Bob", false],
  ]);
  assert.deepEqual(people(3100), [
    ["Ada", true],
    ["Bob", true],
  ]);
  sentence.speaker.confirmedUserId = "Bob";
  assert.deepEqual(people(2100), [
    ["Ada", false],
    ["Bob", true],
  ]);
  assert.deepEqual(people(6250), [
    ["Bob", false],
    ["Grace", false],
  ]);
});

test("only known visual gaps in a mixed movie are available for portraits", () => {
  const camera = track("camera", "camera", [part(0, 200, 1800), part(1, 5000, 6500)]);
  const slide = track("share", "screen", [part(0, 1200, 4000)]);
  assert.equal(hasReplayPicture([camera, slide], 250), true);
  assert.equal(hasReplayPicture([camera, slide], 2300), true);
  assert.equal(hasReplayPicture([camera, slide], 4000), false);
  assert.equal(hasReplayPicture([camera, slide], 5000), true);
  assert.equal(hasReplayPicture([track("old", "screen", [])], 4900), true);
});

test("replay times follow the player clock across the first hour", () => {
  assert.equal(recordingTimeLabel("en", 1.5), "0:01");
  assert.equal(recordingTimeLabel("en", 3599.999), "59:59");
  assert.equal(recordingTimeLabel("en", 3600), "1:00:00");
  assert.equal(recordingTimeLabel("en", 7182.57), "1:59:42");
});

test("a room label, visitor or mismatched endpoint cannot become a directory card", () => {
  const mic = track("bob", "microphone", [part(0, 0, 5000)]);
  const line = passage("bob", 500, 1000);
  assert.deepEqual(recordedSpeaker(line, [mic]), mic.user);
  line.speaker.endpointId = "wrong";
  assert.equal(recordedSpeaker(line, [mic]), undefined);
  line.speaker = { label: "Bob" };
  assert.equal(recordedSpeaker(line, [mic]), undefined);
  line.speaker.confirmedUserId = "grace";
  assert.equal(recordedSpeaker(line, [mic])?.id, "grace");
  line.speaker = {};
  mic.user.id = "meet-visitor:123";
  assert.equal(recordedSpeaker(line, [mic]), undefined);
});
