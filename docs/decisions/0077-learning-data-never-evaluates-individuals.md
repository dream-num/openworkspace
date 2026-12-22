# 0077 Learning data is never used to evaluate individuals

Date: 2026-12-06. Status: accepted (second supplement, Part L.6 and Part S.1). Extends [decision 0076](0076-roles-approvals-forms-learning-data.md) (BP54 learning datasets).

## Context

Open Workspace captures behavioral signals from everyday work — confirmations, edits, discards, trajectories, process measures, and attention reactions (BP54, Part L, Part M, Part N, Part K) — so that an organization can improve its skills, flows, prompts, and privately owned specialist models.

Learning data can reveal individual behavior through small groups or comparisons between overlapping reports. The workspace needs limits on access, group size and the conditions for enabling capture.

## Decision

1. **Aggregate-only use of captured learning data.** Captured behavioral data, decision labels, process measures, and attention metrics are used strictly in aggregate to improve skills, flows, prompts, specialist models, and organizational processes. They are never used to evaluate, score, rank, or surveil individual employees.
2. **Managers, HR and administrators must have no per-person learning queries.**
   - The capture store and trace store expose **no query by person** over HTTP, MCP, CLI, or Admin pages for managers, HR, or administrators.
   - The only two person-scoped operations permitted are: (a) a person's **own self-service view** ("What of my work was used for learning", located in the account menu beside *My agents*, displaying the department switches that apply to them and their opt-out control where required by law), and (b) a person's **erasure** flow (BP54, SR-D.3).
3. **Confirm regional requirements before enabling capture.** Admin presents relevant notices, including employee consultation and notification prompts. Enabling capture for a department or app requires an audited confirmation from the administrator.
4. **Minimum group size for every figure about people (`S.1`, BP64).**
   - `modules/organization` provides `organization.privacy.minimumGroupSize`. The default is **10** and the minimum is **5**. Only administrators with the privacy privilege may change it. Each change is audited.
   - Reports, dashboards and programmatic endpoints must suppress figures for groups below the threshold and return only `fewer than <N> people`. For eligible groups, show the headcount with the aggregate. This applies to learning, process, attention, pending-change and AI usage measures.
   - Apply the same minimum to the group remaining after all filters in a request. This check covers one query at a time. Comparing overlapping groups may still reveal information about individuals.
   - **Explicit exclusions:** a person's own self-service view (item 2) and per-person billing/quota usage (A2, AP7), which exist for cost accounting and quotas rather than learning or behavioral measurement.

## Alternatives

- **Policy-only prohibition with audit logging of manager lookups:** Insufficient; once a per-person query endpoint exists, downstream BI scripts or ad-hoc requests can misuse it, eroding employee trust. Enforcing absence of per-person queries at the store and capability boundary makes the promise verifiable in tests.
- A lower minimum would allow reports for very small groups, increasing the risk of identifying an individual's contribution.

## Consequences

- `modules/models`, `modules/copilot`, `modules/notifications` and `modules/organization` must apply these query restrictions across HTTP, MCP and the CLI.
- Admin › Apps › AI models › Learning must collect confirmation before capture. Aggregate reports must use the configured group size.
- Recorded in [docs/requirements-business-plus.md](../requirements-business-plus.md) (`LRN-LOOP-*`, `PRV-BP-*`) and scheduled across `BP59` (`#1204`) and `BP64` (`#1209`).
