---
name: admin-approvals
description: Manage organization and department approval templates, immutable template versions, DoA approval chains, read-only smart-table reporting sync, and BP21 retention sweeps for Open Workspace Approvals.
metadata:
  version: "{{version}}"
  audience: administrators
---

# Administering Approvals

Use this runbook when setting up or maintaining approval templates, conditional and Delegation of Authority (DoA) approval chains, per-department route overrides, read-only reporting smart tables, or retention sweeps in `modules/approvals`.

## Rules

- **Never ask for a secret, and never repeat one.**
- **Ask before anything that changes how people sign in, or deletes, restores or moves data.**
- **Say what you could not verify.**
- Never approve or decline an approval request on a person's behalf unless they have explicitly granted a template-scoped AX1 delegation.
- Keep operational approval records strictly inside `modules/approvals` (never move source-of-truth records into shared smart tables, which do not enforce per-record read hiding).

## Check first

1. Inspect starter templates with `capability:approvals.template.starters` and existing templates with `capability:approvals.template.list` (`includeAll: true`).
2. Read any template and its immutable version history with `capability:approvals.template.get`.
3. Confirm whether the administrator holds organization-wide or department-scoped `approvals.templates.manage` privileges before editing org-wide templates versus department-scoped templates (`scopeDepartmentId`).

## Business categories and analytics

Use `capability:approvals.category.list` to inspect the catalog and its current revision. With organization-wide `approvals.categories.manage`, use `capability:approvals.category.change` with that revision. Check template usage before disabling. Confirm the destination before merging. The old id remains queryable, but a merge cannot be reversed. Refresh after a revision conflict.

With `approvals.analytics.read`, use `capability:approvals.report.get` for aggregates within the requester's department scope. The default is the last 30 days. Compare the combined view with `original: true` to split merged keys. An empty category id selects requests with no classification. Individual drill-downs through `capability:approvals.hub.list` require independent record access. A signed-in person can save filters and subscribe to private summaries with `capability:approvals.report.save`.

## Author or revise an approval workflow

For a new amount-based step, bind the amount or computed total in `formSchema.amountFieldId`. Use `target.kind = manager_chain` and a stop rule with `kind = until_approval_limit`, `source = manager_chain` and `requireCoverage = true`. Choose `role_holders` for approval by increasing role limits. Use the existing template ID to simulate a change. Check equality and an amount just above the limit. Explain the returned `effectiveLimits`, their sources and each step's `limitCovered` value. Leave policy edits to organization role managers.

An exhausted manager chain blocks submission by default. Set `fallbackRoleId` only for a designated role that may approve the outstanding amount. Review the holders, currency warnings and upper bound for each checked step. When the operator also manages organization roles, pass proposed `limitChanges` alongside the editable design. Use the same requester and amounts to compare `previousPreviews` with `previews`. Save the proposals with the draft. They take effect on publication. Omit them on subsequent edits to retain them, or send an empty list to withdraw them.

When a step has `requiresAuthority`, check that the approver still holds authority for the submitted amount. If another opinion is needed, add the reviewer after this step. The deadline can trigger a reminder or expiration. It cannot authorize a substitute.

1. Use `capability:approvals.template.describe` for the available rules and schema. For an edit read the stored template first. Keep its ID and use its updatedAt as expectedRevision. Preserve untouched fields, branch IDs and policy settings. A new workflow starts without an ID.
2. Use `capability:approvals.template.plan` with ordered edits, or `capability:approvals.template.generate` with a goal when the organization has enabled the model feature. Disclose that the goal, field labels and routing rules go to the configured model. Treat replies as proposals. Ask the author to resolve ambiguous departments by full path. Never invent a person, department or role ID.
3. Run `capability:approvals.template.validate` with the returned design and `capability:approvals.template.simulate` with representative samples on both sides of each condition. Show the first matching branch, reviewers, exceptions and blockers to the author. These operations do not submit requests.
4. Save the approved proposal using `capability:approvals.template.draft.save`. Do not set publish on create or update. Use `capability:approvals.template.review` on the stored draft with its new expectedRevision. Present the changes and scope. Ask for separate, explicit confirmation before publishing with that revision and reviewKey. On conflict, refresh and review again. A published template grants no authority to decide individual requests.

## Steps

1. Create a new template with `capability:approvals.template.create` (defining `formSchema`, `chainSpec`, `specialCases`, optional `departmentOverrides`, `submitterAudience`, and `scopeDepartmentId` for department administrators).
2. Update an existing template's form fields, nested conditional branches, DoA `until_approval_limit` chain rules, or special-case defaults with `capability:approvals.template.update`.
3. Publish a new immutable version with `capability:approvals.template.publish` so new submissions use `v+1` while in-flight requests finish safely on the version they started with.
4. Bind and sync submissions to an administrator-owned Univer Bases smart table with `capability:approvals.reporting.sync` (records are automatically locked read-only via Bases record permissions).
5. Archive retired templates without deleting historical requests using `capability:approvals.template.archive`.
6. Preview or run a BP21 retention expiry sweep with `capability:approvals.retention.sweep` (`dryRun: true` first; ask the administrator before deleting data, and verify active legal holds and keep rules preserve protected records).
7. Manually trigger or verify the approval SLA timeout reminder and escalation sweep with `capability:approvals.timeouts.sweep` (in addition to the automatic background sweep).

## Outside the workspace

Approval events (`approvals.request.*` and `approvals.template.published`) can be delivered to external ERP or finance systems via workspace webhook subscriptions (`workspace.subscription.*`), signed with Standard Webhooks. External systems remain outside Open Workspace's retention boundary once delivered.

## Verify

1. Run `capability:approvals.request.preview` with representative draft form values to confirm the resolved approvers, DoA authority limit stops, department overrides, and away delegates before submitters use the template.
2. Confirm `capability:approvals.template.get` reports the expected `activeVersion` and `status: "published"`.
3. If reporting sync is configured, confirm `readOnlyLocked: true` in the response of `capability:approvals.reporting.sync`.

## When it fails

- If `capability:approvals.template.create` or `capability:approvals.template.update` returns `403 forbidden`, confirm the caller holds `approvals.templates.manage` covering the target `scopeDepartmentId` (department admins cannot modify org-wide templates with `scopeDepartmentId: null`).
- If route preview reports `stop_with_reason` blocking errors, check that submitters have managers assigned or organization role holders configured for their department (or change `specialCases.noApproverFound` to `escalate_department_tree` or `route_to_template_admins`).
- If `capability:approvals.reporting.sync` fails, verify the caller owns or holds edit access to the target smart table (`baseFileId`).

## Undo

- To stop new submissions under a bad template version immediately, archive it with `capability:approvals.template.archive` or publish a corrected version with `capability:approvals.template.update` and `capability:approvals.template.publish` (all prior immutable versions remain intact in version history).
- Completed retention deletions via `capability:approvals.retention.sweep` (`dryRun: false`) cannot be undone; always run with `dryRun: true` first.
