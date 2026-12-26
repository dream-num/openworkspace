# Glossary

Shared terms for policies and for work across systems. Terms are listed alphabetically. The terms of the retired register of decisions are in the records that introduced them, [0083](decisions/0083-positioning-system-of-record-for-decisions.md) to [0089](decisions/0089-decision-evidence-anchors-provenance-stances.md).

### acknowledgement
A compliance record stating which member confirmed reading a specific version of a [policy in force](#policy-in-force) and when (`Z.16`). Completion rates are shown under `S.1` minimum group size; named records are visible only to holders of a compliance privilege with every read audited, and are never used for individual evaluation ([decision 0077](decisions/0077-learning-data-never-evaluates-individuals.md), [decision 0087](decisions/0087-policies-in-force.md)).

### driver
The system that owns orchestrating a flow or sub-flow — either Open Workspace or a named outside system (`Y.5`). When Open Workspace drives, it owns waiting, retrying, timing out, and ending; when an outside system drives, Open Workspace executes its part, reports completion at declared handover points, and never retries or times out the outside process.

### graded outcome
A status recording how far an outside write or business action progressed (`Y.3`): `sent`, `accepted` (system acknowledged receipt), `stored` (confirmed by read-back or receipt), `completed in business terms` (confirmed by callback or event from the system of record — carrying the highest learning weight, `Y.9`), or `unknown` (shown separately and excluded from success/failure rates and learning datasets).

### policy in force
The specific version of a Drive document carrying the `"Policy"` classification label that has been approved and locked via `BP55` file approval and whose `[effectiveFrom, effectiveUntil]` [validity window](#validity-window) covers the queried date (`Z.16`, [decision 0087](decisions/0087-policies-in-force.md)). Represented by `Policy` in the core ontology with bitemporal valid time (`BP68`).

### quote anchor
An optional excerpt stored on text-bearing `PassageAnchor` kinds (`paragraph`, `cell`, `comment`, `message`, `mailPart`, `transcriptSegment`, `minutes`) holding the exact cited text plus up to 32 characters of surrounding context before and after (`Z.17 E.8`), enabling resilient re-anchoring (`"this passage moved"`) when a document is later edited.

### steward
The workspace person or group assigned operational responsibility for an outside connection (`Y.6`). Correlated connection health incidents and circuit-breaker alerts route to the steward and holders of `automation.connections.manage`; an optional **outside contact** (name and address) is shown to the steward for human outreach and is never contacted automatically.

### supersession
The explicit `supersedes` link by which a newer [policy in force](#policy-in-force) replaces an earlier one while keeping the full chain intact in bitemporal valid time (`BP68`, `Z.16`).

### validity window
The `[effectiveFrom, effectiveUntil]` period during which a [policy in force](#policy-in-force) applies (`Z.16`).
