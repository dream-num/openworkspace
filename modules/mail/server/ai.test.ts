import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { MailMessage, MailThread } from "@open-workspace/mail-contracts";
import { createMailAi, formatThreadDigest, mergeBusy, repeatedThreadSentence } from "./ai.ts";

test("mergeBusy handles empty, zero-length, inverted, and overlapping intervals safely", () => {
  assert.deepEqual(mergeBusy([]), []);
  assert.deepEqual(mergeBusy([{ start: 1000, end: 1000 }]), []);
  assert.deepEqual(
    mergeBusy([
      { start: 2000, end: 1000 },
      { start: 500, end: 500 },
    ]),
    [],
  );
  assert.deepEqual(
    mergeBusy([
      { start: 300, end: 300 },
      { start: 200, end: 400 },
      { start: 100, end: 250 },
      { start: 500, end: 600 },
      { start: 600, end: 700 },
    ]),
    [
      { start: 100, end: 400 },
      { start: 500, end: 700 },
    ],
  );
});

test("mail digests fold adjacent copies without losing positions or changing recipients", () => {
  const first = { from: "a", to: ["b"], subject: "Sales", text: "Approved" };
  const messages = [first, first, { ...first, to: ["c"] }, first, { ...first, text: "Revised" }];
  const digest = formatThreadDigest({ messages } as unknown as MailThread);
  assert.match(digest, /\[#1-#2\] From: a \| To: b/);
  assert.match(digest, /\[#3\] From: a \| To: c/);
  assert.match(digest, /\[#4\] From: a \| To: b/);
  assert.match(digest, /\[#5\].*\nRevised/);
  assert.equal(digest.match(/Same excerpt as #1/g)?.length, 2);
});

test("verbatim summaries require a full thread of the same repeated body", () => {
  const sentence = "Sales and project progress. ";
  const first = { subject: "Review", text: sentence.repeat(12) };
  const read = (change: object) =>
    repeatedThreadSentence({ messages: [first, { ...first, ...change }] } as unknown as MailThread);
  assert.equal(read({}), sentence.trim());
  assert.equal(read({ subject: "Other" }), undefined);
  assert.equal(read({ text: first.text + "Approval is pending." }), undefined);
  assert.equal(read({ attachments: [{ name: "Report" }] }), undefined);
});

test("mail questions never cite or send a saved draft to the model, including draft-only search hits", async () => {
  const actor: ExecutionContext = {
    actor: { kind: "person", id: "ada", name: "Ada" },
    workspace: "default",
    role: "member",
    scopes: ["read"],
    channel: "http",
    requestId: "ask",
  };
  const mailbox = "ada@example.test";
  const request: MailMessage = {
    id: "incoming",
    threadId: "quote",
    to: [mailbox],
    cc: [],
    bcc: [],
    replyTo: [],
    subject: "Quote",
    text: "Pricing arrives Tuesday. Please confirm the quote after reviewing it.",
    from: "buyer@example.test",
    receivedAt: 1,
    preview: "",
    unread: false,
    attachments: [],
    inReplyTo: [],
    references: [],
    draft: false,
    folders: ["inbox"],
  };
  const draft = { ...request, id: "unsent", from: mailbox, draft: true, text: "I agree to the price" };
  const ai = createMailAi({
    async use() {
      return { mailbox: { address: mailbox, rights: { read: true, sendAs: false } } };
    },
    async thread(_, { message }) {
      return { id: message, mailbox, subject: "Quote", messages: message === draft.id ? [draft] : [request, draft] };
    },
    async search() {
      return { mailbox, messages: [draft, request], total: 2, position: 0 };
    },
    async draftSave() {
      return assert.fail("No write");
    },
    models: {
      async available() {
        return { state: "ready" };
      },
      async generate(input) {
        assert.match(JSON.stringify(input.messages[0]), /keep it separate from reply deadlines/);
        assert.match(JSON.stringify(input.messages), /Please confirm the quote/);
        assert.doesNotMatch(JSON.stringify(input.messages), /I agree to the price/);
        return { text: "Confirmation requested", finish: "stop", usage: {}, toolCalls: [] };
      },
    },
  });
  for (const message of [undefined, request.id]) {
    const result = await ai.ask(actor, { mailbox, message, question: "Quote?" });
    assert.deepEqual(
      result.citations.map((entry) => entry.message),
      [request.id],
    );
  }
  await assert.rejects(ai.summarize(actor, { mailbox, message: draft.id }), /no delivered messages/);
});
