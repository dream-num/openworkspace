# Approvals: implementation plan

Carried out in BP55 Step 2 following [DESIGN.md](DESIGN.md) and [README.md](README.md).

## Steps

1. Add `@open-workspace/core/approvals`, grant resource kinds, admin privilege registration, and thin server-core ports.
2. Add additive dual-DB migrations `635`–`639` with SQLite & PostgreSQL repositories, schema snapshots, and migration/move tests.
3. Implement `modules/approvals/server`: template versioning, chain resolver (4 termination rules, nested conditions, 6 special cases, pre-submit preview), strict record visibility, unified hub, Chat card & AP3 phone-link actions, AX1 delegation guard, reporting sync, BP21/BP54 hooks, and all 7 outbox events.
4. Wire cross-module ports cleanly in Chat, Office, Automation, Calendar, Todos, Organization, and Copilot.
5. Implement `modules/approvals/client` GM3 UI (EN + `zh-CN`) and `skills/admin-approvals/SKILL.md`.
6. Verify dual-DB tests, `pnpm check`, `pnpm build`, and Playwright E2E.
7. Extend BP55 B.2–B.4 with one-step templates, shared formatted text, department review, stage summaries and scoped away cover. Exercise concurrent votes and cover on SQLite and PostgreSQL and capture the desktop and phone workflows in Playwright.
8. Share business categories across Drive, Admin and the Approval Center. Preserve historical classifications and cover scoped reports, drill-down, subscriptions and mobile views on both supported databases.

9. BP55 B.2–B.4 covers template authoring across the responsive canvas, assistant, HTTP, MCP and CLI. Verify scoped directory lookups, simulated branches, draft isolation and revision-bound publication.
