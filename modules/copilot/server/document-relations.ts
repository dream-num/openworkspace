// Only unambiguous, explicitly stated relationships qualify. Keep the
// endpoints and source clauses in memory for the duration of this check.
const latin = /\bfrom\s+([\p{L}\p{N}_-]+)\s+to\s+([\p{L}\p{N}_-]+)\b/giu;
const destinationFirst = /\bto\s+([\p{L}\p{N}_-]+)\s+from\s+([\p{L}\p{N}_-]+)\b/giu;
const arrow = /(?<![\p{L}\p{N}_-])([\p{L}\p{N}_-]+)\s*(?:\u2192|->)\s*([\p{L}\p{N}_-]+)/gu;
const chinese =
  /(?:\u4ece|\u7531)(\p{Script=Han}{1,10}?)(?:\u5230|\u5411|\u652f\u4ed8\u7ed9)(\p{Script=Han}{1,10}?)(?=\u7684|\u652f\u4ed8|\u7ed3\u7b97|\u4ed8\u6b3e|[\s,.\u3002]|$)/gu;
const compact = (s: string) =>
  s
    .slice(0, 16_384)
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[*_\x60]/g, "");

export function direction(text: string) {
  const found = new Set<string>();
  const body = compact(text);
  for (const pattern of [latin, destinationFirst, arrow, chinese]) {
    for (const [, left, right] of body.matchAll(pattern)) {
      const [from, to] = pattern === destinationFirst ? [right, left] : [left, right];
      if (from === to || /^\d+$/.test(from)) continue;
      found.add(JSON.stringify([from, to]));
    }
  }
  if (found.size > 1) return null;
  return found.values().next().value;
}

function comparison(prefix: string) {
  if (/(?:>=|\u2265|at least|no less than|\u4e0d\u4f4e\u4e8e|\u81f3\u5c11|\u5927\u4e8e\u7b49\u4e8e)$/.test(prefix))
    return "min";
  if (/(?:<=|\u2264|at most|no more than|\u4e0d\u8d85\u8fc7|\u81f3\u591a|\u5c0f\u4e8e\u7b49\u4e8e)$/.test(prefix))
    return "max";
  if (/(?:>|\b(?:above|over|more than|greater than|exceeds?)|\u8d85\u8fc7|\u5927\u4e8e|\u9ad8\u4e8e)$/.test(prefix))
    return "above";
  if (/(?:<|\b(?:below|under|less than|lower than)|\u5c0f\u4e8e|\u4f4e\u4e8e)$/.test(prefix)) return "below";
}

// Separate quantities by assertion. A number occurring somewhere in a file
// is insufficient when another sentence binds it to the opposite transfer.
function claims(text: string) {
  const normalized = compact(text).replace(/(\d),(?=\d{3}(?:\D|$))/g, "$1");
  return normalized.split(/[;!?\u3002\n]|\.(?!\d)/u).flatMap((sentence) => {
    const quantities = [...sentence.matchAll(/-?\d+(?:\.\d+)?%?/g)];
    if (!quantities.length) return [];
    const link = direction(sentence);
    return quantities.map((match) => {
      const prefix = sentence.slice(Math.max(0, match.index - 96), match.index).trimEnd();
      const operator = comparison(prefix);
      // Keep the subject of a threshold. A different rule with the same
      // comparison operator can legitimately mention the requested number.
      const clause =
        operator &&
        prefix
          .split(/[,:\u3001]/u)
          .at(-1)!
          .trim()
          .replace(/\s+/g, " ");
      const subject =
        clause && ((clause.match(/\p{L}+/gu)?.length ?? 0) >= 2 || /\p{Script=Han}{4}/u.test(clause))
          ? clause
          : undefined;
      return { amount: match[0], link, comparison: operator, subject };
    });
  });
}

function sourceClaims(documents: string[]) {
  type Entry = ReturnType<typeof claims>[number] & { index: number };
  const sources = new Map<string, Entry[]>();
  const thresholds = new Map<string, Set<string>>();
  for (const [index, file] of documents.entries()) {
    for (const item of claims(file)) {
      if (item.subject) {
        const values = thresholds.get(item.subject) ?? new Set<string>();
        values.add(item.amount);
        thresholds.set(item.subject, values);
      }
      const group = sources.get(item.amount) ?? [];
      group.push({ ...item, index });
      sources.set(item.amount, group);
    }
  }
  return {
    get: (amount: string) => sources.get(amount),
    contradicts(claim: ReturnType<typeof claims>[number]) {
      if (!claim.subject) return false;
      const values = thresholds.get(claim.subject);
      return !!values && !values.has(claim.amount);
    },
  };
}

// Quarantine only explicit contradictions. An omitted fact or a model
// outage is not evidence that an existing method is unsafe.
export function contradictedSources(prompt: string, answer: string, documents: string[]) {
  const requested = direction(prompt);
  if (requested === null || direction(answer) !== requested) return [];
  const sources = sourceClaims(documents);
  const conflicts = new Set<number>();
  for (const claim of claims(answer)) {
    const candidates = sources.get(claim.amount);
    if (
      !candidates?.every((item) => {
        if (sources.contradicts(claim)) return true;
        if (requested && item.link && item.link !== requested) return true;
        return claim.comparison && item.comparison && item.comparison !== claim.comparison;
      })
    )
      continue;
    for (const { index } of candidates) conflicts.add(index);
  }
  return [...conflicts];
}

export function supportsResult(request: string | undefined, answer: string, documents: string[]) {
  const stated = direction(answer);
  if (stated === null || (stated && request !== stated)) return false;
  if (request && !stated) {
    // A labelled result often drops the leading preposition.
    const [from, to] = JSON.parse(request) as [string, string];
    const words = compact(answer).match(/[\p{L}\p{N}_-]+/gu) ?? [];
    const names = (a: string, b: string) =>
      words.some((w, i) => w === a && words[i + 1] === "to" && words[i + 2] === b);
    if (!names(from, to) || names(to, from)) return false;
  }
  if (
    request &&
    !documents.some((file) =>
      compact(file)
        .split(/[;!?\u3002\n]|\.(?!\d)/u)
        .some((sentence) => direction(sentence) === request),
    )
  )
    return false;
  const sources = sourceClaims(documents);
  for (const claim of claims(answer)) {
    if (sources.contradicts(claim)) return false;
    const choices = sources.get(claim.amount);
    // Single-digit list numbers are common in formatted replies.
    if (!choices && claim.amount.length === 1 && !claim.comparison) continue;
    if (
      !choices?.some((source) => {
        if (source.link === null || (source.link && source.link !== request)) return false;
        return !claim.comparison || source.comparison === claim.comparison;
      })
    )
      return false;
  }
  return true;
}
