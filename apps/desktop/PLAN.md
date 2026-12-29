# Desktop client: plan

The packages and their order are in the [roadmap](../../docs/roadmap.md#the-desktop-client). This page holds the steps of the package that is being built.

## DT1, the foundation

1. **The contract.** `platform/core/src/desktop.ts`: the routes, `DesktopInfo`, the code's request and answer, the address scheme.
2. **The server.** `GET /workspace-api/desktop` in the host; the code and the exchange in `modules/identity/server/desktop.ts`, with the setting, the event and the audit. DAT-01 to DAT-03 over HTTP on SQLite and PostgreSQL.
3. **The page.** `#/desktop` answers a computer's request; "Open in the desktop app" in the account menu. English and Chinese, light and dark, desktop and phone widths. The page's half of DAT-04.
4. **The client.** `ows-client` with the address, the hand-over and the session, tested against a stand-in server; `ows-desktop` with the first window, colors and texts. The client's half of DAT-04, and DAT-05.
5. **The workflow.** Formatting, lints, tests, licenses and a build on macOS, Windows and Linux, run when `apps/desktop` or a pack's tokens change.

6. **From installing to the first workspace** ([decision 0154](../../docs/decisions/0154-from-installing-to-the-first-workspace.md)). The two forms of the first window, the address in what was pasted, the address that comes with the client, several workspaces, and one on the person's own computer. DAT-34 to DAT-38. Left: a walk on Windows and Linux with a published archive.
7. **All the languages of the page** ([decision 0155](../../docs/decisions/0155-the-desktop-clients-languages.md)). The first window in 19 languages, the texts of 17 from the workspace, dates and numbers by language and region, and an arrangement that begins at the right for Arabic and Persian. DAT-39 and DAT-40. Left: people who speak the 17 languages read them, as on the page.

## DT3, the shell

1. **Calls.** `ows-api` from the server's description, with `pnpm desktop:api`; `ows-client` with calls, refusals, the live channel, the store, uploads and downloads, tested against a stand-in server. The client's half of DAT-09 and DAT-10.
2. **The shell.** `ows-ui` with the packs' colors, texts, times, faces, parts and the tour; `ows-shell` with the bar, the rail, going from place to place, search, notices and settings; the first run leads into it. DAT-09 to DAT-11.
3. **The first app.** To-dos, as the example the others follow, and [the guide](AGENTS.md) for them.

## DT4, communication

1. **Chat.** Conversations, messages, threads, files, search, and what is written without a connection. DAT-12.
2. **Mail and Contacts.** DAT-13, and the address book of DAT-14.
3. **Calendar.** With what it shares with To-dos. DAT-14.

## DT5, files

1. **Pages in the client.** `ows-web`, and the apps `files`, `sites` and the company home that show them. `forms` draws its forms itself. DAT-15 for the editors, DAT-16.
   The frame of an editor drawn by the client on macOS, the page's files kept by version and fetched ahead ([decision 0142](../../docs/decisions/0142-the-client-draws-the-editors-frame.md)).
2. **Drive and the search with answers.** The rest of DAT-15.
3. **Windows.** For a file, a conversation, a mail or an app, when it is asked for ([decision 0145](../../docs/decisions/0145-windows-of-their-own.md)).
4. **The frame on Linux.** On Windows the client draws it, and the page leaves out what the client's menus cover. On Linux the page still draws its own.

5. **Local Office preview.** DAT-15 and DAT-26. [Decision 0156](../../docs/decisions/0156-local-office-preview.md) covers the signed viewer and native importer. Exercise a cold open, a batch with duplicate paths, an offline reopen, an incompatible update, a changed original and a rejected modified helper before distributing a release.

## DT6, the sync folder

1. **The engine.** `ows-sync`: what both sides last agreed on, the rules for every combination, and each step made so that it can be broken off. Storms of random changes and breaks test it. Changed blocks only, limits, pauses, names that stay out and folders left out. DAT-17 to DAT-19.
2. **The folder of a person.** `apps/drive/src/computer`: choosing it, what is kept in it, what waits and what went wrong, two versions of a file, and what came and went, in Drive under This computer, in Drive's settings and in the first run.
3. **Files only in Drive.** Fetched when they are opened, by Cloud Files on Windows with Explorer's own signs, and by small files that say so on macOS and Linux, with emblems where GVfs keeps them.
4. **In the Finder.** A File Provider extension and a Finder Sync extension on macOS. Needs the project's signing.

## DT7, the agent and work

1. **Copilot and the Workspace Agent.** DAT-20.
2. **Approvals, Projects, Flows and Workbench.** DAT-21. Projects was compared with the page section by section on 2026-12-29 ([what differs](DESIGN.md#projects)). Left: its walks on Windows and Linux.
3. **Groups, and the person's own sign-in and security.** Admin opens in the browser. DAT-22.
4. **Agents on the person's computer.** `ows-harness` finds and starts Codex, Claude Code, Antigravity and thirteen more that speak the Agent Client Protocol, as in the person's own terminal, and holds the first three to less where that was chosen; Settings, the composer's button and the window in Chat ([decision 0152](../../docs/decisions/0152-agents-on-own-computers.md)). DAT-29 to DAT-33. Left: a walk on Windows and Linux, and the first twelve of them with accounts of their makers.

## DT8, calls and Meet

1. **The call.** `ows-calls` speaks `open-workspace.rtc` and `ows-engine` holds the library behind an interface of ours; the window of a call. DAT-23, DAT-24.
2. **Meet.** Meetings before, during and after the call. DAT-25.

## DT9, the release

1. **Installed and kept up to date.** The contract of the release and the report in `platform/core/src/desktop.ts`, given out and taken by the server; "Get the desktop app" on the page; `ows-computer`; the packages, and the workflow that installs each one and lets it update itself. It needs nothing of DT4 to DT8, so it is built beside them. DAT-26 to DAT-28 with a key made for the test.
2. **Published.** With the owner's keys: signed packages in the project's release and their description in the server's. The whole client is walked through on the three systems.

## After DT1

DT2 and DT3 start side by side. DT2 writes its measurements here, with the computer, the versions and the date.
