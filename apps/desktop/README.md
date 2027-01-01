# Desktop client

The workspace as an application on macOS, Windows and Linux, in Rust with GPUI.

On a new computer, pick a language and choose **Quick demo** to explore a sample launch offline. Approve the budget in Chat and follow the reply to the project or rehearsal. Open Workbench to see the team's schedule, progress, tasks and files. Turn a meeting action into a task, follow its link in Chat and complete it. Pick a question in Copilot for an example answer based on the current tasks. **Reset** starts the story over. **Exit demo** brings back the address field. Neither keeps the changes.

Try joining a call, sending mail, asking your own question, uploading a file or opening a preview in the browser. The client explains what needs a connection. **Keep exploring** leaves your work in place, including the question or draft. **Connect workspace** ends the demo, discards its changes and returns to the address field. Nothing is sent or queued for later.

To save work on this computer, choose [**Create a workspace**](../../docs/guides/desktop.md#a-workspace-on-your-own-computer) in a client that offers the signed server download. Complete setup in the browser and confirm the connection to return to the app. To join a team, enter its workspace address. **Need the address?** offers a message to copy and send to the administrator.

On macOS, open **Workspace** in the system menu bar for About, Check for updates, Settings, Workspaces, Services, the commands to hide or show apps, and Quit.

On Windows and Linux the menu bar starts with File on the left of the title bar. File ends with Quit. Help includes Settings and Workspaces, followed by Check for updates and About. Press F10 and use the arrow keys to navigate the menus. In a narrow window a single button opens all six menus.

Command+/ on macOS and Ctrl+/ elsewhere show the available shortcuts. In an editor, use Command+T or Ctrl+T to search the workspace.

Technical design: [DESIGN.md](DESIGN.md). Implementation plan: [PLAN.md](PLAN.md). How an app is written: [AGENTS.md](AGENTS.md).

| | |
| --- | --- |
| Work packages | DT1 to DT9, in the [roadmap](../../docs/roadmap.md#the-desktop-client) |
| Read first | [Decision 0139](../../docs/decisions/0139-native-desktop-client.md), [Clients](../../docs/design/clients.md) |
| Depends on | The server's published protocols at run time; the token files of `interfaces/` when it is built. No package of the page or the server |
| Today | DT1 is done, and DT3 to DT9 are in progress. The client finds a workspace, signs the person in through their browser and keeps the session in the system's keychain. It remembers several workspaces, takes an address that came with the installer or from the organization, and can hold a workspace on the person's own computer to try. It speaks the page's 19 languages, 17 of them with texts that the workspace gives it and that wait for people who speak them, and begins at the right in Arabic and Persian. It has the shell with search, notices and settings, and every app of the workspace: Workbench, Chat, Mail, Meet, Calendar, To-dos, Drive, Contacts, Groups, Copilot and the Workspace Agent, Approvals, Projects, Flows, Forms, Sites, the homes of the seven kinds of Office files, Notifications, and the person's own sign-in and security. Administration of the organization is the page's alone and opens in the browser. The editors and sites are shown in web views; forms are drawn by the client, from the editor to the answers. A file opens in the client's window; a file, a conversation, a mail or an app gets a window of its own when it is asked for. On macOS the client draws the menus and the toolbar of an editor, and keeps the page's files on the computer so that an editor opens in a second or two. Drive's folders can be kept as files on the computer, here at once or fetched when they are opened, also from colleagues' computers nearby; this has run on macOS, Windows 11 and Ubuntu, and nobody has seen its signs in Explorer or in a file manager of Linux yet. What is new reaches the person through their system's own notifications, and the number of what is unread stands on the client's icon; the code of both for Windows and Linux compiles and has not run yet. Every app that opens things out of a list stands in three columns: the categories, the list, and what is open. A double click gives that a window of its own. What stands side by side is drawn as wide as the person wants it within limits. Calls carry sound, cameras and a shared screen, reach telephones and have breakout rooms. Chat takes pictures of the screen, draws on them, records the screen and sends video messages. A person holds a key or the star and talks to their agent from anywhere in the client. Meet blurs or replaces the background of the camera and checks the network before a person goes in. On macOS that was tried with a screen, a camera and a voice that are made up. Its code for Windows and Linux has not run yet. What was opened once is there without a network too, in every app that the client draws, and the settings say how much of the disk that takes. On macOS that holds for Office documents as well: they open, are edited, and send their changes once the workspace is back. Codex, Claude Code or Antigravity on the person's computer can answer as their assistant or do work it is handed, also from a mention in Chat, once the administrator and the person allow it. Codex and Antigravity did so on macOS with real accounts, Claude Code only against a pretended service. On Windows Codex is not offered, since nothing keeps it to its folder there, and the others have run neither there nor on Linux. What an app cannot do here opens in the browser. Web views have run on the three systems. So has a call between two ends within one program; a call over the media service has run on macOS alone so far. Cameras and sound were made up in both. Packages can be built, installed and updated; the project publishes none before it has its signing keys |

## Run it

The offline demo requires no account or server. For a persistent workspace, install the server on this computer and complete administrator setup. [Team access](../../docs/guides/desktop.md#let-other-computers-connect) can be enabled later without reinstalling or moving files.

Rust 1.100.1 is needed, which GPUI 0.3 requires; `rust-toolchain.toml` names it, so rustup installs it by itself.

```bash
cd apps/desktop && cargo run -p ows-desktop
```

`--language zh-CN` and `--look slack.plum:dark` try a language and a palette without changing the system's. English and Chinese are in the client, the other 17 languages come from the workspace ([decision 0155](../../docs/decisions/0155-the-desktop-clients-languages.md)): `pnpm dev` and a built page both have them. The palettes are `clear`, which a new computer begins with, `slack`, `slack.slate`, `slack.emerald`, `slack.plum` and `google`, each `light` or `dark`. On Linux the packages that [the workflow](../../.github/workflows/desktop.yml) installs are needed to build.

| Check | Command, in `apps/desktop` |
| --- | --- |
| Formatting and lints | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Tests, the window's included, without a screen | `cargo test --workspace --locked` |
| Each step of the window as a picture (macOS and Linux) | `OWS_PICTURES=<directory> cargo test -p ows-desktop -- --ignored pictures` |
| The apps, walked through against a workspace that runs | [The tour](AGENTS.md#the-tour) |
| `ows` against the tests of the command line, in the repository's root | `cargo build -p ows-command` in `apps/desktop`, then `OWS_COMMAND=$PWD/apps/desktop/target/debug/ows node --test apps/cli/src/cli.test.ts` |
| Licenses, advisories and sources | `cargo deny check licenses advisories bans sources` |

When measuring startup on macOS, run the built tour executable from a directory of its own. The first Core Text lookup can spend seconds enumerating the build products in Cargo's `deps` directory. Measure the first visible item before any further click on the selected start page. A tour exercises a headless window and the apps it installs. Measure a packaged client separately for full application launch time. For a saved inbox, start recording the application before its window appears. Report launch to first visible frame and first visible frame to readable rows separately. Repeat with the mail service delayed. For newsletters, record scroll input and changes to the visible body separately from the time spent fetching pictures.

## Preview a local Office file

After signing in, use **Open local file** on the Sheets, Docs or Slides home, drop a file there, or choose Open Workspace in the system's **Open with** menu. The client can read `.xlsx`, `.docx` and `.pptx` files. It leaves the default app and original untouched. Only **Upload to Drive and open** sends the original to the workspace, creating a separate online file.

The first local preview automatically downloads the signed importer and viewer from the desktop publisher. No workspace setup is required. The file window shows progress and offers **Try again** if downloading or displaying the file fails. A retry checks the local cache first.

Once both components are cached, the same account can preview offline even with offline document editing off. Clearing the ordinary cache keeps offline previews available. Clear **Offline Office previews** separately to remove the components until the next preview. Multiple files open two conversions at a time. Opening the same path brings its existing window forward. If the original changes before upload, preview it again to confirm what will be shared. For deployment and the tests with a signed build see [local preview](DESIGN.md#local-office-preview).

### Cached Office files in Drive

With **Edit documents without a network** enabled, open an uploaded Office file online first. If the workspace allows a local copy, the desktop client caches the original and prepares the same preview components in the background. You can then open that copy read-only without a connection. The Drive preview returns when the workspace is back. Disabling offline editing removes these cached originals. Files opened directly from disk remain available.

## Continuing a conversation

Open an assistant conversation from history to continue with the same connected program. Selecting it here leaves the default unchanged. When Codex resumes its own thread, the client refers to unchanged images and skips unchanged surrounding messages. It supplies the pixels again on a reply to an opening clarification or when the current request or follow-up names an image. Quoted messages, excerpts and the private question still accompany the reply. A new thread receives the complete material again.

## Packages

```bash
pnpm desktop:package --version 1.2.3 --out <directory>
```

It makes the package for the system it runs on, with the `ows` command line inside. The library that carries calls, 110 to 270 MB for each system, is fetched once into `~/.cache/open-workspace` by `node scripts/desktop-webrtc.ts` and compared with the checksum in that script. For a build by hand, set `LK_CUSTOM_WEBRTC` to the folder it prints. Otherwise the build fetches the library itself and checks nothing. Windows needs [NSIS](https://nsis.sourceforge.io), Linux `dpkg-deb`. Without signatures the package works, and the system warns whoever opens it.

`node scripts/test-desktop-package.ts <older> <newer>` installs a package, starts it, uses its command line and lets it update itself, with two folders that `desktop:package` and `desktop:package manifest` made. On Windows and Linux it installs on the computer it runs on, so [the workflow](../../.github/workflows/desktop-package.yml) runs it there.

A package holds no names of functions. They are in `open-workspace-<version>-<system>-<arch>.names.gz` beside it, and `node scripts/desktop-names.ts <report> <names>` puts them into the report of a client that ended unexpectedly. Keep that file for every version people use.

A tour that sits in an installed client takes the pictures of an update (`an_installed_client_updates_itself`).

Each release also has the archives of [the workspace on a person's own computer](DESIGN.md#a-workspace-on-this-computer), which [apps/server](../server/README.md) makes. The client looks for them in the project's release. A build of your own names its places with `OWS_DOWNLOADS`, several apart by a space, and takes only what its own key signed.

## Releases

Merging a change to the root `package.json` or either packaging workflow into `main` starts Desktop packages and Local workspace packages for all supported targets. A manual run repeats the rehearsal. These builds use temporary keys and never publish. Pair a `desktop-package-<target>` installer with its `desktop-preview-<target>` files from the same run if testing the preview server. Do not distribute rehearsal builds as updates.

For a published release the installer, the separately downloaded native importers and the compressed viewer must use the same signing identity. The desktop job signs the six converters and one viewer in `converter.json`. The release workflow publishes the manifest, signature, importers and viewer packs from `desktop-manifest` beside the installers. The workspace packages still include the components for older clients. A previous compatible cached viewer and importer remain usable when the new manifest is unsupported.

A client takes only updates signed with the key it was built with. Whoever publishes packages, the project or a company with a build of its own, makes that key once:

1. `pnpm desktop:package keys <file>` writes the private key to the file and prints the public one.
2. Put the public key in `apps/desktop/release.pub`, or give it as `OWS_RELEASE_KEY` where packages are built.
3. Keep the private key where releases are signed, with a copy in a safe place. A lost key means that every person installs the next version by hand.
4. After the packages of every system are in one folder, `OWS_RELEASE_SIGNING_KEY="$(cat <file>)" pnpm desktop:package manifest <folder>` describes and signs them.

The project's release workflow does this when the repository's variable `DESKTOP_RELEASES` is `true`, with these secrets:

| Secret | Holds |
| --- | --- |
| `DESKTOP_RELEASE_KEY` | The private key of step 1 |
| `GO_BUILD_CERTIFICATE_BASE64`, `GO_P12_PASSWORD` | The organization's Developer ID Application certificate as a base64-encoded `.p12` and its password |
| `DESKTOP_MACOS_CERTIFICATE`, `DESKTOP_MACOS_CERTIFICATE_PASSWORD` | Optional pair to use instead of the shared certificate and password |
| `DESKTOP_MACOS_IDENTITY` | Optional exact certificate name or fingerprint when the keychain contains more than one valid Developer ID Application identity |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Apple ID, app-specific password and developer team for notarization |
| `DESKTOP_NOTARY_KEY`, `DESKTOP_NOTARY_KEY_ID`, `DESKTOP_NOTARY_ISSUER` | Alternative App Store Connect key, key ID and issuer. A complete set takes precedence over the Apple ID. |

A release stops without the update key and a complete set of notarization credentials. The signing step validates them with Apple and stores the profile in a temporary keychain for both the app and the disk image. The macOS job requires a complete certificate pair and one matching Developer ID Application identity. It removes the temporary keychain and key files after packaging. Pull requests and rehearsals on main use a temporary update key and ad hoc macOS signing.

Windows packages are signed by the command in `OWS_WINDOWS_SIGN`, which the workflow does not set yet: it depends on whether the owner takes a certificate or a signing service.

## Owns

- The windows, menus, notifications and system integration on the three systems
- The session in the system's keychain, and the cache on the computer
- Its own Cargo workspace and lockfile, and its own workflow

## Offers to others

- The address scheme `open-workspace:`, which the page's "Open in the desktop app" uses
- The packages people install, and their signed description, which the server gives out

## Rules

- Rust only here. `apps/desktop` is a Cargo workspace of its own; it shares nothing with `engines/`.
- It calls what every client calls. A capability it lacks is added to its module, for every client.
- It is the person's own session and never an app's grant. It names itself in `User-Agent` as `OpenWorkspaceDesktop/<version>`.
- A web view opens only the workspace's own address, or the client's door to it on this computer, and never gets the client's functions. Through the door it leaves changes that were not sent, and nothing else.
- A text is a message with an id, in English and Chinese, and what the page does not say in the other 17 languages as well. Colors come from the packs' tokens.
- GPUI, its components and every engine are pinned to exact versions, and each crate's license is one `deny.toml` allows.
- A token, a code, an address with a code, or the content of a message is never written to a log or a crash report.

## Plan

| Step | Delivers | State |
| --- | --- | --- |
| DT1.1 | What an address answers, the hand-over of a session, the page's two ways to it | done |
| DT1.2 | The first window: address, sign-in, the packs' colors, the page's 19 languages, and the workflow on three systems | done |
| DT1.3 | The first window for whoever has an address and whoever has none, an address that comes with the installer or from the organization, several workspaces, and one on the person's own computer | in progress |
| DT3.1 | Types from the server's description, calls, the live channel, the store, uploads and downloads | in progress |
| DT3.2 | The parts every app is drawn with, the shell, search, notices and settings | in progress |
| DT4.1 | Chat | in progress |
| DT4.2 | Mail and Contacts | in progress |
| DT4.3 | Calendar | in progress |
| DT5.1 | Pages in the client: the editors, Sites and the company home | in progress |
| DT5.2 | Drive and the search with answers. Drive imports from other tools in a dialog of its own | in progress |
| DT6.1 | The engine of the sync folder | in progress |
| DT6.2 | The folder in Drive and in the first run | in progress |
| DT6.3 | Files only in Drive that come when they are opened, with signs in Explorer and in the file managers of Linux | in progress |
| DT6.4 | The same in the Finder, by an extension that needs the project's signing | planned |
| DT7.1 | Copilot and the Workspace Agent | in progress |
| DT7.2 | Approvals, Projects, Flows and Workbench | in progress |
| DT7.3 | Groups, and the person's own sign-in and security | in progress |
| DT8.1 | The call and its engine | in progress |
| DT8.2 | Meet around the call. Presented files are followed and led without access of one's own, and the call floats by itself | in progress |
| DT9.1 | The download on the page, packages for the three systems, updates from the workspace, reports of an unexpected end, and what the client changes on the computer | in progress |
| DT9.2 | Signed releases, and the whole client accepted on the three systems | planned |

Set a step's state here when it is merged (`planned`, `in progress`, `done`), and keep the "Today" line true.
