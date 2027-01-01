import { isDeepStrictEqual } from "node:util";
import { pageBudget, READ_CONTEXT, words } from "@open-workspace/server-core/agent-access";
import type { ContextSources, contextRecords } from "@open-workspace/server-core/agent-access";
import { materialBudget, requestCost, textCost } from "@open-workspace/server-core/models";
import type { Message, MessagePart, ToolDefinition } from "@open-workspace/server-core/models";
import type { AgentTool } from "./agent.ts";

/** A single note or text edit can return a whole presentation. Keep only the native readback of that edit. */
export function savedSlideChange(result: unknown, input: { change: string; slide: unknown; element?: string }) {
  const { slide, change, element } = input;
  if (change !== "set_text" && change !== "set_notes") return result;
  if (!result || typeof result !== "object" || !("slides" in result) || !Array.isArray(result.slides)) return result;
  const page = result.slides.find((item) => (typeof slide === "string" ? item.id === slide : item.number === slide));
  if (!page) return result;
  const current = { id: page.id, number: page.number, slideCount: result.slides.length };
  if (change === "set_notes") return { ...current, notes: page.notes ?? "" };
  const box = element && page.elements?.find((item: { id: string }) => item.id === element);
  return box ? { ...current, element: box } : result;
}

/** For an in-place revision show every slide's text and notes before fetching page geometry. */
export function slideOverview(result: unknown) {
  if (!result || typeof result !== "object" || !("slides" in result) || !Array.isArray(result.slides)) return result;
  if (result.slides.length < 2 || result.slides.length > 20) return result;
  const slides = result.slides.map(({ id, number, notes, elements }) => ({
    id,
    number,
    notes,
    text: elements.flatMap((element: { id: string; text?: string }) =>
      element.text ? [[element.id, element.text]] : [],
    ),
  }));
  return {
    ...result,
    slides,
    overview: "Text pairs are [element id, text]. To inspect geometry and other objects use slideId.",
  };
}

/** A small editable document can use the larger material budget before paging. */
export function wholeResult(name: string) {
  return name === "sites_file_read" || name === "office_board_add" || name === "office_slide_read";
}

// A recorded sequence finishes with a single model turn. Reserve space
// for every authorized check, including evidence beyond the first page.
// Keep whole records, preserve ties and never present a sample as exhaustive.
const evidenceBudget = 3500;
export function methodBudget(checks: number) {
  return Math.min(pageBudget, Math.floor(evidenceBudget / checks));
}

function evidenceTerms(text: string) {
  const terms = words(text, "exact");
  for (const match of text.matchAll(/\b\d{2,}(?:[./-]\d+)*\b/g)) terms.add(match[0]);
  return terms;
}

export function methodPreview(
  records: ReturnType<typeof contextRecords>,
  prompt: string,
  budget: number,
  subject?: string,
) {
  const terms = evidenceTerms(prompt.slice(0, 4096));
  const label = subject?.normalize("NFKC").toLowerCase().trim();
  const references = new Set([...terms].filter((term) => /^\d/.test(term)));
  const rows: { text: string; score: number }[] = [];
  let remaining = 256 * 1024;
  for (const { text } of records) {
    remaining -= text.length;
    if (remaining < 0) break;
    // A dated request may paraphrase the approved subject. Resolve the
    // requested identifiers first, then the exact subject, then word overlap.
    let score = label && text.normalize("NFKC").toLowerCase().includes(label) ? terms.size + 1 : 0;
    for (const term of evidenceTerms(text)) {
      if (references.has(term)) score += 2 * (terms.size + 1);
      else if (terms.has(term)) score++;
    }
    rows.push({ text, score });
    if (rows.length === 256) break;
  }
  // Leave room for the page handle, count and JSON framing.
  let available = budget - 128;
  const items: string[] = [];
  for (const row of rows.sort((a, b) => b.score - a.score)) {
    const cost = textCost(JSON.stringify(row.text)) + 1;
    if (cost > available) break;
    items.push(row.text);
    available -= cost;
  }
  return { items, partial: items.length < records.length };
}

/** Keep the latest evidence inline. Replace heavy older results without orphaning any tool calls. */
export function pageResults(
  messages: Message[],
  sources: ContextSources,
  required?: ReadonlySet<string>,
  tools?: ReadonlyMap<string, Pick<AgentTool, "effect">>,
) {
  // A source page needs to stay together even if project metadata arrived in
  // the same batch. Count both against the same bounded working set.
  let remaining = messages.some(
    (message) =>
      message.role === "tool" && message.content.some((part) => part.type === "tool-result" && wholeResult(part.name)),
  )
    ? materialBudget
    : evidenceBudget;
  const calls = new Map<string, Extract<MessagePart, { type: "tool-call" }>>();
  const latest = new Map<string, { id: string; input: unknown; text: string }>();
  const updated = new Set<string>();
  for (const message of messages) {
    if (message.role !== "assistant" || typeof message.content === "string") continue;
    for (const part of message.content) {
      if (part.type === "tool-call") calls.set(part.id, part);
    }
  }
  for (const message of messages.toReversed()) {
    if (message.role === "user" || message.role === "system") latest.clear();
    if (message.role !== "tool") continue;
    for (const part of message.content) {
      if (part.type !== "tool-result") continue;
      const call = calls.get(part.id);
      const read = call?.name === part.name && tools?.get(part.name)?.effect === "none";
      if (!read || part.error || typeof part.output !== "string") latest.clear();
      if (typeof part.output !== "string") continue;
      if (part.error) {
        // A validation failure may echo the entire malformed website.
        const reason = part.output.split("\nReceived arguments:", 1)[0];
        part.output = reason.length > 400 ? reason.slice(0, 400) + "… (error abbreviated)" : reason;
        continue;
      }
      // Offsets and source from before a successful write are stale. Keep
      // them available by handle for comparisons, outside the active draft.
      const target = (call?.input as { site?: unknown } | null)?.site;
      const site = typeof target === "string" ? target : undefined;
      if (site && (part.name === "sites_part_replace" || part.name === "sites_draft_update")) updated.add(site);
      const stale = site && updated.has(site) && (part.name === "sites_file_read" || part.name === "sites_part_read");
      const text = part.output;
      const cost = textCost(text);
      // Only the model copy is folded. Both reads ran with fresh permissions. An intervening write,
      // failed call or new instruction ends the comparison. Never replace a mandatory readback.
      const previous = latest.get(part.name);
      latest.delete(part.name);
      if (
        read &&
        !stale &&
        previous?.text === text &&
        !required?.has(part.id) &&
        !text.startsWith('{"source":"result/') &&
        isDeepStrictEqual(previous.input, call.input)
      ) {
        const source = "result/" + part.id;
        const reference = { source, read: READ_CONTEXT, identicalTo: previous.id };
        const referenceCost = textCost(JSON.stringify(reference));
        if (referenceCost < cost) {
          sources[source] = async () => [{ text }];
          part.output = reference;
          remaining -= referenceCost;
          latest.set(part.name, previous);
          continue;
        }
      }
      if (!stale && cost <= remaining && (wholeResult(part.name) || cost <= pageBudget)) {
        if (read) latest.set(part.name, { id: part.id, input: call.input, text });
        remaining -= cost;
        continue;
      }
      // Never let a complete-sheet answer proceed with missing evidence.
      if (required?.has(part.id))
        throw new Error("The complete result exceeds the context budget. Select a smaller range.");
      if (part.name === READ_CONTEXT) {
        part.output = { omitted: "Earlier page. Repeat the read if needed." };
        continue;
      }
      // Keep the original cursor accessible. Wrapping an already paged result
      // behind a second handle would make the next search inspect the envelope.
      if (text.startsWith('{"source":"result/')) {
        try {
          const page = JSON.parse(text);
          if (page.read === READ_CONTEXT && Object.hasOwn(sources, page.source)) {
            part.output = {
              source: page.source,
              read: READ_CONTEXT,
              count: page.count,
              ...(stale && { superseded: true }),
            };
            continue;
          }
        } catch {
          /* A tool may return plain text that starts like a page. */
        }
      }
      const source = "result/" + part.id;
      sources[source] = async () => [{ text }];
      part.output = { source, read: READ_CONTEXT, characters: text.length, ...(stale && { superseded: true }) };
    }
  }
}

export class ConversationBudgetError extends Error {}

/** Compact only the outbound copy. The original calls, authorizations and audit records stay intact. */
export function fitConversation(
  messages: Message[],
  tools: ToolDefinition[],
  keep: ReadonlySet<string>,
  required?: ReadonlySet<string>,
  sources?: ContextSources,
) {
  const limit = 2 * materialBudget;
  if (requestCost({ messages, tools }) <= limit) return;
  const essential = tools.filter((tool) => keep.has(tool.name));
  // A model can submit a large form, slide deck or repeated invalid payload in a single call.
  for (const message of messages) {
    if (message.role !== "assistant" || typeof message.content === "string") continue;
    if (!message.content.some((part) => part.type === "tool-call")) continue;
    message.content = message.content.filter((part) => part.type !== "text");
    for (const part of message.content) {
      if (part.type !== "tool-call" || textCost(JSON.stringify(part.input ?? null)) <= 400) continue;
      const fields = (part.input ?? {}) as Record<string, unknown>;
      const ids: Record<string, unknown> = {};
      for (const key of ["id", "site", "path", "version", "baseVersion", "source", "offset", "start"]) {
        const field = fields[key];
        if (typeof field === "number" || (typeof field === "string" && field.length <= 128)) ids[key] = field;
      }
      part.input = ids;
    }
  }
  // Drop old turns as units. Never orphan tool responses, remove the current
  // request or discard any page required for an exact readback.
  let over = requestCost({ messages, tools: essential }) - limit;
  if (over > 0) {
    const current = messages.findLastIndex((message) => message.role === "user");
    const latest = messages.findLastIndex((message) => message.role === "assistant");
    const note = "Earlier turns were omitted. Check saved state before repeating any action.";
    over += 64 + textCost(note);
    const retained: Message[] = [];
    for (let i = 0; i < messages.length;) {
      const start = i++;
      const first = messages[start];
      if (first.role === "user" && start < current && messages[i]?.role === "assistant") i++;
      while (messages[i]?.role === "tool") i++;
      const group = messages.slice(start, i);
      const protectedTurn =
        first.role === "system" ||
        start === current ||
        (start <= latest && i > latest) ||
        group.some((m) => m.role === "tool" && m.content.some((p) => p.type === "tool-result" && required?.has(p.id)));
      if (over <= 0 || protectedTurn) retained.push(...group);
      else over -= requestCost({ messages: group }) - 128;
    }
    if (retained.length < messages.length) {
      if (retained[0]?.role === "system") retained[0].content += "\n" + note;
      else retained.unshift({ role: "system", content: note });
      messages.splice(0, messages.length, ...retained);
    }
  }
  // Discovery can restore lower-priority schemas. Charge the actual serialized
  // request including JSON escaping, message framing and image allowances.
  for (let i = tools.length - 1; i >= 0 && requestCost({ messages, tools }) > limit; i--) {
    if (!keep.has(tools[i].name)) tools.splice(i, 1);
  }
  // Parallel slide reads can fit individually yet exceed the limit once encoded alongside the edit schemas.
  // Page only optional reads. Never hide a mutation receipt, request, denial or required source.
  if (sources && tools.some((tool) => tool.name === READ_CONTEXT) && requestCost({ messages, tools }) > limit) {
    for (const message of messages) {
      if (message.role !== "tool") continue;
      for (const part of message.content) {
        if (
          part.type !== "tool-result" ||
          part.name !== "office_slide_read" ||
          part.error ||
          required?.has(part.id) ||
          typeof part.output !== "string" ||
          part.output.length < 400
        )
          continue;
        const text = part.output;
        const source = "result/" + part.id;
        if (Object.hasOwn(sources, source)) continue;
        sources[source] = async () => [{ text }];
        part.output = { source, read: READ_CONTEXT, characters: text.length };
        if (requestCost({ messages, tools }) <= limit) return;
      }
    }
  }
  if (requestCost({ messages, tools }) > limit) {
    throw new ConversationBudgetError(
      "The request and required evidence exceed the context budget. Narrow the search or select a smaller range.",
    );
  }
}
