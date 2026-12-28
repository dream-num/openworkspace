import type { AgentNotice, ProjectSlot } from "@open-workspace/copilot-contracts";
import { suggestions } from "./next-steps.ts";
import type { Step, StepSource } from "./next-steps.ts";

export interface ReminderItem {
  source: StepSource;
  plan: Step[];
  slot?: ProjectSlot;
  preparation?: AgentNotice["preparation"];
}

/** Quiet updates may replace one project in a previous delivery. Never borrow work from a different delivery. */
export function reminderItems(notices: AgentNotice[], reference: string): ReminderItem[] {
  const slots = notices.flatMap((notice) => notice.agenda ?? []);
  const projects: ReminderItem[] = [];
  const due: ReminderItem[] = [];
  for (const notice of notices) {
    if ((notice.id === reference || notice.dueGroup === reference) && !notice.projects) {
      const { id, title, minutes, meetingRecap, todo, preparation } = notice;
      if (!minutes && !meetingRecap && !todo && !preparation) continue;
      const source = { id, title, minutes, meetingRecap, todo };
      due.push({ source, preparation, plan: suggestions(source) });
      continue;
    }
    for (const project of notice.projects ?? []) {
      if ((project.reminder ?? notice.id) !== reference && !project.dueGroups?.includes(reference)) continue;
      const source = { id: notice.id, title: notice.title, project };
      projects.push({ source, plan: suggestions(source) });
    }
  }
  const rank = (row: ReminderItem) => {
    const index = slots.findIndex((slot) => slot.projectId === row.source.project?.id);
    return index < 0 ? slots.length : index;
  };
  const ordered = projects.sort((a, b) => rank(a) - rank(b));
  const calendar = slots.flatMap((slot) => {
    const row = projects.find((row) => row.source.project?.id === slot.projectId);
    return row && slot.block ? [{ source: row.source, plan: [], slot }] : [];
  });
  // Preserve agenda priority even when the first project only needs time reserved.
  const primary = ordered.map((row) => {
    if (row.plan.length) return row;
    return calendar.find((item) => item.source === row.source) ?? row;
  });
  return [...primary, ...due, ...calendar.filter((item) => !primary.includes(item))];
}

export interface ReviewReceipt {
  step?: Step;
  file?: string;
  pending?: string;
  finished?: boolean;
}

/** Store identifiers only. A subsequent handoff must re-read its saved source with the current permissions. */
export function receiptKey(scope: string, row: ReminderItem) {
  return JSON.stringify([scope, row.source.id, row.source.project?.id, row.plan, row.slot?.taskId, row.slot?.version]);
}

const memory = new Map<string, ReviewReceipt>();
export function receipt(key: string): ReviewReceipt {
  const value = memory.get(key);
  if (value) return value;
  try {
    const saved = JSON.parse(sessionStorage.getItem("ows-notice-review:" + key) ?? "null");
    if (!saved || typeof saved !== "object") return {};
    return {
      ...(typeof saved.file === "string" && { file: saved.file }),
      ...(typeof saved.pending === "string" && { pending: saved.pending }),
      ...(typeof saved.step === "string" && { step: saved.step }),
      finished: saved.finished === true,
    };
  } catch {
    return {};
  }
}

export function recordReceipt(key: string, value: ReviewReceipt) {
  memory.set(key, value);
  try {
    sessionStorage.setItem("ows-notice-review:" + key, JSON.stringify(value));
  } catch {
    /* A storage restriction still leaves the current tab's in-memory receipt. */
  }
}
