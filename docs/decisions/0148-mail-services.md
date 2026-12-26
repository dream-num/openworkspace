# 0148 Mail services and personal mailboxes

Date: 2026-12-26. Status: proposed.

## Context

An organization can run hosted mail, keep existing mail at another provider and send system notifications independently (MAIL-007, MAIL-010, MAIL-022). A single active provider would require a company-wide switch even when only one team is migrating. A single suggested pair of servers cannot represent multiple domains with different audiences.

## Decision

Keep the deployment's hosted engine, incoming route, outgoing gateway and notification sender separate. Represent each managed external domain once in an organization setting. Administrators update the directory with a version check. Eligibility is the union of named members and selected department subtrees. Empty lists include everyone. An explicit policy controls additional domains. Saved bindings still belong to individuals and keep their sealed credentials. Administrators select a primary address from active personal bindings.

Use `mail.external.policy.set` for directory changes and `mail.gateway.set` for SMTP endpoint and credential changes. Generic setting writes and resets for those values are rejected. A change of host, port, transport security or login clears the saved password unless the request supplies a new one. An archived department remains in the saved audience until an administrator removes it. If the chosen primary is no longer allowed, Mail uses an eligible personal mailbox and retains the original preference for recovery.

The setup guide keeps only public progress in the administrator's browser tab. Actions that publish configuration take effect immediately. Finishing the guide or discarding its draft cannot roll back an explicit save.

## Consequences

Existing installations start with an empty directory and keep their existing connection options. An administrator can stage a new domain alongside the old one. Changing MX, provisioning SES and confirming receipt require the DNS and mail operators. Disabling a service keeps its bindings so access can be restored. Removal requires disconnecting affected mailboxes. Editing one directory can conflict with a concurrent edit to another entry. The administrator must reload before retrying.

See [Mail setup](../../modules/mail/README.md#mail-setup), [API tests](../../apps/api/src/mail-external-bp40.test.ts) and [browser flows](../../tests/mail-external.spec.ts).
