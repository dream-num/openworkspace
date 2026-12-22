# 0075 Trial connectivity, stored-data upgrades, file imports and Flows data connections

Date: 2026-12-06. Status: accepted. Amends [AGENTS.md](../../AGENTS.md#several-agents-at-once) (stored-data compatibility rule), [decision 0042](0042-agent-permissions.md) (safety-floor approval for external writes from personal connections), [decision 0073](0073-business-plus-scope.md) (phase 1 Business Plus scope), and [decision 0074](0074-departments.md) (two delegated department-administrator privileges for data connections and node grants).

## Context

A single-machine deployment needs clear network prerequisites, a safe upgrade path and ways to bring in existing data.

1. **Network reachability.** A deployment can reach external services without accepting inbound internet connections.
2. **Stored-data upgrades from day one of the trial:** Previously, compatibility was deferred entirely until the first public v1.0 release tag. Once real people use the first trial build, losing saved documents, chats, calendars, files, flows, departments, or settings across upgrades is unacceptable—even while HTTP APIs, events, and capabilities still evolve before the release tag.
3. **Moving in from existing tools without live account credentials:** Phase 1 teams need a practical path to bring their existing Google Workspace, Feishu, DingTalk, and local files, calendars, and contacts into Open Workspace without waiting for live external OAuth API connectors.
4. **Data connections and safeguards for Flows data sync (`BP52`):** Synchronizing company databases and APIs into spreadsheets and smart tables requires clear ownership boundaries (organization, department, and personal connections), safe caller-scoped parameter binding, and operational safeguards protecting both source databases and sensitive synced data.

## Decision

1. **Document each feature's network prerequisites.**
   - Web Push requires outbound access to browser push services. On iOS, add the workspace to the Home Screen first.
   - AI features require access to the configured model provider.
   - Check the [trial guide](../guides/trial.md) for additional network and domain requirements for external mail and DNS checks (`BP42`), remote TURN relays (`BP43`) and public ACME certificates.

2. **Preserve stored data from the first trial version (`BP45`).**
   - HTTP APIs, events and capabilities can evolve until the v1.0 release tag (`#1153`).
   - Complete organization export/import is **not** the upgrade path; upgrades are forward migrations guarded by four CI checks running on every pull request:
     1. **Committed schema snapshots of both SQLite and PostgreSQL** (`platform/database/schema-snapshot.{sqlite,postgres}.json`) generated from the migrations. Any unmigrated schema drift or edit to an already-baselined migration fails CI. Any destructive schema change (dropping or renaming a table or column, narrowing a column type, adding a `NOT NULL` column without a default, tightening nullability, or destructive DDL) requires a data-preserving forward migration carrying existing data over and the `migration` pull request label.
     2. **Multi-module upgrade drill on every pull request** (`apps/api/src/upgrade-drill.test.ts`): committed realistic baseline databases for both SQLite (`baseline.sqlite`) and PostgreSQL (`baseline.postgres.sql`) holding saved records across Organization/Departments/Groups/Settings/Retention, Drive/Office, Chat, Calendar, Contacts, Mail, Flows, Sites, and Models; CI applies current migrations, starts the real API server, reads every item via authenticated HTTP/capability calls, and compares every field against `expected-baseline.json`.
     3. **Old Univer documents compatibility suite** (`apps/api/src/univer-compat.test.ts`): committed saved Univer Document, Workbook/Spreadsheet (with formulas and multiple sheets), Slides, and Smart Table/Base snapshots opened and verified through headless Univer on every pull request and every Univer SDK upgrade.
     4. **Moving the baseline forward** (`pnpm stability:baseline`): each version shipped to the trial becomes the new schema and upgrade-drill baseline.
   - The lead reviews every `migration` pull request; any change that would delete people's stored data requires explicit owner approval.

3. **Import exported files without live accounts (`BP53`, after `BP23` and `BP26`).**
   - Phase 1 imports standard export files people download from tools they are leaving, testable end to end in CI with sample files and zero outside accounts:
     - **Google Takeout archives:** Drive files preserving folder structure, Calendar (`.ics`), and Contacts (`.vcf`, `.csv`).
     - **Feishu and DingTalk exports:** documents, calendars, and address books as tables.
     - **Arbitrary folders of files**, `.ics`, and `.vcf` archives.
   - Every import runs a **dry run first** showing what will be imported, where it will land, and what cannot be imported with exact reasons, followed by a queued background worker job producing a per-item success/failure report.
   - Reuses existing file conversions and contacts vCard/CSV import, and adds calendar `.ics` bulk import where missing.
   - Members import their own data; organization administrators can import on behalf of members with full audit logging.
   - Chat history is explicitly excluded from phase 1 file imports. Live account-to-account API migrations (Google, Microsoft, Feishu APIs) and full organization transfer between installations remain later phases.

4. **Three-layer data connections, published nodes, and safeguards for Flows data sync (`BP52`).**
   - **Three connection layers:**
     - **Organization nodes** — created by organization administrators; granted to departments (with or without descendants), groups, and people.
     - **Department nodes** — created by scoped department administrators within their scope; granted to people inside their departments.
     - **Personal connections** — created by any member where organization/department policy allows (default: everyone may add read-only connections; configurable per department to nobody, chosen departments/groups, or everyone); used strictly by their owner across their flows, Copilot, and secretary.
   - **Published nodes & caller-bound parameters:**
     - A node publishes an operation from a connection with a name, icon, description, parameter form, and (for databases) a predefined parameterized query naming tables, columns, and a row limit so flow authors never see addresses, credentials, or raw SQL.
     - Server-filled caller-bound parameters (`caller.id`, `caller.department`, `caller.departmentPath`) cannot be spoofed or overridden by callers.
     - Ad-hoc SQL against a connection is a separate grant, off by default.
     - Granting cascades hierarchically: department administrators may re-grant organization nodes only inside what they were granted and inside their scope; withdrawing an upper grant withdraws every downstream grant automatically.
     - Two delegated department-administrator privileges join the `BP51` privilege table: `departments.connections` (department data connections and nodes within scope) and `departments.nodeGrants` (granting received organization nodes onward within scope).
   - **Personal connection governance:** Credentials are sealed and never shared or handed over. Writing *out* of the workspace through a personal connection is a safety floor requiring approval under [decision 0042](0042-agent-permissions.md). Deployment address/SSRF rules still apply (private addresses only where allowed). Departing members' personal connections stop automatically; successors reconnect with their own credentials. Administrators see addresses and usage (never secrets) and can disable any personal connection with audit logging.
   - **Node versioning:** Editing a node creates a new version; existing flows stay pinned to their saved version and show an upgrade notice; disabling a node stops dependent flows with an actionable reason.
   - **Safeguards:**
     - **Labels follow the data:** A spreadsheet or smart table written by a sensitivity-labelled node (`BP30`) automatically inherits that label and its sharing/download restrictions.
     - **No bulk data in run history:** Data-step run history retains counts and at most 20 sample rows, never full query payloads, governed by a configurable run-detail retention setting with a cited industry default.
     - **Protect source databases:** Each database connection enforces concurrent query limits (default `2`) and optional allowed run windows (e.g., nighttime only); [docs/guides/administrator.md](../guides/administrator.md) recommends connecting a read replica.
     - **Service-account organization flows:** Built-in templates create organization flows running as service accounts so critical syncs survive employee departures and absences.
     - **Schema drift, table freshness, and Copilot node execution:** Pause and alert on source column drift, display last-synced freshness and "Sync now" on bound tables, and allow Copilot to invoke permitted nodes using their descriptions (phase 1 as time allows, otherwise immediately following).

## Alternatives

- **Postponing upgrade checks until v1.0** would leave data saved in earlier versions without migration coverage.
- **Using complete organization export/import as the upgrade path:** Slow, disruptive, prone to partial fidelity, and incompatible with in-place rolling upgrades. In-place forward migrations verified by CI drills are fast, deterministic, and match single-machine and cluster operations.
- **Requiring live OAuth APIs for phase 1 migration (`BP53`):** Blocked by external vendor app reviews, tenant consent, and untestable external credentials in CI. Importing standard export files delivers immediate value and 100% deterministic CI coverage.
- **Exposing raw database connections directly to every flow author (`BP52`):** Leaks credentials and unrestricted SQL access across departments. Separating connections from published parameterized nodes with server-filled caller bindings and three ownership layers preserves least privilege while keeping Flows approachable.

## Consequences

- `AGENTS.md` enforces trial-onward stored-data safety immediately while keeping HTTP/MCP/event contracts flexible until the v1.0 release tag.
- `BP45` defines all four CI checks (`scripts/schema-snapshot.mjs`, `apps/api/src/upgrade-drill.test.ts`, `apps/api/src/univer-compat.test.ts`, and `pnpm stability:baseline`).
- `docs/guides/trial.md`, `docs/guides/installation.md`, `docs/guides/administrator.md`, and `docs/guides/stability.md` document trial internet capabilities, read-replica guidance for Flows data sync, and the BP45 CI/baseline workflows.
- `docs/roadmap.md` and `docs/requirements-business-plus.md` register the upgraded `BP45` requirements (`STAB-BP-001` to `STAB-BP-004`), new `BP53` file-export migration package (`IMP-BP-001` to `IMP-BP-005`), extended `BP52` data sync package (`SYNC-BP-001` to `SYNC-BP-012`), and the two new `BP51` delegated privileges (`departments.connections` and `departments.nodeGrants`).
