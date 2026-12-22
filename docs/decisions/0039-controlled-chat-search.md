# 0039 Workspace controls Chat search on the Matrix provider

Date: 2026-11-22. Status: accepted for the design. Extends the Matrix candidate in [0006](0006-chat-and-meet-built-here.md). The deployment and operations checks remain release gates.

## Context

Chat search must apply each member's history grant and Drive permissions to both results and related metadata. The [M1.0 verification](../../modules/chat/VERIFICATION.md) evaluated the service boundary with synthetic conversations and grants.

## Decision

1. **One public search path.** The browser and programmatic clients use a Workspace Chat capability. The deployment exposes an allowlisted Matrix ingress for SDK operations authorized by M1.1. Search stays off that ingress, including legacy API versions. The homeserver origin uses a private listener. An external homeserver is eligible when the administrator can enforce that same boundary for the Workspace clients and credentials.
2. **Workspace authorizes the query.** Establish the caller and organization, intersect the requested conversation filter with readable conversations, and apply the active member's history grant to each event. Obtain candidates through Matrix HTTP APIs over the private provider connection. Compare earlier history with the trusted event position recorded for that room. Resolve Drive links and card metadata through Drive under the same reader's execution context.
3. **Publish only authorized results.** Start with results and an opaque continuation when another authorized result is available. Keep the upstream count and cursor inside the service. Bind the continuation to the caller, query and effective scope. Check access again on continuation and when opening a result. Keep scans bounded and test sparse visible pages.
4. **Qualify the provider before release.** M1.1 tests the one-command optional startup profile, issuance and revocation across devices, and recovery of the workspace, homeserver and media together. The production PostgreSQL backup exception to [0004](0004-postgresql.md) remains a separate release decision.

## Alternatives

- A provider-only search interface would need to enforce the same Workspace history and Drive permissions for every client.
- A Workspace-database provider stays possible behind the same contract. Revisit it if the controlled Matrix deployment fails the remaining qualification checks.

## Consequences

The supported ingress and revocation rules are part of M1.1. Search behavior is part of M1.4, including text, conversation, sender and date filtering and links to the original message or thread. The [M1.0 harness](../../tests/verification/chat/README.md) exercises the boundary before either product step.
