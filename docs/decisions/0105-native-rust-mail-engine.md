# 0105 Native Apache-2.0 Rust mail engine (`open-workspace-mail`)

Date: 2026-12-11. Status: accepted. Establishes the native, multi-tenant, Apache-2.0 self-hosted mail engine (`open-workspace-mail`) as the sole self-hosted mail backend alongside Gmail, Microsoft 365, and external IMAP/SMTP. Aligns with [0001](0001-stack.md), [0004](0004-postgresql.md), [0005](0005-public-releases-only.md), [0006](0006-chat-and-meet-built-here.md), [0016](0016-heavy-work-optional-and-queued.md), [0017](0017-several-machines.md), [0019](0019-licenses.md), [0075](0075-trial-internet-stored-data-imports-data-nodes.md), [0084](0084-phase-1-boundary.md) (decision stages: `discuss`, `carry out`), and [0085](0085-apache-2-license.md).

## Context

Self-hosted mail needs tenant isolation, a consistent identity and permission model for shared mailboxes, durable delivery history and support for [cluster deployments](0017-several-machines.md). The earlier integration synchronized account and delivery state with a separate server. The project's [dependency policy](0019-licenses.md) excludes AGPL-3.0 code from workspace packages and images.

## Decision

1. **Native Apache-2.0 Rust mail service (`services/mail`, binary `open-workspace-mail`, package `@open-workspace/mail-service`).**
   - Build a clean-room, multi-tenant Rust mail engine under `services/mail/` (Cargo workspace) behind a thin TypeScript provider (`modules/mail/server/providers/native.ts`).
   - All performance-critical paths run in Rust: RFC 5322/MIME parsing and building, SPF/DKIM/DMARC/ARC signing and verification, full-text indexing, streaming Blob storage with SHA-256 deduplication and Zstd compression, inbound SMTP (`:25`), outbound MTA delivery queue, and external client protocols (SMTP Submission `:587`/`:465` and IMAP4rev1 `:993`).
   - External JMAP endpoints are not exposed; `apps/api` communicates with `open-workspace-mail` over a private internal protocol (Unix domain socket or loopback HTTP on a single machine; mTLS HTTP/2 in a cluster), while `open-workspace-mail` calls back to `apps/api` for real-time authorization and routing decisions.

2. **Clean-room implementation and permissive Rust dependencies only.**
   - Implement the protocols and state machines from public IETF specifications. Follow the project's dependency and source requirements in [decision 0019](0019-licenses.md).
   - Publicly released `Apache-2.0` / `MIT` / `BSD` / `ISC` / `Zlib` crates from crates.io are permitted (including standalone permissive protocol libraries such as `mail-parser`, `mail-builder`, `mail-auth`, `mail-send`, `smtp-proto`, `encodify`, `imap-codec`, `tantivy`, `hickory-dns`, `tokio`, and `rustls`), pinned in `Cargo.lock` and enforced in CI via `cargo-deny` (`services/mail/deny.toml`).
   - Anti-spam and antivirus follow the optional-service model ([0016](0016-heavy-work-optional-and-queued.md)): built-in SPF/DKIM/DMARC/ARC, DNSBL, rate limits, and organization rules run natively; deep spam scoring integrates optionally over HTTP with Rspamd (`Apache-2.0`), and virus scanning integrates optionally over TCP/socket with an operator-managed ClamAV daemon (never bundled).

3. **Single source of truth for schema, storage, identity, and stable IDs.**
   - All native mail tables live in the workspace database (`platform/database/src/schema/mail-native.ts`, paired SQLite and PostgreSQL migrations) and belong to `workspaceTables` for `db:move`, backup/restore, and upgrade drills ([0075](0075-trial-internet-stored-data-imports-data-nodes.md)). `open-workspace-mail` verifies the migration version on startup and never runs separate schema migrations.
   - Raw `.eml` messages and attachments live in `connectors/storage` (local directory or S3/SeaweedFS) under the isolated `mail/v1/sha256/...` key namespace, deduplicated by SHA-256 and reference-counted in `mail_blobs`.
   - Every mailbox, folder/label, thread, message, draft, attachment, outbox entry, and delivery event carries a stable, workspace-owned ID (`mailbox_id`, `draft_id`, `send_id`, `modseq`, `imap_uid`).
   - `modules/organization` and `modules/authorization` remain the sole authority for users, shared-mailbox read/send-as rights, retained leaver mailboxes, and app-password / OAuth2 client grants.

4. **Cluster-native alignment with decision 0017.**
   - Single-machine deployments run on SQLite, local blob directory, in-memory fan-out, and SQLite FTS5 (or optional local Tantivy).
   - Multi-machine deployments share the cluster's PostgreSQL (authoritative state, `FOR UPDATE SKIP LOCKED` + database-clock leases for outbound delivery, `tsvector`/GIN full-text search), S3/SeaweedFS blob store, and Valkey bus (`workspace.mail.*` channels with RESP2 and sharded `SPUBLISH`/`SSUBSCRIBE` in Valkey Cluster mode for cross-node Web Mail arrival, IMAP `IDLE` wakeups, revocation disconnects, and per-domain outbound rate coordination).
   - `mail` joins a cluster as a standard optional role (`openworkspace join --role mail`) with cluster CA mTLS certificates and L4 PROXY Protocol v2 support for preserving real client IPs on ports 25/465/587/993.

5. **Sole self-hosted mail backend behind one Mail contract.**
   - `modules/mail/contracts` defines `mailProviderKinds` as `["native", "gmail", "microsoft", "imap"]`.
   - `modules/mail/server` connects `SelfHostedMailBackend` to `open-workspace-mail` through `providers/native.ts`. Run the `MAT-*` acceptance suites on SQLite and PostgreSQL.

## Consequences

- Open Workspace ships a first-class, multi-tenant, cluster-capable, Apache-2.0 mail engine (`open-workspace-mail`) with permanent delivery tracing (`mail_delivery_events`) and unified authorization across Web Mail, MCP, Flows, IMAP, and SMTP Submission.
- `services/mail/` introduces the repository's first Rust Cargo workspace with `deny.toml` license gating and cross-platform binary builds (`darwin-arm64`, `linux-x64`, `linux-arm64`).
- External connectors (`gmail`, `microsoft`, `imap`) remain intact behind `MailProvider` alongside `native`.
