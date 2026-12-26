# 0083 Open Workspace's positioning: a system of record for decisions

Date: 2026-12-08. Status: superseded by [decision 0147](0147-whose-work-gets-easier.md), except the boundaries in point 3 (BP71, Plan 2026-12-08 Part 0). Extends [decision 0031](0031-knowledge.md), [decision 0054](0054-ai-features-are-turned-on.md), [decision 0076](0076-roles-approvals-forms-learning-data.md), [decision 0080](0080-outside-services-through-connectors.md), and [decision 0081](0081-bitemporal-knowledge-access.md).

## Context

A transaction records an outcome. To understand the decision later, a team also needs the options it considered, the information available at the time, the policy it applied and the people it consulted. These details may span conversations, documents and approvals.

## Decision

1. **Positioning statement (Part 0.1).**
   - **Open Workspace is a self-hostable system of record for decisions, built on a complete workspace.**
   - **One place, one set of rights.** People and their agents prepare, discuss, decide, carry out, and review their work in one workspace under one authorization service.
   - **The organization keeps the context of every decision:**
     - what was known, and when;
     - who discussed it, and what was said;
     - which options there were;
     - who decided, and why;
     - what was done;
     - what came of it.
   - **The same context serves AI.** It is the organization's AI context platform, serving its own secretary and agents as well as outside agents operating over MCP and the CLI under each person's rights.
   - Three layers of one product:
     - **The workspace is the means.** Documents, sheets, chat, meetings, mail, calendar, tasks, approvals, forms, and flows are where work and discussion happen.
     - **Decisions are the value.** Everyday work ends in decisions — an expense approved, a discount granted, a supplier chosen, final document wording, a customer followed up first — recorded with their full context where no ERP or CRM captures it.
     - **AI context is what it gives AI.** Agents act reliably only when grounded in the organization's entities, rules, policies, precedents, and past rationale.

2. **Connect decisions to source records (Part 0.2).**
   - Record the reasoning alongside the discussion while the details are available.
   - Link the decision to the relevant entities and time-specific facts in the [knowledge graph](0081-bitemporal-knowledge-access.md). Apply the [shared authorization service](0076-roles-approvals-forms-learning-data.md) when reading the sources.

3. **Architectural boundaries that follow (Part 0.3).**
   - Flows coordinate work, LLMOps evaluates model outputs and AIOps monitors operations. Outside systems retain their own business records. The workspace stores references to them.
   - Use standard protocols for identity, mail, calendar and chat integrations. Outside agents use MCP or the CLI ([decision 0080](0080-outside-services-through-connectors.md)).
   - **A model is strongly recommended, never required.** Decision context accumulates through three paths (Z.14): structured sources and manual entry with zero model configured, the workspace's own configured model, and people's own outside agents writing back over MCP. Without a model, the system of record for decisions stays whole (thinner, never absent).
   - **People decide; agents decide only within delegation, and are reviewed by default** ([decision 0086](0086-agents-decide-within-delegation.md)).

## Alternatives

- **Reconstructing decisions from external integrations** would require reconciling history access and identity across providers, and could omit context from the original discussion.
- **Hosting general-purpose agents** would expand the runtime and permissions needed for each deployment. Existing interfaces let external agents work with authorized records.
- **Storing the source documents alone** would leave readers to reconstruct which options were considered and how the outcome followed from them.

## Consequences

- `docs/architecture.md`, `docs/README.md`, `README.md`, and `docs/glossary.md` adopt this positioning statement and vocabulary.
- Phase 1 scope and future feature prioritization are governed by [decision 0084](0084-phase-1-boundary.md): every new feature names the stage of a decision it serves (`notice`, `prepare`, `discuss`, `decide`, `carry out`, `review`).
- A new `modules/decisions` module (`BP73`–`BP76`, `BP83`–`BP84`, `BP89`–`BP92`) ties existing approvals, pending changes, minutes, chat, document comments, flows, bitemporal knowledge, and cross-system traces into first-class decisions.
