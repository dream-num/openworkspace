export default {
  "office.starter.pending": "An editor must finish creating this file from its template first. Try again shortly.",
  "office.author.app": "{name} (app)",
  "office.author.agent": "{name} (AI)",
  "office.author.delegated": "{person} via {app} (AI)",
  "office.generate.audioName": "{name} (Audio)",
  "office.review.disabled":
    "Your organization does not offer worktrees. An administrator turns them on in Admin, under Features.",
  "office.review.service":
    "This server runs without the collaboration service, which keeps a document's worktrees, so there is nowhere to keep an agent's change apart for review.",
  "office.covers.setup": "Set WORKSPACE_COVERS_URL (or run `pnpm covers`) to enable file covers.",
  "office.covers.page": "The cover service needs its built render page (`pnpm build:render`).",
  "office.covers.browser": "The cover service needs a Chromium browser (`pnpm covers`).",
  "office.covers.missing": "The cover service is unavailable.",
  "office.review.staleReminderTitle": "Unmerged agent draft waiting for review",
  "office.review.staleReminderBody":
    "An agent worktree has been waiting for over {days} days. It was re-checked against the latest document.",
  "office.review.staleDiscardedTitle": "Stale agent draft discarded",
  "office.review.staleDiscardedBody":
    "An unmerged agent worktree was discarded after {days} days without confirmation.",
  "office.refusal.file": "There is no such file, or it is not shared with you.",
  "office.refusal.worktree": "This worktree no longer exists, or you cannot see it.",
  "office.refusal.worktreeHidden":
    "Only people who may edit this document, and its reviewers, can open an agent’s worktree. It holds changes nobody has merged yet.",
  "office.review.staleWaiting":
    "The draft by {agent} has waited {days, plural, one {# day} other {# days}} for confirmation.",
  "office.review.staleConflict":
    "The draft by {agent} no longer fits the document. Someone else changed the same part.",
  "office.review.staleDiscardRule":
    "It is discarded after {days, plural, one {# day} other {# days}} if nobody confirms it.",
  "office.review.staleDiscarded":
    "The draft by {agent} was discarded because nobody confirmed it within {days, plural, one {# day} other {# days}}. The document has not changed.",
  "office.review.openDraft": "Review draft",
};
