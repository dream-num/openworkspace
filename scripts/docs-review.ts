import { posix } from "node:path";

type Report = (line: number, message: string, warning?: boolean) => void;

// The checkout-only docs job runs before dependencies are installed. Keep the
// Markdown subset here in step with the examples in docs/README.md.
export function prose(text: string) {
  let fence = "";
  return text.split(/\r?\n/).map((line) => {
    const marker = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line);
    if (fence) {
      if (marker && marker[1].startsWith(fence) && !marker[2].trim()) fence = "";
      return "";
    }
    if (!marker) return line;
    fence = marker[1];
    return "";
  });
}

export function anchors(lines: string[]) {
  const ids = new Set<string>();
  for (const line of lines) {
    for (const tag of line.matchAll(/<a\s+(?:name|id)=["']([^"']+)["']/gi)) ids.add(tag[1]);
    const title = /^ {0,3}#{1,6}\s+(.+)$/.exec(line)?.[1];
    if (!title) continue;
    const slug = title
      .trim()
      .replace(/\s+#+$/, "")
      .replace(/\[([^\]]*)\]\([^)]+\)/g, "$1")
      .replace(/<[^>]+>/g, "")
      .toLowerCase()
      .replace(/[^\p{L}\p{M}\p{N} _-]/gu, "")
      .replaceAll(" ", "-");
    let id = slug;
    for (let n = 1; ids.has(id); n++) id = `${slug}-${n}`;
    ids.add(id);
  }
  return ids;
}

export function checkLinks(
  file: string,
  lines: string[],
  headings: Map<string, Set<string>>,
  exists: (path: string) => boolean,
  report: Report,
) {
  for (const [i, line] of lines.entries()) {
    const visible = line.replace(/(`+).*?\1/g, "");
    for (const match of visible.matchAll(
      /\]\((<[^>]+>|(?:[^()\s]|\([^()]*\))+)(?:\s+"[^"]*")?\)|^ {0,3}\[[^\]]+\]:\s*(\S+)/g,
    )) {
      const target = (match[1] ?? match[2]).replace(/^<|>$/g, "");
      if (/^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(target)) continue;
      let path, anchor;
      try {
        const [url, fragment] = target.split("#", 2);
        const relative = decodeURIComponent(url.split("?")[0]);
        path = relative ? posix.join(posix.dirname(file), relative) : file;
        anchor = decodeURIComponent(fragment ?? "");
      } catch {
        report(i + 1, "invalid link encoding");
        continue;
      }
      if (path === ".." || path.startsWith("../") || !exists(path)) {
        report(i + 1, "missing local link target");
      } else if (anchor && headings.has(path) && !headings.get(path)?.has(anchor)) {
        report(i + 1, "missing Markdown section");
      }
      const number = /\[(?:decision )?(\d{4})$/i.exec(visible.slice(0, match.index))?.[1];
      if (number && path.startsWith("docs/decisions/") && !posix.basename(path).startsWith(number + "-")) {
        report(i + 1, "decision link number differs from its target");
      }
    }
  }
}

const privateValues = [
  /-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----/,
  /\bhttps?:\/\/[^\s/:@]+:[^\s/@]+@/i,
  /\b(?:(?:VITE_)?UNIVER_LICENSE(?:_KEY)?|WORKSPACE_SECRET_KEY|CLIENT_SECRET|API_KEY|AWS_SECRET_ACCESS_KEY|GITHUB_TOKEN|ACCESS_TOKEN)["']?\s*[:=]\s*["']?[a-z0-9_+/=-]{16,}/i,
  /\b(?:gh[pousr]_[a-z0-9]{36,}|github_pat_[a-z0-9_]{40,}|sk-(?:proj-)?[a-z0-9_-]{32,})\b/i,
];
const homePath = /(?:^|[\s"'`=(])(?:(?:\/Users|\/home)\/[\w.-]+\/|[a-z]:\\Users\\[\w.-]+\\)/i;

// Synthetic domains are suitable in examples and test fixtures.
function hasAccount(line: string) {
  for (const match of line.matchAll(/\b[\w.+-]{1,64}@([\w-]+(?:\.[\w-]+)+)\b/gi)) {
    if (line.slice(0, match.index).endsWith("://")) continue;
    if (!/(?:^|\.)(?:example\.(?:com|net|org)|example|test|invalid|localhost)$/i.test(match[1])) return true;
  }
  return false;
}

const review = [
  [
    /\b(?:the owner(?: of the project)? (?:asked|said|answered|decided|confirmed)|in (?:progress|review) on `(?:wp|feat|fix)\/)/i,
    "keep the decision and move coordination to the issue",
  ],
  [
    /\b(?:owner decisions? (?:#\d+|[A-Z]\d+)|owner(?:'s (?:answers?|decisions?|choice))?,? (?:on |of )?20\d\d-\d\d-\d\d|owner's answers? \d+)\b/i,
    "keep the outcome and cite a public requirement or decision",
  ],
  [
    /\b(?:wp|feat|fix)\/[\w.-]+ (?:merged with|based on)|\bprivate (?:repo(?:sitory)?|pull request)\b/i,
    "use public evidence or a commit reference",
  ],
  [
    /\b(?:required by (?:regional |local )?law|metadata is never\s+stripped|confirmed will\s+come)\b|\u6cd5\u89c4\u5f3a\u5236\u8981\u6c42|\u6c38\u8fdc\u4e0d\u4f1a\u5265\u79bb/i,
    "describe the current product behavior and limitations",
  ],
  [
    /\b(?:first (?:enterprise )?customer|commercial (?:terms|negotiations)|legally (?:required|locked)|guarantees? compliance|(?:vendor|provider|Univer) (?:promised|will add))\b/i,
    "check customer references, commitments and legal claims",
  ],
  [
    /\b(?:experimental|benchmark.only)\b.*\b(?:production.ready|generally available|enabled by default)\b/i,
    "verify feature status and defaults",
  ],
] as const;

// Include examples in publication checks. Never echo matched text or link targets.
export function checkPublication(text: string, changed: (line: number) => boolean, report: Report) {
  for (const [i, line] of text.split("\n").entries()) {
    if (!changed(i + 1)) continue;
    if (privateValues.some((pattern) => pattern.test(line))) report(i + 1, "possible credential");
    if (homePath.test(line)) report(i + 1, "personal home directory");
    if (hasAccount(line)) report(i + 1, "use a synthetic account or verify the public contact", true);
    if (
      /^\|\s*[\w-]+\s*\|.*\|\s*done\b[^|]*\b(?:external acceptance pending|pending external acceptance|awaiting (?:the )?owner(?:'s)? acceptance)\b/i.test(
        line,
      )
    ) {
      report(i + 1, "keep the package in progress until external acceptance");
    }
    for (const [pattern, message] of review) if (pattern.test(line)) report(i + 1, message, true);
  }
}

export function checkDecisions(
  documents: Map<string, string[]>,
  isNew: (file: string) => boolean,
  report: (file: string, line: number, message: string) => void,
) {
  const index = "docs/README.md";
  const entries = new Set<string>();
  for (const [i, line] of (documents.get(index) ?? []).entries()) {
    const row = /^\|\s*\[(\d{4})\]\((decisions\/[^)]+\.md)\)\s*\|/.exec(line);
    if (!row) continue;
    if (entries.has(row[2])) report(index, i + 1, "duplicate decision index entry");
    entries.add(row[2]);
  }

  const ids = new Set<string>();
  for (const [file, lines] of documents) {
    if (!file.startsWith("docs/decisions/")) continue;
    const id = /^docs\/decisions\/(\d{4})-[a-z0-9-]+\.md$/.exec(file)?.[1];
    if (!id) {
      report(file, 1, "expected NNNN-short-name.md");
      continue;
    }
    if (ids.has(id)) report(file, 1, "duplicate decision number");
    ids.add(id);
    if (!entries.has(file.slice(5))) report(file, 1, "missing from docs/README.md");
    if (/^# (\d{4})\b/.exec(lines[0])?.[1] !== id) report(file, 1, "decision heading must match the file number");

    const header = lines.slice(1, 6).join("\n");
    // An existing record normally acquires this status when a new one is added.
    const superseded = /\bStatus: superseded\b(.*)/i.exec(header);
    if (superseded) {
      const successor = /\]\((\d{4}-[a-z0-9-]+\.md)\)/.exec(superseded[1])?.[1];
      if (!successor || !documents.has("docs/decisions/" + successor) || successor === posix.basename(file)) {
        report(file, 3, "link the superseding decision on the status line");
      }
    }

    // Preserve earlier records with prose status lines and unknown approval dates.
    if (!isNew(file)) continue;
    const date = /^Date: (\d{4}-\d{2}-\d{2})\b/m.exec(header)?.[1];
    if (!date || !Number.isFinite(Date.parse(date)) || new Date(date).toISOString().slice(0, 10) !== date) {
      report(file, 3, "expected a valid decision date (YYYY-MM-DD)");
    }
    if (!/\bStatus: (proposed|accepted|superseded|deprecated)(?:[.\s]|$)/i.test(header)) {
      report(file, 3, "expected a decision status from the template");
    }
  }
}
