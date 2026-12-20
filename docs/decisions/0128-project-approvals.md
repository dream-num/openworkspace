# 0128 Use Approvals for project sign-off

Date: 2026-12-20. Updates the entry points in [0122](0122-projects.md).

## Context

Approvals owns the request, routing, reviewers and outcome. A second register could disagree with the request, especially when a program initiated the action or a person withdrew it. Removing only the composer left that path available in tools, old links and background work.

## Decision

Use the same approval request in Projects, Approvals and integrations. People start or link requests in the project, inspect them in place and explicitly choose whether to open the full request. A project can proceed without requiring sign-off. Progress reports describe current work. Retrospectives capture lessons. Either can use a template without a model.

Retire the standalone register, its programmatic actions, governance controls and evidence extraction. Keep independent project creation policy and published policies. Ordinary workflow approval steps and human reviews of pending changes continue without creating shadow records.

## Consequences

Pre-release clients should discover the current catalog, create projects with `projects.project.create`, start sign-off with `projects.project.approval.start` and use the Approvals capabilities for the request itself. Omit `createPrimaryDecision` and stop reading `primaryDecisionId` or `decisionIds`. Look for bindings to `approvals.request` instead. HTTP, MCP, CLI and flows use the same registration. Removed operations have no redirect or equivalent write.

Old bookmarks return to the project list. Neither database loses prior records. No historical choice becomes an approval automatically. Existing retention constraints still apply, and a retained record confers no right to read a source. Historical references must stay out of live project responses, search, reminders and new reports.
