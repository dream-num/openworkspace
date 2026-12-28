import { callCapability } from "@open-workspace/client-core/capabilities";
import type { PinnedAnchor } from "@open-workspace/core/anchors";
import { DISCUSSION_EVENT, projectForSchedule, projectIncludesEvent } from "@open-workspace/core/projects";
import type { ProjectIdentitySnapshot } from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { instant } from "@open-workspace/intl/time";
import { projectApi } from "./project-api";
import { conversationType } from "./project-groups";

interface Occurrence {
  event: string;
  calendar: string;
  recurrenceId: string;
  start: string;
  end: string;
  time: { kind: string };
  hidden?: boolean;
  invited?: boolean;
  response?: string;
}

async function personalEvent(item: Occurrence, userId: string) {
  if (item.invited || item.response === "accepted" || item.calendar === "primary:" + userId) return true;
  // Seeing a team calendar does not by itself put the reader in its meetings.
  type Guest = { id: string };
  const event = await callCapability<{
    createdBy: string;
    attendees: Guest[];
    occurrences?: { recurrenceId: string; attendees: Guest[] }[];
  }>("calendar.event.get", { event: item.event });
  return (
    event.createdBy === userId ||
    event.attendees.some((person) => person.id === userId) ||
    event.occurrences?.some(
      (slot) => slot.recurrenceId === item.recurrenceId && slot.attendees.some((person) => person.id === userId),
    )
  );
}

export async function scheduledProject(identity: ProjectIdentitySnapshot, candidates: string[], now = Date.now()) {
  try {
    const { occurrences } = await callCapability<{ occurrences: Occurrence[] }>("calendar.event.list", {
      from: instant(now),
      to: instant(now + 1),
    });
    const current = occurrences.filter(
      (item) =>
        !item.hidden &&
        item.time.kind !== "allDay" &&
        item.response !== "declined" &&
        item.response !== "agent" &&
        Date.parse(item.start) <= now &&
        now < Date.parse(item.end),
    );
    const targets = [
      ...Array.from(new Set(current.map((item) => item.event)), (id) => ({ type: DISCUSSION_EVENT, id })),
      ...Array.from(new Set(current.map((item) => item.calendar)), (id) => ({ type: "calendar.calendar", id })),
    ];
    // A partial list could turn an ambiguous match into a false positive.
    if (!targets.length || targets.length > 100) return;
    const live = await projectApi.identityMe(targets);
    if (live.workspaceId !== identity.workspaceId || live.userId !== identity.userId) return;
    const goals = live.activeGoals.filter((goal) => candidates.includes(goal.id));
    const attending: Occurrence[] = [];
    for (const item of current) {
      if (goals.some((goal) => projectIncludesEvent(goal, item)) && (await personalEvent(item, identity.userId)))
        attending.push(item);
    }
    if (!attending.length) return;
    return {
      id: projectForSchedule(goals, attending)?.id,
      until: Math.min(...attending.map((item) => Date.parse(item.end))),
    };
  } catch {
    // Calendar is optional. A missing or inaccessible schedule leaves the choice open.
    return undefined;
  }
}

export async function communicationProjects({ resource, anchor }: PinnedAnchor) {
  // A Chat selection identifies a message, but the project binding belongs to its space.
  const targets = [];
  if (anchor.kind === "message") targets.push({ type: conversationType, id: anchor.conversation });
  if (anchor.kind === "task") targets.push({ type: "todos.item", id: anchor.taskId });
  if (anchor.kind === "comment") targets.push({ type: FILE_RESOURCE, id: resource.id });
  const identity = await projectApi.identityMe(targets);
  if (identity.workspaceId !== resource.workspace) return { projects: [], selected: undefined };
  const projects = identity.activeGoals.filter((goal) => goal.state === "active" && goal.canCollectEvidence);
  const direct = identity.activeGoals.filter((goal) => goal.boundResources.length > 0);
  const candidates = direct.length ? direct : identity.activeGoals;
  if (!projects.length) return { projects, selected: undefined };
  const selected =
    direct.length === 1
      ? direct[0].id
      : (
          await scheduledProject(
            identity,
            candidates.map((goal) => goal.id),
          )
        )?.id;
  return { projects, selected: projects.find((goal) => goal.id === selected)?.id };
}
