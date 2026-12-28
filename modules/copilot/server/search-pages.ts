import { scanOutsideContent } from "@open-workspace/server-core/prompt-injection";
import { exactField, incompleteEvidence } from "./search-evidence.ts";

/** An exact page lookup needs a publisher and a subject from the user, independent of the model's query. */
export function pageIntent(
  prompt: string,
):
  | {
      publisher: string;
      title: string;
      provider?: string;
      month?: boolean;
      code?: boolean;
      numeric?: boolean;
      count?: { subject: string; unit: string };
    }
  | undefined {
  const single = exactField(prompt);
  if (single && ["number", "digits", "digit", "month and year"].includes(single.field)) {
    // Bind the source independently of the requested output. Never infer the
    // publisher from the model's arguments or from an untrusted search result.
    const parts = /^([^\n?!]{1,320}?) on ((?:[a-z0-9-]+\.)+[a-z]{2,})\.\s+([^?!\n]{1,250})\?$/i.exec(single.question);
    if (!parts) return;
    const [, instruction, host, question] = parts;
    const target =
      /^(?:search|use) ([\w-]+) for (?:the )?(.+)$/i.exec(instruction) ??
      /^using ([\w-]+), (?:look up|find) (?:the )?(.+)$/i.exec(instruction);
    if (!target) return;
    const provider = target[1].toLowerCase(),
      publisher = host.toLowerCase().replace(/^www\./, "");
    const subject = target[2];
    // Direct extraction is safe only for a self-reference. A different
    // subject in the question must not inherit the first subject’s evidence.
    const code = /\s+reference$/i.test(subject) && /^what is its (?:three-digit )?(?:status )?code$/i.test(question);
    const month = single.field === "month and year";
    if (
      month &&
      (!/^[a-z]{2,12} \d{1,8} [^\n?!]{1,180}$/i.test(subject) ||
        !/^(?:what month and year|when) was it published$/i.test(question))
    )
      return;
    if (
      !month &&
      (!/^[\w -]{2,110}$/.test(subject) || (!code && !/^according to (?:that|the|this) page,/i.test(question)))
    )
      return;
    const title = words(month ? subject : subject.replace(code ? / reference$/i : / page$/i, ""));
    if (!title) return;
    const intent = { publisher, title, provider };
    if (code) return month ? undefined : { ...intent, code: true };
    if (month) return { ...intent, month: true };
    // A possession count names both the owner and the unit in the question.
    const quantity = /\bhow many ([a-z]+) (?:does|do) ([a-z -]+) have$/i.exec(question);
    const owner = quantity && words(quantity[2]);
    const count =
      quantity && owner && (title === owner || title.startsWith(owner + " "))
        ? { subject: owner, unit: words(quantity[1]) }
        : undefined;
    return { ...intent, numeric: true, ...(count && { count }) };
  }
  const request =
    /^(?:please\s+)?(?:find|search for|look up|fetch) (?:the )?official ([a-z0-9.-]+) (?:web)?page (?:about|for|on) (.+?)(?: (?:in ([\w-]+) search results|(?:using|via) ([\w-]+)))?[.!]?\s+(?:return|give|reply with) only (?:its |the )?(?:exact )?url[.!]?$/iu.exec(
      prompt.trim(),
    ) ??
    /^(?:\u8bf7)?(?:\u67e5\u627e|\u641c\u7d22|\u627e\u5230)\s*([a-z0-9.-]+)\s*\u5b98\u65b9(?:\u5173\u4e8e)?(.+?)\u7684?\u9875\u9762[\uff0c\u3002, ]+\u53ea\u8fd4\u56de(?:\u51c6\u786e)?(?:URL|\u94fe\u63a5|\u7f51\u5740)[\u3002.]?$/iu.exec(
      prompt.trim(),
    );
  if (!request) return;
  const [, publisher, subject, provider, via] = request;
  const title = words(subject);
  if (!title) return;
  return {
    publisher: publisher.toLowerCase().replace(/^www\./, ""),
    title,
    provider: (provider ?? via)?.toLowerCase(),
  };
}

type PageIntent = NonNullable<ReturnType<typeof pageIntent>>;

/** Public identifier conventions supply a candidate for a read, never evidence.
 * No host, path or query string from a result or model argument enters this function. */
export function publicationTarget(intent: PageIntent) {
  if (!intent.provider || intent.numeric || intent.code) return;
  const { publisher, title } = intent;
  if (publisher === "rfc-editor.org") {
    const number = /^rfc ([1-9]\d{0,5}) [a-z]/.exec(title)?.[1];
    if (number) return "https://www.rfc-editor.org/rfc/rfc" + number + ".html";
  }
  if (publisher === "peps.python.org") {
    const number = /^pep (\d{1,4}) [a-z]/.exec(title)?.[1];
    if (number) return "https://peps.python.org/pep-" + number.padStart(4, "0") + "/";
  }
  if (publisher === "w3.org") {
    // Some Technical Reports use the series initials and compact major/minor version.
    const version = /^([a-z ]+) ([a-z]{2,12}) (\d) (\d)$/.exec(title);
    if (
      version &&
      version[1]
        .split(" ")
        .map((word) => word[0])
        .join("") === version[2]
    ) {
      return "https://www.w3.org/TR/" + version[2].toUpperCase() + version[3] + version[4] + "/";
    }
  }
}

export function searchMeasures() {
  return {
    search_cooldown_preflight_total: 0,
    search_page_runs_total: 0,
    search_evidence_hits_total: 0,
    search_evidence_misses_total: 0,
    search_initial_hits_total: 0,
    search_refinements_total: 0,
    search_duplicates_blocked_total: 0,
    search_budget_blocked_total: 0,
    search_terms_pruned_total: 0,
  };
}

/** A private lookup gets one initial search and one distinct refinement.
 * Only bind fields already selected by the agent. Neither the publisher nor
 * the subject ever comes from a search result. */
export function pageLookup(intent: PageIntent, measures = searchMeasures()) {
  const sentByTool = new Map<string, Set<string>>();
  const sent = new Set<string>();
  let attempts = 0;
  let pair: string[] | undefined;
  const available = (name: string) => !pair || !sentByTool.has(name);
  const url = publicationTarget(intent);
  const site = "site:" + intent.publisher;
  const number = intent.title.split(" ").slice(0, 2).join("");
  const publication = site + " " + number + " publication date";
  const article = site + "/" + intent.title.replaceAll(" ", "/");
  const normal = (query: string) => query.trim().toLowerCase().replace(/\s+/g, " ");
  return {
    ...intent,
    publication:
      url && intent.provider
        ? {
            url,
            provider: intent.provider,
            objective: intent.month
              ? "Extract just the first masthead row and Published metadata from the document header. Include the document identifier, title and month and year. Exclude other references."
              : "Extract only the H1 heading of the publication. Exclude all body text, links, contact information, discussion and section headings.",
          }
        : undefined,
    // With both strategies on one grant, reserve the second attempt for
    // independent evidence. The model may choose either strategy first.
    pairReads(names: string[]) {
      pair = names;
    },
    alternative() {
      return pair?.find(available);
    },
    available,
    prepare(operation: string, args: Record<string, unknown>) {
      if (attempts) {
        if (
          operation === "web_search" &&
          Array.isArray(args.search_queries) &&
          args.search_queries.every((term) => typeof term === "string" && term.trim())
        ) {
          const fresh = args.search_queries.filter((term) => !sent.has(normal(term)));
          if (fresh.length && fresh.length < args.search_queries.length) {
            measures.search_terms_pruned_total += args.search_queries.length - fresh.length;
            return { ...args, search_queries: fresh };
          }
        }
        return args;
      }
      if (intent.month && operation === "web_search_exa" && typeof args.query === "string" && args.query.trim()) {
        return { ...args, query: publication };
      }
      if (
        intent.numeric &&
        operation === "web_search" &&
        Array.isArray(args.search_queries) &&
        args.search_queries.length &&
        args.search_queries.every((value) => typeof value === "string" && value.trim())
      ) {
        // For a count, ask for the subject and the counted noun together.
        // Mixing generic title queries into this batch can displace the
        // passage with the answer. The agent's objective stays unchanged.
        const compatible = (term: string) => {
          for (const [operator] of normal(term).matchAll(/\bsite:\S+/g)) {
            const scope = operator.replace(/\/$/, "");
            if (scope !== site && scope !== article) return false;
          }
          return true;
        };
        if (intent.count && args.search_queries.every(compatible)) {
          return { ...args, search_queries: [article + " " + intent.count.subject + " " + intent.count.unit] };
        }
        // Keep the subject terms chosen by the agent. A path is only
        // a search operator, never a candidate for publication.
        const terms = args.search_queries.map((term: string) => {
          const keywords = term
            .trim()
            .split(/\s+/)
            .filter((word) => ![site, intent.publisher].includes(normal(word)));
          if (!keywords.length || keywords.some((word) => /^site:/i.test(word))) return term;
          return article + " " + keywords.join(" ");
        });
        return { ...args, search_queries: [...new Set(terms)] };
      }
      return args;
    },
    take(name: string, input: unknown) {
      if (attempts >= 2) {
        measures.search_budget_blocked_total++;
        return false;
      }
      const args = input as Record<string, unknown> | undefined;
      const queries = Array.isArray(args?.search_queries)
        ? args.search_queries
        : [args?.query ?? args?.q ?? args?.objective];
      const terms = queries.filter((term): term is string => typeof term === "string").map(normal);
      const prior = sentByTool.get(name) ?? new Set<string>();
      if (!available(name) || (terms.length && terms.every((term) => prior.has(term)))) {
        measures.search_duplicates_blocked_total++;
        return false;
      }
      if (attempts) measures.search_refinements_total++;
      for (const term of terms) {
        sent.add(term);
        prior.add(term);
      }
      sentByTool.set(name, prior);
      attempts++;
      return true;
    },
    finish(hit: boolean) {
      measures.search_page_runs_total++;
      if (hit) {
        measures.search_evidence_hits_total++;
        if (attempts === 1) measures.search_initial_hits_total++;
      } else measures.search_evidence_misses_total++;
    },
    refine(hint?: string) {
      const alternative = site + ' "' + intent.title.slice(0, 180) + '"';
      if (hint && sent.has(normal(hint))) return sent.has(normal(alternative)) ? undefined : alternative;
      return hint;
    },
  };
}

function words(text: string) {
  return text
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

type Page = { url: string; title: string; excerpts?: unknown };
type Row = Record<string, unknown>;

// Search result records are provider envelopes. Keep their failure markers
// separate from the user-defined columns in ordinary business tool results.
export function unusablePage(row: Row) {
  if (
    incompleteEvidence(row) ||
    row.ok === false ||
    row.success === false ||
    row.status === "failed" ||
    row.status === "error"
  )
    return true;
  return [row.errors, row.warnings].some((issues) => issues != null && (!Array.isArray(issues) || issues.length > 0));
}

/** Only for an approved, read-only public search. Keep the connector verdict and
 * audit intact. A hidden character in one independently framed document excludes
 * that entire document. Never split text on a delimiter supplied by a page. */
export function isolatedSearchPages(result: unknown) {
  if (!result || typeof result !== "object") return;
  const { injectionFlagged, requiresDetailReview, matchedInjectionRules, data, ...envelope } = result as Row;
  const hiddenOnly = (rules: unknown) =>
    Array.isArray(rules) && rules.length === 1 && rules[0] === "unicode_zero_width_obfuscation";
  if (
    envelope.outsideOrg !== true ||
    injectionFlagged !== true ||
    requiresDetailReview !== true ||
    !hiddenOnly(matchedInjectionRules) ||
    unusablePage(envelope) ||
    !data ||
    typeof data !== "object"
  )
    return;
  const { results, ...metadata } = data as Row;
  if (!Array.isArray(results) || unusablePage(metadata)) return;
  // Stay within the complete scan window of scanOutsideContent. Require the
  // original finding to be reproducible and confined to the rejected records.
  const raw = JSON.stringify(data);
  const hidden = /[\u200b-\u200f\ufeff\u{e0000}-\u{e007f}]/u;
  if (
    raw.length > 200_000 ||
    !hiddenOnly(scanOutsideContent(raw).matchedRules) ||
    hidden.test(JSON.stringify(metadata)) ||
    scanOutsideContent(JSON.stringify(metadata)).flagged
  )
    return;
  const clean = [];
  const isolated = [];
  for (const row of results) {
    if (
      !row ||
      typeof row !== "object" ||
      unusablePage(row) ||
      typeof row.title !== "string" ||
      typeof row.url !== "string" ||
      !Array.isArray(row.excerpts) ||
      !row.excerpts.every((part: unknown) => typeof part === "string")
    )
      return;
    const text = JSON.stringify(row);
    const scan = scanOutsideContent(text);
    if (scan.flagged && !hiddenOnly(scan.matchedRules)) return;
    if (hidden.test(text)) {
      isolated.push(row);
      continue;
    }
    const url = URL.parse(row.url);
    if (!url || !/^https?:$/.test(url.protocol) || url.username || url.password || scan.flagged) return;
    clean.push({ title: row.title, url: row.url, excerpts: row.excerpts });
  }
  if (
    !clean.length ||
    !hiddenOnly(scanOutsideContent(JSON.stringify(isolated)).matchedRules) ||
    scanOutsideContent(JSON.stringify(clean)).flagged
  )
    return;
  return { outsideOrg: true, data: clean };
}

// Read record headers, not links embedded in snippets, query echoes or metadata.
export function pages(data: unknown): Page[] {
  if (typeof data === "string") {
    if (/^\s*[[{]/.test(data)) {
      try {
        return pages(JSON.parse(data));
      } catch {
        return [];
      }
    }
    return data.split(/\r?\n\r?\n---\r?\n\r?\n/).flatMap((block) => {
      const match = /^Title: ([^\r\n]+)\r?\nURL: (\S+)(?:\r?\n|$)/.exec(block.trim());
      return match ? [{ title: match[1], url: match[2], excerpts: [block] }] : [];
    });
  }
  if (!data || typeof data !== "object") return [];
  const record = data as Row;
  if (unusablePage(record)) return [];
  const web = record.web as Row | undefined;
  const results = Array.isArray(data) ? data : (record.results ?? (web && !unusablePage(web) && web.results));
  if (!Array.isArray(results)) return [];
  return results.filter(
    (item): item is Page => typeof item?.title === "string" && typeof item.url === "string" && !unusablePage(item),
  );
}

/** A numbered publication may put its acronym before or after its title.
 * Require the complete number in the last path segment, including minor versions. */
function publication(title: string, path: string) {
  const id = /(?:^| )([a-z]{2,}) (\d+(?: \d+)*)(?: |$)/.exec(title);
  let segment: string;
  try {
    segment = decodeURIComponent(path).toLowerCase();
  } catch {
    return false;
  }
  const slug = /^([a-z]{2,})[-_]?(\d+(?:[._-]\d+)*)(?:\.html?|\.pdf)?$/.exec(segment);
  if (!id || !slug || slug[1] !== id[1]) return;
  const expected = id[2].split(" ");
  const actual = slug[2].split(/[._-]/);
  if (actual.length === 1 && expected.length > 1) return actual[0] === expected.join("") ? id[1] : false;
  if (actual.length !== expected.length) return false;
  const normalize = (part: string) => part.replace(/^0+(?=\d)/, "");
  return actual.every((part, i) => normalize(part) === normalize(expected[i])) ? id[1] : false;
}

function conflictingHeadings(text: string, title: string, subject: string, acronym?: string) {
  const headings = [...text.matchAll(/^#\s+(.+)$/gm)].map((match) => words(match[1]));
  return headings.some((heading, index) => {
    if (heading === title || heading === subject) return false;
    // Some publishers prepend the series masthead above the individual publication.
    const initials = heading
      .split(" ")
      .map((word) => word[0])
      .join("");
    return !(index === 0 && acronym && initials === acronym && headings[1] === subject);
  });
}

// Only a month in the publication header is evidence. References, index pages
// and search-engine crawl dates are not publication metadata.
function headerMonths(page: Page, title: string) {
  if (!Array.isArray(page.excerpts)) return [];
  const dates: string[] = [];
  const published = new Set<string>();
  const [series, number] = title.split(" ");
  const identifier = series + " " + number;
  for (const text of page.excerpts) {
    if (typeof text !== "string") return [];
    const excerpt = withoutExamples(text);
    if (excerpt === undefined) return [];
    const prefix = excerpt.length > 1600 ? excerpt.slice(0, 1600).replace(/[^\n]*$/, "") : excerpt;
    const header = prefix.split(/\b(?:Abstract|Contents|Introduction|References)\b/i)[0];
    // Published RFCs also render their masthead as a three-column table.
    // Only the first row is a masthead. Bind both its identifier and subject.
    const top = /^\s*\|? *(RFC \d+) *\|([^|\n]+)\| *([A-Za-z]+ [12]\d{3}) *\|? *\r?\n\|?[^|\n]+\|[^|\n]+\|[^|\n]+/.exec(
      header,
    );
    const publicationDate =
      /^[-*#\s]*((?:January|February|March|April|May|June|July|August|September|October|November|December) [12]\d{3})\.?\s*$/;
    if (top) {
      if (words(top[1] + " " + top[2]) !== title || !publicationDate.test(top[3])) return [];
      dates.push(top[3]);
    }
    // Renderers may flatten the metadata onto one line or return it in
    // another excerpt. It can contradict a heading but cannot replace it.
    for (const match of header.matchAll(/\bPublished:\s*\|?\s*([A-Za-z]+ [12]\d{3})\b/gi)) {
      published.add(match[1]);
    }
    const lines = header
      .replace(/^Published:[ \t]*\r?\n(?=\w+ \d{4}\s*$)/gim, "Published: ")
      .replace(/\[([^\]\n]+)\]\([^\n)]*\)/g, "$1")
      .split(/\r?\n/)
      .filter((line) => line.trim());
    let heading = false;
    for (const line of lines) {
      const normalized = words(line.replace(/\bSTD\s+\d+\s*:/i, ""));
      // Ignore inconsistent identifiers, even on a result with an otherwise correct title.
      const [label, value] = normalized.split(" ");
      if (label === series && /^\d+$/.test(value) && value !== number) return [];
      if (normalized === title || normalized === identifier) {
        heading = true;
        continue;
      }
      const field = /^\s*\|?\s*Published:\s*\|?\s*(.*?)\s*\|?\s*$/i.exec(line);
      const explicit = field && publicationDate.exec(field[1]);
      if (explicit) published.add(explicit[1]);
      if (!heading) continue;
      // A subject tag or a bibliographic table row can separate the identifier
      // from its date. A new heading or unrelated label ends that association.
      if (
        !line.trimStart().startsWith("#") &&
        (normalized === title.slice(identifier.length + 1) ||
          (/^[-*\s]*[A-Z]{2,12}\s*$/.test(line) && title.split(" ").includes(normalized)))
      )
        continue;
      if (/^\s*\|\s*(?:STD|Obsoletes|Updates|Category):\s*\|[^|]+\|\s*$/i.test(line)) continue;
      const date = field ? explicit : publicationDate.exec(line);
      if (date) dates.push(date[1]);
      else heading = false;
    }
  }
  return dates.length ? [...dates, ...published] : [];
}

/** Keep numerical answers tied to the selected article. The model still
 * chooses the relevant fact. Do not accept a substring of a larger value. */
export function supportedNumber(answer: string, excerpts: readonly string[]) {
  const value = answer.trim();
  if (!/^\d{1,16}(?:\.\d{1,10})?$/.test(value)) return;
  const unit =
    value.length === 1 &&
    ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"][Number(value)];
  const literal = value.replace(".", "\\.");
  const pattern = new RegExp("(?<![\\w.,+-])(?:" + literal + (unit ? "|" + unit : "") + ")(?!\\w|[.,]\\d)", "i");
  for (const excerpt of excerpts) {
    // Ignore link targets, signs and grouped numbers rather than trusting
    // isolated digits at the edges of a URL or a formatted quantity.
    const text = excerpt
      .replace(/\]\([^\n]*?\)|https?:\/\/\S+/gi, " ")
      .replace(/[+\-\u2212\uff0d\uff0b]\s*\d+(?:[.,]\d+)*/gu, " ")
      .replace(/\d+(?:[\u00a0\u202f\u2009 '\u2019]\d{3})+(?:[.,]\d+)?/gu, " ");
    if (pattern.test(text)) return value;
  }
}

/** Accept a direct statement about the requested subject and unit. A
 * nearby digit, a comparison to another subject or a conflicting count
 * cannot settle the question. Only read words from the selected record. */
function articleCount(count: NonNullable<PageIntent["count"]>, excerpts: string[]) {
  if (!/^[a-z ]+$/.test(count.subject) || !/^[a-z]+$/.test(count.unit)) return;
  const digits = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
  const unit = count.unit.endsWith("s") ? count.unit.slice(0, -1) + "s?" : count.unit;
  const sentence = new RegExp(
    "(?:^|[.!?]\\s+)" +
      count.subject +
      " (?:has|have) (\\d{1,16}|" +
      digits.join("|") +
      ") (?:([a-z-]+) )?" +
      unit +
      "\\b",
    "gi",
  );
  let found: { amount: string; qualifier: string; list?: string } | undefined;
  for (const excerpt of excerpts) {
    for (const line of excerpt.split(/\r?\n/)) {
      // Providers may link the names in a list. Keep the visible names
      // only, never read numbers from link targets.
      const text = line
        .trim()
        .replace(/\[([A-Z][a-z-]+)\]\(https?:\/\/[^\s()]+\)/g, "$1")
        .replace(/\s+/g, " ");
      for (const match of text.matchAll(sentence)) {
        const value = match[1].toLowerCase();
        const index = digits.indexOf(value);
        const amount = index < 0 ? value : String(index);
        const qualifier = match[2]?.toLowerCase() ?? "";
        if (qualifier && !["small", "large", "known", "main", "natural"].includes(qualifier)) return;
        if (found && (found.amount !== amount || found.qualifier !== qualifier)) return;
        found ??= { amount, qualifier };
        const tail = text.slice(match.index + match[0].length);
        // Require a complete statement. Items may also be explicitly
        // named in apposition. Reject comparisons, partial counts, lists
        // of additional items and questions, even after the right noun.
        if (!/^[.!](?:\s|$)/.test(tail)) {
          const list = /^\s*[,:] ([^.!?]+?)(?:\s*, (?:that|which) [^\d,.!?]+)?[.!](?:\s|$)/.exec(tail);
          if (!list) return;
          const names = list[1].split(/,? and |, /);
          if (
            names.length !== Number(amount) ||
            new Set(names).size !== names.length ||
            !names.every((name) => /^[A-Z][a-z-]+$/.test(name))
          )
            return;
          const identity = names.sort().join(" ");
          if (found.list && found.list !== identity) return;
          found.list = identity;
        }
      }
    }
  }
  return found?.amount;
}

// Examples may contain headings. Discard fenced blocks as a unit and
// reject excerpts that end inside a block rather than guessing its extent.
function withoutExamples(text: string) {
  const lines: string[] = [];
  let fence: string | undefined;
  for (const line of text.split(/\r?\n/)) {
    const marker = /^ {0,3}(\x60{3,}|~{3,})(.*)$/.exec(line);
    if (fence) {
      if (marker?.[1].startsWith(fence) && !marker[2].trim()) fence = undefined;
    } else if (marker) {
      fence = marker[1];
    } else lines.push(line);
  }
  return fence ? undefined : lines.join("\n");
}

/** A bound publication read is a single complete response for the exact requested
 * address. A redirect, a result list with failures or an echoed URL cannot attest it. */
export function resolvePublication(intent: PageIntent, source: unknown) {
  const target = publicationTarget(intent);
  const row = source as Row;
  const data = row?.data as Row;
  if (
    !target ||
    row?.outsideOrg !== true ||
    unusablePage(row) ||
    !data ||
    unusablePage(data) ||
    !Array.isArray(data.results) ||
    data.results.length !== 1
  )
    return;
  const [page] = pages(data);
  if (page?.url !== target || !Array.isArray(page.excerpts) || !page.excerpts.length) return;
  if (intent.month) return resolvePage(intent, source).answer;
  const excerpts: string[] = [];
  for (const text of page.excerpts) {
    if (typeof text !== "string") return;
    const clean = withoutExamples(text);
    if (clean === undefined) return;
    excerpts.push(clean);
  }
  if (!excerpts.some((text) => [...text.matchAll(/^# (.+)$/gm)].some((match) => words(match[1]) === intent.title)))
    return;
  return resolvePage(intent, { outsideOrg: true, data: [{ ...page, excerpts }] }).answer;
}

/** Only publish evidence from a dedicated result. A search hint can never become a link. */
export function resolvePage(
  intent: PageIntent,
  source: unknown,
): { answer?: string; retry?: string; article?: { title: string; url: string; excerpts: string[] } } {
  const row = source as Row;
  if (!row?.outsideOrg || unusablePage(row)) return {};
  const hosts = new Set<string>();
  const matches = new Set<string>();
  const specific = new Set<string>();
  const months = new Set<string>();
  const articles = new Map<string, string[]>();
  const slugs = new Set<string>();
  const target = URL.parse(publicationTarget(intent) ?? "")?.pathname.replace(/\/$/, "");
  for (const page of pages(row.data)) {
    const url = URL.parse(page.url);
    if (
      !url ||
      !page.url.startsWith("https://") ||
      page.url.length > 2048 ||
      url.protocol !== "https:" ||
      url.username ||
      url.password ||
      url.port ||
      /[\s\\<>]/.test(page.url)
    )
      continue;
    const host = url.hostname.replace(/^www\./, "");
    const [label, suffix, extra] = host.split(".");
    if (host !== intent.publisher && !(label === intent.publisher && suffix && !extra)) continue;
    // A provider may prefix the title with the publisher and its exact origin.
    const prefix = /^[a-z0-9-]+ (https:\/\/[^\s/]+)\/? (.+)$/i.exec(page.title);
    const title = words(prefix && prefix[1] === url.origin ? prefix[2] : page.title);
    const publisher = words(intent.publisher);
    if (intent.code) {
      if (host !== intent.publisher || url.search || url.hash || !Array.isArray(page.excerpts)) continue;
      const path = url.pathname.split("/").filter(Boolean);
      const code = path.at(-1);
      if (!code || !/^\d{3}$/.test(code) || !title.startsWith(code + " ")) continue;
      const subject = intent.title.replace(/ (?:status|code)$/, "");
      const heading = (prefix && prefix[1] === url.origin ? prefix[2] : page.title).split(/ [|–-] /);
      const phrase = words(heading[0]).slice(code.length + 1);
      // A subset of the heading can mean the opposite status.
      if (!phrase || (subject !== phrase && subject !== words(heading[1] ?? "") + " " + phrase)) continue;
      if (intent.title.endsWith(" status") && path.at(-2)?.toLowerCase() !== "status") continue;
      if (
        page.excerpts.some(
          (text) =>
            typeof text === "string" &&
            words(text.replace(/^(?:Title|URL):.*$/gm, "").replace(/https?:\/\/\S+/g, ""))
              .split(" ")
              .includes(code),
        )
      ) {
        matches.add(code);
      }
      continue;
    }
    if (intent.numeric) {
      if (
        host !== intent.publisher ||
        url.search ||
        url.hash ||
        /[).,]$/.test(url.pathname) ||
        !Array.isArray(page.excerpts)
      )
        continue;
      if (words(page.title.split(/ [|–-] /)[0]) !== intent.title) continue;
      const excerpts = page.excerpts
        .filter((text): text is string => typeof text === "string")
        .map((text) => text.replace(/^(?:Title|URL|Published Date|Author):[^\n]*$/gm, "").trim())
        .filter(Boolean);
      if (excerpts.length) articles.set(page.url, [...(articles.get(page.url) ?? []), ...excerpts]);
      continue;
    }
    const heading = words(page.title.split(" | ")[0]);
    if (
      title !== intent.title &&
      title !== publisher + " " + intent.title &&
      title !== intent.title + " " + publisher &&
      !(intent.month && heading === intent.title)
    )
      continue;
    const path = url.pathname.split("/").filter(Boolean).at(-1) ?? "";
    const series = publication(intent.title, path);
    if (series === false) continue;
    if (series && (url.search || url.hash)) {
      // Only a verified series identifier can become a search term. Do
      // not forward directories, tracking data or arbitrary result text.
      if (/^[a-z]{2,12}[-_]?\d{1,10}$/i.test(path)) slugs.add(path);
      continue;
    }
    // A history or news page may repeat both the exact title and the
    // identifier. For known series require a publisher's publication path.
    if (target) {
      const actual = url.pathname.replace(/\/$/, "");
      const info =
        intent.month &&
        host === "rfc-editor.org" &&
        actual === target.replace("/rfc/", "/info/").replace(/\.html$/, "");
      const document =
        intent.month &&
        host === "rfc-editor.org" &&
        actual.replace(/\.(?:pdf|txt)$/, "") === target.replace(/\.html$/, "");
      if (url.search || url.hash || (actual !== target && !info && !document)) continue;
    }
    if (intent.month) {
      if (series && host === intent.publisher) {
        for (const month of headerMonths(page, intent.title)) months.add(month);
      }
      continue;
    }
    if (
      Array.isArray(page.excerpts) &&
      page.excerpts.some((text) => typeof text === "string" && conflictingHeadings(text, title, intent.title, series))
    )
      continue;
    hosts.add(host);
    matches.add(page.url);
    if (series || words(path) === intent.title) specific.add(page.url);
  }
  if (intent.numeric) {
    if (articles.size === 1) {
      const [url, excerpts] = [...articles][0];
      if (!intent.count) return { article: { title: intent.title, url, excerpts } };
      const answer = articleCount(intent.count, excerpts);
      if (answer) return { answer };
    }
    if (intent.count)
      return {
        retry:
          "site:" +
          intent.publisher +
          ' "' +
          intent.title +
          '" "' +
          intent.count.subject +
          ' has" ' +
          intent.count.unit,
      };
    return { retry: "site:" + intent.publisher + "/" + intent.title.replaceAll(" ", "/") + " " + intent.title };
  }
  if (intent.code) return matches.size === 1 ? { answer: [...matches][0] } : {};
  const best = specific.size ? specific : matches;
  if (intent.month && months.size === 1) return { answer: [...months][0] };
  if (hosts.size === 1 && best.size === 1) return { answer: [...best][0] };
  if (slugs.size === 1 && !best.size && !intent.month)
    return { retry: '"' + intent.publisher + "/" + [...slugs][0] + '"' };
  if (intent.month)
    return {
      retry: "site:" + intent.publisher + " " + intent.title.split(" ").slice(0, 2).join("") + " publication date",
    };
  return {};
}
