import assert from "node:assert/strict";
import test from "node:test";
import type { MailMessage, MailSummary } from "@open-workspace/mail-contracts";
import { recentMail } from "./recent.ts";
import type { MailBindingRecord } from "./repository.ts";

const binding: MailBindingRecord = {
  workspace: "org",
  user: "member",
  address: "member@example.test",
  provider: "gmail",
  kind: "personal",
  state: "active",
  createdAt: 0,
  secret: "grant-reference",
};
const day = 86_400_000;
const summary = (id: string, receivedAt = 100 * day): MailSummary => ({
  id,
  receivedAt,
  from: "sender@example.test",
  to: [binding.address],
  subject: "Plan",
  preview: "Planning",
  unread: true,
  starred: false,
});

test("Recent mail isolates grants and workspaces, expires by age or lifetime and skips drafts", () => {
  let now = 100 * day;
  const cache = recentMail(() => now);
  const personal = cache.open(binding, 30)!;
  personal.remember(summary("past", now - 30 * day));
  assert.equal(personal.summary("past"), undefined);
  personal.remember(summary("recent"), "link", "v1");
  assert.equal(personal.summary("recent", "v1")?.links, "link");
  assert.equal(personal.summary("recent", "v2"), undefined);
  for (const other of [
    { user: "other" },
    { workspace: "other" },
    { address: "other@example.test" },
    { secret: "another-grant" },
  ]) {
    assert.equal(cache.open({ ...binding, ...other }, 30)?.summary("recent", "v1"), undefined);
  }
  const message: MailMessage = {
    ...summary("body"),
    threadId: "conversation",
    cc: [],
    bcc: [],
    replyTo: [],
    text: "Message text",
    attachments: [],
    folders: ["inbox"],
    draft: true,
    references: [],
    inReplyTo: [],
  };
  personal.opened(message);
  assert.equal(personal.body(message.id), undefined);
  personal.opened({ ...message, draft: false });
  assert.equal(personal.body(message.id)?.text, message.text);
  now += 30 * 60_000;
  cache.prune();
  assert.equal(cache.bytes(), 0);
  personal.remember(summary("item"));
  assert.ok(cache.bytes());
  assert.equal(cache.open(binding, 0), undefined);
  assert.equal(cache.bytes(), 0);
});

test("A large mailbox cannot exceed its own budget or displace every other mailbox", () => {
  const cache = recentMail(() => 100 * day, 8192, 3072);
  const first = cache.open(binding, 30)!;
  const second = cache.open({ ...binding, user: "other" }, 30)!;
  second.remember(summary("only"));
  for (let i = 0; i < 10_000; i++) first.remember(summary(String(i)));
  assert.ok(cache.bytes() <= 6144);
  assert.ok(second.summary("only"));
  assert.equal(first.summary("0"), undefined);
  assert.ok(first.summary("9999"));
  first.remember({ ...summary("big"), preview: "x".repeat(10_000) });
  assert.equal(first.summary("big"), undefined);
  for (let i = 0; i < 100; i++) cache.open({ ...binding, user: String(i) }, 30)?.remember(summary("only"));
  assert.ok(cache.bytes() <= 8192);
  assert.equal(second.summary("only"), undefined);
});
