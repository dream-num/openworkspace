import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import { addDraftAttachments, addressList, draftHtml, draftsOf, draftText, reopenDraftBody } from "./drafts.ts";
import type { Draft } from "./drafts.ts";
import { placeOf, routeOf, selectMailbox } from "./place.ts";
import { folderPages, mailboxAnswers, mergeChanges } from "./scope.ts";
import { asksSomething, parseSearch, searchText } from "./search.ts";

/* Web Mail's rules in the page (E2): what the search box means, answers kept to their mailbox, drafts per mailbox. */

test("startup and navigation agree on the mailbox and distinguish folders from deep links (MAIL-023)", () => {
  const mailbox = "ada+news@example.test";
  const sent = { mailbox, view: "sent", query: "" } as const;
  const route = routeOf(sent).slice(1);
  const place = placeOf(route);
  assert.deepEqual(place, sent);
  assert.equal(selectMailbox(place, undefined, "ada").address, mailbox);
  assert.equal(placeOf("/mail").view, "inbox");
  assert.equal(placeOf(`${route}/thread%2F1`).message, "thread/1");
  assert.equal(placeOf("/mail//search/is%3Aunread").view, "search");
  assert.equal(placeOf("/mail//label/priority").label, "priority");
});

test("the search box reads Gmail's operators into the conditions the server answers (MAIL-027)", () => {
  const query = parseSearch(
    "from:carol subject:(march invoice) after:2024/01/01 before:2024-12-31 has:attachment total",
    "Asia/Tokyo",
  );
  assert.equal(query.from, "carol");
  assert.equal(query.subject, "march invoice");
  assert.equal(query.after, Date.parse("2023-12-31T15:00Z"));
  assert.equal(query.before, Date.parse("2024-12-30T15:00Z"));
  assert.equal(query.hasAttachment, true);
  assert.equal(query.text, "total");
  assert.equal(query.folder, "all");
  assert.deepEqual(parseSearch("in:sent -has:attachment to:bob@openworkspace.test", "Asia/Tokyo"), {
    folder: "sent",
    hasAttachment: false,
    to: "bob@openworkspace.test",
  });
  // What is not an operator, or not a date, is looked for as words.
  assert.deepEqual(parseSearch('"exact words" after:yesterday', "Asia/Tokyo"), {
    folder: "all",
    text: "exact words after:yesterday",
  });
  // The options and the box say the same.
  assert.equal(
    searchText(query, "Asia/Tokyo"),
    "from:carol subject:(march invoice) after:2024/01/01 before:2024/12/31 has:attachment total",
  );
  assert.deepEqual(parseSearch(searchText(query, "Asia/Tokyo"), "Asia/Tokyo"), query);
  assert.equal(asksSomething(parseSearch("in:inbox", "Asia/Tokyo")), false);
  assert.equal(asksSomething(parseSearch("hello", "Asia/Tokyo")), true);
});

test("an answer is kept only by the mailbox that asked, and only when it is the latest (MAIL-023)", async () => {
  const answers = mailboxAnswers();
  answers.switchTo("support@openworkspace.test");
  let release!: (value: string[]) => void;
  const late = answers.ask(
    "list",
    "support@openworkspace.test",
    () =>
      new Promise<string[]>((resolve) => {
        release = resolve;
      }),
  );
  answers.switchTo("alice@openworkspace.test");
  const own = await answers.ask("list", "alice@openworkspace.test", async () => ["Alice's"]);
  release(["support's"]);
  assert.deepEqual(own, { value: ["Alice's"] });
  assert.equal(await late, undefined);
  // A later question of the same kind in the same mailbox wins too, and a refusal that came too late is dropped.
  const first = answers.ask(
    "list",
    "alice@openworkspace.test",
    () => new Promise<string>((resolve) => setTimeout(() => resolve("first"), 10)),
  );
  const second = await answers.ask("list", "alice@openworkspace.test", async () => "second");
  assert.deepEqual(second, { value: "second" });
  assert.equal(await first, undefined);
  const refused = answers.ask(
    "thread",
    "alice@openworkspace.test",
    () => new Promise<string>((_resolve, reject) => setTimeout(() => reject(new Error("forbidden")), 10)),
  );
  answers.switchTo("support@openworkspace.test");
  assert.equal(await refused, undefined);
  await assert.rejects(
    answers.ask("thread", "support@openworkspace.test", async () => {
      throw new Error("forbidden");
    }),
    /forbidden/,
  );
});

test("a folder reuses its empty page, then shows it during a single fresh read (MAIL-090)", async () => {
  let now = 0;
  const mailbox = "alice@openworkspace.test";
  const empty = { mailbox, messages: [], total: 0, position: 0 };
  let calls = 0;
  const pages = folderPages(
    mailbox,
    async () => {
      if (++calls === 1) return empty;
      throw new Error("forbidden");
    },
    () => now,
  );
  assert.equal(await pages.read("inbox"), empty);
  now = 14_999;
  assert.equal(await pages.read("inbox"), empty);
  assert.equal(calls, 1);
  now++;
  const refresh = pages.read("inbox");
  assert.equal(pages.reading("inbox"), true);
  assert.equal(pages.reading("sent"), false);
  assert.equal(pages.read("inbox"), refresh);
  assert.equal(calls, 2);
  assert.equal(pages.shown("inbox"), empty);
  await assert.rejects(refresh, /forbidden/);
  assert.equal(pages.reading("inbox"), false);
  assert.equal(pages.shown("inbox"), undefined);
});

test("an invalidated folder read cannot replace a newer answer (MAIL-023)", async () => {
  const mailbox = "alice@openworkspace.test";
  const fresh = { mailbox, messages: [], total: 0, position: 0 };
  let calls = 0;
  const pages = folderPages(mailbox, () =>
    ++calls === 1 ? setImmediate({ ...fresh, total: 1 }) : Promise.resolve(fresh),
  );
  const pending = pages.read("sent");
  pages.clear();
  assert.equal(pages.reading("sent"), false);
  assert.equal(await pages.read("sent"), fresh);
  await pending;
  assert.equal(pages.shown("sent"), fresh);
});

test("a draft keeps the mailbox it was started from, and each mailbox shows only its own (MAIL-023)", () => {
  const kept = new Map<string, string>();
  const storage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => {
      kept.set(key, value);
    },
    removeItem: (key: string) => {
      kept.delete(key);
    },
  };
  const drafts = draftsOf(storage, "ada");
  const draft: Draft = {
    send: "s1",
    mode: "new",
    from: "support@openworkspace.test",
    to: "bob@openworkspace.test",
    cc: "",
    bcc: "",
    subject: "Hi",
    text: "",
    attachments: [],
  };
  drafts.put(draft);
  assert.deepEqual(drafts.get("support@openworkspace.test"), draft);
  assert.equal(drafts.get("alice@openworkspace.test"), undefined);
  assert.equal(draftsOf(storage, "grace").get("support@openworkspace.test"), undefined);
  drafts.remove("support@openworkspace.test");
  assert.equal(drafts.get("support@openworkspace.test"), undefined);
  // With no room for its files, the draft is kept without them.
  let calls = 0;
  const full = {
    ...storage,
    setItem: (key: string, value: string) => {
      if (calls++ === 0) throw new Error("QuotaExceededError");
      kept.set(key, value);
    },
  };
  draftsOf(full, "ada").put({
    ...draft,
    attachments: [{ name: "big.bin", type: "application/octet-stream", size: 3, content: "AAAA" }],
  });
  assert.deepEqual(drafts.get("support@openworkspace.test")?.attachments, []);
  const remote = { name: "brief.txt", type: "text/plain", size: 3, blobId: "brief" };
  const local = { name: "new.txt", type: "text/plain", size: 3, content: "AQID" };
  const mixed = { ...draft, id: "provider-draft", attachments: [{ ...remote, content: "AAAA" }, local] };
  drafts.put(mixed);
  assert.deepEqual(drafts.get(draft.from)?.attachments, [remote, local]);
  calls = 0;
  draftsOf(full, "ada").put(mixed);
  assert.deepEqual(drafts.get(draft.from)?.attachments, [remote]);
  assert.deepEqual(addressList("bob@openworkspace.test, <carol@example.com>; dave@example.com"), [
    "bob@openworkspace.test",
    "carol@example.com",
    "dave@example.com",
  ]);
});

test("MAIL-051: a local file and a Drive copy share the draft limit in either completion order", () => {
  const card = { file: "prices", name: "prices.xlsx" };
  const other = { file: "notes", name: "Notes" };
  const draft = { attachments: [], cards: [card, other] };
  const local = { name: "brief.pdf", type: "application/pdf", size: 4 };
  const copy = { name: card.name, type: "application/octet-stream", size: 7 };

  const localFirst = addDraftAttachments(draft, [local], 10)!;
  assert.equal(addDraftAttachments(localFirst, [copy], 10, card), undefined);
  assert.deepEqual(localFirst, { attachments: [local], cards: [card, other] });
  const copyFirst = addDraftAttachments(draft, [copy], 10, card)!;
  assert.equal(addDraftAttachments(copyFirst, [local], 10), undefined);
  assert.deepEqual(copyFirst, { attachments: [copy], cards: [other] });
  assert.deepEqual(addDraftAttachments(localFirst, [copy], 11, card), { attachments: [local, copy], cards: [other] });
});

test("provider drafts keep editable Drive cards and preserve ordinary message text", () => {
  const origin = "https://workspace.example";
  const text = "Notes\nhttps://workspace.example/#/file/manual\n\nSee below.\n";
  const cards = [
    { file: "a/b", name: "Project brief" },
    { file: "c", name: "Budget" },
  ];
  for (const body of ["", text]) {
    const stored = draftText({ text: body, cards }, origin);
    assert.deepEqual(reopenDraftBody(stored.replaceAll("\n", "\r\n"), origin), { text: body, cards, synced: true });
    assert.equal(draftText(reopenDraftBody(stored, origin), origin), stored);
  }
  for (const plain of [
    text,
    "Notes\n\nKeep this\nhttps://other.example/#/file/a",
    "Notes\n\nInline link: https://workspace.example/#/file/a",
  ]) {
    assert.deepEqual(reopenDraftBody(plain, origin), { text: plain, synced: true });
  }
  const legacy: Draft = {
    send: "draft",
    mode: "new",
    from: "a@example.test",
    to: "",
    cc: "",
    bcc: "",
    subject: "",
    text,
    attachments: [],
    cards,
  };
  assert.deepEqual(reopenDraftBody(text, origin, legacy), { text, cards, synced: false });

  const richStoredHtml = draftHtml({ html: "<div><strong>Notes</strong></div>", cards }, origin)!;
  assert.ok(richStoredHtml.includes("<strong>Notes</strong>"));
  assert.ok(richStoredHtml.includes("https://workspace.example/#/file/a%2Fb"));
  const reopenedRich = reopenDraftBody(draftText({ text: "Notes", cards }, origin), origin, undefined, richStoredHtml);
  assert.equal(reopenedRich.html, "<div><strong>Notes</strong></div>");
  assert.deepEqual(reopenedRich.cards, cards);
});

test("out-of-range dates in a search URL stay searchable text", () => {
  const text = "after:0001/01/01 before:9999/12/31 after:2026/02/29";
  assert.deepEqual(parseSearch(text, "Asia/Tokyo"), { folder: "all", text });
});

test("an updated page follows the server order, dropping moved mail and replacing changed rows (MAIL-023)", () => {
  const held = { versions: ["a", "b", "c"], messages: ["A", "B", "C"] };
  const next = { versions: ["new", "c", "b2"], messages: ["New", "B read"] };
  assert.deepEqual(mergeChanges(held, next), ["New", "C", "B read"]);
  assert.deepEqual(mergeChanges(held, { versions: [], messages: [] }), []);
  assert.equal(mergeChanges(undefined, next), undefined);
  assert.equal(mergeChanges(held, { versions: ["a"], messages: ["extra"] }), undefined);
  assert.deepEqual(mergeChanges(held, { messages: ["full"] }), ["full"]);
});

test("rapid return to a loading folder receives the local preview on the latest visit", async () => {
  const mailbox = "alice@openworkspace.test";
  const local = { mailbox, messages: [], total: 0, position: 0 };
  const visits: string[] = [];
  const pages = folderPages(mailbox, async (_mailbox, _query, preview) => {
    await setImmediate();
    preview(local);
    return setImmediate(local);
  });
  const read = pages.read("inbox", () => visits.push("previous"));
  assert.equal(
    pages.read("inbox", () => visits.push("current")),
    read,
  );
  await setImmediate();
  assert.deepEqual(visits, ["current"]);
  assert.equal(pages.shown("inbox"), local);
  await read;
});
