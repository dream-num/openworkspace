# 0126. Personal credentials belong to an interactive conversation

First recorded: 2026-12-20.

## Decision

**Prepare and discuss** (AI-04, AI-06, SAT-02 to SAT-04). Keep organization model choice and personal billing independent. Enterprise conversations and scheduled work keep their existing models. A verified personal key is never a deployment connection, role default or fallback. Putting these keys in the connection catalog would let routing, sharing and automated work select someone's personal account.

Admin saves one organization policy with a mode, audience, provider allowlist and optional exact model IDs. An empty list disables personal use. A deployment lock, an enterprise-only model allowlist, disabled Copilot, emergency stop, private data rule or residency restriction takes precedence. Department grants cover direct members. A provider grant authorizes its service, including its own routing if the provider is an aggregator.

| Mode | What can leave |
| --- | --- |
| Off | Nothing through personal credentials. Members can remove a previously saved key. |
| Text only | The member's explicit text, the recent text turns supplied by the temporary chat and a fixed instruction. No workspace retrieval, tools, page, attachments or enterprise history. |
| Custom | The question and an allowlisted set of read operations for selected sources. Each question starts without previous results. Strip unrelated fields before serializing records, including cards, attachment previews and linked resources. |
| Full | A separate interactive Copilot conversation with its usual authorized context, tool checks and approvals. No access to another enterprise session by passing its ID. |

## Consequences

- The server seals a single credential per organization and member. It can decrypt it at runtime. Personal endpoints come from fixed presets. Redirects and user-supplied addresses are rejected. A short synthetic generation verifies a replacement before a conditional write. Clearing or replacing a key invalidates pending verification and prior tickets.
- Only the signed-in member can discover models, verify a key and initiate personal use. The HTTP capabilities exclude MCP, CLI and automation. Tool calls still pass through the ordinary authorization pipeline. Organization administrators can revoke access without retrieving credentials.
- Each request runs in the provider queue. The server checks the grant before dispatch, after waiting and before releasing an answer. Revocation prevents later use. It cannot recall previously sent requests or detect every secret someone manually types.
- Text chat lives in browser component memory. Custom and full sessions use ordinary server run storage and retention, are kept out of enterprise history navigation and are excluded from learning trajectories. Personal billing records include the provider, model, outcome, duration and reported tokens without a corporate price. No new tables or dependencies.
