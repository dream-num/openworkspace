import { answerBlock } from "@open-workspace/copilot-contracts";
import type { DeviceWork } from "@open-workspace/copilot-contracts";
import { excerpts as evidenceExcerpts, textCost } from "@open-workspace/server-core/models";
import type { OwnProgramMaterial } from "@open-workspace/server-core/own-programs";
import type { AttachmentExcerpt } from "./attachments.ts";
import type { copilotMessages } from "./run-messages.ts";

type Translate = Awaited<ReturnType<typeof copilotMessages>>;
type Conversation = Pick<DeviceWork, "prompt" | "history" | "material">;

/** Only the assistant's choices and forms can fill a reply. Code, pages and actions stay out of it. */
export function questionWithControl(answer: string) {
  const source = answer.trim();
  const start = /^```workspace-(choices|form|view)\s*$/m.exec(source);
  if (!start) return unresolved(source) ? { text: source } : undefined;
  const rest = source.slice(start.index);
  // Some programs put a closing sentence after the choice. Validate the block alone.
  const close = /^```[ \t]*\r?$/m.exec(rest);
  const control = close ? rest.slice(0, close.index + 3) : rest;
  const block = answerBlock(control);
  const text = [source.slice(0, start.index).trim(), rest.slice(control.length).trim()].filter(Boolean).join("\n\n");
  if (block?.kind === "choices" || (block?.kind === "visual" && block.view.kind === "form")) {
    return { text, control };
  }
  // An unfinished form or choice is still private. The owner can answer in words.
  if (start[1] !== "view" || /"kind"\s*:\s*"form"/.test(control)) return { text };
}

export const historyBudget = 1_200;

/** Leave the control intact when the surrounding exchange overflows the history window.
 * Keep roles separate. The full authorized turn remains available through history paging. */
export function questionHistory(previous: { prompt: string; answer: string }, reply: string, budget: number) {
  const question = questionWithControl(previous.answer);
  if (!question?.control) return;
  if (textCost(previous.prompt) + textCost(previous.answer) <= budget)
    return { prompt: previous.prompt, answer: previous.answer };
  const room = budget - textCost(question.control) - 2;
  if (room < 64) return;
  const [prompt, text] = evidenceExcerpts([previous.prompt, question.text], reply, room);
  return { prompt, answer: text ? text + "\n" + question.control : question.control };
}

/** A new message can arrive during generation. Every piece already in the
 * prompt must still be readable and unchanged, including the file revisions. */
export function retainsEvidence(before: string, after: string) {
  if (before === after) return true;
  const original: OwnProgramMaterial = JSON.parse(before);
  const current: OwnProgramMaterial = JSON.parse(after);
  if (original.place !== current.place || JSON.stringify(original.request) !== JSON.stringify(current.request))
    return false;
  const allowed = new Map([...current.pointed, ...current.around].map((item) => [item.id, JSON.stringify(item)]));
  return [...original.pointed, ...original.around].every((item) => allowed.get(item.id) === JSON.stringify(item));
}

function sharedFiles(data: Partial<OwnProgramMaterial>) {
  return [data.request, ...(data.pointed ?? []), ...(data.around ?? [])].flatMap((row) => row?.attachments ?? []);
}

/** A filename alone answers a scope question. Leave other messages and links
 * available, but avoid loading unrelated media again. Never add a file id. */
export function conversationFiles(material: { text: string; attachments: string[] }, prompt: string) {
  const files = sharedFiles(JSON.parse(material.text));
  const selected = new Set(files.filter((file) => file.name === prompt).map((file) => file.id));
  return selected.size ? material.attachments.filter((id) => selected.has(id)) : material.attachments;
}

/** A resumed CLI thread knows its own output, but it never saw the question the server substituted.
 * Carry the visible question next to the sources, without promoting model output to instructions. */
export function conversationMaterial(
  source: string | undefined,
  excerpts: AttachmentExcerpt[] | undefined,
  previous?: { prompt: string; answer: string },
  inlineImages?: string[],
  reply?: { prompt: string; first: boolean; readAgain: string },
) {
  const prior = source && previous ? questionHistory(previous, "", historyBudget) : undefined;
  const followUp = prior && { request: prior.prompt, question: prior.answer };
  if (!excerpts && !followUp && !inlineImages?.length) return source;
  const data = JSON.parse(source ?? "{}");
  // A resumed program may omit the surrounding messages that originally named these images.
  const files = inlineImages?.length ? sharedFiles(data) : [];
  const images = inlineImages?.map((file, index) => ({
    file,
    name: files.find((item) => item.id === file)?.name,
    inputImage: index + 1,
  }));
  // The first answer can defer the visual work using plain text or needsInput JSON.
  // A later retry can have no file name at all. Keep the ordered image mapping intact.
  const refreshImages =
    images?.length &&
    reply &&
    (reply.prompt === reply.readAgain ||
      (reply.first && previous && asksForInput(previous.answer)) ||
      images.some(
        ({ name }) =>
          name && [reply.prompt, followUp?.request, followUp?.question].some((text) => text?.includes(name)),
      ));
  return JSON.stringify({
    ...data,
    excerpts,
    inlineImages: images,
    ...(refreshImages && { refreshImages: true }),
    followUp,
  });
}

// A request for evidence in ordinary prose must not turn into an approvable group post.
function unresolved(text: string) {
  return text.split(/[\n.!?\u3002\uff01\uff1f]/u).some((sentence) => {
    const start = sentence
      .trimStart()
      .replace(/^(?:[-*#> ]+|\d+[.)]\s*)/u, "")
      .slice(0, 160);
    return (
      /^(?:sorry,?\s+)?(?:I|we)\s+(?:still\s+)?(?:can['\u2019]t|cannot|couldn['\u2019]t|was unable to|were unable to|could not)\s+(?:directly\s+)?(?:read|open|access|verify|confirm|complete|determine|find|extract|view|see|inspect)\b/iu.test(
        start,
      ) ||
      /^(?:I|we) (?:still )?need (?:you to|more (?:information|details))\b/iu.test(start) ||
      /^(?:\u62b1\u6b49[\uff0c, ]*)?(?:\u6211|\u76ee\u524d|\u6682\u65f6){0,3}(?:\u672a\u80fd|\u65e0\u6cd5|\u6ca1\u80fd|\u6ca1\u6709|\u672a|\u6ca1)(?:\u76f4\u63a5)?(?:\u8bfb\u53d6|\u8bfb\u5230|\u6253\u5f00|\u83b7\u53d6|\u770b\u5230|\u67e5\u770b|\u786e\u8ba4|\u6838\u5b9e|\u5b8c\u6210|\u8bc6\u522b|\u8bbf\u95ee)/u.test(
        start,
      )
    );
  });
}

function equationMismatch(text: string) {
  // Accept only a complete, isolated equality. Dates, ranges, rounding and compound expressions are ambiguous.
  const simple =
    /(?:^|[\s(\uff08:\uff1a])(\d{1,8})\s*([+\-\xd7*])\s*(\d{1,8})\s*=\s*(\d{1,16})(?=$|\.(?:\s|$)|[)\uff09\uff0c\u3002!\uff01;\uff1b\n])/gu;
  for (const match of text.matchAll(simple)) {
    if (/[+\-\xd7*/\xf7=]\s*$/u.test(text.slice(0, match.index))) continue;
    const [, left, op, right, stated] = match;
    const value = op === "+" ? +left + +right : op === "-" ? +left - +right : +left * +right;
    if (Number.isSafeInteger(value) && value !== +stated)
      return { left, op, right, value, start: match.index + match[0].length - stated.length, length: stated.length };
  }
}

/** Compare like units only. A per-unit limit is a lower bound, not a reason to reject extra capacity. */
function capacityMismatch(sources: string[], answer: string) {
  const per =
    /\u6bcf(?<classifier>[\u8f86\u53f0\u4e2a\u53ea])?(?<group>\p{Script=Han}{1,4}?)\u7684?(?:\u6700\u591a|\u4e0a\u9650|\u9650|\u4ec5|\u53ef|\u80fd|\u81f3\u591a|\u88c5|\u8f7d|\u653e|\u5bb9\u7eb3|\u4e3a|\u6539\u4e3a|\u662f|[ :\uff1a]){0,6}(?<limit>\d{1,7})\s*(?<item>\p{Script=Han})|(?<![\d.,+-])(?<per>\d{1,7})\s+(?<items>[a-z]+)\s+per\s+(?<unit>[a-z]+)\b/giu;
  // The latest statement of each constraint wins. Several different values
  // in that same statement are ambiguous, even if an older one was clear.
  const limits = sources.map((source) => [...source.matchAll(per)]).find((matches) => matches.length) ?? [];
  const last = limits.at(-1);
  if (!last?.groups || limits.some((match) => match[0] !== last[0])) return;
  const units = last.groups;
  const group = units.group ?? units.unit;
  const item = units.item ?? units.items;
  const limit = Number(units.limit ?? units.per);
  if (!limit || group === item) return;
  // An explicit quantity supersedes the old one in an attachment. Ignore the limit itself as a possible total.
  const quantity = new RegExp("(?<![\\d.,])(\\d{1,7})\\s*" + item + (units.group ? "" : "s?\\b"), "giu");
  const amounts =
    sources.map((source) => [...source.replace(per, " ").matchAll(quantity)]).find((matches) => matches.length) ?? [];
  const quantities = new Set(amounts.map((match) => Number(match[1])));
  if (quantities.size !== 1) return;
  const amount = Number(amounts[0][1]);
  const label = units.classifier
    ? "(?:" + units.classifier + "(?:" + group + ")?|" + group + ")"
    : units.group
      ? "(?:\\u8f86|\\u53f0|\\u4e2a|\\u53ea)?" + group
      : group + "s?\\b";
  const reserveEnd = "\\u5907\\u7528(?:" + group + ")?(?!\\p{Script=Han})";
  const spare = units.group
    ? new RegExp(
        "(?<![\\d.,])(\\d{1,4}|\\u4e00)\\s*(?:" +
          label +
          "|[\\u8f86\\u53f0\\u4e2a\\u53ea]?\\u7a7a" +
          group +
          "|[\\u8f86\\u53f0\\u4e2a\\u53ea])" +
          reserveEnd,
        "iu",
      )
    : new RegExp("(?<![\\d.,])(\\d{1,4}|one)\\s+(?:empty\\s+)?spare\\s+" + label, "iu");
  let reserve = 0;
  let classifier: string | undefined = units.classifier;
  for (const source of sources) {
    if (
      /(?:\u53d6\u6d88|\u4e0d\u7559|\u4e0d\u8981|\u65e0\u9700|\u4e0d\u9700).{0,5}\u5907\u7528|\b(?:no|without|cancel the) spare/iu.test(
        source,
      )
    )
      break;
    const match = spare.exec(source);
    if (match) {
      if (spare.test(source.slice(match.index + match[0].length))) return;
      classifier ??= match[0].match(/[\u8f86\u53f0\u4e2a\u53ea]/u)?.[0];
      reserve = /^(?:\u4e00|one)$/iu.test(match[1]) ? 1 : Number(match[1]);
      break;
    }
    // Starting a complete calculation does not carry over a previous reserve.
    if (source.match(per) && source.replace(per, " ").match(quantity) && !continues(source)) break;
  }
  const number = "(?<![\\d.,])(\\d{1,7})\\s*";
  const groups = new RegExp(number + label, "giu");
  const claims = [...answer.matchAll(groups)];
  const totals = claims.filter((claim) =>
    /(?:\u603b\u8ba1|\u5408\u8ba1|\u5171\u9700|\u4e00\u5171|\u5171|\u603b\u5171|\u81f3\u5c11|\u9700\u8981|\u5206(?:\u4e3a|\u6210)?|\u603b\u6570|total|need|requires?)\s*[:\uff1a]?\s*$/iu.test(
      answer.slice(Math.max(0, claim.index - 24), claim.index),
    ),
  );
  // A phrase like "five including one spare" states a total without a prefix.
  // Infer a missing classifier only for one unambiguous count. An earlier
  // proposal and its replacement can use different styles in the same answer.
  if (!totals.length && units.group && reserve) {
    const counted = classifier ? "(?:" + label + "|" + classifier + ")" : label;
    const inclusive = new RegExp(
      number +
        counted +
        "\\s*(?:[(\\uff08]\\s*)?(?:\\u542b|\\u5305\\u62ec)\\s*(?:(?:\\d{1,4}|\\u4e00)\\s*)?(?:" +
        counted +
        "\\s*)?" +
        reserveEnd,
      "gu",
    );
    // A table and its summary may repeat the same inclusive count.
    const compact = [...answer.matchAll(inclusive)];
    if (compact.length && !new RegExp(number + counted, "u").test(answer.replace(inclusive, " "))) {
      totals.push(...compact);
    }
  }
  const count = totals[0];
  if (!count || totals.some((claim) => claim[1] !== count[1])) return;
  if (/\b(?:first|another|more|additional|remaining)\b|\u5148\u7528|\u9996\u6279|\u518d\u52a0/iu.test(answer)) return;
  // A sufficient total can still claim more full groups than the available stock can fill.
  const full = units.group
    ? new RegExp("(?:^|[\\u3002\\uff0c,\\n])\\s*\\u6ee1\\u8f7d\\s*(\\d{1,7})\\s*" + label, "iu")
    : new RegExp("(?:^|[.,\\n])\\s*(\\d{1,7})\\s+full\\s+" + label, "iu");
  const loaded = Number(full.exec(answer)?.[1]);
  if (loaded <= Number(count[1]) && loaded * limit > amount) return { loaded, amount, limit };
  // A count of loaded units may exclude a separate reserve.
  if (
    reserve &&
    /\u5206(?:\u4e3a|\u6210)?\s*$/u.test(answer.slice(0, count.index)) &&
    !/(?:\u542b|\u5305\u62ec).{0,12}\u5907\u7528/u.test(answer)
  )
    return;
  const minimum = Math.ceil(amount / limit) + reserve;
  if (Number(count[1]) < minimum) return { amount, limit, reserve, minimum };
}

function choices(question: string, first: string, second: string) {
  return [question, "\x60\x60\x60workspace-choices", first, second, "\x60\x60\x60"].join("\n");
}

function continues(text: string) {
  return /(?:\b(?:same|previous|earlier|keep|continue|as before)\b|\u6cbf\u7528|\u4fdd\u7559|\u521a\u624d|\u4e0a\u6b21|\u7ee7\u7eed|\u4e0d\u53d8)/iu.test(
    text,
  );
}

const newTask =
  /\b(?:new task|another project|start over)\b|\u65b0\u4efb\u52a1|\u53e6\u4e00\u6279|\u91cd\u65b0\u5f00\u59cb/iu;

function asksForInput(answer: string) {
  if (questionWithControl(answer) || /[?\uff1f]\s*$/u.test(answer)) return true;
  const json = answer.trim().replace(/^\x60{3}(?:json)?\s*|\s*\x60{3}$/gi, "");
  if (!json.startsWith("{")) return false;
  try {
    const question = JSON.parse(json)?.needsInput;
    return typeof question === "string" && !!question.trim();
  } catch {
    return false;
  }
}

// Repeated retries still address the original request. Stop at an edit or any other reply.
function reviewRequest(work: Conversation, t: Translate) {
  let request = work.prompt;
  let index = work.history.length;
  while (index > 0) {
    const prior = work.history[index - 1];
    const alternative =
      request === t("copilot.review.readAgain") ? t("copilot.review.partial") : t("copilot.review.showInputs");
    if (request.includes("\n") || !prior.answer.endsWith(choices("", request, alternative))) break;
    request = prior.prompt;
    index--;
  }
  const earlier: string[] = [];
  let connected = continues(request);
  if (!newTask.test(request)) {
    // A short selection or form answer often repeats none of the original
    // terms. A control links the turns, but only user text supplies facts.
    for (const prior of work.history.slice(Math.max(0, index - 8), index).toReversed()) {
      const reply = prior.answer === t("copilot.review.narrow") || asksForInput(prior.answer);
      if (!connected && !reply && earlier.length && !continues(earlier.at(-1)!)) break;
      if (!earlier.length && reply) connected = true;
      earlier.push(prior.prompt);
      if (newTask.test(prior.prompt)) break;
    }
  }
  return { request, earlier, connected };
}

export function reviewAnswer(
  work: Conversation,
  answer: string,
  t: Translate,
  reads: ReadonlySet<string> = new Set(),
  failedRead = false,
) {
  const text = answer.trim();
  if (/^\x60\x60\x60workspace-(choices|form|view)\s*$/m.test(text) || /"needsInput"\s*:/.test(text)) return;
  const clean = text.replaceAll("**", "");
  const equation = equationMismatch(text);
  const material: Partial<OwnProgramMaterial> & { excerpts?: AttachmentExcerpt[] } = JSON.parse(work.material ?? "{}");
  const { request, earlier, connected } = reviewRequest(work, t);
  const missing = material.excerpts?.some(
    (entry) => !entry.excerpt && !!entry.name && request.includes(entry.name) && !reads.has(entry.file),
  );
  const acceptedGaps = request === t("copilot.review.partial");
  if (!acceptedGaps && (text === t("copilot.lookup.unverified") || text === t("copilot.chat.repeated")))
    return choices(text, t("copilot.review.readAgain"), t("copilot.review.partial"));
  if (!acceptedGaps && (missing || failedRead)) {
    return choices(
      t(missing ? "copilot.review.file" : "copilot.lookup.unverified"),
      t("copilot.review.readAgain"),
      t("copilot.review.partial"),
    );
  }
  // Only consult earlier evidence for an explicit calculation or continuation. A prior task may use similar units.
  const related =
    connected ||
    /(?:\b(?:total|calculate|recalculate|how many|spare|capacity)\b|\u603b\u6570|\u5907\u7528|\u91cd\u7b97|\u6838\u7b97|\u8ba1\u7b97|\u591a\u5c11|\u51e0\u8f86)/iu.test(
      request,
    );
  const evidence = related
    ? [
        ...(material.excerpts ?? []).map((file) => file.excerpt),
        ...(material.pointed?.length ? material.pointed : (material.around ?? []).slice(-1)).map((item) => item.text),
      ]
    : [];
  const sources = related ? [request, ...earlier, evidence.join("\n")] : [request];
  const capacity = capacityMismatch(sources, clean);
  const revise = (calculation: string) => t("copilot.review.recalculate", { calculation });
  if (capacity) {
    if (capacity.loaded !== undefined) {
      const { loaded, limit, amount } = capacity;
      const calculation = loaded + " \u00d7 " + limit + " = " + loaded * limit + " > " + amount;
      return choices(
        calculation + "\n" + t("copilot.review.missing"),
        revise(calculation),
        t("copilot.review.showInputs"),
      );
    }
    const { amount, limit, reserve, minimum } = capacity;
    const calculation = "\u2308" + amount + " \u00f7 " + limit + "\u2309 + " + reserve + " = " + minimum;
    return choices(
      t("copilot.review.capacity", { amount, limit, reserve, minimum }),
      revise(calculation),
      t("copilot.review.showInputs"),
    );
  }
  if (equation) {
    const { left, op, right, value, start, length } = equation;
    const choice = revise([left, op, right, "=", value].join(" "));
    const question = choices(
      t("copilot.review.equation", { left, op, right, value }),
      choice,
      t("copilot.review.showInputs"),
    );
    // Some programs repeat the literal transcription even after the owner selected the correction.
    // Change only the exact equality they accepted. A second discrepancy still requires review.
    if (work.prompt === choice && work.history.at(-1)?.answer === question) {
      const fixed = text.slice(0, start) + value + text.slice(start + length);
      if (!equationMismatch(fixed) && !unresolved(fixed)) return fixed;
    }
    return question;
  }
  if (!text || (!acceptedGaps && unresolved(clean))) {
    const question = t("copilot.review.missing");
    return choices(
      text ? text + "\n\n" + question : question,
      t("copilot.review.readAgain"),
      t("copilot.review.partial"),
    );
  }
}
