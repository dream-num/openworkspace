/** Live events shared by the private Chat and call controls. */
export { agentProfileChanged } from "@open-workspace/core/agent-activity";
export const conversationChanged = "copilot.agent.conversation.changed";
export const meetingPreviewSourceChanges = [
  "calendar.event.updated",
  "calendar.event.deleted",
  "chat.message.edited",
  "chat.message.removed",
];
export const copilotRunStarted = "copilot.run.started";
export const copilotSessionRemoved = "copilot.session.removed";
/** Source changes that refresh the employee's private secretary conversation. */
export const secretarySourceChanges = [
  "mail.message.sent",
  "mail.message.arrived",
  "mail.message.moved",
  "files.file.changed",
  "chat.message.created",
  "chat.message.edited",
  "chat.message.removed",
  "chat.member.removed",
  "chat.preference.changed",
  "chat.conversation.deleted",
];

/** A private conversation with the signed-in person's Workspace Agent. */
export const highlightSources = ["direct", "mention", "thread"] as const;
export const highlightFormats = ["todo", "doc", "sheet", "slide"] as const;
export type HighlightFormat = (typeof highlightFormats)[number];
export type HighlightSource = (typeof highlightSources)[number];
export interface HighlightPreferences {
  sources: HighlightSource[];
  minutes: number;
  version: number;
}
export interface ChatHighlight {
  author: string;
  excerpt: string;
  route: string;
  reason: HighlightSource;
}

/** Destinations offered for an employee's private notice. Each module owns its own submission. */
export const stepOperations = {
  sheet: "office.document.create",
  slide: "office.document.create",
  task: "todos.item.create",
  meeting: "calendar.event.create",
  chat: "chat.conversation.create",
  mail: "mail.draft.save",
  update: "copilot.agent.project.stage",
  report: "office.document.create",
  contract: "office.document.create",
  approval: "approvals.request.create",
  project: "projects.project.create",
  flow: "copilot.schedule.create",
  site: "sites.project.create",
  form: "forms.form.create",
} as const;

export type NoticeStep = keyof typeof stepOperations;
export const noticeSteps = Object.keys(stepOperations) as NoticeStep[];

export const projectAlertKinds = [
  "deadline",
  "missed",
  "overdue",
  "today",
  "conflict",
  "overlap",
  "behind",
  "approaching",
  "milestone",
  "unplanned",
] as const;
export interface ProjectSlot {
  projectId: string;
  taskId: string;
  title: string;
  version: number;
  block?: { start: string; end: string; timeZone: string; startAt: string; endAt: string };
  blocked?: boolean;
}

export interface ProjectAlert {
  kind: (typeof projectAlertKinds)[number];
  title: string;
  date: string;
  count: number;
  taskId?: string;
  overlapWith?: { id: string; title: string };
  prerequisite?: { id: string; title: string };
  openTask?: { id: string; title: string };
}

export interface AgentNotice {
  /** Only present on a private notice while all of its original turns remain readable. */
  preference?: string;
  inboxOnly?: boolean;
  id: string;
  at: number;
  kind: "proposal" | "work";
  title: string;
  highlight?: ChatHighlight[];
  highlightRevision?: string;
  highlightOutputs?: { id: string; format: HighlightFormat }[];
  minutes?: {
    recording: string;
    points: string[];
    topics?: string[];
    disagreements?: string[];
    questions?: string[];
    proposed?: string[];
    unassigned?: string[];
    todos?: { id: string; title: string; due?: string; pending?: boolean }[];
    file?: string;
    create?: { summary: string; expectedRevision: number };
  };
  meetingRecap?: {
    summary: string;
    call: string;
    meeting?: string;
    title?: string;
    decisions: string[];
    actions: { title: string; todo?: string; dueDate?: string; acceptedInMeeting?: boolean }[];
    openQuestions?: string[];
    link: string;
    file?: string;
  };
  preparation?: {
    event: string;
    recurrenceId: string;
    start: string;
    points: { text: string; route: string }[];
    file?: string;
  };
  todo?: { id: string; title: string };
  dueGroup?: string;
  agenda?: ProjectSlot[];
  projects?: {
    id: string;
    title: string;
    items: ProjectAlert[];
    followUp?: boolean;
    routine?: string;
    steps?: NoticeStep[];
    delegated?: boolean;
    reminder?: string;
    dueGroups?: string[];
  }[];
  report?: { id: string; name: string };
  followup?: {
    mailbox: string;
    message: string;
    item: string;
    subject: string;
    excerpt: string;
    recipients: string[];
    reply?: string;
  };
  attendeeNotes?: {
    id: string;
    call: string;
    meeting?: string;
    meetingTitle?: string;
    agentName: string;
    summary: string;
    spokeUpdate: boolean;
    itemCount: number;
  };
  request?: string;
}

export interface AgentCallingSettings {
  enabled: boolean;
  onProposal: boolean;
  at?: number;
  /** The event to discuss at the chosen time, checked again as the person when read. */
  calendarEvent?: string;
  version: number;
}

export const agentCallStates = ["ringing", "accepted", "declined", "ended", "missed"] as const;
export interface AgentCallInvitation {
  id: string;
  session: string;
  state: (typeof agentCallStates)[number];
  createdAt: number;
  expiresAt: number;
}

export interface AgentConversation {
  session: string;
  /** Changes when the employee clears the conversation. */
  generation?: number;
  notices: AgentNotice[];
  highlightPreferences?: HighlightPreferences;
  calling: AgentCallingSettings;
  invitation?: AgentCallInvitation;
}
