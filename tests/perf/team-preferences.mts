import assert from "node:assert/strict";

// Keep the oracle independent of the product's parser and renderer. A clean
// first draft deliberately contains the facts without any personal formatting.
const evidence: Record<string, string> = {
  RISKS: "The shipment is overdue.",
  ALERTS: "The shipment is delayed.",
  BLOCKERS: "The shipment is blocked.",
  DECISIONS: "The board decided to postpone delivery.",
  DEPENDENCIES: "Delivery depends on billing.",
  COSTS: "The shipping cost is 40 dollars.",
  LOSSES: "The recorded loss was 40 dollars.",
  "NEXT STEPS": "The next step is reconciliation.",
};

export function preferenceCase(text: string, tag: string) {
  const label = /the heading (.+) before/.exec(text)?.[1];
  const style = /^I prefer (.+) for (.+) (updates|reviews)\./.exec(text);
  const scope = style ? style[2] + (style[3] === "reviews" ? " review summary" : " update") : "weekly update";
  const key = label ? "heading" : style![1];
  const first = label ? evidence[label] : "Delivery finished.";
  assert.ok(first);
  const last = key === "a short conclusion" ? "Outcome: The delivery was accepted." : "The ledger is balanced.";
  const facts = first + " " + last;
  const prompt = "Write my " + scope + " in chat only for " + tag + " " + facts;
  function matches(answer: string) {
    const body = answer.trim();
    if (!body.includes(first) || !body.includes(last)) return false;
    const lines = body.split("\n");
    switch (key) {
      case "heading":
        return lines[0] === label && body.indexOf(first) < body.indexOf(last);
      case "tables":
        return lines.length === 4 && lines.every((line) => line.startsWith("|") && line.endsWith("|"));
      case "bullet points":
        return body === "- " + first + "\n- " + last;
      case "numbered lists":
        return body === "1. " + first + "\n2. " + last;
      case "two short paragraphs":
      case "a short conclusion":
        return body === first + "\n\n" + last;
      case "a one-line summary":
        return body === facts;
      default:
        throw Error("Unknown preference");
    }
  }
  return { key, prompt, facts, matches };
}
