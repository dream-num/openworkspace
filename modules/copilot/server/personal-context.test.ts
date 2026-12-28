import assert from "node:assert/strict";
import { test } from "node:test";
import { personalReads, personalResult } from "./personal-context.ts";

test("custom personal sources omit linked files, cards, attendees and future fields before paging", () => {
  const linked = { id: "restricted", preview: "data:image/png;base64,restricted" };
  const message = {
    id: "msg",
    text: "authorized",
    files: [linked],
    card: linked,
    task: linked,
    sender: linked,
    links: [linked],
  };
  const event = {
    title: "authorized",
    time: { start: 1, end: 2, private: linked },
    attachments: [linked],
    attendees: [linked],
    meeting: linked,
  };
  const file = { name: "authorized", source: linked, owner: linked, labels: [linked] };
  const payloads: Record<string, unknown> = {
    "chat.message.get": message,
    "chat.message.list": { messages: [message], root: linked },
    "chat.message.search": { results: [message] },
    "calendar.event.get": event,
    "calendar.event.list": { occurrences: [event] },
    "drive.file.search": { files: [file] },
    "drive.file.list": [file],
    "drive.file.read": "authorized",
    "mail.mailbox.list": { mailboxes: [{ address: "authorized", rights: linked }] },
    "mail.message.search": { messages: [{ subject: "authorized", attachments: [linked] }] },
  };
  for (const id of Object.values(personalReads).flat()) {
    const output = JSON.stringify(personalResult(id, payloads[id]));
    assert.match(output, /authorized/, id);
    assert.doesNotMatch(output, /restricted/, id);
  }
  assert.throws(() => personalResult("chat.message.search", { results: "restricted" }));
  assert.throws(() => personalResult("drive.file.delete", linked));
});
