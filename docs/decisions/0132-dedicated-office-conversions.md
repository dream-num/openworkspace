# 0132 A dedicated Office conversion member

Date: 2026-12-22. Status: proposed. N5, W14, CL-02, CL-03, CL-04 and CL-10. Decision stage **carry out**.

## Context

Large conversions compete with interactive editing on small installations. The SDK's Exchange service keeps its own conversion handles in memory. Forwarding its HTTP requests across machines would require sticky routing for submissions, progress and downloads. The workspace already gives callers durable task IDs.

## Decision

Keep the SDK routes on the collaboration server and assign the existing conversion queue to one optional `exchange` member. Run the SDK conversion and poll its in-memory handle in that same process. Reuse the cluster's database, file store, authorization checks, bus and task leases. Keep the default worker behavior when the role is absent.

## Consequences

The conversion machine needs the same trust as a general worker. It opens the cluster control listener and no collaboration rooms. The one dedicated slot is a deployment rule. The SDK reports the collaboration entitlement separately. Membership reserves the queue even across an outage, so large jobs cannot unexpectedly return to an interactive machine. Operators can restart the member or explicitly release the reservation by leaving or removing it. Tasks already leased at enrollment can finish where they started.
