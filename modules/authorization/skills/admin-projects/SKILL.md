---
name: admin-projects
description: Inspect and update who can create projects and whether managers have read access to team projects.
metadata:
  version: "{{version}}"
  audience: administrators
---

# Project access

Open Workspace {{version}}. Use this when an administrator wants to review or change project creation or manager visibility.

## Rules

1. **Never ask for a secret, and never repeat one.** Use the current session.
2. **Ask before anything that changes how people sign in, or deletes, restores or moves data.** Explain the scope before changing access.
3. **Say what you could not verify.** Distinguish the saved policy from the access a specific person has tested.

## Check first

Check the caller's privileges with `capability:admin.me`. Read `capability:authorization.project.policy.get` and inspect `setting:projects.managerVisibility` with `capability:admin.setting.list`. Keep a copy of the values for rollback.

## Steps

1. Confirm which members should be able to create projects. Set the creation policy with `capability:authorization.project.policy.set`.
2. For read-only visibility through the reporting structure, use `capability:admin.setting.change`. Files and approvals always check their own permissions.

## Outside the workspace

No external service is required.

## Verify

Read the policy and setting again. Check creation access using `capability:projects.identity.me` as the affected member.

## When it fails

If access is denied, check the caller's privileges and organization. For a version conflict, read the current policy and confirm any intervening changes.

## Undo

Restore the recorded values with the same operations and the current versions.
