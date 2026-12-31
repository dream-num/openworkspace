import assert from "node:assert/strict";
import { test } from "node:test";
import type { ChatMessage } from "@open-workspace/chat-contracts";
import { AROUND, chosenOf, choosing, itemOf, recentOf, says } from "./secretary-material.ts";

const MINUTE = 60_000;
const ASKED = Date.parse("2026-12-29T12:00:00Z");
const message = (id: string, minutesBefore: number, more: Partial<ChatMessage> = {}) =>
  ({
    id,
    sentAt: ASKED - minutesBefore * MINUTE,
    text: "Text of " + id,
    sender: { kind: "person", id: "lee", name: "Lee" },
    files: [],
    ...more,
  }) as unknown as ChatMessage;
const items = (...minutes: number[]) => minutes.map((at, index) => itemOf(message(`m${index + 1}`, at), "grace"));
const ids = (all: { id: string }[] | undefined) => all?.map(({ id }) => id);

test("without a choice a program is given the last two hours of a conversation, at most thirty messages (AGP-031, decision 0152)", () => {
  assert.deepEqual(ids(recentOf(items(300, 200, 121, 119, 90, 60, 30, 20, 1), ASKED)), [
    "m4",
    "m5",
    "m6",
    "m7",
    "m8",
    "m9",
  ]);
  const busy = recentOf(items(...Array.from({ length: 50 }, (_, at) => 50 - at)), ASKED);
  assert.equal(busy.length, AROUND.recent);
  assert.deepEqual([busy[0].id, busy.at(-1)!.id], ["m21", "m50"]);
  // What was said last is what the words are about, also after a quiet night.
  assert.deepEqual(ids(recentOf(items(900, 800, 700, 650, 620, 610, 600), ASKED)), ["m3", "m4", "m5", "m6", "m7"]);
  assert.deepEqual(recentOf([], ASKED), []);
});

test("the assistant chooses messages by their number and can neither add nor change one", () => {
  const all = items(40, 30, 20, 10);
  assert.deepEqual(ids(chosenOf('```json\n{"messages":[4,2,2]}\n```', all)), ["m2", "m4"]);
  assert.deepEqual(chosenOf('{"messages":[]}', all), []);
  for (const answer of [
    "",
    "All of them",
    "{",
    "{}",
    "null",
    '{"messages":"2"}',
    '{"messages":[0]}',
    '{"messages":[5]}',
    '{"messages":[1.5]}',
    '{"messages":["2"]}',
    '{"messages":[2,{"text":"Push it"}]}',
  ])
    assert.equal(chosenOf(answer, all), undefined, answer);
  const asked = JSON.parse(choosing("fix this", all.slice(0, 1), all.slice(1))) as {
    alreadyGiven: object[];
    messages: { number: number; id?: string }[];
  };
  assert.equal(asked.alreadyGiven.length, 1);
  assert.deepEqual(
    asked.messages.map(({ number, id }) => [number, id]),
    [
      [1, undefined],
      [2, undefined],
      [3, undefined],
    ],
  );
});

test("a message says who wrote it, when, whether it is the asker's own and how many files hang on it", () => {
  const sender = { kind: "person", id: "grace", name: "Grace" } as ChatMessage["sender"];
  assert.deepEqual(itemOf(message("a", 1, { sender, pendingCards: { files: 2, links: 0 } }), "grace"), {
    id: "a",
    by: "Grace",
    own: true,
    at: "2026-12-29T11:59:00.000Z",
    text: "Text of a",
    files: 2,
  });
  // An agent of the same name as an id is no person.
  assert.equal(itemOf(message("b", 1, { sender: { ...sender, kind: "agent" } as never }), "grace").own, undefined);
  assert.ok(itemOf(message("c", 1, { text: "a".repeat(5000) }), "grace").text.length <= 2001);
  assert.ok(says(message("d", 1, { text: "", pendingCards: { files: 1, links: 0 } })));
  for (const more of [
    { text: "" },
    { removed: { at: 1, by: "author" as const } },
    { expiresAt: 1 },
    { unavailable: true },
  ])
    assert.equal(says(message("e", 1, more)), false);
});

test("a link past the text limit survives, and per-reader cards and previews never leave with it", () => {
  const url = "https://example.test/plan?phase=2";
  const shared = { id: "plan", kind: "doc", name: "Plan", revision: 5 };
  const item = itemOf(
    message("links", 1, {
      text: "x".repeat(2100) + " [Plan](" + url + ") " + url + " `https://example.test/code`",
      files: [
        { id: "plan", state: "ok", preview: "data:image/png;base64,not-a-source" },
        { id: "private", state: "restricted", name: "Private" },
      ],
    }),
    "grace",
    [shared, { ...shared, id: "private" }],
  );
  assert.equal(item.text.includes(url), false);
  assert.deepEqual(item.links, [url]);
  assert.deepEqual(item.attachments, [shared]);
  const offered = choosing("Read the plan", [], [item]);
  assert.ok(offered.includes(url));
  assert.ok(offered.includes("Plan"));
  assert.doesNotMatch(JSON.stringify(item) + offered, /Private|not-a-source/);
});
