<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/logo-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/logo-light.svg" />
  <img src="docs/assets/readme/logo-light.svg" alt="Open Workspace" width="286" />
</picture>

<p>
  <strong>A self-hosted workspace where files, chat, meetings, and approvals stay connected.</strong><br />
  Built for teams and AI agents working under the same permissions. AI models are optional.
</p>

<p><a href="#quick-start">Quick start</a> &nbsp;·&nbsp; <a href="#a-quick-tour">Tour</a> &nbsp;·&nbsp; <a href="#people-and-ai-agents-under-one-roof">MCP &amp; CLI</a> &nbsp;·&nbsp; <a href="#whats-included">What's included</a> &nbsp;·&nbsp; <a href="#documentation">Docs</a></p>

<p><a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-1f2937?style=flat-square" alt="Apache-2.0 License" /></a>&nbsp;<img src="https://img.shields.io/badge/node-%E2%89%A524.7-1f2937?style=flat-square" alt="Node.js 24.7 or later" />&nbsp;<a href="docs/standards.md"><img src="https://img.shields.io/badge/protocols-MCP%20%C2%B7%20A2A%20%C2%B7%20AG--UI-1a73e8?style=flat-square" alt="MCP, A2A, and AG-UI" /></a>&nbsp;<a href="docs/guides/installation.md"><img src="https://img.shields.io/badge/database-SQLite%20%C2%B7%20PostgreSQL-188038?style=flat-square" alt="SQLite and PostgreSQL" /></a></p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/workbench-dark.webp" />
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/workbench-light.webp" />
  <img src="docs/assets/readme/workbench-light.webp" alt="Open Workspace Workbench showing active tasks, upcoming meetings, files, and team messages" width="100%" />
</picture>

<sub>Workbench brings active tasks, approvals, calendar events, files, and recent messages onto one start page. Light and dark themes are built in.</sub>

</div>

<br />

## Why we built this

Most teams make decisions across five disconnected tools. The budget model lives in one cloud spreadsheet, the trade-offs were argued in chat, the final wording sits in a doc somewhere, and the sign-off is buried in email. Six weeks later, nobody can reconstruct why a choice was made, and any AI assistant you plug in hits walls of expired histories and mismatched permissions.

Open Workspace puts your daily tools in one self-hosted system. Drive, seven Office editors, Chat, Meet, Mail, Calendar, Projects, Approvals, and Flows share a single permission model and audit trail. When a team finishes a discussion, pins a spreadsheet version, and approves a budget inside a project, the reasoning stays next to the result.

<p align="center">
  <img src="docs/assets/readme/illustration-decisions.webp" alt="Everyday documents, charts, calendars, conversations, and approvals converging into clear team decisions" width="680" />
</p>

You don't need an AI model to run it. Every editor, project view, approval chain, and report template works locally without an API key. Turn AI features on one by one when you want them, or keep them off.

---

## A quick tour

### Projects, schedules, and sign-offs in one place

A [project](modules/projects/README.md) links existing Drive files, chat threads, calendar events, tasks, and [approval requests](modules/approvals/README.md) without copying data or widening access. Each source keeps its own permissions, so colleagues only see what they are already allowed to open. Track milestones and task dependencies on the built-in Gantt chart, collect formal sign-off on the Approvals tab, and generate [progress reports or retrospectives](docs/guides/trial-and-demo.md) when the work wraps up.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/projects-gantt-dark.webp" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/projects-gantt-light.webp" />
    <img src="docs/assets/readme/projects-gantt-light.webp" alt="Project Gantt schedule with milestones, dependencies, deadlines, and linked approvals" width="100%" />
  </picture>
</p>

### Seven Office editors, powered by Univer

Docs, pageless Smart Docs, Sheets, Slides, Smart Tables, Whiteboards, and PDFs all run natively inside the workspace on the Univer SDK. Real-time collaboration, threaded comments, version history, private document worktrees, and `.docx` / `.xlsx` / `.pptx` / `.pdf` import and export work out of the box.

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/readme/office-sheets.webp" alt="Univer Sheets running a sales performance model with live charts and attainment calculations" width="100%" />
      <br /><sub><strong>Sheets</strong> — formulas, charts, conditional formatting, and Excel interop</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/readme/office-smart-tables.webp" alt="Smart Tables cash collection dashboard with KPI cards, bar charts, and donut charts" width="100%" />
      <br /><sub><strong>Smart Tables</strong> — structured tables, dashboards, and 1:1 linked Forms</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/readme/office-whiteboard.webp" alt="Whiteboard canvas with project kickoff milestones and sticky notes" width="100%" />
      <br /><sub><strong>Whiteboard</strong> — freeform canvas, sticky notes, and mind maps</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/readme/office-slides.webp" alt="Slides presentation editor with slide filmstrip and speaker notes" width="100%" />
      <br /><sub><strong>Slides</strong> — slide decks, speaker notes, and presentation mode</sub>
    </td>
  </tr>
</table>

### Visual cross-app workflows (`Flows`)

Flows lets you wire workspace events, conditional branches, approval waits, incoming webhooks, external connectors, and optional agent steps on [Open Workflow DSL 1.0](docs/standards.md). Every flow runs static checks before you turn it on, so missing inputs or broken references show up in the editor instead of failing silently in production.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/flows-dark.webp" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/flows-light.webp" />
    <img src="docs/assets/readme/flows-light.webp" alt="Studio visual workflow builder displaying an approval-triggered branching flowchart" width="100%" />
  </picture>
</p>

### Replaceable interface packs

Teams already have muscle memory. Open Workspace ships a Google Workspace-style layout by default alongside a standalone Slack-style pack, both with light and dark themes plus English and Simplified Chinese ([docs/ui](docs/ui)). Here is the same team space in both packs:

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/readme/pack-google-chat.webp" alt="Team chat space rendered in the default Google Workspace interface pack in light mode" width="100%" />
      <br /><sub><strong>Google pack (Light)</strong> — default suite navigation and chat view</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/readme/pack-slack-chat.webp" alt="The exact same team chat space rendered in the Slack interface pack in dark mode" width="100%" />
      <br /><sub><strong>Slack pack (Dark)</strong> — left app rail and compact channel layout</sub>
    </td>
  </tr>
</table>

---

## People and AI agents under one roof

<p align="center">
  <img src="docs/assets/readme/illustration-agents.webp" alt="Teammates and friendly geometric companion agents collaborating at one shared desk under a single permission key" width="680" />
</p>

An agent should never need superuser credentials just to read a doc or check a calendar. In Open Workspace, every operation runs through one [capability catalog](docs/guides/mcp.md). HTTP, MCP, the `ows` CLI, and Flows share the same authorization checks and audit log. (A few sensitive admin changes, like editing approval categories, stay limited to HTTP and the CLI.)

When an admin connects a model, each user gets an embedded Copilot and a personal Workspace Agent with pending-change review and prompt-injection defenses. External MCP clients like Claude Code, Codex, and OpenClaw connect to `POST /workspace-api/mcp` over Streamable HTTP with OAuth 2.1 (`PKCE` and dynamic client registration). They act strictly under the signed-in person's permissions, governed in **Admin › Security › App access control** and revocable anytime in **My agents**.

For terminals, scripts, and CI runners, use `pnpm ows` in a source checkout or install the standalone remote CLI (`@universpace/ows-cli`):

```sh
# From a source checkout (`pnpm cli` also works for workspace and host commands)
pnpm ows drive file list
pnpm ows --help

# After installing @universpace/ows or @universpace/ows-cli
ows login
ows drive file list
ows events tail
```

<details>
<summary><strong>Packages and full <code>ows</code> command reference</strong></summary>

<br />

| Package | Role | Binary |
| --- | --- | --- |
| **`@universpace/ows`** ([apps/server](apps/server/README.md)) | Full self-hosted server package (Web, API, Univer Server SDK, host operations, and built-in CLI) for single machines and cluster nodes. | `ows` |
| **`@universpace/ows-cli`** ([apps/cli](apps/cli/README.md)) | Lightweight remote CLI for developer laptops, scripts, and external agents without the server or frontend bundle. | `ows` |
| **`@open-workspace/client`** ([packages/client](packages/client/package.json)) | Typed TypeScript SDK for calling workspace capabilities over HTTP. | — |

Host operations like `ows service install` require the packaged server (`@universpace/ows`). Run `ows --help` or `ows --version` for local usage.

- **Remote workspace client:** `ows login` / `logout` / `status` / `whoami`, `ows capabilities`, `ows <module> <noun> <verb>` (mapped directly from the server catalog), `ows call <id>`, `ows files [upload|download]`, `ows sites [push|publish]`, `ows task <id> [--wait]`, `ows request wait <id>`, `ows events tail`, `ows skills [list|get]`, `ows setup`.
- **Server & host operations:** `ows start`, `ows install`, `ows service install`, `ows https init|renew|export|trust|enroll`, `ows firewall [rules|show|watch]`, `ows backup` / `backup verify` / `restore`, `ows upgrade [--check|--rollback|status]`, `ows license set`, `ows admin first <email>`, `ows account recover <email>`, `ows add mail|chat|media|recorder|speech|llm`, and cluster commands (`ows cluster enable|status`, `ows init`, `ows token create`, `ows join`, `ows status`, `ows leave`, `ows node remove`, `ows lb nginx|haproxy`).

</details>

---

## What's included

| Area | What you get |
| --- | --- |
| **Drive** | My Drive, Shared Drives, Drive-style search syntax, resumable chunked uploads, file covers, sensitivity labels, retention rules and legal holds, a non-destructive image editor, and Nextcloud mounting. |
| **Office** | Docs, Smart Docs, Sheets, Slides, Smart Tables, Whiteboards, and PDFs on the Univer SDK with real-time editing, comments, version history, private worktrees, and Office/PDF conversion. |
| **Projects & Approvals** | [Projects](modules/projects/README.md) with milestones, Gantt schedules, linked chats and files, relationship graphs, [Approvals](modules/approvals/README.md), and progress reports or retrospectives (with or without AI). |
| **Chat** | DMs, group chats, spaces, threads, Drive-backed files, voice messages, screen capture, auto-translation, space agents, and bridges for Slack, Feishu/Lark, DingTalk, WeCom, Discord, Teams, Google Chat, and webhooks. |
| **Meet** | Video calls, screen sharing, picture-in-picture, live captions, multi-track recording, speech transcription, cited AI minutes, and optional agent hosting. |
| **Mail** | Unified webmail with conversations, labels, and search over four backends: the native Apache-2.0 Rust mail engine (`open-workspace-mail`), Gmail, Microsoft 365, or IMAP/SMTP (plus IMAP migration). |
| **Calendar, Tasks & Contacts** | Shared calendars, availability, and coexistence with Google Calendar, Microsoft 365, and CalDAV; Tasks linked across meetings, chat, and flows; Contacts with vCard import and CardDAV. |
| **Sites & Forms** | Team sites with drafts, previews, releases, and Sheets bindings; Forms mapped 1:1 to Smart Tables with four-tier audience isolation. |
| **Flows** | Visual cross-app workflow builder on Open Workflow DSL 1.0 with pre-run checks, approval waits, webhooks, connectors, and agent steps. |
| **Knowledge & AI** | Full-text (`FTS5` / `tsvector`) and vector (`sqlite-vec` / `pgvector`) search, research notebooks, `schema.org` ontology, bitemporal knowledge graph, unified model routing, privacy-safe learning exports (never scoring individuals), and C2PA / GB 45438-2025 / EU AI Act marking. |
| **Admin & Platform** | Built-in accounts (passkeys & passwords), OIDC SSO, SCIM 2.0, OAuth 2.1, multi-org management, department trees, dynamic groups, audit logs, data regions, portal embedding (`embed/picker`, `embed/editor`), branding, and replaceable interface packs. |

<details>
<summary><strong>Preview the Drive &amp; full app launcher</strong></summary>

<br />

<p align="center">
  <img src="docs/assets/readme/drive-apps.webp" alt="Drive file view with the full grouped Open Workspace app launcher menu open" width="100%" />
</p>

</details>

<details>
<summary><strong>Open standards supported at the boundaries</strong> (<a href="docs/standards.md">docs/standards.md</a>)</summary>

<br />

Open Workspace maintains one internal data model and exchanges open standards at its edges:

| Area | Standards |
| --- | --- |
| **Agent & API protocols** | `MCP` (`2025-03-26`), `A2A` (`1.0`), `AG-UI` (`1.0`), `OpenAPI 3.1`, `CloudEvents 1.0`, `Standard Webhooks` |
| **Evidence, ontology & provenance** | `W3C PROV-O`, `W3C Web Annotation` (`RFC 8118`, `RFC 7111`, `Media Fragments 1.0`), `schema.org` |
| **Workflows, tracing & ML datasets** | `Open Workflow DSL 1.0 (CNCF)`, `OCEL 2.0`, `XES (IEEE 1849-2023)`, `BPMN 2.0.2`, `W3C Trace Context`, `OpenTelemetry GenAI`, `Hugging Face TRL`, `OpenAI DPO`, `Croissant-RAI` |
| **Content provenance & supply chain** | `C2PA 2.1 (JUMBF)`, `GB 45438-2025 (AIGC)`, `EU AI Act Art. 50`, `CycloneDX SBOM` |
| **Identity & collaboration interop** | `OAuth 2.1`, `OIDC 1.0`, `SCIM 2.0`, `SAML 2.0 SP`, `JMAP` / `IMAP` / `SMTP`, `CalDAV` / `iCalendar`, `CardDAV` |

</details>

---

## Quick start

<p align="center">
  <img src="docs/assets/readme/illustration-selfhost.webp" alt="A single compact self-hosted machine connecting a team's laptops, phones, databases, and terminal tools" width="640" />
</p>

Requires **Node.js 24.7.0 or later** and **pnpm 12.29.0**.

```sh
pnpm install --frozen-lockfile
pnpm start
```

That builds the client if needed, initializes SQLite in `.data/`, brings up the workspace in multi-user accounts mode with built-in Chat and local companion services (Meet media, call voice, optional recording, and file covers), and prints a one-time setup link in your terminal.

On your first install, the terminal asks if you want to download optional [local meeting recording tools](docs/guides/installation.md#local-recording). Press Enter to skip, or run `pnpm recorder:install` later. (Only a deployment administrator can turn recording on across organizations.)

### Run with Docker Compose

```sh
POSTGRES_PASSWORD=change-me docker compose up -d
```

Starts Open Workspace alongside PostgreSQL on `http://localhost:3010`. Unauthenticated health checks are exposed at `/workspace-api/health/live` and `/workspace-api/health/ready`. See [docs/guides/installation.md](docs/guides/installation.md) for reverse proxies, TLS, and backup routines.

### Useful startup options

Pass `--open` to launch the setup link in your browser, `--port <number>` to pin a port, or `--help` for every flag. Environment variables in `.env.local` load automatically.

| Command | What it does |
| --- | --- |
| `pnpm start` | Build if needed and start the full workspace on the first free port in `3010–3030`. |
| `pnpm start --https` | Serve over LAN HTTPS (`https://<ip>:<port>`) with an auto-generated local CA in `.data/lan-https/` so cameras, microphones, passkeys, and **Admin › HTTPS and device trust** work across devices. Pass `--ip <ipv4>` to override detection, or `--trust` to trust the CA locally. |
| `pnpm start --minimal` | Start the core workspace without local Meet media, call-voice, recording, or file covers. |
| `pnpm start --no-recorder` | Skip the local recorder for this run (or set `WORKSPACE_LOCAL_RECORDER=off pnpm install` to persist). |
| `pnpm start --only <list>` | Run core plus only the named features (or `--without <list>` to leave specific features out). |
| `pnpm start --fresh` | Boot against a clean temporary directory (`.data/fresh-*`) to test first-run setup safely. |
| `pnpm start --local` | Run in single-user local mode (`WORKSPACE_AUTH=local`) with no sign-in required. |
| `pnpm dev` | Run Vite and the API server together with hot reload (supports `--accounts`, `--local`, `--fresh`, `--open`, `--no-covers`, `--port`; use `pnpm dev:web` or `pnpm serve` to run either side alone). |

### Sizing, storage, and optional services

SQLite in `.data/` (`WORKSPACE_DATA`) runs out of the box with nothing else to install. Past 50 seats, switch to PostgreSQL 15+ via `WORKSPACE_DATABASE=postgres` and `WORKSPACE_DATABASE_URL` (`pnpm postgres` starts a local dev database, and `pnpm db:move` copies data over from SQLite). A single machine handles up to 300 seats. See the [hardware and database sizing guide](docs/guides/performance.md) for measured numbers.

Binary files live on local disk or any S3-compatible store (`pnpm storage:move`). Built-in passkeys and passwords handle authentication by default, with OpenID Connect SSO (`WORKSPACE_AUTH=oidc`) and SCIM 2.0 ready when you want them ([.env.example](.env.example), [docs/guides/accounts.md](docs/guides/accounts.md)). Fresh installs turn on every module, and you can pare them down anytime with `pnpm features --list`, `--only office,mail`, `--without chat,meet`, `--all`, or `--interactive` (stored in git-ignored `workspace.features.json`).

<details>
<summary><strong>Optional companion services (<code>services/</code>)</strong></summary>

<br />

Heavy runtimes stay out of the core install and connect by URL ([decision 0016](docs/decisions/0016-heavy-work-optional-and-queued.md)):

- **Calls & media:** [`services/media`](services/media/README.md) (mediasoup SFU), [`services/call-voice`](services/call-voice/README.md) (call audio for captions & agents), [`services/recorder`](services/recorder/README.md) (FFmpeg multi-track recording), [`services/turn`](services/turn/README.md) (WebRTC TURN relay).
- **Covers & local AI:** [`services/covers`](services/covers/README.md) (headless browser file covers; bare-metal setup via `pnpm covers`), [`services/speech`](services/speech/README.md) (private CPU speech recognition via sherpa-onnx), [`services/llm`](services/llm/README.md) (private CPU models via node-llama-cpp).
- **Native mail & large-scale search:** [`services/mail`](services/mail/README.md) (native Apache-2.0 Rust mail engine `open-workspace-mail`), [`services/mail-import`](services/mail-import/README.md) (IMAP migration), [`services/opensearch`](services/opensearch/README.md) (optional keyword-ranking offload for multi-million-passage deployments; built-in SQLite `FTS5`/`sqlite-vec` and PostgreSQL `tsvector`/`pgvector` cover full-text and vector search out of the box).

</details>

---

## Development & verification

```sh
pnpm check       # Type-check client & server, package boundaries, migrations, schemas, capabilities, links, licenses, messages, tokens
pnpm test:unit   # Run server and script unit tests with Node's built-in test runner
pnpm build       # Production build + 100 KB gzip initial bundle budget check + third-party license notices
pnpm test:e2e    # End-to-end Playwright suite against the production build
pnpm verify      # Run all four checks in order
```

<details>
<summary><strong>Repository layout and extra workspace scripts</strong></summary>

<br />

Open Workspace is a modular pnpm monorepo:

- `platform/` — Shared contracts (`core`), localization (`intl`), client shell & UI (`client-core`), server host & execution pipeline (`server-core`), and dual-database SQL/migrations (`database`).
- `modules/` — Domain modules (`drive`, `office`, `meet`, `chat`, `mail`, `calendar`, `todos`, `contacts`, `projects`, `approvals`, `sites`, `forms`, `automation`, `copilot`, `knowledge`, `models`, `admin`, `identity`, `organization`, `authorization`, and supporting modules), each keeping its own contracts, server, and client packages.
- `protocols/` — `http` (OpenAPI), `mcp`, `a2a`, and `ag-ui` adapters.
- `connectors/` — Storage, Nextcloud, and external chat platform connectors.
- `apps/` — Entry points (`web`, `api`, `cli`, `server`, `sdk`).
- `interfaces/` — Replaceable UI packs (`interfaces/google` by default, plus `interfaces/slack`) and design tokens.
- `services/` — Optional companion services outside the core install.
- `embed/` & `packages/client/` — Embeddable picker/editor frames and the typed HTTP client SDK.

On phones, the account menu lets you switch to the desktop layout; see [mobile editor support](docs/design/clients.md#1-form-factors-in-the-page) for per-device controls. Interface icons come from [Material Symbols](https://fonts.google.com/icons) (Apache-2.0, regenerated via `node scripts/icons.mjs`) and [Lucide](https://lucide.dev) (ISC).

Additional scripts in [package.json](package.json): `pnpm covers`, `pnpm extensions`, `pnpm new:module`, `pnpm modules`, `pnpm postgres`, `pnpm db:move`, `pnpm storage:move`, `pnpm admin:first`, `pnpm account:recover`, `pnpm build:client`, `pnpm test:client`, `pnpm run sbom`, `pnpm bench:300`, `pnpm test:capacity`, `pnpm eval:agent-host`, `pnpm stability:baseline`, `pnpm stability:freeze`.

</details>

---

## Licenses

Open Workspace source code is licensed under **Apache-2.0** ([LICENSE](LICENSE), [NOTICE](NOTICE), [decision 0085](docs/decisions/0085-apache-2-license.md)).

Univer SDK packages (`@univerjs/*`, `@univerjs-pro/*`, `@univer-cli/*`) carry Univer's own license terms. This repository bundles the Univer development license from [univer-workspace](https://github.com/dream-num/univer-workspace) ([decision 0007](docs/decisions/0007-development-license.md)), which runs on `localhost` and `127.0.0.1` out of the box and rotates every 90 days (`pnpm license:sync`).

For other origins (including LAN IPs) or multi-node collaboration, upload Univer's `.zip` (`license.txt` + `licenseKey.txt`) or `.json` in **Admin › Apps › Office import and export**, or store it locally in `.env.local` via `pnpm license:set ./license-univer.zip` or `ows license set --file ./license-univer.zip`. Check expiry with `pnpm license:status` (without printing secrets) or revert with `pnpm license:clear`.

---

## Documentation

| Document | Covers |
| --- | --- |
| [docs/README.md](docs/README.md) | Full document index and documentation rules |
| [docs/architecture.md](docs/architecture.md) | Target architecture, current state, and module boundaries |
| [docs/roadmap.md](docs/roadmap.md) | Work packages, status, and Phase 1 / Phase 2 boundary |
| [docs/standards.md](docs/standards.md) | Aligned and exchanged open standards and mappings |
| [docs/glossary.md](docs/glossary.md) | Canonical terms for decisions, evidence, policies, and cross-system work |
| [docs/guides](docs/guides) | Installation, accounts, MCP, external automation, across-systems workflows, operations, trial & demo, extending |
| [docs/ui](docs/ui) | Default client specification, menus, covers, and WCAG 2.2 AA accessibility |
| [docs/decisions](docs/decisions) | Architecture decision records (ADRs) |
| [SECURITY.md](SECURITY.md) & [docs/guides/security-response.md](docs/guides/security-response.md) | Vulnerability disclosure, signed releases & SBOM verification, EU CRA runbook |
| [LICENSE](LICENSE) & [NOTICE](NOTICE) | Apache-2.0 license and attribution notices |
| [AGENTS.md](AGENTS.md) | Repository guide and verification workflow for contributors and agents |
