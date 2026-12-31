# Projects implementation and acceptance

| Area | Acceptance evidence |
| --- | --- |
| MOD-01, AGF-011, AGF-018 · project fields, saved views, board moves, task handoff and scoped calendar | [Browser workflows](../../tests/__tests__/project-work.spec.ts), [filtered plan writes](server/project-plan.test.ts), [directory pagination](server/project-service.test.ts), [both databases](../../apps/api/src/projects.test.ts) |
| MOD-01, AGF-011, AGF-018 · task hierarchy, cycles, private drafts, team links, filtered creation, view summaries and keyboard editing | [Table and board scenarios](../../tests/project-views.spec.ts), [bounded grouping](../../tests/project-progress.spec.ts), [calendar boundaries](../../platform/core/src/project-work.test.ts), [visibility and validation](server/project-plan.test.ts) |
| Private automatic progress, differences, risks and permission changes | [Reader scenario](../../tests/project-context.spec.ts), [discussion extracts](server/project-digest.test.ts) and [HTTP and MCP](../../apps/api/src/projects.test.ts) |
| Goals, shared calendar access, baseline comparison, milestone membership, dependencies, drag and resize, cross-type evidence | [Browser workflow](../../tests/__tests__/project-planning.spec.ts), [civil time tests](client/task-schedule.test.ts), [both engines](../../apps/api/src/projects.test.ts) |
| Creating a calendar event while scrolling (COM-07), busy Calendar and Gantt views, mobile layouts, month boundaries and overflow | [Browser schedule](../../tests/project-schedule.spec.ts) and [day spans](client/project-month.test.ts) |
| Balanced branches by type | [Layout](client/radial-layout.test.ts) and [six-type browser fixture](../../tests/project-graph-load.spec.ts) |
| Large graphs, bounded lists, worker failure, authorized task titles and browser timing | [Graph load tests](../../tests/project-graph-load.spec.ts) |
| Quiet discussion, optional project capture and approval review | [Chat and comments](../../tests/project-context.spec.ts), [approval preview and retired links](../../tests/project-dashboard.spec.ts) |
| Inline projects, filtered suggestions, scope, comparisons, versions and access loss | [Browser scenario](../../tests/project-context.spec.ts), [reference edits](../copilot/client/project-references.test.ts) and [booking overlap](client/booking-overlap.test.ts) |
| A retained text or Markdown upload scrolls in ranges after archiving and replacing the original | [Archived project reader](../../tests/__tests__/projects.spec.ts) and [verified chunks](server/materials.test.ts) |
| Current project material thumbnails match the same version in Drive and Workbench | [File covers](../../tests/covers.spec.ts) |
| Linked space messages, posting, removal and keeping personal conversations out of previews | [Project chat](../../tests/__tests__/projects.spec.ts) |
| Task state counts, overflow navigation, schedule scope selection and task follow-up | [Dashboard scenarios](../../tests/__tests__/projects.spec.ts) |
| Pinned project controls, keyboard scrolling and inspecting people without changing a task, request or graph selection (PEO-002, PEO-007, A11Y-001) | [Dashboard and person cards](../../tests/project-dashboard.spec.ts) |
| Creation, filtering, reopening, deletion, optional approval and prior project reference | [Browser scenarios](../../tests/__tests__/projects.spec.ts) |
| Owner and participant selection, person cards (PEO-002, PEO-003), group options, button contrast (A11Y-001) and read-only calendar access | [Creation dialog and observer access](../../tests/project-creation.spec.ts) |
| Shared ownership, delegated scopes, revision binding, transfer and deletion | [HTTP and MCP tests](../../apps/api/src/projects.test.ts) and [service tests](server/project-service.test.ts) |
| Communication and restricted content | [Communication tests](server/communication.test.ts) and [opening the original message, email paragraph and Office comment](../../tests/use-as-evidence-bp91.spec.ts) |
| Office revisions, pictures and comparison | [Snapshot tests](../office/server/tools/version-snapshot.test.ts), [revision validation](../office/client/compare-revisions.test.ts) and [six product views](../../tests/office-comparison.spec.ts) |
| Schedule reconstruction | [Project timeline](client/schedule-history.test.ts), [month layout](client/project-month.test.ts) and [source permissions](../knowledge/server/source-history.test.ts) |
| Reports and citations | [Report tests](server/report-service.test.ts) |

## Release checks

- Keep one installable Projects client and server, one project store, one creation policy and no runtime redirects or aliases for the removed application.
- Preserve existing holds, grants and project identifiers on SQLite and PostgreSQL. Verify retention, policies, document links and approval references.
- Exercise the full optional integration matrix in an organization with mail, Chat, calendar, approvals and workflows. Test both a manager and a participant with restricted source access.
- Check both interface packs and the distinct Shared drives route. Verify a copied workflow with an expired recipient or a restricted file remains disabled until reviewed.
- Require a separate approved access process for restricted audit retrieval. Retention alone supplies no reading permission.

## Project updates and coordination checks

- [Overview and coordination](../../tests/project-coordination.spec.ts) checks the risk review, keyboard focus, action size and hover contrast with both interface packs. [Daily work](../../tests/__tests__/project-work.spec.ts) checks inline editing, board navigation and working with Projects disabled. These cover MOD-01, GLB-021 and A11Y-001.
- [Execution group](../../tests/project-creation.spec.ts) checks a group member as the stage contact and the default person field, personal next steps, removal and restored access. [Digest](server/project-digest.test.ts) checks explicit resolutions and ambiguous reports.

[Personal navigation](../../tests/project-pins.spec.ts) checks the three permanent entries, pin order, keyboard access, persistence, independent projects and unpinning the current page on a phone. [Project API tests](../../apps/api/src/projects.test.ts) cover private tabs and reject duplicate, unknown and permanent entries.

- Verify [one discussion across applications](../../tests/project-collaboration.spec.ts), including withdrawal and selective publication.
- Check [team creation and publication access](../../tests/project-creation.spec.ts), including removal and rejoining.
- Exercise member-only preference versions, restricted approvals and signed-in submissions through [HTTP and MCP](../../apps/api/src/projects.test.ts).
- Exercise cross-device layouts, handoffs, personal portfolios, confirmed tasks, intake workflows and weekly drafts through [project work](../../tests/__tests__/project-work.spec.ts) and [project updates](../../tests/project-progress.spec.ts).
- Verify model citations against [known excerpts](server/project-actions.test.ts).
- Verify portfolio load, stage checks, guarded paste, source deduplication, layout reuse, schedule previews and disabled weekly drafts in [coordination](../../tests/project-coordination.spec.ts).
- Verify the [program channels](../../apps/api/src/project-channels.test.ts) and both database engines. Cover stale values, private rules and previous approval versions.
