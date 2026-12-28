import { noticeSteps, stepOperations } from "@open-workspace/copilot-contracts";
import type { AgentNotice, NoticeStep } from "@open-workspace/copilot-contracts";
import { FILE_RESOURCE_TYPE } from "@open-workspace/core/files";
import type { ProjectRecord } from "@open-workspace/core/projects";

export type ProjectReview = NonNullable<AgentNotice["projects"]>[number];
export type StepSource = Pick<AgentNotice, "id" | "title" | "minutes" | "todo" | "meetingRecap"> & {
  project?: ProjectReview;
};
export type Person = { id: string; name: string; email?: string };

export { stepOperations };
export type Step = NoticeStep;
export const steps = noticeSteps;

export function linkedFiles(project?: ProjectRecord) {
  // Each binding keeps a historical revision. One live file can appear at several milestones.
  const files =
    project?.bindings.filter(
      (row) =>
        row.resource.type === FILE_RESOURCE_TYPE &&
        row.resource.workspace === project.workspaceId &&
        row.pinnedNativeRevision !== undefined,
    ) ?? [];
  return [...new Map(files.map((row) => [row.resource.id, row])).values()];
}

/** An actionable title, never a guessed deadline or a guessed recipient extracted from free text. */
export function focusOf(source: StepSource) {
  const item = source.project?.items[0];
  return (
    item?.prerequisite?.title ??
    item?.openTask?.title ??
    item?.title ??
    source.todo?.title ??
    source.minutes?.proposed?.[0] ??
    source.minutes?.unassigned?.[0] ??
    source.minutes?.todos?.[0]?.title ??
    source.minutes?.disagreements?.[0] ??
    source.minutes?.questions?.[0] ??
    source.minutes?.points[0] ??
    source.meetingRecap?.actions[0]?.title ??
    source.meetingRecap?.openQuestions?.[0] ??
    source.title
  );
}

export function suggestions(source: StepSource): Step[] {
  const { project, minutes, meetingRecap } = source;
  // An explicit empty decision means there is nothing else to prepare.
  if (project?.steps) return project.steps;
  if (project?.routine) return ["flow"];
  if (project?.delegated) return ["chat"];
  if (project?.items.some((row) => ["deadline", "today", "milestone", "missed", "approaching"].includes(row.kind)))
    return ["report"];
  if (project?.followUp || project?.items.some((row) => row.prerequisite)) return ["report"];
  if (minutes?.proposed?.length || minutes?.unassigned?.length || meetingRecap?.actions.some((row) => !row.todo))
    return minutes?.questions?.length ? ["task", "form"] : ["task"];
  if (minutes?.disagreements?.length) return ["meeting"];
  if (minutes?.questions?.length || meetingRecap?.openQuestions?.length) return ["form"];
  return [];
}

export function reviewFacts(source: StepSource, risk: (item: ProjectReview["items"][number]) => string) {
  const { project, minutes, meetingRecap } = source;
  if (project) return project.items.map(risk);
  if (minutes)
    return [
      ...(minutes.topics ?? []),
      ...minutes.points,
      ...(minutes.disagreements ?? []),
      ...(minutes.questions ?? []),
      ...(minutes.proposed ?? []),
      ...(minutes.unassigned ?? []),
      ...(minutes.todos?.map((row) => row.title) ?? []),
    ];
  if (meetingRecap)
    return [
      ...meetingRecap.decisions,
      ...(meetingRecap.openQuestions ?? []),
      ...meetingRecap.actions.map((row) => row.title),
    ];
  return [focusOf(source)];
}

/** Suggest a confirmed task owner only. Project membership, meeting attendance and names in text are not consent to contact. */
export function contactFor(review: ProjectReview, project: ProjectRecord, self: string): Person | undefined {
  const first = review.items[0];
  const id = first?.prerequisite?.id ?? first?.openTask?.id ?? first?.taskId;
  if (!self || !id || review.id !== project.id) return;
  const task = project.bindings.find(
    (binding) =>
      binding.resource.type === "todos.item" &&
      binding.resource.workspace === project.workspaceId &&
      binding.resource.id === id,
  )?.taskSchedule;
  const owner = task?.assignee;
  if (task?.state !== "open" || !owner || owner.id === self) return;
  const member = project.participants.find((person) => person.userId === owner.id);
  if (!member && project.ownerId !== owner.id) return;
  return { id: owner.id, name: member?.name || owner.name || owner.id, ...(member?.email && { email: member.email }) };
}

export function currentSource(source: StepSource, notices: AgentNotice[]) {
  const current = notices.find((row) => row.id === source.id);
  if (!current) return false;
  if (source.project) {
    const match = current.projects?.find((row) => row.id === source.project?.id);
    return (
      match?.title === source.project.title &&
      JSON.stringify(match.items) === JSON.stringify(source.project.items) &&
      match.routine === source.project.routine &&
      match.delegated === source.project.delegated &&
      JSON.stringify(match.steps) === JSON.stringify(source.project.steps)
    );
  }
  return (["minutes", "todo", "meetingRecap"] as const).every(
    (key) => JSON.stringify(current[key]) === JSON.stringify(source[key]),
  );
}

const escape = (value: string) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

/** Sites receives a static, unpublished snapshot with literal text only. */
export function dashboard(title: string, entries: string[]) {
  return `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${escape(title)}</title><style>body{font:1rem/1.6 system-ui;max-width:64rem;margin:3rem auto;padding:0 1rem;overflow-wrap:anywhere}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(16rem,100%),1fr));gap:1rem}
article{border:1px solid currentColor;border-radius:1rem;padding:1rem}small{font-variant-numeric:tabular-nums}</style>
<h1>${escape(title)}</h1><main>${entries.map((item, i) => `<article><small>${i + 1} / ${entries.length}</small><p>${escape(item)}</p></article>`).join("")}</main>`;
}
