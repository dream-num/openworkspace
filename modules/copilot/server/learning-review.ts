import { createHash } from "node:crypto";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import { knowledgeMappingCapabilities } from "@open-workspace/core/knowledge";
import type { TopicSuggestions } from "@open-workspace/core/knowledge";
import { administers } from "@open-workspace/core/organization";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { ReportFormat } from "./agent.ts";
import type { Assets } from "./assets.ts";
import { dayOf } from "./hours.ts";
import { declinesMemory, preferenceText } from "./memory-request.ts";
import type { CopilotRepository, StoredNotice, StoredRun, StoredWork } from "./repository.ts";
import type { Routine } from "./work.ts";

export const preferenceWindow = 30 * 86_400_000;
// Only a followed, unqualified veto changes proactive suggestions. No private
// text or other notes are sent to the proposal engine.
export function skipsSchedules(notes: readonly { followed: boolean; text: string }[]) {
  return notes.some(
    (note) =>
      note.followed &&
      /^(?:(?:please )?(?:do not|don't|never) (?:suggest|recommend|propose) (?:scheduled|recurring|weekly) (?:flows|workflows|automations)|(?:\u8bf7)?(?:\u4e0d\u8981|\u522b)(?:\u518d)?(?:\u63a8\u8350|\u5efa\u8bae)(?:\u5b9a\u65f6|\u5468\u671f\u6027)(?:\u6d41\u7a0b|flow))[.!\u3002\uff01]?$/iu.test(
        note.text.trim(),
      ),
  );
}
const fingerprint = (parts: string[]) => createHash("sha256").update(JSON.stringify(parts)).digest("hex");
const scan = "models.learning.proposals.scan";
const topics = knowledgeMappingCapabilities.suggestions.id;

export interface LearningReview {
  day?: string;
  preferences?: { key: string; slot?: string; observations: { day: string; at: number; run: string }[] }[];
}

// A suggestion quotes a person's own short first-person statement. Never infer a standing
// instruction from a tool result, quoted email, document, or one-off exception.
export function preferenceOf(prompt: string) {
  return declinesMemory(prompt) ? undefined : preferenceSubject(prompt);
}

export function preferenceSubject(prompt: string) {
  const text = prompt.trim();
  if (text.length > 600 || /[\n\r<>@\x60"\u201c\u201d]|:\/\//u.test(text)) return;
  const sentence = text.split(/(?<=[.!?\u3002\uff01\uff1f])\s*/u)[0];
  if (
    sentence.length > 160 ||
    !/^(?:I prefer |I like my |\u6211(?:\u66f4)?(?:\u559c\u6b22|\u4e60\u60ef|\u504f\u597d))/iu.test(sentence)
  )
    return;
  if (
    /[?\uff1f]|\b(?:today|this (?:time|week|month|project|task)|(?:for|during|in) (?:this|that|the next)|only for|just for|for now|temporarily|except|unless|password|secret|token|api key)\b|\u4eca\u5929|\u4eca\u65e5|\u8fd9(?:\u6b21|\u5468|\u573a|\u4e2a(?:\u9879\u76ee|\u4f1a\u8bae|\u4efb\u52a1))|\u672c(?:\u5468|\u6b21|\u573a|\u6708)|\u4e34\u65f6|\u5bc6\u7801|\u5bc6\u94a5/iu.test(
      text,
    )
  )
    return;
  return sentence;
}

const scopedOrder =
  /^(?:Begin|Start) (?:each|every) ([a-z]{2,20} report) with the heading ([A-Z][A-Z0-9-]{1,30}) and (?:list|put) ([a-z ]{2,40}) before ([a-z ]{2,40})\.?$/u;

/** Only an explicit request for a single known preference can preselect a save. */
export function literalPreference(prompt: string) {
  const text = /^(?:please remember this|remember this|\u8bf7\u8bb0\u4f4f)[:\uff1a]\s*(.+)$/iu.exec(prompt.trim())?.[1];
  if (text && (preferenceOf(text) === text || scopedOrder.test(text))) return text;
}

export function reportRequest(prompt: string) {
  return /\b(?:write|draft|prepare|compose)\b.{0,60}\b(?:report|update|summary|briefing|recap)\b|\u5199.{0,16}(?:\u62a5\u544a|\u5468\u62a5|\u65e5\u62a5|\u6708\u62a5|\u603b\u7ed3)/iu.test(
    prompt,
  );
}

/** Only one literal layout preference can constrain a private report.
 * Scope, conflicting instructions and other memories stay out of the editor. */
export function reportHeading(prompt: string, notes: readonly { text: string; followed: boolean }[]) {
  return reportLayout(prompt, notes)?.heading;
}

export function reportLayout(prompt: string, notes: readonly { text: string; followed: boolean }[]) {
  if (!reportRequest(prompt)) return;
  // Negated facts such as a payment that has not arrived are still report
  // material. Treat a negation in the request itself as an override.
  const request = prompt.split(/[.!?\u3002\uff1a:\n]/u, 1)[0];
  if (/\b(?:no|not|first|without)\b|\u5148/iu.test(request)) return;
  // A format explicitly requested for this draft wins without changing any note.
  if (!/\b(?:don't|ignore|avoid|omit|skip)\b|\u4e0d\u8981|\u4e0d\u7528/iu.test(request)) {
    if (/\b(?:as|in|using) (?:a )?table\b|\u7528\u8868\u683c/iu.test(request)) return { format: "table" as const };
    if (/\b(?:in|using|with) bullet points\b|\u7528\u8981\u70b9/iu.test(request)) return { format: "bullets" as const };
    if (/\b(?:as|in|using) a numbered list\b|\u7528\u7f16\u53f7\u5217\u8868/iu.test(request))
      return { format: "numbered" as const };
    if (/\b(?:in|on) one line\b|\u7528\u4e00\u53e5\u8bdd/iu.test(request)) return { format: "line" as const };
  }
  if (
    /\b(?:instead|headings?|title|format|start|begin|ignore|omit|skip|don't|do not|table|json|template|verbatim|paragraph|sentence)\b|\u4e0d\u8981|\u4e0d\u7528|\u683c\u5f0f|\u6807\u9898|\u8868\u683c|\u6a21\u677f/iu.test(
      prompt,
    )
  )
    return;
  const formats = new Set<ReportFormat>();
  const subject = normalized(request).replace(/\b(updates|reports|reviews)\b/gu, (word) => word.slice(0, -1));
  for (const note of notes) {
    const choice = note.followed && formatChoice(preferenceText(note.text));
    if (!choice) continue;
    if (
      /\p{Script=Han}/u.test(choice.subject)
        ? request.includes(choice.subject)
        : (" " + subject + " ").includes(" " + choice.subject + " ")
    )
      formats.add(choice.format);
  }
  const format = formats.size === 1 ? [...formats][0] : undefined;
  const layouts = notes.filter((note) => {
    if (!note.followed || !/\b(?:heading|title|section)s?\b|\u6807\u9898/iu.test(note.text)) return false;
    const rule = scopedOrder.exec(note.text);
    return !rule || request.toLowerCase().includes(rule[1]);
  });
  // A rule scoped to one kind of report cannot be reused for other kinds.
  // The topic names guide ordering only. They never supply report facts.
  if (layouts.length === 1) {
    const rule = scopedOrder.exec(layouts[0].text);
    if (
      rule &&
      prompt
        .toLowerCase()
        .split(/[.!?:\n]/u, 1)[0]
        .includes(rule[1])
    ) {
      return { heading: rule[2], priority: rule[3] + " before " + rule[4], format };
    }
  }
  const labels = new Set(layouts.map((note) => preferenceHeading(note.text)));
  if (labels.size === 1 && !labels.has(undefined)) return { heading: [...labels][0], format };
  if (format) return { format };
}

export function preferenceHeading(value: string) {
  const text = preferenceText(value);
  if (preferenceOf(text) !== text) return;
  const english =
    /^(?:I prefer the |I like my )(?:heading|section title) ([A-Z][A-Z0-9-]{1,30}(?: [A-Z][A-Z0-9-]{1,30}){0,2}) (?:first|before (?:ordinary |routine |regular |other )?(?:updates|progress|items|news)|before good news)\.?$/u;
  const chinese =
    /^\u6211(?:\u66f4)?(?:\u559c\u6b22|\u4e60\u60ef|\u504f\u597d)\u5148\u7528([\p{Script=Han}A-Z]{2,12})\u4f5c\u4e3a\u6807\u9898\u3002?$/u;
  return english.exec(text)?.[1] ?? chinese.exec(text)?.[1];
}

function formatChoice(text: string): { subject: string; format: ReportFormat } | undefined {
  const chinese =
    /^\u6211(?:\u66f4)?(?:\u559c\u6b22|\u4e60\u60ef|\u504f\u597d)\u7528(\u8868\u683c|\u8981\u70b9|\u7f16\u53f7\u5217\u8868|\u4e00\u53e5\u8bdd)(?:\u5199|\u6574\u7406|\u5448\u73b0)([\p{Script=Han}A-Za-z]{0,24}(?:\u5468\u62a5|\u65e5\u62a5|\u6708\u62a5|\u62a5\u544a|\u603b\u7ed3))\u3002?$/u.exec(
      text,
    );
  if (chinese) {
    const [, style, subject] = chinese;
    if (style === "\u8868\u683c") return { subject, format: "table" };
    if (style === "\u8981\u70b9") return { subject, format: "bullets" };
    if (style === "\u7f16\u53f7\u5217\u8868") return { subject, format: "numbered" };
    return { subject, format: "line" };
  }
  const match =
    /^I prefer (tables?|a table|bullet points|numbered lists|two short paragraphs|a one-line summary|a short conclusion) (?:for|in my) ([\p{L} -]{2,64})\.?$/iu.exec(
      text,
    );
  if (!match) return;
  const subject = normalized(match[2]).replace(/\b(updates|reports|reviews)$/u, (word) => word.slice(0, -1));
  switch (match[1].toLowerCase()) {
    case "bullet points":
      return { subject, format: "bullets" };
    case "numbered lists":
      return { subject, format: "numbered" };
    case "two short paragraphs":
      return { subject, format: "paragraphs" };
    case "a one-line summary":
      return { subject, format: "line" };
    case "a short conclusion":
      return { subject, format: "conclusion" };
    default:
      return { subject, format: "table" };
  }
}

/** Do not mistake the subject of a personal preference for a new task. */
export function preferenceDeclaration(prompt: string) {
  const phrase = preferenceSubject(prompt);
  if (!phrase || !preferenceSlot(phrase)) return false;
  const rest = prompt.trim().slice(phrase.length).trim();
  if (!rest) return true;
  // A privacy instruction can follow the preference. It must occupy the
  // entire remainder so a separate task never bypasses tool safeguards.
  return (
    declinesMemory(rest) &&
    /^(?:(?:please )?(?:do not|don't|never) (?:remember|save|store|record|retain|keep) (?:this|that|it|my (?:[\p{L}-]+ )?preferences?)|(?:\u4e0d\u8981|\u522b|\u52ff)(?:\u4fdd\u5b58|\u8bb0\u4f4f|\u8bb0\u5f55)(?:\u6211\u7684)?(?:\u5199\u4f5c|\u683c\u5f0f|\u4e2a\u4eba)?\u504f\u597d)[.!\u3002\uff01]?$/iu.test(
      rest,
    )
  );
}

// Only mutually exclusive formats for the same subject compete. A choice for
// one team's updates must not cancel a preference for another team's updates.
export function preferenceSlot(value: string) {
  const text = preferenceText(value);
  if (preferenceHeading(text)) return "heading";
  const choice = formatChoice(text);
  if (choice) return "format:" + choice.subject;
  if (
    /^I prefer (?:short|brief|concise|long|detailed) (?:answers|responses|replies)\.?$/iu.test(text) ||
    /^\u6211(?:\u66f4)?(?:\u559c\u6b22|\u4e60\u60ef|\u504f\u597d)(?:\u7b80\u77ed|\u7b80\u6d01|\u8be6\u7ec6)(?:\u7684)?(?:\u56de\u590d|\u56de\u7b54)\u3002?$/u.test(
      text,
    )
  )
    return "reply-length";
  const order = scopedOrder.exec(text);
  if (order) return "order:" + order[1];
}

export function normalized(text: string) {
  const heading = preferenceHeading(text);
  return heading
    ? "heading:" + heading
    : text
        .normalize("NFKC")
        .toLowerCase()
        .replace(/[\s.!?\u3002]+$/u, "")
        .replace(/\s+/gu, " ");
}

export function observePreference(
  work: StoredWork,
  run: StoredRun,
  phrase: string,
  zone: string,
): StoredWork | undefined {
  if (work.stoppedAt !== undefined) return;
  const at = run.endedAt ?? run.startedAt;
  const day = dayOf(at, zone);
  const key = fingerprint([work.workspace, work.person, normalized(phrase)]);
  const preferences = work.learning?.preferences ?? [];
  const scope = preferenceSlot(phrase);
  const slot = scope && fingerprint([work.workspace, work.person, scope]);
  if (declinesMemory(run.prompt)) {
    const kept = preferences.filter((item) => item.key !== key && (!slot || item.slot !== slot));
    if (kept.length === preferences.length) return;
    return { ...work, learning: { ...work.learning, preferences: kept } };
  }
  const prior = preferences.find((item) => item.key === key);
  const observations = (prior?.observations ?? []).filter((o) => at - o.at < preferenceWindow && o.day !== day);
  observations.push({ day, at, run: run.id });
  return {
    ...work,
    learning: {
      ...work.learning,
      preferences: [
        { key, slot, observations: observations.slice(-3) },
        ...preferences.filter((item) => item.key !== key && (!slot || slot !== item.slot)),
      ].slice(0, 12),
    },
  };
}

/** Only opaque turn identifiers are retained. A removed conversation can no longer supply a preference. */
export async function currentPreference(repository: CopilotRepository, context: ExecutionContext, ids: string[]) {
  if (ids.length !== 3) return;
  let phrase: string | undefined;
  let first = Infinity;
  for (const id of ids) {
    const run = await repository.run(context.workspace, id);
    if (!run || run.user !== context.actor.id || run.state !== "done" || run.context || run.target) return;
    first = Math.min(first, run.startedAt);
    const text = preferenceOf(run.prompt);
    if (!text || (phrase && normalized(phrase) !== normalized(text))) return;
    phrase = text;
  }
  if (!phrase) return;
  const key = normalized(phrase);
  const work = await repository.work(context.workspace, context.actor.id);
  const active = work?.learning?.preferences?.find(
    (item) => item.key === fingerprint([context.workspace, context.actor.id, key]),
  );
  if (!active || active.observations.length < 3 || !active.observations.some((o) => ids.includes(o.run))) return;
  const notes = await repository.notes(context.workspace, context.actor.id);
  // A correction after these observations supersedes the old suggestion.
  const slot = preferenceSlot(phrase);
  if (slot && notes.some((note) => note.followed && note.updatedAt >= first && preferenceSlot(note.text) === slot))
    return;
  if (!notes.some((note) => normalized(preferenceText(note.text)) === key)) return phrase;
}

export function learningReview(options: {
  assets?: Assets;
  repository: CopilotRepository;
  registry: Pick<CapabilityRegistry, "definitions" | "agentDecision" | "check" | "execute">;
  acting(context: ExecutionContext): Promise<ExecutionContext>;
  memory(context: ExecutionContext): Promise<boolean>;
  session(person: string): string;
  deliver(context: ExecutionContext, notice: StoredNotice): Promise<void>;
  change(
    workspace: string,
    person: string,
    change: (work: StoredWork) => StoredWork | undefined,
  ): Promise<StoredWork | undefined>;
}): Routine {
  const { repository, registry } = options;
  const localDay = (context: ExecutionContext, at: number) => dayOf(at, context.localization?.timeZone ?? "UTC");
  return {
    id: "learningReview",
    automaticOnly: true,
    async due(context, at) {
      if (context.role === "guest" || context.actor.kind !== "person") return false;
      return (await repository.work(context.workspace, context.actor.id))?.learning?.day !== localDay(context, at);
    },
    async run(context, at, signal) {
      const person = context.actor.id;
      const day = localDay(context, at);
      const definitions = registry.definitions();
      const acting = await options.acting(context);
      const call = async <T>(id: string, input = {}): Promise<T | undefined> => {
        const def = definitions.find((entry) => entry.id === id);
        if (!def || signal.aborted || (await registry.agentDecision(acting, def)).decision !== "allowed") return;
        try {
          if ((await registry.check(id, input, acting)).refusal) return;
          return (await registry.execute(id, input, acting)) as T;
        } catch (error) {
          // Optional modules and agent rules vary by organization. Never request an exception for a scan.
          if (
            !isWorkspaceError(error) ||
            !["forbidden", "not_enabled", "not_configured", "not_found"].includes(error.code)
          )
            throw error;
        }
      };
      // Claim once for this local day across event and scheduled wakes, including concurrent workers.
      let claimed = false;
      const work = await options.change(context.workspace, person, (current) => {
        claimed = current.learning?.day !== day && current.stoppedAt === undefined;
        if (claimed) return { ...current, learning: { ...current.learning, day } };
      });
      if (!claimed || signal.aborted) return;
      const noticeId = (kind: string, key: string) => "learning-" + fingerprint([context.workspace, person, kind, key]);
      const offer = (kind: "memory" | "knowledge" | "skill" | "assets", key: string, runs?: string[]) =>
        options.deliver(context, {
          id: noticeId(kind, key),
          at,
          kind: "work",
          learning: kind,
          ...(runs && { preferenceRuns: runs }),
        });
      if (work) {
        const status = await options.assets?.revalidate(context, work, options.change);
        if (status) await offer("assets", status);
      }
      const notes = (await options.memory(context)) ? await repository.notes(context.workspace, person) : [];
      const vetoes = notes.filter((note) => skipsSchedules([note]));
      const held = vetoes.length
        ? await options.assets?.blocked(
            context,
            "memory",
            vetoes.map((note) => note.id),
          )
        : undefined;
      const skipSchedules = vetoes.some((note) => !held?.has(note.id));
      const result = await call<{ created: LearningProposalRecord[]; reviewKeys?: string[] }>(
        scan,
        skipSchedules ? { skipSchedules } : {},
      );
      if (result?.reviewKeys?.length) {
        const key = fingerprint(result.reviewKeys.sort());
        if (!(await repository.notice(context.workspace, options.session(person), noticeId("assets", key))))
          await offer("assets", key);
      }
      const paired = new Set(result?.created.map((p) => p.draftPayload.companionSkillId));
      const skills = result?.created.filter((p) => p.kind === "skill" && !paired.has(p.id));
      if (skills?.length)
        await offer(
          "skill",
          skills
            .map((p) => p.id)
            .sort()
            .join(","),
        );
      if (administers(context.role)) {
        const page = await call<TopicSuggestions>(topics);
        if (page?.suggestions.length)
          await offer("knowledge", fingerprint(page.suggestions.map((item) => item.label).sort()));
      }
      const candidates = work?.learning?.preferences?.filter((entry) => entry.observations.length >= 3);
      if (!candidates?.length || !(await options.memory(context))) return;
      const mine = await call<{ structureCaptureEnabled: boolean }>("models.learning.notice.get");
      if (!mine?.structureCaptureEnabled) return;
      for (const entry of candidates) {
        const ids = entry.observations
          .filter((o) => at - o.at < preferenceWindow && o.at > (work?.conversationClearedAt ?? 0))
          .map((o) => o.run);
        if (signal.aborted || ids.length < 3) continue;
        if (await repository.notice(context.workspace, options.session(person), noticeId("memory", entry.key)))
          continue;
        if (await currentPreference(repository, context, ids)) {
          await offer("memory", entry.key, ids);
          break;
        }
      }
    },
  };
}
