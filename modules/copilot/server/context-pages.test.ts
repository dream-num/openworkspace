import assert from "node:assert/strict";
import { test } from "node:test";
import {
  contextRecords,
  pageBudget,
  readPage,
  READ_CONTEXT,
  skillRecords,
} from "@open-workspace/server-core/agent-access";
import type { ContextSources } from "@open-workspace/server-core/agent-access";
import { requestCost, textCost } from "@open-workspace/server-core/models";
import type { Message } from "@open-workspace/server-core/models";
import {
  ConversationBudgetError,
  fitConversation,
  methodBudget,
  methodPreview,
  pageResults,
  savedSlideChange,
  slideOverview,
} from "./context-pages.ts";
import { lookupIntent } from "./lookup.ts";
import { filenameQuery, requiresAdminAudit } from "./tool-discovery.ts";

test("audit log requests are distinct from explicit Drive document tasks", () => {
  assert.ok(requiresAdminAudit("Read the audit logs."));
  assert.ok(requiresAdminAudit("Use admin_audit_list"));
  assert.equal(requiresAdminAudit("Read the audit log CSV from Drive"), false);
  assert.equal(requiresAdminAudit("Summarize delivery activity"), false);
});

test("literal filename searches keep the exact original terms without changing filtered searches", () => {
  assert.equal(filenameQuery('Search filename contains "Contract".'), "Contract");
  assert.equal(filenameQuery("\u6587\u4ef6\u540d\u5305\u542b\u5408\u540c\u7684\u6587\u4ef6"), "\u5408\u540c");
  assert.equal(filenameQuery('Search shared files where filename contains "Contract".'), undefined);
  assert.equal(filenameQuery("Find the latest contract"), undefined);
});

test("a multi-read method keeps matching later records within the shared budget", () => {
  const older = Array.from({ length: 50 }, (_, i) => ({
    title: "Return register 2026-07-01",
    index: i,
    notes: "a".repeat(280),
  }));
  const rows = [
    ...older,
    { title: "Return register 2026-07-09", index: 50 },
    { title: "Return register 2026-07-09", index: 51 },
  ];
  const records = contextRecords(rows);
  for (const checks of [1, 2, 3, 6]) {
    const budget = methodBudget(checks);
    const page = methodPreview(records, "Find return register 2026-07-09", budget);
    assert.ok(page.partial);
    assert.deepEqual(
      page.items.slice(0, 2).map((text) => JSON.parse(text)),
      rows.slice(-2),
    );
    assert.ok(
      textCost(
        JSON.stringify({ source: "result/" + "x".repeat(36), read: READ_CONTEXT, count: records.length, ...page }),
      ) <= budget,
    );
  }
  assert.equal([...records][0].text, JSON.stringify(rows[0]));
  assert.deepEqual(methodPreview(contextRecords([{ title: "a".repeat(5000) }]), "a", methodBudget(6)), {
    items: [],
    partial: true,
  });
});

test("method evidence keeps multilingual records intact and bounds the search", () => {
  const rows = Array.from({ length: 300 }, (_, i) => ({
    title: i === 249 || i === 260 ? "\u4ed3\u5e93\u8bb0\u5f55" : "other",
    index: i,
  }));
  const preview = methodPreview(contextRecords(rows), "\u4ed3\u5e93", methodBudget(3));
  assert.equal(JSON.parse(preview.items[0]).index, 249);
  assert.equal(JSON.parse(preview.items[1]).index, 0);
  assert.equal(preview.partial, true);
});

test("a reviewed subject can disambiguate records without overriding an explicit source", () => {
  const subject = "Harbor meeting minutes";
  const read = (prompt: string, title = subject) =>
    lookupIntent(prompt, undefined, false, undefined, false, title).sources;
  assert.deepEqual(read("Check Harbor meeting minutes."), []);
  assert.deepEqual(read("Check Harbor meeting minutes in my calendar."), ["calendar"]);
  assert.deepEqual(read("Check Harbor meeting minutes against my chat."), ["chat"]);
  assert.deepEqual(read("Check Harbor meeting minutes.", "Other work"), ["calendar"]);
  assert.deepEqual(read("Check Harbor calendar.", "Harbor calendar"), ["calendar"]);
  const records = contextRecords([
    { title: subject + " 2027-05-01" },
    { title: "Harbor setup 2027-06-01" },
    { title: subject + " 2027-06-01" },
  ]);
  const page = methodPreview(records, "Revisit Harbor setup for 2027-06-01", methodBudget(3), subject);
  assert.equal(JSON.parse(page.items[0]).title, subject + " 2027-06-01");
});

test("a worksheet result keeps the original row number across pages", async () => {
  const sheet = {
    range: "B20:C22",
    values: [
      ["x", 1],
      ["y", 2],
      ["last", 3],
    ],
  };
  const source = "result/sheet";
  const sources = { [source]: async () => contextRecords(sheet) };
  const first = await readPage(sources, { source, limit: 2 });
  assert.equal(first.next, 2);
  const last = await readPage(sources, { source, offset: first.next });
  assert.deepEqual(
    last.items?.map((text) => JSON.parse(text)),
    [
      { row: 21, values: ["y", 2] },
      { row: 22, values: ["last", 3] },
    ],
  );
});

test("read pages filter by query and half-open time range before applying offsets", async () => {
  const sources = { history: async () => ["past", "A", "none", "a2", "after"].map((text, at) => ({ at, text })) };
  const input = { source: "history", from: 1, until: 4, query: "a", limit: 1 };
  const result = await readPage(sources, input);
  assert.deepEqual(result, { items: ["A"], next: 1 });
  assert.deepEqual(await readPage(sources, { ...input, offset: result.next }), { items: ["a2"] });
  for (const source of ["constructor", "__proto__", "other"]) assert.ok((await readPage(sources, { source })).error);
});

test("overflow from parallel slide reads keeps the latest evidence and exposes a run-owned page for the rest", async () => {
  const messages = (): Message[] => [
    { role: "system", content: "s".repeat(24000) },
    { role: "user", content: "Update these slides" },
    {
      role: "assistant",
      content: ["one", "two"].map((id) => ({
        type: "tool-call" as const,
        name: "office_slide_read",
        id,
        input: { id },
      })),
    },
    ...["one", "two"].map((id): Message => ({
      role: "tool",
      content: [{ type: "tool-result", name: "office_slide_read", id, output: id.repeat(2200) }],
    })),
  ];
  const tools = [{ name: READ_CONTEXT, description: "Read a page", input: { type: "object" } }];
  const copy = messages(),
    sources: ContextSources = {},
    keep = new Set([READ_CONTEXT]);
  fitConversation(copy, tools, keep, new Set(["two"]), sources);
  assert.deepEqual(Object.keys(sources), ["result/one"]);
  assert.deepEqual(await sources["result/one"](), [{ text: "one".repeat(2200) }]);
  assert.ok(JSON.stringify(copy).includes("two".repeat(2200)));
  assert.throws(() => fitConversation(messages(), tools, keep, new Set(["one", "two"]), {}), ConversationBudgetError);
});

test("parallel note receipts retain just the confirmed note for each native page", () => {
  const deck = {
    slides: [
      { id: "2", number: 1, notes: "First" },
      { id: "p2", number: 2, notes: "Next" },
    ],
  };
  assert.deepEqual(savedSlideChange(deck, { slide: "2", change: "set_notes" }), {
    id: "2",
    number: 1,
    notes: "First",
    slideCount: 2,
  });
  assert.deepEqual(savedSlideChange(deck, { slide: 2, change: "set_notes" }), {
    id: "p2",
    number: 2,
    notes: "Next",
    slideCount: 2,
  });
  assert.equal(savedSlideChange(deck, { slide: "unknown", change: "set_notes" }), deck);
  const box = { id: "box", text: "Monthly cost" };
  const result = { slides: [{ id: "slide", number: 1, elements: [box, { id: "other" }] }] };
  assert.deepEqual(savedSlideChange(result, { slide: 1, change: "set_text", element: box.id }), {
    id: "slide",
    number: 1,
    slideCount: 1,
    element: box,
  });
  assert.equal(savedSlideChange(result, { slide: 1, change: "set_text", element: "missing" }), result);
  assert.equal(savedSlideChange(result, { slide: 1, change: "move" }), result);
});

test("slide overviews preserve the last notes and text IDs without rewriting a native response", () => {
  const slides = [1, 2, 3, 4].map((number) => ({
    number,
    id: "p" + number,
    notes: "Notes " + number,
    elements: [{ id: "box" + number, text: "Part " + number, left: 20 }, { id: "line" }],
  }));
  const overview = slideOverview({ slides }) as { slides: unknown[] };
  assert.deepEqual(overview.slides.at(-1), { id: "p4", number: 4, notes: "Notes 4", text: [["box4", "Part 4"]] });
  assert.equal(slides[3].elements[0].left, 20);
  const detail = { slides: [slides[1]] };
  assert.equal(slideOverview(detail), detail);
  assert.equal(slideOverview("title"), "title");
});

test("a short slide deck stays together while oversized reads and unrelated results still page", () => {
  for (const [name, count, inline] of [
    ["office_slide_read", 9000, true],
    ["office_slide_read", 19000, false],
    ["office_sheet_read", 9000, false],
  ] as const) {
    const output = "a".repeat(count);
    const messages: Message[] = [{ role: "tool", content: [{ type: "tool-result", name, id: "deck", output }] }];
    const sources: ContextSources = {};
    pageResults(messages, sources);
    assert.equal(JSON.stringify(messages).includes(output), inline);
    assert.equal(Object.keys(sources).length, inline ? 0 : 1);
  }
});

test("a required sheet page cannot be evicted in favor of a later one", () => {
  const results: Message[] = ["first", "last"].map((id) => ({
    role: "tool",
    content: [{ type: "tool-result", name: "read_workspace_context", id, output: "a".repeat(6000) }],
  }));
  assert.throws(() => pageResults(results, {}, new Set(["first", "last"])), /smaller range/);
});

test("a large tool result can be paged to its last character in its own run only", async () => {
  const output = "Record ".repeat(6000) + "last";
  const messages: Message[] = [{ role: "tool", content: [{ type: "tool-result", name: "read", id: "a", output }] }];
  const sources: ContextSources = {};
  pageResults(messages, sources);
  assert.ok(JSON.stringify(messages).length < 300);
  let text = "";
  let offset: number | undefined = 0;
  do {
    const page = await readPage(sources, { source: "result/a", offset });
    text += page.items!.join("");
    offset = page.next;
  } while (offset !== undefined);
  assert.equal(text, output);
  assert.ok((await readPage({}, { source: "result/a" })).error);
});

test("a directory of 100,000 files serializes one page plus one lookahead and stays searchable", async (t) => {
  let visited = 0;
  const files = Array.from({ length: 100_000 }, (_, id) => ({
    get name() {
      visited++;
      return "draft-" + id;
    },
  }));
  const records = contextRecords({ files });
  const sources = { files: async () => records };
  const first = await readPage(sources, { source: "files", limit: 3 });
  assert.equal(first.next, 3);
  assert.equal(visited, 3); // count header and two files, then one lookahead
  const start = performance.now();
  const last = await readPage(sources, { source: "files", query: "DRAFT-99999" });
  assert.deepEqual(last, { items: ['{"name":"draft-99999"}'] });
  t.diagnostic(
    "100,000 files, first page visited 3 files, last match in " + Math.round(performance.now() - start) + " ms",
  );
});

test("notification pages preserve each request link with its body and the server cursor", async () => {
  const notifications = Array.from({ length: 6 }, (_, i) => ({
    link: "/#/requests/" + i,
    body: "Calendar event " + i,
  }));
  const records = contextRecords({ notifications, cursor: "remaining" });
  assert.equal(records.length, 7);
  const sources = { notices: async () => records };
  const first = await readPage(sources, { source: "notices", limit: 3 });
  assert.equal(first.next, 3);
  assert.deepEqual(JSON.parse(first.items![0]), { notifications: { count: 6 }, cursor: "remaining" });
  const rest = await readPage(sources, { source: "notices", offset: first.next });
  assert.deepEqual(
    [...first.items!.slice(1), ...rest.items!].map((item) => JSON.parse(item)),
    notifications,
  );
});

test("long HTML supports a literal search across chunk boundaries and at the tail", async () => {
  const needle = "C++[v2].*";
  const html = "a".repeat(5998) + needle + "x".repeat(2_000_000) + needle + "\u{1F44B}";
  const sources = { html: async () => contextRecords(html) };
  const input = { source: "html", query: needle, limit: 1 };
  const first = await readPage(sources, input);
  assert.equal(first.next, 1);
  assert.ok(first.items?.[0].includes(needle));
  const last = await readPage(sources, { ...input, offset: first.next });
  assert.ok(last.items?.[0].endsWith(needle + "\u{1F44B}"));
  assert.equal(last.next, undefined);
  assert.ok(textCost(JSON.stringify(last)) < pageBudget);
});

test("an unsuccessful skill search never expands to the unfiltered directory", async () => {
  const skills = async () => skillRecords([{ name: "core", description: "Workspace" }]);
  assert.deepEqual(await readPage({ skills }, { source: "skills", query: "missing" }), { items: [] });
});

test("Pi keeps distinct evidence and both receipts when a large authorized read repeats", async () => {
  const name = "drive_file_read";
  const evidence = "a".repeat(4500);
  const read = (id: string, file = "a", output = evidence, error = false): Message[] => [
    { role: "assistant", content: [{ type: "tool-call", name, id, input: { id: file } }] },
    { role: "tool", content: [{ type: "tool-result", name, id, output, error }] },
  ];
  const tools = new Map([[name, { effect: "none" as const }]]);
  const messages = [...read("prior", "b", "b".repeat(4500)), ...read("first"), ...read("last")];
  const full = structuredClone(messages);
  const sources: ContextSources = {};
  pageResults(messages, sources, new Set(["prior"]), tools);
  assert.deepEqual(messages.slice(-2), full.slice(-2));
  assert.deepEqual(messages.slice(0, 3), full.slice(0, 3));
  assert.ok(requestCost({ messages }) < requestCost({ messages: full }) - 1200);
  assert.match(JSON.stringify(messages[3]), /"identicalTo":"last"/);
  assert.deepEqual(await sources["result/first"](), [{ text: evidence }]);
  assert.equal(messages.length, full.length);
  for (const barrier of [
    [{ role: "user", content: "Check again." }] as Message[],
    [{ role: "tool", content: [{ type: "tool-result", name: "save", id: "edit", output: "saved" }] }] as Message[],
    read("failed", "a", "denied", true),
    read("changed", "a", "updated"),
    read("different", "b", "other"),
  ]) {
    const copy = [...read("first"), ...barrier, ...read("last")];
    pageResults(copy, {}, undefined, tools);
    assert.doesNotMatch(JSON.stringify(copy), /identicalTo/);
  }
  for (const later of [read("last", "b"), read("last", "a", "c".repeat(4500))]) {
    const copy = [...read("first"), ...later];
    pageResults(copy, {}, undefined, tools);
    assert.doesNotMatch(JSON.stringify(copy), /identicalTo/);
  }
  const exact = [...read("first"), ...read("last")];
  pageResults(exact, {}, new Set(["first"]), tools);
  assert.deepEqual(exact, [...read("first"), ...read("last")]);
  const edits = structuredClone(exact);
  pageResults(edits, {}, undefined, new Map([[name, { effect: "write" as const }]]));
  assert.deepEqual(edits, exact);
});
