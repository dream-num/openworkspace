import { createHash } from "node:crypto";
import type { DocumentPurpose } from "@open-workspace/core/learning";
import { intlTextProvider } from "@open-workspace/intl/text";
import { words } from "@open-workspace/server-core/agent-access";
import { direction, supportsResult } from "./document-relations.ts";

// Separate the requested operation from its subject. A translation or a write
// mentioning the same business terms is not a request to repeat an analysis.
const operations: [DocumentPurpose["action"], RegExp][] = [
  ["translate", /\b(?:translat\w*|locali[sz]\w*)\b|\u7ffb\u8bd1|\u8bd1\u6210|\u7ffb\u8b6f/iu],
  ["summarize", /\b(?:summari[sz]\w*|summary|briefing|digest)\b|\u603b\u7ed3|\u6458\u8981|\u6982\u62ec|\u7e3d\u7d50/iu],
  [
    "calculate",
    /\b(?:calculat\w*|compute|estimate|recalculate)\b|\u8ba1\u7b97|\u6838\u7b97|\u6d4b\u7b97|\u8a08\u7b97/iu,
  ],
  ["extract", /\b(?:extract|transcribe|list|enumerate)\b|\u63d0\u53d6|\u5217\u51fa|\u62bd\u53d6/iu],
  [
    "inspect",
    /\b(?:check|compare|verify|review|reconcile|validate|audit|assess|inspect|analy[sz]e|what|which)\b|\u6838\u5bf9|\u6838\u67e5|\u68c0\u67e5|\u6bd4\u8f83|\u5bf9\u6bd4|\u5206\u6790|\u5ba1\u6838|\u6838\u5be6|\u6838\u5c0d|\u591a\u5c11|\u662f\u5426/iu,
  ],
];
const incompatible =
  /\b(?:not|never|don['’]t|without|send|publish|approve|delete|edit|modify|rewrite|replace|share|submit|schedule|email|upload|rename|export)\b|\u4e0d\u8981|\u65e0\u9700|\u4fee\u6539|\u53d1\u9001|\u63d0\u4ea4|\u5220\u9664|\u53d1\u5e03|\u5bfc\u51fa|\u6539\u5199|\u5206\u4eab/iu;
const generic = words(
  "file files documents attached attachment read both guide guides compare check review verify using current result above below first second",
);
export function operation(text: string) {
  if (incompatible.test(text)) return;
  const goals = operations.filter(([, pattern]) => pattern.test(text));
  // A question word alone should not override a more specific request.
  if (goals.length > 1 && goals.at(-1)?.[0] === "inspect" && /\b(?:what|which)\b/i.test(text)) goals.pop();
  if (goals.length === 1) return goals[0][0];
}

function subjects(text: string) {
  return [
    ...words(
      text
        .slice(0, 16_384)
        .normalize("NFKC")
        .replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2"),
    ),
  ].filter((term) => !generic.has(term));
}

function evidence(text: string) {
  const bounded = text
    .slice(0, 16_384)
    .normalize("NFKC")
    .replace(/(\d),(?=\d{3}(?:\D|$))/g, "$1");
  const quantities = bounded.match(/\d+(?:\.\d+)?%?/g) ?? [];
  return new Set([...subjects(bounded), ...quantities]);
}

// Scope fingerprints to the private user and source set. Never copy terms,
// numbers or model text from the documents into a skill or a learning export.
function fingerprint(scope: string, term: string) {
  return createHash("sha256")
    .update(JSON.stringify([scope, term]))
    .digest("hex")
    .slice(0, 24);
}

export function purposeScope(workspace: string, actor: string, files: ReadonlySet<string>) {
  return JSON.stringify([workspace, actor, [...files].sort()]);
}

export function documentPurpose(
  scope: string,
  prompt: string,
  answer: string,
  documents: string[],
): DocumentPurpose | undefined {
  const action = operation(prompt);
  if (!action || !answer.trim() || !documents.length) return;
  if (
    /\b(?:cannot|could not|can't|unable to|inconclusive|insufficient evidence|not enough information)\b|\u65e0\u6cd5|\u4e0d\u80fd\u786e\u8ba4|\u4fe1\u606f\u4e0d\u8db3|\u8bc1\u636e\u4e0d\u8db3|\u7121\u6cd5/iu.test(
      answer,
    )
  )
    return;
  const result = evidence(answer);
  const files = documents.map(evidence);
  // A check cannot introduce an unsupported amount or percentage. A
  // calculation can legitimately produce a new value from the operands.
  const link = direction(prompt);
  if (link === null) return;
  if ((action === "inspect" || action === "extract") && !supportsResult(link, answer, documents)) return;
  // Successful I/O is insufficient. Require a distinct signal in the
  // result from each source, not a phrase repeated in every attachment.
  for (const file of files) {
    const supported = [...file].some(
      (term) => result.has(term) && files.every((other) => other === file || !other.has(term)),
    );
    if (!supported) return;
  }
  const topics = subjects(prompt).filter((term) => files.some((f) => f.has(term)) && result.has(term));
  if (topics.length < 2) return;
  return {
    action,
    topics: topics.slice(0, 16).map((term) => fingerprint(scope, term)),
    ...(link && { relation: fingerprint(scope, link) }),
  };
}

// Only published, unambiguous aliases can supply a missing business term.
// Never match a short alias inside a different word or use an alias as a verb.
export function approvedSynonyms(prompt: string, aliases: readonly (readonly string[])[]) {
  const owners = new Map<string, readonly string[] | undefined>();
  for (const group of aliases) {
    for (const alias of group) {
      const key = alias.normalize("NFKC").toLowerCase();
      owners.set(key, owners.has(key) ? undefined : group);
    }
  }
  const extra = new Set<string>();
  if (!owners.size) return extra;
  const request = prompt.slice(0, 16_384).normalize("NFKC").toLowerCase();
  for (const { segment, isWordLike } of intlTextProvider.segment(request, undefined, "word")) {
    if (!isWordLike) continue;
    const group = owners.get(segment);
    if (!group) continue;
    for (const alias of group) {
      if (owners.get(alias.normalize("NFKC").toLowerCase()) !== group) continue;
      const terms = subjects(alias);
      if (terms.length === 1) extra.add(terms[0]);
    }
  }
  return extra;
}

export function fitsPurpose(scope: string, prompt: string, purpose: DocumentPurpose, synonyms?: Set<string>) {
  if (operation(prompt) !== purpose.action) return false;
  const link = direction(prompt);
  if (link === null || (link && fingerprint(scope, link)) !== purpose.relation) return false;
  const asked = new Set(
    subjects(prompt)
      .slice(0, 128)
      .map((term) => fingerprint(scope, term)),
  );
  // A synonym may corroborate one term. It cannot supply a subject by itself.
  let overlap = purpose.topics.filter((term) => asked.has(term)).length;
  if (synonyms && overlap > 0) {
    for (const term of synonyms) {
      const alternative = fingerprint(scope, term);
      if (purpose.topics.includes(alternative) && !asked.has(alternative)) {
        overlap++;
        break;
      }
    }
  }
  // Two incidental terms can name the context without naming the actual
  // business subject. With short signatures require every learned term.
  return overlap >= 2 && overlap * 4 >= purpose.topics.length * 3;
}
