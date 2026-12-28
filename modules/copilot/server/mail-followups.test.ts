import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { currentMail, extractFollowup, latestMailText, mailCandidates } from "./mail-followups.ts";
import type { MailSource } from "./mail-followups.ts";

test("a resolved reply never revives a request from quoted history, even when the sorter repeats it", async () => {
  const context: ExecutionContext = {
    workspace: "office",
    actor: { kind: "person", id: "employee", name: "Employee" },
    scopes: ["read"],
    channel: "automation",
    requestId: "wake",
  };
  const excerpt = "Please send the contract tomorrow.";
  for (const header of [
    "On Tuesday Lin wrote:",
    "在 2026年11月23日，林写道：",
    "From: Lin\r\nSent: Tuesday",
    "发件人：林\r\n发送时间：星期二",
    "-----Original Message-----",
  ]) {
    const message = {
      id: "reply",
      text: "Resolved.\r\n" + header + "\r\n" + excerpt,
      from: "lin@example.test",
      to: [],
      replyTo: [],
      folders: ["inbox"],
      draft: false,
      subject: "Contract",
      receivedAt: 1,
    };
    const result = await extractFollowup(
      {
        async generate(input) {
          assert.equal(input.messages.at(-1)?.content, "Resolved.");
          return { text: "", output: { excerpt, reply: "I will do it." }, finish: "stop", usage: {}, toolCalls: [] };
        },
      },
      context,
      { message, outgoing: false, recipients: [message.from] },
    );
    assert.equal(result, undefined);
  }
  assert.equal(latestMailText("> " + excerpt), "");
  assert.equal(latestMailText(excerpt + "\n> Old message"), excerpt);
});

test("mail follow-ups require a mailbox with threads and a complete history of the selected message", async () => {
  const context: ExecutionContext = {
    workspace: "office",
    actor: { kind: "person", id: "employee", name: "Employee" },
    scopes: ["read"],
    channel: "automation",
    requestId: "wake",
  };
  const imap = "employee@imap.test",
    outlook = "employee@outlook.test";
  const original = {
    id: "request",
    from: "sender@example.test",
    replyTo: [],
    text: "Please review.",
    folders: ["inbox"],
    draft: false,
  };
  const mailboxes = [imap, outlook].map((address) => ({
    address,
    kind: "personal",
    rights: { read: true, sendAs: true },
    abilities: [{ ability: "threadHistory", available: address === outlook }],
  }));
  let historyComplete = false;
  const registry: Pick<CapabilityRegistry, "execute"> = {
    async execute(id, args, caller) {
      assert.equal(caller, context);
      if (id === "mail.mailbox.list") return { mailboxes };
      const { mailbox, folder } = args as { mailbox: string; folder?: string };
      assert.equal(mailbox, outlook, "a single-message provider cannot identify an unanswered request");
      if (id === "mail.message.search")
        return { messages: folder === "inbox" ? [original] : [], total: folder === "inbox" ? 1 : 0 };
      assert.equal(id, "mail.thread.get");
      return { historyComplete, messages: [original] };
    },
  };
  const candidates: MailSource[] = [];
  await mailCandidates(registry, context, 0, 100, async (source) => {
    candidates.push(source);
  });
  assert.deepEqual(candidates, [{ mailbox: outlook, message: original.id }]);
  assert.equal(await currentMail(registry, context, { mailbox: imap, message: original.id }), undefined);
  assert.equal(await currentMail(registry, context, candidates[0]), undefined);
  historyComplete = true;
  assert.deepEqual((await currentMail(registry, context, candidates[0]))?.recipients, [original.from]);
});
