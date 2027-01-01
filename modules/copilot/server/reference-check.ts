import { toolName } from "@open-workspace/core/capability";
import type { LearningTrial } from "@open-workspace/core/learning";
import { isPlainDate } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";
import type { AgentTool } from "./agent.ts";
import type { Strategy } from "./learning-cycle.ts";
import { trialKey } from "./learning-cycle.ts";
import { eventDay, lookupIntent } from "./lookup.ts";
import type { LookupIntent } from "./lookup.ts";

type Row = Record<string, unknown>;
type Read = { id: string; input: Row };
export type ReferenceResult = { state: "verified"; value: string } | { state: "missing" | "conflict" | "partial" };
const row = (v: unknown): v is Row => !!v && typeof v === "object" && !Array.isArray(v);
const normalize = (v: string) => v.normalize("NFKC").trim().replace(/\s+/gu, " ").toLowerCase();
export const revisionLabel = /\b(?:r(?:ev(?:ision)?)?|v(?:ersion)?)\s*\d+(?:\.\d+)*\b/gu;
export const methodFamily = (subject: string) => normalize(normalize(subject).replace(revisionLabel, " "));
const task = "todos.item.list";
const calendar = "calendar.calendar.list";
const project = "projects.project.list";
const messages = "chat.message.search";
const events = "calendar.event.list";
const columns: Record<string, [string, string]> = {
  [task]: ["items", "title"],
  [project]: ["goals", "title"],
  [messages]: ["results", "text"],
  [events]: ["occurrences", "title"],
};

// Directory membership alone cannot establish what a message or appointment says.
// Only bind whole labelled records. Prose, search parameters and quoted fragments
// cannot supply a key, and a truncated page cannot establish uniqueness.
function records(id: string, value: unknown) {
  const [collection, field] = columns[id];
  if (row(value) && (value.cursor || value.nextCursor || value.next || value.hasMore || value.truncated)) return;
  const entries = Array.isArray(value) ? value : row(value) ? value[collection] : undefined;
  if (!Array.isArray(entries) || entries.length > 256) return;
  const labels: string[] = [];
  for (const item of entries) {
    if (!row(item) || item.truncated) return;
    if (id === task && item.completedAt != null) continue;
    const label = item[field];
    if (typeof label !== "string" || label.length > 1024 || /[\r\n]/.test(label)) return;
    labels.push(label);
  }
  return labels;
}

const statuses = [
  {
    id: "open",
    request: /\bopen\b|\u672a\u7ed3|\u672a\u5173\u95ed/iu,
    record: /^(?:open\b|\u672a\u7ed3|\u672a\u5173\u95ed)/iu,
  },
  { id: "pending", request: /\bpending\b|\u5f85\u5904\u7406/iu, record: /^(?:pending\b|\u5f85\u5904\u7406)/iu },
  { id: "active", request: /\bactive\b|\u6709\u6548/iu, record: /^(?:active\b|\u6709\u6548)/iu },
];

function parse(label: string, date: string, status: RegExp) {
  const parts = label.split(date);
  if (parts.length !== 2) return;
  const subject = normalize(parts[0].replace(/[\s|/:\uFF1A]+$/u, ""));
  const detail = parts[1].trim().replace(/^[|/:\uFF1A]\s*/u, "");
  if (!subject || !status.test(detail)) return;
  const rest = detail
    .replace(status, "")
    .trim()
    .replace(/^(?:(?:ref(?:erence)?|id|code|\u7f16\u53f7)(?=[\s#:\uFF1A])\s*)?[#:\uFF1A]?\s*/iu, "");
  const code = /^(?=[\w.-]*\d)[a-z0-9][a-z0-9._-]{1,62}[a-z0-9]$/i.test(rest) ? rest : undefined;
  return { subject, code, invalid: !code && !!rest && !/^[-\u2013\u2014]\s+[\p{L} ]{1,64}$/u.test(rest) };
}

function namesSubject(request: string, subject: string) {
  // A partial name ("East" inside "North East", or "Line 1" inside "Line 10")
  // must not silently redirect an exact lookup.
  if (subject.length < 2) return false;
  const at = request.indexOf(subject);
  return (
    at >= 0 &&
    /(?:^|\b(?:for|check|review|on|in|about|verify|revisit)\s+|[\u201c"']|\u67e5\u8be2|\u6838\u5bf9|\u5173\u4e8e)$/iu.test(
      request.slice(0, at),
    ) &&
    /^(?:$|[,.?!"'\u201d\u3002\uff0c]|\s+(?:for|on|in|at|using|with|and)\b|\s*\d{4}-|\u7684)/iu.test(
      request.slice(at + subject.length),
    )
  );
}

export function fitsReferenceSubject(prompt: string, subject: string) {
  const request = normalize(prompt);
  const title = normalize(subject);
  // A name inside a longer title is a different target. A semantic
  // match can still supply the subject of an unnamed, paraphrased job.
  if (request.includes(title)) return namesSubject(request, title);
  const named = /^(?:for|review|check|verify|revisit) ([^,;.!?]{2,120}) (?:for|on) (?:the )?\d{4}-\d\d-\d\d\b/iu.exec(
    request,
  );
  return !named;
}

export function referenceGoal(prompt: string) {
  // This shortcut is only for a single identifier. Do not replace a request
  // for analysis, a calculation, a particular file or an explicit exclusion.
  if (
    !/\b(?:(?:only|single|one|unique)\s+(?:(?:the|single|unique|open|pending|active)\s+)*(?:reference(?:\s+(?:code|number))?|identifier|ticket number|case id)|(?:reference(?:\s+(?:code|number))?|identifier|ticket number|case id)\s+only)\b|(?:\u552f\u4e00|\u53ea(?:\u7ed9|\u9700|\u8981|\u8fd4\u56de))(?:\u672a\u7ed3|\u672a\u5173\u95ed|\u5f85\u5904\u7406|\u6709\u6548|\u7684|\u552f\u4e00){0,3}(?:\u7f16\u53f7|\u5355\u53f7)/iu.test(
      prompt,
    ) ||
    /\b(?:summari[sz]e|summary|analy[sz]e|analysis|calculate|describe|explain|reasons?|(?:reference(?:\s+(?:code|number))?|identifier|ticket number|case id)\s+(?:and|plus|with))\b|\u603b\u7ed3|\u6458\u8981|\u5206\u6790|\u89e3\u91ca|\u539f\u56e0|\u8ba1\u7b97/iu.test(
      prompt.replace(
        /\bif\b[^.!?]{0,100}\b(?:missing|conflicts?|disagree|unavailable|incomplete)\b[^.!?]{0,30},\s*explain\b/giu,
        "",
      ),
    ) ||
    /\b(?:mail|email|files?|documents?|spreadsheets?|sms|voicemail|without (?:checking|using|reading|opening)|only (?:use|check|read|search|from|in)|use only|except|(?:ignore|exclude|skip|without) (?:the )?(?:tasks|calendar|messages|chat)|(?:do not|don't|never) (?:use|search|check|read|open) (?!the web\b|web\b))\b|\u4ec5\u9650|\u6392\u9664|\u53ea(?:\u7528|\u67e5|\u4ece|\u770b)|\u4e0d\u8981(?:\u8bfb|\u67e5|\u7528)/iu.test(
      prompt,
    )
  )
    return;
  const dates = prompt.match(/(?<!\d)\d{4}-\d\d-\d\d(?!\d)/g);
  const states = statuses.filter((s) => s.request.test(prompt));
  if (dates?.length !== 1 || states.length !== 1) return;
  const date = dates[0];
  if (!isPlainDate(date)) return;
  return { date, status: states[0] };
}

type AvailableRead = Pick<AgentTool, "name" | "effect" | "capability" | "request">;
export function referenceCheck(
  prompt: string,
  intent: LookupIntent,
  tools: AvailableRead[],
  method?: {
    subject: string;
    reads: readonly string[];
    strategies?: readonly Strategy[];
    variants?: readonly string[];
  },
  clock?: { time: ITimeService; zone: string },
) {
  if (
    !intent.readOnly ||
    intent.tutorial ||
    intent.guarded ||
    intent.related ||
    intent.refresh ||
    intent.publicSources ||
    intent.allowedSources ||
    intent.service ||
    intent.chatDraft ||
    intent.sources.some((s) => s !== "chat" && s !== "calendar")
  )
    return;
  const goalRecord = referenceGoal(prompt);
  if (!goalRecord) return;
  const { date, status } = goalRecord;
  const request = normalize(prompt);
  if (method && !fitsReferenceSubject(prompt, method.subject)) return;
  const scope = method ? request.replace(normalize(method.subject), " ") : request;
  const asksMessages =
    intent.sources.includes("chat") || /\b(?:messages?|chat)\b|\u6d88\u606f|\u804a\u5929/iu.test(scope);
  // Timing words in a dated label may be part of its name. Only
  // suppress an inferred channel when an independent source clause
  // remains and the primary record later proves the whole label.
  const targetTitle =
    !method && intent.sources.includes("calendar") && asksMessages && /\btasks?\b/iu.test(scope)
      ? /^(?:review|check|verify|revisit) ([^,;.!?]{3,120}) (?:for|on) (?:the )?\d{4}-\d\d-\d\d\b/iu.exec(request)?.[1]
      : undefined;
  const channels = targetTitle
    ? lookupIntent(prompt, undefined, false, undefined, false, targetTitle).sources
    : intent.sources;
  const asksEvents =
    channels.includes("calendar") ||
    /\b(?:calendar|appointments?|bookings?|time slots?)\b|\u65e5\u5386|\u9884\u7ea6/iu.test(scope);
  const needsTasks = /\b(?:tasks?|to-dos?|actions?)\b|\u5f85\u529e|\u4efb\u52a1/iu.test(scope);
  // Training selects between registered readers, never arbitrary capabilities
  // or arguments. A named source or restriction always overrides history.
  const goal = "reference.v1." + status.id;
  const corroborate =
    /\b(?:cross[- ]check|verify|check|confirm) (?:against|with|using) (?:the )?(?:related|supporting|linked) records\b|(?:\u5173\u8054|\u76f8\u5173)\u8bb0\u5f55(?:\u6838\u5bf9|\u9a8c\u8bc1)/iu.test(
      scope,
    );
  if (
    /\b(?:tasks?|messages?|chat|calendar|appointments?) only\b|\b(?:excluding|avoid|omit|no access to)\b|\u4ec5\u67e5|\u4e0d\u67e5/iu.test(
      scope,
    )
  )
    return;
  const learned =
    !asksMessages && !asksEvents && corroborate && method && namesSubject(request, normalize(method.subject))
      ? method.strategies?.find((s) => s.goal === goal)?.candidate
      : undefined;
  const needsMessages = asksMessages || learned === "messages" || learned === "messages+events";
  const needsEvents = asksEvents || learned === "events" || learned === "messages+events";
  const variants = method?.variants && new Set(method.variants.map(normalize));
  if (variants && !asksMessages && !asksEvents) return;
  if (corroborate && !needsEvents && !needsMessages) return;
  if (!needsMessages && !needsEvents && !needsTasks) return;
  const base = method?.reads ?? [...(needsTasks ? [task] : []), ...(needsEvents ? [calendar] : [])];
  // A calendar is a container. Its name cannot supply, validate or
  // contradict the reference on an appointment.
  const primary = base.includes(task) ? task : events;
  if (
    (primary === events && !needsEvents) ||
    base.length > 6 ||
    base.some((id) => ![task, calendar, project, "chat.conversation.list", "todos.list.list"].includes(id))
  )
    return;
  if (
    (needsTasks && !base.includes(task)) ||
    (needsEvents && !base.includes(calendar)) ||
    (needsMessages && method && !base.includes("chat.conversation.list")) ||
    (/\bprojects?\b|\u9879\u76ee/iu.test(prompt) && !base.includes(project))
  )
    return;
  const plan: Read[] = base.map((id) => ({ id, input: {} }));
  if (needsMessages) plan.push({ id: messages, input: { query: date, limit: 50 } });
  if (needsEvents) {
    if (!clock) return;
    plan.push({ id: events, input: eventDay(prompt, date, clock.zone, clock.time) });
  }
  if (
    plan.some(
      ({ id }) =>
        !tools.some((t) => t.capability === id && t.name === toolName(id) && t.effect === "none" && !t.request),
    )
  )
    return;
  function accumulator() {
    const collected = new Map<string, string[]>();
    const labels = (id: string) => collected.get(id) ?? [];
    let cursor = 0,
      partial = false;
    const matching = (id: string) =>
      labels(id).flatMap((label) => {
        const item = parse(label, date, status.record);
        if (!item) return [];
        const expected = method ? normalize(method.subject) : targetTitle;
        // A version with no approved skill still conflicts with a
        // different version on this date. It cannot authorize a result.
        const eligible = variants
          ? methodFamily(item.subject) === expected
          : expected
            ? item.subject === expected
            : namesSubject(request, item.subject);
        return eligible ? [item] : [];
      });
    function result(primaryOnly = false): ReferenceResult {
      if (partial || cursor !== plan.length) return { state: "partial" };
      const sources = new Set(primaryOnly ? [primary] : [primary, ...plan.slice(base.length).map((x) => x.id)]);
      const main = matching(primary);
      if (main.length > 1) return { state: "conflict" };
      if (!main.length) return { state: "missing" };
      const subject = main[0].subject;
      if (variants && !variants.has(subject)) return { state: "missing" };
      if (base.includes(project)) {
        const matches = labels(project)
          .filter((label) => label.endsWith(date))
          .map((label) => normalize(label.slice(0, -date.length).replace(/[\s|/:\uFF1A]+$/u, "")))
          .filter((name) => name === subject || (variants && methodFamily(name) === methodFamily(subject)));
        if (!matches.length) return { state: "missing" };
        if (matches.length > 1 || matches[0] !== subject) return { state: "conflict" };
      }
      const codes = new Set<string>();
      let missing = false;
      for (const source of sources) {
        const items = matching(source);
        if (items.some((item) => item.subject !== subject)) return { state: "conflict" };
        if (!items.length) missing = true;
        for (const item of items) {
          if (item.invalid) return { state: "partial" };
          if (item.code) codes.add(item.code);
          else if (source !== primary) missing = true;
        }
      }
      if (codes.size > 1) return { state: "conflict" };
      if (missing || !codes.size) return { state: "missing" };
      return { state: "verified", value: [...codes][0] };
    }
    return {
      observe(id: string, value: unknown) {
        if (plan[cursor]?.id !== id) {
          partial = true;
          return;
        }
        cursor++;
        if (!columns[id]) return;
        const rows = records(id, value);
        if (rows) collected.set(id, rows);
        else partial = true;
      },
      result,
      subject: () => matching(primary)[0]?.subject,
    };
  }
  const observed = accumulator();
  let confirmedSubject: string | undefined;
  let trial: Omit<LearningTrial, "caseKey"> | undefined;
  return {
    plan,
    observe: observed.observe,
    result: observed.result,
    verifiedSubject: () => confirmedSubject,
    inferred: !!learned,
    trial: (ownerScope: string): LearningTrial | undefined =>
      trial && { ...trial, caseKey: trialKey(ownerScope, goal, date) },
    async confirm(read: (step: Read) => Promise<unknown>): Promise<ReferenceResult> {
      trial = undefined;
      confirmedSubject = undefined;
      const original = observed.result();
      if (original.state !== "verified") return original;
      // Membership, the task state and even the confirmation can change
      // between calls. Do not publish a replacement found during recheck.
      const current = accumulator();
      for (const step of plan) current.observe(step.id, await read(step));
      const checked = current.result();
      if (checked.state === "verified") {
        if (original.value !== checked.value || observed.subject() !== current.subject()) return { state: "conflict" };
        confirmedSubject = current.subject();
      }
      if (
        method &&
        !variants &&
        primary === task &&
        checked.state === "verified" &&
        (needsMessages || needsEvents) &&
        namesSubject(request, normalize(method.subject))
      ) {
        // The counterfactual is evaluated against both snapshots. Credit
        // only information missing from the primary on both passes.
        const before = observed.result(true),
          after = current.result(true);
        if (before.state === after.state)
          trial = {
            version: 1,
            goal,
            candidate: needsMessages ? (needsEvents ? "messages+events" : "messages") : "events",
            difference: before.state === "missing" ? "gain" : "equal",
            mode: learned ? "applied" : "observed",
          };
      }
      return checked;
    },
  };
}
