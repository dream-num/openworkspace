# MCP adapter

Capabilities as tools for assistants and programs, at one endpoint.

The core Office toolset includes smart tables and whiteboards. For a complete task, use the compact agent endpoint to find and describe `copilot_run_start`, call it with an idempotency key, then read `copilot_run_read` on the native endpoint. Stop at a pending confirmation. Compare successful `tool.ended` file IDs with the saved steps and read the actual file before reporting success. The [shared client harness](../../tests/support/secretary-harness.ts) accepts either an MCP or CLI transport.

Pass the returned session to `startSecretary` for a follow-up. Resume an interrupted poll with `followSecretary` and the existing run ID. Use `secretaryMetrics` on the result to count recorded workspace steps separately from model service calls. The optional `run.finished.modelCalls` includes corrections. If the event has expired or a provider did not report usage, exclude the missing measurement from averages and report the observed sample size. A finished run alone does not establish that the task was solved.

### Discovering operations for an editor

Pass `{"query":"*","targetKind":"base"}` to `find_workspace_tools` to list operations declaring smart-table support. Keep the same filter on each page and use the returned `next` as `offset`. Omit the filter to find general tools. The result contains only ready tools available to this caller. `describe_workspace_tool` includes `targetKinds` and, for creation, `inputByKind`. Native `tools/list` carries the same data under `_meta["open-workspace/targetKinds"]` and `_meta["open-workspace/inputByKind"]`.

Use `discoverOperation(transport, "office_base_read", "base")` in the shared harness to check both discovery and the complete schema before calling the reader. The server independently checks the supplied ID, grants, file permissions and revision requirements.

### Checking file delivery

Define the checklist before starting work. For example, request a two-record smart table and a separate spreadsheet with the same name. Pass this input to `copilot_run_read` or send the same JSON on stdin to `ows call copilot.run.read - --json --no-wait`. Replace the run ID with the saved receipt.

```json
{
  "id": "original-run-id",
  "after": 0,
  "expectedFiles": [
    { "kind": "base", "name": "Handover", "minimumItems": 2 },
    { "kind": "sheet", "name": "Handover" }
  ]
}
```

Use `id` for an existing file and `parentId` to constrain the destination. The server checks at most 50 entries against distinct, currently readable saved files. For a board or slide deck the default minimum is one element or populated page. Specify zero for an intentionally empty file. Set the minimum explicitly for a smart table. The response includes `run.verified` IDs and zero-based `run.missing` checklist indices when checked. Use the original ID to resume after a disconnect.

- `running` and `waiting` require polling or a decision from the principal. Never issue a decision automatically.
- `success` and `recovered` indicate a matched file checklist. Pass an independent content reader to `checkSecretaryDelivery` to verify facts, formulas, record IDs or required fields before reporting completion.
- `unverified` covers missing evidence, including a read without a checklist. Check the native resource. An expired event stream leaves event consistency unverified.
- For `partial`, `failed` or `cancelled`, preserve receipts and inspect the outstanding work. When present, follow `run.recovery.nextAction` and check its code and affected fields. A write with unknown status requires checking the original task. Never replay a write based on a transport retry flag. The harness retries a transient read at most once and honors an explicit rate-limit delay of up to 30 seconds.

Technical design: [DESIGN.md](DESIGN.md). Implementation plan: [PLAN.md](PLAN.md).

| | |
| --- | --- |
| Work packages | W2, W9, T1, X4 (annotations from each capability), X7 (toolsets, server instructions and skills, errors with a hint, [decision 0035](../../docs/decisions/0035-ways-in-for-agents.md)), in the [roadmap](../../docs/roadmap.md) |
| Requirements | MCP-01 to MCP-07, AGF-002 |
| Read first | [Guide: MCP](../../docs/guides/mcp.md), [Architecture, section 15](../../docs/architecture.md#15-agents-mcp-and-automation) |
| Depends on | `platform/server-core`, `modules/identity` |
| Today | With a task credential provider, connectors can initialize, discover tools and call them through task-bound admission. A result ticket belongs to the same task. An authentication challenge includes the shared `sign_in` resolution in JSON-RPC error data. `protocols/mcp/src/mcp.ts`: Streamable HTTP, stateless; `initialize` server information carries the caller's organization name in `serverInfo.title` (AGF-030); the capabilities served over MCP that can run now for the caller's organization, as tools named by the rule, in pages of 50 by name, each with `readOnlyHint`, `destructiveHint`, `idempotentHint` and `openWorldHint` from its capability's effect, idempotency and reach (`tools.ts`, X4); a call of a tool left out of MCP answers with the capability's reason; with accounts, apps sign in with OAuth (K1). Office tools use the same registry for slide content, smart-table records, whiteboard elements and exports to Drive (T1). MCP serves the core toolset by default, selected toolsets by path or query, versioned skills and instructions, error guidance, and principal-bound result continuations and downloads. X9: the skills are the server's registry (`SERVER_SKILLS`), to which this adapter's three are added like every part's; `skills/list`, `skills/get`, the resources and `workspace.skills.list` and `.get` answer by the caller, so a skill for administrators exists only for a caller who may administer. |
## Owns

- The endpoint, tool names from capability ids, paging, notice of a changed list
- The protocol revision supported, stated and tested

## Offers to others

- The MCP endpoint

## Plan

| Step | Delivers | State |
| --- | --- | --- |
| W2 | Tools come from capability definitions; names follow the namespace rule (AT-37) | done |
| W9 | Paging in the order of names, the list by the organization's services and the token, old calls refused with the reason, administration only where opened (AT-28, AT-29, AT-38, AT-50). List-change notifications need sessions, which the endpoint does not keep | done |
| X4 | Every tool annotated from its capability; a tool left out of MCP answers with its reason (AGF-002, AGT-01). The check that every capability says what the annotations need is `scripts/capabilities.mjs` | done |
| T1 | Expose Office content and export capabilities through the registry and enforce the caller’s file permissions | done ([acceptance](../../modules/office/T1-acceptance.md)) |
| P1 | Resources and prompts (MCP-07) | planned |

Set a step's state here when it is merged (`planned`, `in progress`, `done`), and keep the "Today" line true.

## Rules here

- A scope on a tool is not permission on what a call names
- A token is never passed on to another system
