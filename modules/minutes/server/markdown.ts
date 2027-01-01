import type { MeetingSummary } from "@open-workspace/core/call-artifacts";

// A meeting can contain URLs, inline HTML, or Markdown syntax. Its words remain literal text in the exported document.
function literal(text: string) {
  return text
    .replace(/\s+/gu, " ")
    .trim()
    .replace(/[!-/:-@[-`{-~]/g, "\\$&");
}
function time(ms: number) {
  const whole = Math.floor(ms / 1000);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}.${String(ms % 1000).padStart(3, "0")}`;
}

export function summaryMarkdown(summary: MeetingSummary): string {
  const lines = ["# Meeting minutes", "", `Transcript revision ${summary.sourceRevision}`, ""];
  if (summary.overview) {
    lines.push("## Overview", "", literal(summary.overview.text), "");
    for (const cite of summary.overview.evidence) lines.push(`- \`${time(cite.startMs)}–${time(cite.endMs)}\``);
    lines.push("");
  }
  for (const section of ["Summary", "Next steps"] as const) {
    const items = summary.structuredResult.filter((item) =>
      section === "Next steps" ? item.kind === "action" : item.kind !== "action",
    );
    if (!items.length) continue;
    lines.push("## " + section, "");
    for (const item of items) {
      const split = item.kind === "action" ? -1 : item.text.indexOf("\n\n");
      if (split > 0 && item.text.slice(split).trim()) {
        lines.push("", "### " + literal(item.text.slice(0, split)), "", literal(item.text.slice(split)), "");
      } else {
        lines.push(`- **${item.kind}** — ${literal(item.text)}`);
      }
      if (item.confirmedInMeeting) lines.push("  - Confirmed in meeting");
      if (item.acceptedInMeeting) lines.push("  - Accepted in the meeting (pending owner confirmation)");
      if (item.assigneeId) lines.push("  - Confirmed owner: " + literal(item.assigneeId));
      if (item.dueDate) lines.push("  - Confirmed due date: " + literal(item.dueDate));
      else if (item.suggestedDue && !item.text.includes(item.suggestedDue.phrase))
        lines.push("  - Quoted deadline: " + literal(item.suggestedDue.phrase));
      for (const cite of item.evidence) lines.push(`  - \`${time(cite.startMs)}–${time(cite.endMs)}\``);
    }
    lines.push("");
  }
  if (summary.parkedItems?.length) {
    lines.push("## Parked items", "");
    for (const parked of summary.parkedItems) {
      const by = parked.raisedByName ?? parked.raisedBy;
      lines.push(`- ${literal(parked.text)}${by ? ` (raised by ${literal(by)})` : ""}`);
    }
    lines.push("");
  }
  if (summary.openQuestions?.length) {
    lines.push("## Open questions", "");
    for (const entry of summary.openQuestions) {
      lines.push(`- **open question** — ${literal(entry.question)} (asked by ${literal(entry.askedBy.name)})`);
    }
    lines.push("");
  }
  if (
    !summary.overview &&
    !summary.structuredResult.length &&
    !summary.parkedItems?.length &&
    !summary.openQuestions?.length
  )
    lines.push("No supported points were found in this transcript.");
  return lines.join("\n") + "\n";
}
