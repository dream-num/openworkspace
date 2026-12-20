import { evidenceLinks } from "./search-evidence.ts";

const urlPattern = /https?:\/\/[^\s<>"'\x60\\()[\]\u3002\uff0c\uff08\uff09\uff1b\u3010\u3011]+/giu;
const identifier = /\b[A-Z][A-Z0-9]{0,15}[-_/]\d[\w-]*\b/g;
const currency = /\b(?:USD|GBP|CNY|JPY|EUR|AUD|INR|CAD|RMB)\b|\u4eba\u6c11\u5e01|\u7f8e\u5143|\u6b27\u5143|\u82f1\u9551|\u65e5\u5143|[$¥£€]|(?<=\d)\s*\u5143/giu;

function amounts(text: string) {
  const values = text.replaceAll(urlPattern, " ").replaceAll(identifier, " ")
    .replace(/#\/file\/[\w-]+|[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}/gi, " ")
    .replace(/^\s*\d+[.)]\s+/gm, "").replace(/(\d{4})-(\d\d)-(\d\d)T?/g, "$1 $2 $3 ")
    .replace(/\b(\d\d):(\d\d)(?::\d\d(?:\.\d+)?)?Z?\b/g, "$1 $2")
    .replace(/(\d+(?:\.\d+)?)\s*\u4e07/g, (_, number) => String(Number(number) * 10_000));
  return [...values.replace(/(\d),(?=\d{3}\b)/g, "$1").matchAll(/(?<![\w.])[-\u2212]?\d+(?:\.\d+)?(?!\w)/g)]
    .map(match => Number(match[0].replace("\u2212", "-"))).filter(Number.isFinite);
}

/** Count commitments against a gross balance only. An available/net field may
 * already exclude them, and an explicit request for gross capacity must not double-charge them. */
function capacityCommitments(head: unknown[], prompt: string) {
  const headers = head.map(cell => typeof cell === "string" ? cell.trim().toLowerCase().replace(/[-_]+/g, " ") : "");
  const available = /\b(?:available|availability|remaining|uncommitted|spare|free|surplus|shortfall|shortage|left over)\b|\u53ef\u7528|\u7a7a\u4f59|\u5269\u4f59|\u7f3a\u53e3|\u7ed3\u4f59/iu;
  if (!available.test(prompt) || headers.some(title => available.test(title) || /^net\b/.test(title))) return new Set<number>();
  const gross = /^(?:on hand|gross|capacity|total capacity|total|balance|stock|supply|\u603b\u91cf|\u603b\u5bb9\u91cf|\u5e93\u5b58|\u5728\u5e93|\u4f59\u989d)$/u;
  const commitments = new Set<number>();
  if (headers.filter(title => gross.test(title)).length !== 1) return commitments;
  const occupied = /^(?:(?:already )?(?:pre ?allocated|allocated|reserved|committed|earmarked|booked|encumbered)(?: (?:amount|units|capacity|quantity))?|\u5df2?(?:\u9884\u5206\u914d|\u5206\u914d|\u5360\u7528|\u9884\u8ba2|\u9501\u5b9a|\u9884\u7559|\u627f\u8bfa)(?:\u91cf|\u6570)?)$/u;
  for (const [index, title] of headers.entries()) {
    if (occupied.test(title)) commitments.add(index);
  }
  return commitments;
}

/** A table can establish counts without containing any numeric cells. Only use complete rows,
 * and keep computed frequencies separate from the original quantities. */
export function tableFacts(values: unknown[], prompt: string) {
  const derived = new Set<number>();
  const deductions: number[][] = [];
  const [head, ...rows] = values;
  if (!Array.isArray(head) || !rows.length || head.length > 128 || rows.length > 1000 ||
    !rows.every(row => Array.isArray(row) && row.length === head.length)) return { derived, deductions };
  const commitments = capacityCommitments(head, prompt);
  const words = prompt.toLowerCase();
  const distinct = /\b(?:unique|distinct|deduplicate)\b|\u53bb\u91cd|\u4e0d\u91cd\u590d/iu.test(prompt);
  const keys: number[] = [];
  const filters = new Map<number, Set<string>>();
  for (const [index, title] of head.entries()) {
    if (typeof title !== "string" || !title.trim()) continue;
    const cells = rows.flatMap(row => Array.isArray(row) ? [row[index]] : []);
    if (cells.every(cell => typeof cell === "string" && cell.trim())) {
      const counts = new Map<string, number>();
      for (const cell of cells) counts.set(cell, (counts.get(cell) ?? 0) + 1);
      const named = [...counts.keys()].filter(value => words.includes(value.toLowerCase()));
      const column = words.includes(title.toLowerCase());
      if (distinct && column && !named.length) keys.push(index);
      const included = named.filter(value => {
        const at = words.indexOf(value.toLowerCase());
        return !/(?:\b(?:not|except|exclude|excluding|without)\s+(?:the )?|\u6392\u9664|\u4e0d\u542b|\u4e0d\u8ba1)\s*$/u.test(words.slice(0, at)) &&
          !/^\s*(?:\u4e0d\u7b97|\u4e0d\u8ba1|\u9664\u5916|\u6392\u9664)/u.test(words.slice(at + value.length));
      });
      if (included.length) filters.set(index, new Set(included));
      if (distinct) continue;
      const selected = new Set(named.length ? included : column ? counts.keys() : []);
      for (const [value, count] of counts) {
        if (!selected.has(value)) continue;
        derived.add(rows.length);
        derived.add(count);
        derived.add(100 * count / rows.length);
      }
    }
    // Require arithmetic support for explicit deductions, including when the model quotes
    // the column verbatim but then silently drops it from its own calculation.
    const label = title.trim().toLowerCase();
    const at = words.indexOf(label);
    if (label.length < 2 || !cells.every(cell => Number.isSafeInteger(cell) && cell >= 0)) continue;
    if (commitments.has(index) || at >= 0 && /(?:\b(?:deduct(?:ing)?|subtract(?:ing)?|minus|less|without (?:using|spending|drawing on|touching))\s+(?:the\s+)?|\u6263\u9664|\u6263\u51cf|\u51cf\u53bb|\u4e0d\u52a8\u7528|\u4e0d\u4f7f\u7528)\s*$/u.test(words.slice(0, at))) {
      const positive = cells.filter(n => n > 0);
      if (positive.length) deductions.push(positive);
    }
  }
  // A single named key has an unambiguous distinct count. Match exact category values
  // within each column and intersect filters before counting that key.
  if (!distinct && filters.size > 1 && [...filters.values()].every(set => set.size === 1)) {
    const conditions = [...filters];
    derived.add(rows.filter(row => Array.isArray(row) && conditions.every(([index, options]) => options.has(row[index]))).length);
  }
  if (keys.length === 1) {
    const unique = new Set<string>();
    const conditions = [...filters];
    for (const row of rows) {
      if (Array.isArray(row) && conditions.every(([index, options]) => options.has(row[index]))) unique.add(row[keys[0]]);
    }
    derived.add(unique.size);
  }
  return { derived, deductions };
}

function provesDeductions(text: string, columns: number[][]) {
  const terms: number[] = [];
  // No expression evaluation. Accept additive ledgers with an explicit result, by row or by column.
  const plain = text.replaceAll("*", "").replaceAll("\u2212", "-").replace(/(\d),(?=\d{3}\b)/g, "$1");
  for (const line of plain.split(/\r?\n/)) {
    if (line.length > 1000) return false;
    const equation = /(?:^|[^\d.+*/%-])(\d+(?:\s*[+-]\s*\d+)+)\s*=\s*(-?\d+)(?![\d.]\d)/g;
    for (const match of line.matchAll(equation)) {
      const operands = match[1].replaceAll(/\s/g, "").match(/[+-]?\d+/g)!.map(Number);
      if (!operands.every(Number.isSafeInteger) || operands.reduce((a, b) => a + b, 0) !== Number(match[2])) return false;
      terms.push(...operands.filter(n => n < 0).map(n => -n));
    }
  }
  const consume = (n: number) => {
    const i = terms.indexOf(n);
    if (i < 0) return false;
    terms.splice(i, 1);
    return true;
  };
  return columns.every(column => consume(column.reduce((a, b) => a + b, 0)) || column.every(consume));
}

function address(link: string) {
  const parsed = URL.parse(link.replace(/[.,]$/, ""));
  if (!parsed || parsed.username || parsed.password) return;
  // A trailing slash on a path is meaningful. Never accept an arbitrary subdomain or a prefix.
  return parsed.href;
}

/** A leading affirmative cannot be published if a later sentence negates the same claim.
 * Only compare repeated terms, not distinct subjects on opposite sides of a comparison. */
function reversedVerdict(text: string, prompt: string) {
  // Different nouns can express the same reconciliation verdict. Normalize the
  // conclusion only, leaving the source text and quantities untouched.
  const normalize = (s: string) => s.toLowerCase().replace(/\b(?:errors?|mistakes?|mismatches|mismatch|discrepanc(?:y|ies))\b/g, "discrepancy");
  const [lead, ...rest] = normalize(text).replaceAll("*", "").split(/[\u3002\uff01\uff1f.!?\n]/u);
  if (!/^\s*(?:yes\b|\u662f\u7684|\u5bf9\u7684|\u6ca1\u9519)/u.test(lead)) return false;
  const asked = /\b(?:is|was|would) (?:this|it|that) (?:an? )?([a-z]{4,})\s*\?/i.exec(normalize(prompt))?.[1];
  if (asked && rest.some(line => line.trim().startsWith("no " + asked) || asked === "discrepancy" && /^\s*no (?:\w+ ){1,2}discrepancy\b/.test(line))) return true;
  // Compare explicit conclusions, not every adjective in the evidence. A leading answer can
  // reverse itself through a negative prefix as well as a separate "not".
  const predicate = /\b([a-z]+)\s+(?:is|are|was|were|seem|seems)\s+(?:both\s+)?([a-z]{5,})\b/gu;
  const initial = [...lead.matchAll(predicate)];
  for (const line of rest) {
    for (const [, subject, word] of line.matchAll(predicate)) {
      for (const [, firstSubject, first] of initial) {
        if (subject !== firstSubject && !/^\s*(?:so|therefore|thus|hence|in conclusion)\b/u.test(line)) continue;
        const [longer, shorter] = first.length > word.length ? [first, word] : [word, first];
        if (longer.endsWith(shorter) && /^(?:in|un|non|dis)$/u.test(longer.slice(0, -shorter.length))) return true;
      }
    }
  }
  const claims = lead.match(/\b[a-z]{5,}\b|[\u4e00-\u9fff]{2,}/gu) ?? [];
  return rest.some(line => claims.some(term => {
    const at = line.indexOf(term);
    return at > 0 && /(?:\b(?:no|not|never|without)\s+(?:\w+\s+){0,2}|\u4e0d|\u65e0|\u6ca1\u6709|\u5e76\u975e)$/u.test(line.slice(0, at));
  }));
}

/** A business record can support the decision it records without establishing a
 * legal obligation or an organization-wide rule. Keep those authorities separate. */
function unsupportedAuthority(answer: string, source: string) {
  const legal = /\b(?:by law|legally (?:binding|required|valid|effective|enforceable)|statutory|legal (?:basis|force|effect|authority)|under (?:the )?(?:law|regulations?))\b|\u6cd5\u5b9a|\u4f9d\u6cd5|\u6cd5\u5f8b(?:\u6548\u529b|\u4f9d\u636e|\u89c4\u5b9a|\u8981\u6c42|\u7ea6\u675f\u529b)/iu;
  const policy = /\b(?:company|corporate|internal|organization(?:al)?) (?:polic(?:y|ies)|rules?|procedures?)\b|(?:\u516c\u53f8|\u4f01\u4e1a|\u7ec4\u7ec7|\u5185\u90e8)(?:\u89c4\u5b9a|\u5236\u5ea6|\u653f\u7b56|\u6d41\u7a0b|\u89c4\u7ae0)/iu;
  const unsupported = [legal, policy].filter(pattern => !pattern.test(source));
  const uncertain = /\b(?:cannot|can't|unable to|insufficient evidence|could not) (?:confirm|determine|verify|establish|infer)\b|\u65e0\u6cd5(?:\u786e\u8ba4|\u8bc1\u660e|\u6838\u5b9e|\u5224\u65ad|\u65ad\u5b9a)/iu;
  const clauses = answer.split(/[.!?,;\uff0c\uff1b\n\u3002\uff01\uff1f]|\b(?:and|but|yet|whereas|however|although|while)\b|\u4f46|\u5374|\u7136\u800c|\u800c\u4e14/iu);
  for (const clause of clauses) {
    for (const pattern of unsupported) {
      const claim = pattern.exec(clause);
      if (claim && !uncertain.test(clause.slice(0, claim.index))) return true;
    }
  }
  return false;
}

/** Compare the actual answer to successful results, never to model-proposed queries or tool errors. */
export function supportedClaims(answer: string, prompt: string, records: string[], external: boolean, tables: ReturnType<typeof tableFacts>[] = []) {
  // A provider may serialize an attempted call as text. It is neither a tool decision
  // nor a user-facing answer. Never execute it or publish it, even after a successful read.
  if (/<\/?(?:tool_call|function_call)\b/i.test(answer) ||
      /"\s*(?:name|function)\s*"\s*:/i.test(answer) && /"(?:arguments|parameters|input)"\s*:/i.test(answer)) return false;
  if (reversedVerdict(answer, prompt)) return false;
  const source = records.join("\n");
  const links = answer.match(urlPattern) ?? [];
  if (external && !links.length) return false;
  if (links.length) {
    const urls = new Set(evidenceLinks({ outsideOrg: true, data: records }).map(address).filter(Boolean));
    if (links.some(link => !address(link) || !urls.has(address(link)))) return false;
  }
  const text = answer.replaceAll(urlPattern, " ");
  if (unsupportedAuthority(text, source.replaceAll(urlPattern, " "))) return false;
  if (external) {
    // API identifiers are exact names. A real citation does not support a made-up method.
    const method = /\b[a-z][\w-]*\.[a-z]\w*[A-Z]\w*\b/g;
    const known = new Set(source.replaceAll(urlPattern, " ").match(method));
    if (text.match(method)?.some(name => !known.has(name))) return false;
  }
  const ids = new Set(source.match(identifier));
  if (text.match(identifier)?.some(id => !ids.has(id))) return false;
  const units = (s: string) => s.replace(/(\d)\s*\*+\s*/g, "$1").match(currency)?.map(t => t.trim().toLowerCase()) ?? [];
  const known = new Set(units(source));
  if (known.has("usd")) { known.add("$"); known.add("\u7f8e\u5143"); }
  if (known.has("cny") || known.has("rmb")) { known.add("\u5143"); known.add("\u4eba\u6c11\u5e01"); }
  if (units(text).some(unit => !known.has(unit))) return false;
  // Check literal quantities on direct reads. Derived values need their own operation, not
  // a substring match (a duration is not an event timestamp, nor a difference an invoice).
  const calculation = /\b(?:deduct|subtract|minus|calculate|percent|compare|how many|how much|minutes?|gap|difference|left|reconcile|surplus|shortage|time|change)\b|\u6263\u9664|\u6263\u51cf|\u51cf\u53bb|\u8ba1\u7b97|\u7b97\u51fa|\u5dee|\u5c11|\u6bd4|\u5206\u949f|\u53d8\u52a8|\u63d0\u524d|\u63a8\u8fdf|\u51cf|\u603b|\u5171|\u51e0|\u7387|\u589e\u957f|\u65f6\u95f4|\u5317\u4eac\u65f6\u95f4/iu;
  const inputs = new Set(amounts(source));
  const deductions = tables.flatMap(table => table.deductions);
  if (deductions.length && amounts(text).length && !provesDeductions(text, deductions)) return false;
  // A required ledger establishes calculation intent even for a plain "what is" question.
  const calculate = deductions.length > 0 || calculation.test(prompt);
  const derived = new Set(tables.flatMap(table => [...table.derived]));
  if (/\bminutes?\b|\u5206\u949f/iu.test(prompt + " " + text)) {
    const minutes = new Set<number>();
    for (const m of source.matchAll(/(?:\b|T)([01]?\d|2[0-3]):([0-5]\d)(?::\d\d)?(?!\d)/g)) {
      minutes.add(Number(m[1]) * 60 + Number(m[2]));
      if (minutes.size > 32) break;
    }
    if (minutes.size >= 2 && minutes.size <= 32) {
      const intervals = new Set<number>();
      for (const a of minutes) for (const b of minutes) if (a > b) intervals.add(a - b);
      for (const m of text.replaceAll("*", "").matchAll(/(\d+)\s*(?:minutes?\b|\u5206\u949f)/giu)) {
        if (!intervals.has(Number(m[1])) && !source.includes(m[0])) return false;
      }
      for (const interval of intervals) derived.add(interval);
    }
  }
  const reported = amounts(text);
  const missing = reported.filter(n => !inputs.has(n) && !(calculate && derived.has(n)));
  if (!missing.length) return true;
  if (!calculate || !inputs.size) return false;
  // A number in the question is an operand, never evidence for a direct answer.
  const provided = new Set(amounts(prompt));
  const operands = new Set([...inputs, ...provided]);
  // Bound work independently of the size of a source. Require derived quantities to be
  // reachable from the supplied figures, including subtotals and percentage calculations.
  if (operands.size > 128 || missing.length > 64) return false;
  const possible = new Set<number>();
  for (const percent of source.matchAll(/(\d+(?:\.\d+)?)\s*%/g)) {
    const fraction = Number(percent[1]) / 100;
    possible.add(1);
    possible.add(fraction);
    possible.add(1 + fraction);
    possible.add(1 - fraction);
  }
  for (const a of inputs) for (const b of operands) {
    possible.add(a + b);
    possible.add(a - b);
    possible.add(a * b);
    possible.add(a * b / 100);
    if (b) possible.add(100 * a / b);
  }
  // Quantities written in the user's question may be quoted alongside observed or derived figures.
  const quoted = new Set(reported.filter(n => inputs.has(n)));
  return missing.every(n => {
    if (quoted.size && provided.has(n)) return true;
    // A requested quantity may exceed a measured limit. Bind the reverse
    // difference to a quoted measurement, without turning it into a new operand.
    for (const value of quoted) if (provided.has(n + value)) return true;
    if (possible.has(n)) return true;
    for (const a of operands) if (possible.has(n - a) || possible.has(n + a) || possible.has(a - n)) return true;
    return false;
  });
}
