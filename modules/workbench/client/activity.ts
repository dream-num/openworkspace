/** The apps whose record of a person's own work is kept. */
export type Recorded = "tasks" | "drive" | "approvals" | "chat";
/** One thing the person did, as `workbench.activity.list` tells it. */
export interface Fact {
  source: Recorded; id: string; at: number; title?: string;
  action: "completed" | "sent" | "created" | "edited" | "submitted" | "decided" | "returned";
}
