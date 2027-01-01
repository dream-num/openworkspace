# Desktop client: design

The choices and their reasons are in [decision 0139](../../docs/decisions/0139-native-desktop-client.md). This page says how they are built.

## Crates

| Crate | Holds | May depend on |
| --- | --- | --- |
| `ows-api` | The types of the capabilities the client calls, made from the server's description when it is built | nothing of ours |
| `ows-client` | The address, the hand-over, the session, calls, the live channel, moving files and the store on the computer. No interface | `ows-api` |
| `ows-page` in `page/` | Reads what the client takes from the page's sources, its words above all, when it is built and in its tests, whatever their layout | nothing |
| `ows-ui` | What every app is drawn with and works through: colors, texts, times, faces, fields for people, parts, routes, the workspace, and the tour that tests drive | `ows-api`, `ows-client` |
| `ows-computer` | What the client does to the computer it is installed on: one client at a time, starting with the computer, the command line, reports of an unexpected end and coming back after it, the sign in the menu bar or tray, and updates. No interface | `ows-client` |
| `ows-command` in `command/` | The command line `ows`, a program of its own beside the client | `ows-client` |
| `ows-web` in `web/` | What is made of web content: a place of the workspace's page, and given text with a layout of its own | `ows-client`, `ows-ui`; the shell only in its tests |
| `ows-sync` in `sync/` | The sync folder: what both sides have, what follows from it, and carrying it out without losing anything. No interface | `ows-api`, `ows-client` |
| `ows-harness` in `harness/` | The agent programs a person has on this computer: finding one, holding it to what was allowed, and doing the turns that wait for it. No interface and no network of its own | nothing of ours |
| `ows-calls` in `calls/` | A call without a window: signaling, the negotiation of formats and connections, and this device's part. What captures, encodes and plays is a trait | `ows-client`, `ows-backdrop` |
| `ows-engine` in `engine/` | That trait on Google's WebRTC library, as the crate `libwebrtc` brings it. Nothing of the library is known outside | `ows-calls`, `ows-backdrop` |
| `ows-backdrop` in `backdrop/` | What stands behind a person in the picture of their camera: the network that finds the person, the mixing, and its rules for a slow computer | nothing |
| `ows-capture` in `capture/` | Pictures of the screen, recordings and films behind `ows_ui::capture`: the systems' own capture, encoders and decoders | `ows-calls`, `ows-engine`, `ows-sound`, `ows-ui` for its traits |
| `ows-shell` | The window around the apps: the bar, the rail, search, notices, settings, and the way from place to place | `ows-api`, `ows-client`, `ows-ui`, `ows-computer` |
| `ows-<app>` in `apps/` | One app each | `ows-ui`, `ows-api`, `ows-client`; the shell only in its tests |
| `ows-desktop` | The program: the first run, the window, the system's integration, the list of apps | all of them |

The sync folder and the calls know no window, so that their tests run without a screen, a camera or a network. [AGENTS.md](AGENTS.md) says how an app is written.

## Finding a workspace

The first window is the first step ([decision 0154](../../docs/decisions/0154-from-installing-to-the-first-workspace.md)). It has two forms, and a choice of the 19 languages at its top right until somebody has signed in.

- **An address is known**: it is shown, with one button that signs in there, in the browser. Nothing is sent before the person presses. The address is the workspace that was open last, or what came with the client (`computer/src/preset.rs`): `WorkspaceAddress` in a macOS configuration profile, in the Windows policy `Software\Policies\Open Workspace`, given to the installer as `/WORKSPACE=`, or in `/etc/open-workspace/desktop.conf`; and on Windows the installer's own name, as the server gives it out.
- **None is known.** The first window offers the address field with help beside it, [a quick demo](#quick-demo), and [a workspace on this computer](#a-workspace-on-this-computer) when a signed download is available.

A person types a domain or an IP address, with or without a scheme and a port. What they paste may have words, quotes and marks around the address, or full-width characters: the client takes the address out of it and says under the field how it read it (`Address::in_text`). It never corrects a spelling. The client asks `GET /workspace-api/desktop` there and gets a `DesktopInfo` ([contract](../../platform/core/src/desktop.ts)):

- Without a scheme it asks over HTTPS. It asks over HTTP by itself only for this computer (`localhost`, `127.0.0.1`, `[::1]`). For any other address it says that the connection would not be encrypted, and asks over HTTP when the person chooses so.
- An IP address of a private network that does not answer without a port is asked at 3010 too, where a workspace listens unless it was told otherwise.
- It follows no redirect to another host. It says where the address leads and offers to go there, unless that would be without encryption. It takes an answer only when `product` is `open-workspace`.
- A certificate the system does not trust is refused. The message names the address and sends the person to whoever runs the workspace, who enrolls computers with `ows https enroll`. There is no "continue anyway".
- `desktop` is the version of what the client relies on. A client that does not speak it says which side is older.

## Handing the session over

Both ways end in the same call, and in a session of the desktop's own.

**The desktop asks.** It makes a secret and a state, listens on a free port of `127.0.0.1`, and opens `<origin>/#/desktop?challenge=…&state=…&port=…&device=…` in the browser. The page has the person sign in where they are not, then shows the account, the organization, the computer's name and what connecting means. Connect answers with a code and sends the browser to `http://127.0.0.1:<port>/connected?code=…&state=…`. Cancel sends it there with `error=declined`. The desktop checks the state, sends the browser back to `<origin>/#/desktop?ended=connected` or `ended=declined`, where the page says that it can be closed, and exchanges the code with its secret.

**The page asks.** "Open in the desktop app" makes a code that is bound to no secret, and opens `open-workspace://connect?server=…&account=…&code=…&open=…`. The desktop shows the address and the account, says so where the address is not encrypted, and sends nothing before the person clicks. Anyone can write such a link: one whose code leads to another account than it names connects nothing. A desktop that is connected to that address already drops the code and opens the place; for one that is signed in somewhere else it is one more workspace, and the first keeps its session. The account menu offers it in a browser that has connected a desktop before, and "Get the desktop app" to everyone on a computer the client runs on.

| Call | Who | Does |
| --- | --- | --- |
| `GET /workspace-api/desktop` | Anyone | What is at this address |
| `POST /workspace-api/desktop/code` | The page, with the person's session and its own `Origin` | Makes a code, or answers the desktop that the person declined |
| `POST /workspace-api/desktop/session` | The desktop, with the code | Starts its session: the cookie, the person and the organization |

Rules the server holds ([server/desktop.ts](../../modules/identity/server/desktop.ts)):

- A code is 256 random bits, kept as SHA-256, taken once, and refused five minutes after it was made. Everything that is wrong with a code gets one answer.
- A code bound to a challenge needs the secret, and a secret sent for an unbound code is refused, so that neither way can be passed off as the other.
- The answer goes to a loopback address with a port of 1024 or more, or to the desktop's scheme. The server builds it; the page passes no address.
- The session it is made from must still stand when the code is exchanged. The new one keeps its sign-in time, its way of signing in, its end and its organization. A session that still owes a step, or that the set-up link started, makes no code.
- The exchange refuses a request that comes from a browser (`Origin` or `Sec-Fetch-Site`), and gives the token in the cookie alone, so that a script in the page never reads it.
- `identity.desktopAccess` turns the client off for an organization: no code is made or exchanged there, and a request that names itself as the desktop is nobody there from the next call.
- Each connection and each refusal by a person or by policy is in the audit as `identity.desktop.connect`, and a connection is the event `identity.desktop.connected`.

These calls are no capabilities, as signing in is none: a program signs in as itself, with OAuth ([decision 0023](../../docs/decisions/0023-apps-sign-in-with-oauth.md)).

A deployment without accounts has one person and no session. `signIn` is false there and the client connects at once.

## Several workspaces

The client keeps a list of the workspaces it knows (`client/src/workspaces.rs`): the address, the organization's name, the account, and whether it is the one on this computer. No secret is in it. Each has its own entry in the keychain and its own rows in the store, which are kept by address and account.

- One is open. The account menu lists the others and adds one. Going to another asks what is open to save, as quitting does, closes the workspace's windows, its live channel and its sync folder, and opens the other with the session it has. One whose session ended asks to sign in again, with its address filled in.
- Adding one leaves the open one signed in, and Cancel leads back to it. A link to a document of another workspace on the list offers to go there.
- Signing out ends the session of the open one, takes what was kept of it from this computer and opens the one before it.
- Notices, calls and the sync folder are those of the open one alone, and the menu says so.
- `This computer › Remove everything` signs out of all of them, takes away what the client keeps, with the workspace on this computer, and ends the client. On Windows the uninstaller does it.

## Quick demo

The first window opens the same shell and the same Workbench, Chat, Approvals, Tasks, Drive, Meet, Calendar, Mail, Projects and Copilot entries as a signed-in workspace. A banner below the title bar offers reset and exit. The demo never emits a connection, asks for an account or installs a service.

Each visit has an in-memory store and a local source for the workspace API. The source answers the requests used by the sample, refuses unsupported operations and sends a live reset when the answers change. Approving the budget updates the request, adds the team's reply to Chat and completes the review in Tasks and Projects. The client blocks network requests for that API. Reset and exit end the workspace and discard the visit. The first window remembers the selected language as usual.

The banner owns a single timer for the arrival of the approval request. The reply links to the project and rehearsal. Workbench uses its built-in landscape, glass and six live widgets. Its layout can be changed during the visit. The progress ring, project milestones and guided Copilot answers all use the same tasks. Copilot opens example questions through its conversation history and reads the answer anew on each selection.

Meet and Calendar share a schedule in the computer's time zone. From the meeting notes, the transcript and minutes open through a regular minutes link. Proposing the action adds one task, links it to the minutes and project and notifies the group. A retry cannot duplicate it. Meeting attachments and project files open in Drive. The local source builds five Markdown files and borrows four built-in Forms covers. Drive previews them without an Office editor or a download. Mail can hold text drafts during a visit. Calling, delivering mail, running a model and collaborative editing require a workspace.

The build packs the story in `shell/demo` separately for each language. For languages whose labels usually come from the workspace, `shell/demo-labels.json` maps the labels on the demo path to the existing desktop and page catalogs. The first window inflates just the selected language on a background thread. Its turn check ignores a late result after cancellation. These labels never mark a full workspace catalog as loaded.

The desktop-only demo has two separate checks. The local source refuses unsupported requests with a translated reason. A refusal by itself never opens a dialog, since a background read may issue the same request as a person. The controls for calls, sending mail, asking Copilot, uploading and opening the browser check `workspace::Online` before starting work. A signed-in workspace follows its usual path, including its own permissions and network errors. Only the visit listens for these actions and owns the dialog, its translations and its lifetime. Meet can offer an explanation without enabling RTC. Dismissing the dialog preserves input. Connecting goes through the same exit as the banner and requires a deliberate choice.

To capture the first window and the native apps on Windows, set `OWS_PICTURES` to a folder outside the repository and run `cargo test -p ows-desktop --bin ows-desktop --no-default-features --locked -- offline_demo_windows --ignored --nocapture --test-threads=1` in this directory. The tour needs a Windows graphics device and saves 46 views for each language. It checks control names, opens and dismisses the prompts, finds the saved draft, returns to setup and fails on missing translations or English fallback labels. Set `OWS_LANGUAGES` to space-separated language tags for a subset and `OWS_DEMO_LOOK` to a palette such as `slack.plum:dark` to repeat the walk in another theme.

## A workspace on this computer

For whoever has no workspace yet, or wants one for themselves. The project publishes it beside each release as one archive for each system, with a description, `local.json`, signed as the client's own ([contract](../../platform/core/src/desktop.ts), [how it is made and started](../server/DESIGN.md)). `computer/src/local.rs` does the work, `shell/src/local.rs` holds its state for the first window and the settings, and the normal setup and administration pages own accounts and sample teams.

1. **Offering.** The client asks for the description of its own version, and says what is fetched and what it takes on the disk. A build without a key offers nothing, and the line is not there.
2. **Fetching.** The archive goes on where it broke off. Its size and hash have to be those of the description, and there has to be room for it. One bar covers fetching, unpacking and starting, with the time that is left once it can be told. The person can go on with something else: the system tells them when it is ready.
3. **Starting.** The client starts it with a folder, a port from 3480 on, the language and the time zone, and holds its standard input. New workspaces use accounts. The first administrator opens the ordinary setup wizard with a one-use token in the fragment. Its public desktop request survives the administrator reload. After the last step the person can continue to the usual consent screen and return through the loopback listener. Existing sessions are checked only after the child announces its address.
4. **Its place** is `Open Workspace Local` beside the client's own folder: `program`, which a newer one replaces, and `data`, which is the person's. Deleting it asks whether `data` goes too, and keeps it unless the person says so. The Windows uninstaller asks the same.

An accounts server remains available on loopback when switching workspaces. Quitting stops it unless the administrator has enabled [team access](../../docs/guides/desktop.md#let-other-computers-connect). The same server and data stay in the user's session. The next client reconnects through the launcher. Turn off team access before updating or deleting the server. Older personal workspaces keep their no-account mode and close on switch.

## Session

The token is kept in the system's keychain under the workspace's address, one entry for each, and sent as the cookie the server named. It goes to that origin alone and follows no redirect. When the server says that nobody is signed in, the client forgets it and shows the page's sign-in again. Signing out calls `POST /workspace-api/sign-out` first. When the keychain has not given the token after two seconds, the start says that the system may be asking the person.

## Calls

The client calls capabilities, as programs do: `POST /workspace-api/capabilities/<id>`, with the session's cookie. There is no hand-written list of their shapes. `api/used/<module>.txt` names the ones the client calls; `pnpm desktop:api` takes their schemas out of the server's OpenAPI description into `api/schema/`, and `build.rs` writes a type for each. A capability that changes shows itself in the review as a changed file, and in the build where the client reads what is no longer there. `pnpm desktop:api --check` refuses a schema that is out of date.

- A type is named after its capability and the field it is in, `drive::file_search::File`, so that no name depends on what else the client calls. An object that several capabilities of a module answer is one type under each of their names. Alternatives become one type with every field of them. Where a list may hold an id in place of the object, it is `OrId<T>`.
- In an input, a field left out keeps what is there and `null` takes it away: `Option<Option<T>>` tells the two apart.
- A refusal carries the server's message in the person's language, and the code and details an app reacts to. "Nobody is signed in" ends the session, whoever asked.

**The live channel** is the page's own: a WebSocket at `/workspace-api/live`, one for the client. It resumes where it left off, and tells the apps to read again where it cannot. Events are hints: an app reads what it shows again, by the same rules as at first.

**The store** is one SQLite file per computer (`client/src/store.rs`), for every app and by account, with three tables:

| Table | Holds | Goes away |
| --- | --- | --- |
| `answers` | The last answer of everything that was read, and the small files that may be kept | By itself, by hand in the settings, and on signing out |
| `own` | What the person wrote or arranged here: messages and mail that wait to be sent, drafts, the last searches | Once it was sent, and on signing out |
| `choices` | The look, the widths and what else belongs to the computer | Never by itself |

- **Every read is kept, and no app does anything for it.** Each call goes through `Api::ask`, and `client/src/kept.rs` keeps its answer there. Whether a capability only reads is taken from the server's description (`api/reads.txt`), so a new one is kept from its first day. `api/not-kept.txt` names the exceptions with their reasons: secrets, what works once, what is so at this moment, the words of a search, and the content of a file where the answer does not say whether it is protected.
- **An old answer is replaced as soon as there is a new one.** Where nothing answers, the last answer comes at once, and for ten seconds nobody waits for a connection that is gone. The hub then asks after 5 seconds, and less often up to 5 minutes, or follows the live channel, and has every view read again once the workspace is back. What must not act on something old, as the sync folder, asks through `api.fresh()`.
- **Protected files are never written to the computer.** A file's content and cover are kept only where the server sends `X-Content-May-Keep`, which it does for files under no protected place. A file that becomes protected loses its copy with the next list of files or the next time it is opened. Messages of an ephemeral conversation are not kept, and others no longer than they last.
- **It keeps room for the rest.** The answers take at most a tenth of the disk and 10 GB, as in Firefox, and always leave 2 GB or a tenth of the disk free, as in Chrome. What was looked at longest ago goes first, and after 60 days without a look. The settings show the size and clear it. What was not sent yet is never cleared.
- **Signing out** removes everything of the account, and says so before if something was not sent. A session that ended by itself removes the answers, and what was not sent waits for the same person.

## The shell

Opening a workspace reads `workspace.module.list`. The same desktop build offers a module's entries only when its state is `running` and the organization has it on. Offline startup uses the last saved list. Without Notifications the shared inbox still opens Requests, and the shell omits the bell and unread count.

For EXT-11, the shell checks again on a Live `services` hint and on every connection, including a resumed one. One background read runs at a time. A newer hint invalidates a pending result. A failed read leaves the last confirmed list in place. Pages and navigation history follow app ids when the rail changes. A removed destination leads to All apps. The shell never restarts the workspace to apply the change.

After applying the list the shell tells open pages which modules changed. With `cx.follow_modules`, Calendar clears or reloads tasks, Chat checks its optional actions and Requests updates its shared inbox. The shell routes `#/calendar/tasks` links directly to Tasks even when Calendar is absent.

One arrangement (decision 0139, item 6): a bar over the whole window with back, forward, search, the connection, the bell and the person; a rail of apps with their names; an app's own list beside it; and its content. "All apps" lists every app the organization has on. An app that this version does not draw opens in the browser. Two clicks on an app in the rail go on to what waits there, where the app says so (`Page::next_waiting`): Chat opens the next unread conversation after the open one, pinned ones first, and passes over what is muted, as its number on the rail does. An open app counts what waits for the person in it; for one that was not opened yet `ows_ui::count` asks the workspace, as the page does, so that the number on the rail is there from the start.

- **Places are the page's addresses.** `#/chat/c/<id>` means the same in a notification, a search result, a message and a link from the browser. The shell gives it to the app that takes its first part, and to the browser where none does.
- **Menus and shortcuts.** `ows_ui::shortcuts` names the commands, their keys, scopes and label ids. The shell shares six menus across the three systems. On macOS, AppKit names the first menu after the bundle's short name, Workspace. It holds About, Check for updates, Settings, Workspaces, system commands and Quit. On Windows and Linux, File ends with Quit and Help includes Settings and Workspaces, then Check for updates and About. The space before File matches the gap between labels in the title bar. All six headings share one button when their translated labels no longer fit. Each popup opens below the bar and keeps the original editing focus as its command target. An app opens its own creation UI through a route or `Page::create`. A return through history carries no creation request.
- **The focused view has first use of a key.** In Chat, Mail and Forms, K with Command or Control links a selection. Without a selection it searches. Editors keep their own link, indentation, subscript and shortcut keys. The web view forwards only the workspace commands allowed by the client, including Command or Control with T for search. Print and zoom act on the focused document or page.
- **Search** (Command or Control with K) finds apps and commands on the computer at once, and people, chat, files and mail in the workspace as the person may read them.
- **Notices** are the workspace's own list: who is told what, and when it is quiet, is the server's decision. Which apps notify is the same setting as on the page. What is new reaches the person through the notifications of their system, in front of the client as well: [below](#notifications-of-the-system).
- **A new computer.** After the first sign-in one page offers what is worth setting up here: starting with the computer, the command line where it can be installed, and what the apps add with `SetupPart` in `ows-ui`, which today are the sync folder and the Workspace Agent. Skip is as large as Done. Everything on it can be found again in Settings or in the app, and it is shown once.
- **A panel beside every app.** The assistant's stands at the right of whichever app is open, as on the page: its button is before the bell, it is drawn wider at its edge between 340 and 760, two clicks bring it back, and Escape closes it. An app brings it with `beside::add`, asks it something with `beside::ask`, and `Workspace::at` tells the panel what the person looks at. Where the app would keep less than 560 the panel lies over it. A panel says through `Beside::whole` where it does not belong: Studio's stands beside a conversation alone. The editor of a site has the assistant in its page, where it is told what the person picked there: the client then draws no star of its own (`beside::has_own`).
- **A part inside another app.** Where the page draws something of one module within another's page, its crate offers it with `inside::add` and the app that has the place lists it: the search with answers is a part of the assistant's app, and there is no Knowledge app.
- **A person's card** is one part, `ui/src/who.rs`, with the ways and measures of the page's `PersonCard.tsx`. It opens after 400 ms under a pointer that rests on a face or a name, closes 200 ms after it left, and stays for a press or the keyboard until Escape or a press elsewhere. It says who somebody is and offers how to reach them, and their department, groups and shared chats open beside it, or in its place where there is no room. A department's people and heads have cards themselves, which open over it. What was read is kept for a minute, so that a list of people asks the workspace once for each. One layer in every window draws them, over dialogs as well.
- **An edge that can be drawn** is one part, `ui/src/edge.rs`, with the ways of [the page's](../../docs/ui/README.md#panels-that-can-be-drawn-wider): 8 to take hold of, a line of 2 in the primary color under the pointer, the arrows by 16, Home and End, and two clicks or Enter back to the usual width. Its owner gives [`Limits`](ui/src/edge.rs) for both sides and keeps the width for this computer. A smaller window shows less of it and forgets nothing.
- **An app in reach.** What goes on while another app is open, such as a call, is drawn by its app over every page (`workspace::over`).
- **Settings** have the page's groups and order: the person's profile and appearance, language and region with where the workspace starts and what agents may learn from, notifications, how messages look, signing in and security, the assistant, and connections. What the page keeps for the account is kept there; the palette, light or dark and what is about this computer stay here. The menu under the person's picture is the page's too, with do not disturb, help and feedback. It names the person's other organizations and the invitations that wait: choosing one changes the session on the server, and the client closes everything and begins again in it, with its own kept answers and its own synced folder.
- **Help, a person's first steps and feedback** are pages of the client. The words of the first two come from the page's own catalogs when it is built (`shell/page.json`), so nothing is written twice. A picture goes with feedback only where the person chose, pasted or took one, and it can be drawn on first.
- **What the organization stopped** is said over the client and over each window of its own, from `GET /workspace-api/emergency-stop`, which every member may ask.

## The agents' faces

An agent's face lives as on the page ([decision 0061](../../docs/decisions/0061-the-agents-face-is-an-open-bot-avatar.md)): the 23 shapes, the six states, the blinking, the eyes that follow the pointer, and the ribbons. The page has them of Open Bot Avatar, which draws on a browser's canvas. The client draws them itself, in `ui/src/face`:

- **The shapes are data.** The package works a volume out of each outline once, in some hundred cross sections. `scripts/desktop-faces.ts` has it do so and writes what it finds to `faces.bin`, 453 KB and about 0.3 MB in the installer. A shape is read when its first face is drawn.
- **The motion is the package's in Rust.** `tests.rs` holds more than 200 frames, of every shape, state and change of a state, to what the package draws (`films.json`), within a ten-thousandth of the face's size. `pnpm check` compares both files with the package.
- **Where it moves is the page's rule, but for one place.** `people::agent` gives a face that lives. `.still()` holds it: a suspended agent, one whose owner left, most lists. `.rests()` has it move only while the agent is at something and under the pointer. The messages of a conversation have that, where the page has every face move: a history shows many of them, and each keeps its window drawing. With less motion asked of the system, and for a shape that a newer workspace has, the server's picture stands there. The page has a face celebrate for the keyboard's focus as well, the client for the pointer alone.
- **What it costs.** GPUI draws a window as a whole, so a face costs what its window does. On an Apple M3 Pro the optimized build takes 0.8 ms to draw Chat's home and 2.3 ms for an open conversation, and a face adds 0.03 to 0.2 ms by its shape. For the open conversation that is about 3 % of one core at rest and 7 % while the agent is at work, and showing the frames adds about 1 %. All faces step together, 30 times a second at most and 12 at rest where they are small, and a face out of sight does not step.

## Notifications of the system

What happened elsewhere, as a new message or a request, is told by the system: at the top right of a Mac, at the bottom right of Windows, and where the desktop of a Linux puts it. What the person did themself, as "Saved" with its Undo, is said at the foot of the window (`ows_ui::said`). Neither takes the other's place.

- **What is told where** is decided in one function with tests, `Case::way` of `shell/src/announce.rs`. A notice that is for information alone, of a kind the person muted, or that the server holds back, as what is urgent beyond so many a day, only counts behind the bell. While Do not disturb or focus time lasts it waits, and comes after that at the pace the server gives. In a meeting and outside of the person's hours only what is urgent comes, and what people write to them, as on the page. The conversation or the place that is open in front of the person is not announced, and neither is a call that rings over the window already.
- **Where the system shows nothing of the client**, because the person refused it or the desktop has no such service, the card of the notifications app stands in for it. Otherwise that card never shows. It stays while the person uses the rest of the window: Escape closes it where they are at it.
- **The person is asked once**, never at the start: on the page for a new computer, or in the window when the first notice comes, with a sentence of what it is for. The system puts its own question after they agreed. Settings › Notifications says how it stands, asks, or opens the system's settings. How it stands is always read there: when nobody answers the question, macOS tells the client no while its settings may say yes. macOS ties the answer to the signature: a build without a certificate is a new app to it after every update, and the person is asked again.
- **A click** brings the client to the front and opens the thing, in the window it stands in. "Mark as read" and, for a message, "Reply" work in the notification. An app adds its words and takes an answer with `ows_ui::announce::tells`; Chat does. What was read elsewhere goes from the notification center, and so does all of it on signing out.
- **The number of what is unread**, the same as on the bell, stands on the client's icon. It goes at zero.
- **On a shared screen** the person can have notifications name the app alone. Then there is nothing to answer in them either.

`computer/src/notify` is one interface, [`Center`](computer/src/notify/mod.rs), with a file for each system. A thread of its own speaks to the system, so that nothing in the window waits for it.

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| By | `UNUserNotificationCenter` | Toasts of WinRT, registered for the person without a shortcut | `org.freedesktop.Notifications` over D-Bus |
| Permission | Asked once | Given until the person turns it off | None: the desktop's own settings |
| Put together | By conversation | By conversation, in the notification center | As the desktop does |
| Buttons and an answer | Both | Both | Buttons where the service has actions; an answer in Plasma |
| After the client ended | Stay, and a click starts it | Taken out | Taken out |
| Number on the icon | Dock | A picture over the button of the taskbar, 9+ at most | Launchers that hear `com.canonical.Unity.LauncherEntry`, as Plasma's and Ubuntu's |

It follows Apple's guidelines for [asking in context](https://developer.apple.com/documentation/usernotifications/asking-permission-to-use-notifications) and for [notifications and badges](https://developer.apple.com/design/human-interface-guidelines/notifications), what Microsoft documents of [toasts and their history](https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.toastnotificationhistory) and of [the picture on the taskbar](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-itaskbarlist3-setoverlayicon), and the [specification of the Linux desktops](https://specifications.freedesktop.org/notification/latest/). A toast in the window stands 5 seconds, 10 with a button, within the 4 to 10 of [Material's snackbars](https://m3.material.io/components/snackbar/guidelines).

A walk pretends the system: `ows_shell::testing::system::with_system`.
- **What the agent follows up** is a part of `apps/copilot` that stands in the list, under the bell and on the card through `ows_ui::inside`. A mail leaves only when the person sends it themself, and can be taken back for a moment.
- **What the assistant suggests** opens as a card of its own from the bell and the list, with what is true of it now. `apps/agents` reads and draws it through `ows_ui::inside`, and `apps/notices` has the head and the choices, which show only while something can be decided. One that is urgent or for somebody else keeps the full details.
- **What became of an answer** that was put into an empty draft is remembered in `ows_ui::origin` by the draft's name. Both texts are compared on this computer, and the workspace learns the kind of change alone.

### Chat and sync in the system tray

The tray shows the [Open Workspace mark](../../public/favicon.svg) until the active workspace has a usable image. It follows the desktop's brand refresh and theme. As on the page, the organization's compact mark inherits the shared logo unless Admin sets a separate mark. Browser tab, header and sign-in images stay in their own places. Switching workspaces drops the previous image and any pending result. The installed application icon stays the same.

When a sync folder is connected, a badge in the lower corner shows whether it is up to date, syncing, paused or needs attention. The client prepares all five pictures once per mark. Windows takes a 32 × 32 PNG and Linux takes the same pixels in ARGB order. On macOS the 18-point menu bar item uses a 36 × 36 template for the product mark. Organization images retain their colors because an opaque image would otherwise appear as a solid square.

Chat and the sync folder share one icon for the active workspace. Each can be used on its own. The menu keeps the sync status, folder and pause or resume actions when a folder is connected. On macOS the menu bar item opens the menu. On Windows and on Linux desktops that send an activation, pressing the icon opens Chat when available. Linux desktops supply the menu through StatusNotifierItem and D-Bus Menu. Where the desktop sends a secondary activation, usually a middle click, it opens the unread panel. A desktop without a tray keeps the ordinary in-app entry.

On Windows the notification area's hover event opens a preview without taking focus, subject to the person's notification and preview choices. Both Windows and Linux have an explicit unread menu item. Only while this panel is requested, Chat reads a bounded list of unread conversations and follows changes. It shows up to six recent conversations with their faces and counts. Closing it leaves read positions alone. Choosing a conversation opens its usual route. During initial computer setup, that route waits for the person to finish or skip setup so messages stay unread until the conversation is visible. Switching workspaces closes the panel and discards pending actions from the old workspace.

## The desk of the Workbench

`apps/workbench` lays out the page's desk ([decision 0141](../../docs/decisions/0141-workbench-desk.md), [its design](../../modules/workbench/DESIGN.md#widget-desk)): the same grid, sizes, templates, backgrounds and sample content, the same saved arrangement and the same capabilities. A desk that is changed in one of them stands so in the other.

- **An app says its widgets when it starts**, with `ows_ui::desk::offer`, and draws them as views with the trait `Tile`. The desk lays out only what the server offers this person and an installed app of the client can draw. A widget of the server that this version does not know keeps its place in the order when the desk is saved.
- **The kit** is `ui/src/desk`: the card and its room, the four sizes of type, buttons, checks, lines, a field, rings, and the waiting, empty and failed states. Its measures are written in `u`, so that the dialogs show whole desks smaller with one number, `desk::scaled`.
- **A widget in a dialog is a sample**: made-up content of the page, no reads, no clicks and no stops for the keyboard.
- **A widget with nothing to show gives up its place** (`Tile::is_empty`), also while the desk is arranged. It keeps the one it has in the saved order, and the first with a `headline` says it at the top. A desk that was left for two minutes or more reads again (`Tile::back`).
- **The glass is prepared, not painted.** The client cannot blur what lies behind a view, and the page does not either. One picture is blurred once, and each card shows its part of it. A person's own picture is read once from Drive and measured for its brightness by the page's formula (`desk/scene.rs`).
- **Everything a pointer does has keys**: arrows move, the menu of a widget changes its size and removes it, Escape puts a held widget back. Each change shows at once, is saved behind it and offers to be undone.

## The columns and the messages of Chat

- **Three columns** where the page has two (`columns.rs`): the groups, the list of the one that is open, and the conversation. The page folds its groups into a tree in one narrow column. A window of the client is wide and stays open all day, so there a group is a plain line and its conversations stand beside it as Home shows them, with the last message, its time and what is new.
- **The groups** (`side.rs`) are Home, Mentions and Starred, then Direct messages, Spaces and the person's own in the order the person drags them into, then Apps. The place of the two built-in ones is kept on the computer. Agents and the apps that tell something stand together under Apps. The groups of a person are the sections that the page has (`chat.section.*`): a conversation is moved with its menu or dropped on one. Looking through another group leaves the open conversation as it is, and the address with it.
- **The widths** are kept for each computer: 160 to 300 for the groups and 280 to 520 for the list, and the conversation keeps at least 360. The button at the head of the list hides the groups. Where a window is too narrow for all three, the list gives way first and then the groups, which lie over the list while that button asks for them.
- **What stands beside a conversation**, a thread, the members, the shared files, the tasks, the pins or an agent's run, has one width for all of them: 320 to 800, and [the page's limits](../../docs/ui/chat.md#the-width-of-the-panels-beside-a-conversation) otherwise. Until someone draws it, it takes 43 of a hundred, between 320 and 400, since the list stands there too.
- **A file attached to a message** is held by the workspace for its writer alone ("Only you") and becomes a file of Drive when the message is sent. The person can put it into Drive before that. A draft brings it back, and what is never sent goes after a week.
- **Whoever is named with @** is told after a moment. `ows_ui::mention::Notice` says so, counts to the server's own time and takes the name back with Undo. An app keeps one while its place is open.
- **Who has read a message** (`receipts.rs`) hangs on the ring at the message and points at it, 320 wide: the two tabs with their counts, and below them the people, read on as the list is scrolled. Both lists are as high as the longer one, so that it does not jump from tab to tab.
- **The message style** (`style.rs`) is the page's, from the same capability, and `message.rs` draws it by the measures in [docs/ui/chat.md](../../docs/ui/chat.md#message-style). Every open conversation follows a change of it, wherever it was made. The panel that sets it (`style_panel.rs`) is one view in Chat's settings and in the client's own.
- **What is written has its look at once**, as [on the page](../../docs/ui/chat.md#with-a-second-person-measured-on-2026-11-23), and the signs that are sent for a look are never seen. The field holds the words, `looks.rs` how each of them looks and what that is sent as, and `composer/pen.rs` joins the two and takes a change back in steps. A look inside of a word is sent with a tag, `[b]…[/b]`, since `*…*` counts between words alone: Chinese has no spaces for it. The page and the client are held together by [`rich-cases.json`](../../modules/chat/client/rich-cases.json), which the page's own editor writes. The field uses one font, so code has a background in the composer and a monospace font in the sent message.
- **Pasting into Chat** (DAT-12, CHAT-010, CHAT-011, CHAT-151) uses the system's HTML clipboard format alongside GPUI's text, files and pictures. The client reads only the selection on Windows. As on the page, it imports supported marks, lists, quotes, code and HTTP(S) destinations. It keeps the tab-separated text of a spreadsheet, ignores hidden content and never imports mention identities. Copying within Chat keeps the original marks. Code takes literal text. The paste menu can keep formatting, use the original plain text or attach the accompanying picture if there is one. The choice uses the clipboard at paste time, and switching to plain text keeps the paste as one undo step. The desktop shortcut for the plain text alternative is Ctrl+Shift+V or Command+Shift+V on macOS.
- **Markdown in Chat** keeps typed and pasted source in drafts, edits, replies and sent text. Headings, tables, task lists, double emphasis and language fences select the shared Markdown view for the bubble. The bubble preserves single line breaks in prose and uses the page's compact headings. The reader marks soft breaks only on a display copy after parsing, so code and table structure stay intact. A toolbar selection across table cells puts the marks inside each cell. A second press removes them. The table's pipes and alignment row stay intact. The page makes the same choice, tested with `modules/chat/client/markdown-cases.json`. Single-star bold in ordinary Chat, toolbar code and rectangular spreadsheet text keep their previous meaning. Enter continues a formatted message. Ctrl+Enter or Command+Enter sends it.
- **What is looked at** (`pointing.rs`) decides which message shows its buttons and its time. The pointer may go from a bubble to its buttons over the gap between them, and the message under the buttons does not answer meanwhile.

## The cards of Chat and of the agent

What a message or an answer carries is drawn here from the same answers of the workspace as on the page, with the page's words, measures, states and buttons. No card is a web page.

- **In a room** (`apps/chat/src`): `run.rs` shows what an agent or an app does for whoever named it, under the message that asked and in a place of its own beside the conversation, from waiting through a question or a permission to the answer. Only who asked gets the questions and the buttons. `secretary.rs` shows what one's own secretary drafted, as the very card that would be sent, and `poll.rs`, `survey.rs`, `proposal.rs`, `invitation.rs`, `task_card.rs` and `kinds.rs` the rest.
- **In the agent's panel and in its conversation** (`apps/copilot/src`): `acted.rs`, `said.rs` and `output.rs` are what an answer consists of, `notices.rs`, `steps.rs`, `material.rs`, `followup.rs` and `highlight.rs` what the agent tells of its own accord, and `approvals.rs`, `change_details.rs` and `review.rs` what waits for a yes. `math.rs`, `diagram.rs` and `written.rs` draw formulas, Mermaid's flowcharts and mind maps, and a page the assistant wrote, which is cleaned before it is shown or kept. `recovery.rs` says what a run could not finish, as the run itself tells it.
- **Nothing is sent by a card that only prepares.** A reply, a file to be passed on or a mail goes into what the person is writing, or into a review they confirm.
- **A permission is asked for on the workspace's own page alone.** An address that leads anywhere else is not offered.
- **A thread** begins with the message it is about, then says how many answers there are. A long one opens at its newest.

Two things are on the page alone: what is done to the selection in an open editor, since the page does not tell the client what is selected (the tools in `office.rs` ask for the slide or the range instead), and its first talk about who it is to be.

## Windows of their own

`ui/src/apart.rs` opens a place beside the client's window ([decision 0145](../../docs/decisions/0145-windows-of-their-own.md)).

- **A place of no app** is registered with `apart::alone`: a file is one, and so is a text, a picture or a PDF that Drive draws itself. It opens in the client's window, at the right of the app the person came from, or of the app of its module where that one has nothing to show there. `shell/src/shell/alone.rs` keeps the one on show and the last ones before it for ten minutes: one for every 4 GB of the computer's memory, two at least and four at most, so that going back and forth between a few files shows each at once. `apart::leave` closes it, and the app has the whole room again.
- **The app at its left** answers `Page::beside` with how wide it stays, and `Page::keeps` with which of its addresses it shows there while the other stays open. What an app registers there says its address (`under`), its module, how large its window is and its page. An app that draws a kind of file itself, as Forms does, says so with `apart::draws`, and a file of that kind opens there and not in a page.
- **Three columns** are the arrangement of every app that opens things out of a list: categories, list, content. `ows_ui::lists::Lists` holds the first two while something is open beside them: how wide they are, the button that folds the categories away, the lines with what is open among them, and which line is to be brought into sight. `ows_ui::pane::Pane` is a panel beside a content, at either side, drawn within the limits of its `Room` and remembered on the computer; where there is no room for both, one of them has it. `ows_ui::place::Head` is the head over the content, and the bar of its window. Chat, Mail, Drive, Forms, Sites, Projects, Flows, Approvals, Groups and the notices stand so. Contacts, To-dos and Meet have their details at the right of the list instead. The calendar keeps a side of one width for its small month, and what is no single thing out of a list, as the templates and the numbers of Approvals, has the whole room. Drive keeps its list, with names alone, where one click goes on to the next file; its places stand before the list where the document has 900 left. Chat keeps the conversation. The edge between the two draws the app wider or narrower: Drive's list from 220 to 720, Chat from 320 to 800, and the document keeps at least 440. The app gets a `Neighbor` with what was drawn and answers with its width and its limits, so that Drive shows its places as soon as there is room for them, whoever made it. The edge lies on the app's side, as the page of a document takes every press over itself. Where less than 440 would be left for the document, it has the whole room.
- **All tasks** shows the lists side by side, and below each other where there is no room. The check box before a list decides only whether it stands there; its row opens it alone. Which lists are left out and the order of each are kept on the computer. My Tasks holds what is the person's own in every space and project, by the page's rule (`filter::is_in`).
- **A meeting from elsewhere**: `calendar?create=meeting&title=…&conversation=…` and `&invite=…` open a new event. While the calendar is in front of a person, their mirrored Google calendars are asked for at once and every 30 seconds; the server alone does so every five minutes.
- **Markdown and text files** share the [virtual list](ui/src/markdown/pages.rs) in Drive, Chat, Mail and project comparisons. The list asks for the next 64 KiB on approach. A worker reads ranges from Drive, Mail and retained project uploads, with one byte of lookahead, or slices local files. Mail and project attachment responses stay out of the offline cache. The reader retains lightweight byte cursors to reopen earlier ranges. GPUI draws only nearby blocks, like the [web reader](../../docs/ui/drive.md#markdown-previews). The native reader uses local formula and diagram layout, keeps unsupported expressions as text and uses a placeholder for embedded images.
- **Drive's previews**: film and sound play where they stand, up to 512 MB. What the computer cannot decode is given to the system's player, and the preview says so. The words of a PDF come from the library that draws its pages, so they can be selected, found and followed. The client has no way to a printer and opens the PDF in the system's app. AVIF and HEIC are read by the operating system, on macOS and Windows; Linux shows them as files.
- **What is uploaded** takes a small picture with it, made on the computer by `ows_ui::small`: 416 pixels wide, a photo as JPEG, transparency as lossless WebP. The workspace makes none by itself.
- **Importing from other tools** (`apps/drive/src/import.rs`) shows a preview that changes nothing and starts the workspace's own run once the person agrees. The run goes on when the dialog is closed or the client ends, and is found again in the list of earlier ones. Files are read and put into the request off the main thread, so that what is chosen is held once.
- **Out of the client** it goes with the second press of a double click, or with "Open in a new window" in the menu of a list. Once it has saved, its page moves into that window as it is, and the list has the whole room again. A route to it leads to that window from then on, wherever it comes from. From a window of its own, a file opens in another one.
- **Any other place** is opened with `open_apart`, a whole app with `open_app`. While its window is open, a route within it goes there from that window, and in the client from anywhere else.
- **One height for every head**: `parts::HEAD`, 57, is that of the head over a list, a conversation, a document and a panel beside it, so that what stands side by side is one line. It is the height of an editor's name with the menus under it.
- **The bar** of a window is as high as that. A page draws its own with `Page::bar`; without one it holds the title. `apart::marks` are the buttons of the panels, such as the assistant's. `place::browser` opens the place in the browser. The system's own button closes the window.
- **The panels stand beside its page too**, where the kind of window has room for them: `beside::now` is what this window looks at, and so the assistant is asked about this file and not about the client's page.
- **Closing** asks `Page::leave`, which answers once what is written is saved. The size is kept for each kind.
- **A double click** is `apart::Pressed`: the first press opens the thing at once and is remembered with what stood there before; the second, wherever it lands, takes it into a window.

## The homes of Office

`apps/office` has seven apps, Docs, Smart Docs, Sheets, Slides, Smart Tables, Whiteboard and PDF, each the page's `ProductHome.tsx` with one kind of file: the templates, the files of that kind and the way to bring one in. A file itself is the page's editor and opens beside the list as every file does.

- **The templates are the page's.** `build.rs` reads them and the words about them out of `modules/office/client`, so that a template added there is here with the next build. Their pictures, and those of Sites, are not in the package, where they took 2.5 MB: the page's build lists where it put them (`/starter-covers.json`), and `ows_ui::start` fetches the ones that are looked at and keeps them on the computer. Until one is here its place is quiet, and where there is none the kind's own mark stands in it.
- **The parts are shared**: `ui/src/start` has the templates with their gallery, their preview and those of the organization, and the files in cards and lines. Sites uses all of it and Forms its parts.

## Forms

A form is drawn by the client from its making to its answers (`apps/forms`), without a page. `model.rs` is the page's own model, and what a newer server adds to a form is kept as it came, so that saving one here loses nothing. `engine.rs` follows `platform/core/src/forms.ts` rule for rule: which question comes next, what an answer has to be, and what a question scores. Its tests ask the same of it that the page's do (`tests/engine.json`). The server checks every answer again.

- **Making one** (`builder`): questions, sections, pictures, rules, quizzes and the look, changed in place, with undo, and saved while the person goes on. A form that someone else changed meanwhile is not written over.
- **Filling one in** (`fill`): section by section, with what was written kept until it is sent. A link may answer some questions beforehand (`?q.<question>=…`); the dialog that publishes a form makes such links.
- **The answers** (`responses`): counts and charts, one after the other, as a table, and marks for a quiz.
- **What opens in the browser**: a video in a form, and a form of another workspace.

## Projects

`apps/projects` shows a project as the page does: the same sections, views, words, icons and defaults, from the same records. A view that is saved in one of them is the same view in the other, and so are the order on a board, the pinned sections and the fields.

- **The work views** are in `src/work`. `model.rs` and `grid.rs` follow `work-model.ts` and the page's grid rule for rule, with tests of their own: filters, sorts, groups, sums, formulas, ranges, what is copied and what is pasted. A card or a line that is dragged is moved at once and taken back where the server refuses.
- **The progress list** uses the space below its toolbar. The table owns both axes of scrolling and keeps the header and frozen columns visible. `table/reckon.rs` maps column edges and line offsets to the viewport, with extra cells at the edges for scrolling. Resizing a field keeps the title width stable. `model/grouping.rs` partitions row indices by the ordered fields of a view. Each heading has a full path so equal values under different parents collapse independently. Only leaves have task rows and an add action. A view keeps column labels separate from project field definitions. The grouping panel lists active levels first. Opening a level replaces its field in place. Adding a subgroup opens the same field list. Actions for the whole view stay in the footer.
- **Editing a task** in the list and in its details uses the same controls in `work/cells`. A percentage previews while it moves and saves once on release. A checkbox has distinct unset, checked and unchecked values. Copying a field to another type leaves the original values intact. The Schedule cell and task details share the date and time controls. Changing the planned block preserves the deadline and time zone. On wide windows task details can expand to half the width. Task creation and editing search the project's own member list by name or email, with the current assignee first.
- **The days of a project** are Calendar's own. An app crate never depends on another, so `ows_ui::surface` holds what the two say to each other: which project, which day, who takes part and which tasks, and back what the person turned to, made or opened. A workspace without Calendar shows a month of the project's own instead.
- **Tasks in other apps**, the cards in Chat, the widgets of the Workbench and the project button of an editor open the same task and the same project. What is new reaches an open project over the live channel.
- **A dialog that belongs to an app beside** is that app's: a request for approval that is started here opens the form of Approvals, which offers the project's files and its earlier requests as the page does.

The client differs from the page in these places, and nowhere else on purpose:

| In the client | Why |
| --- | --- |
| The scopes of the list, My next steps and Portfolios stand in the column at the left, and there is no way "Back to projects" | Every app that opens things out of a list has [three columns](#windows-of-their-own) |
| A policy that is cited and has no file is read in a dialog over the projects | The page has nothing under it but its bar |
| What a project kept of a PDF or a document, and two revisions of a document, are seen in the browser. Words and pictures are shown and compared here | The page has the viewers of the editors for them |
| A project, a file or a record opens beside the list or in a window of its own, where the page opens a tab | A client has windows, no tabs |
| The project's days have the client's Calendar look, with soft blocks | The same event looks the same in Calendar |
| What was saved, and what went wrong, is said by the client's own message in the corner | All apps say it there |
| The form of a new project asks before it throws away what was written | It holds more than a sentence, and Escape is pressed quickly |
| A task that would wait for itself is refused in the form, not only by the server | The answer comes without a round trip |
| The column of a task's days is 12 wider unless a view says otherwise | The letters of the system are wider, and a day with its hours has to fit |
| What gets another form where it is narrow, as the graph that is a list below 780 and the month that counts below 660, goes by its own width. Some of it goes by the window's on the page | The columns beside it take from the window |
| "Wide" gives a view the whole window, not the whole screen | The window can be made as large as the screen by the system |
| Names in Chinese are sorted by their code points | The client has no collation by language yet |

## Flows

`apps/flows` draws the chart, the step panel and the runs itself, from the same definition as the page.

- **A flow that ends in a choice** whose cases each jump to a last step of their own is shown as numbered paths. `model/ends.rs` follows the page's `terminal-paths.ts` rule for rule, with tests of the same cases: which switch counts, what of a condition is said in its name, which reviewers it asks for and the sample input.
- **A sample is checked before it is shown.** The page evaluates the condition with the workspace's whole expression language. `model/guard.rs` reads the part of it that such conditions are written in: paths, comparisons, `and`, `or`, `not`, `//` and `length`. A condition that needs more stands there as it is, without a sample.
- **Who would decide now** is asked for with one press, through `approvals.request.preview`, and nothing is sent. The answer goes with the step: another selection forgets it.
- **A result somebody looked at** is told to the workspace once (`run/seen.rs`): the output of a run for real that is done, 1.5 seconds in sight, in a window that is in front. It says that the report was opened and nothing of what is in it.

## The frame of a window

The client draws the whole window, with one bar on every system (`ui/src/frame.rs`). Only the buttons that make it smaller, larger or close it stand where the system has them:

| System | The buttons | Who presses them |
| --- | --- | --- |
| macOS | The system's own, at the left of the bar, which leaves them their place | The system |
| Windows | Drawn at the right end of the bar, in its colors | The system, which is told where they stand |
| Linux | Drawn where the desktop is set to have them, left or right, and only those the window manager offers. A desktop that insists on a bar of its own keeps it, and the client draws no buttons | The client |

- **A press on the bar moves the window**, so what can be pressed on it keeps the press from the bar (`.occlude()`). Without that Windows would take the press for itself, and the button would hear nothing. A tour fails on such a button.
- **Closing** is asked first with `frame::on_close`, whichever button it was: a page saves, and a client that is to go on running only puts its window away.
- **A window on Linux is larger than what is seen**, by the shadow around it. `frame::inner` is the client's part, and everything measures that.

The client was looked at on a Windows 11 desktop with every app. On Linux the client's windows use X11 wherever the desktop offers it, also beside Wayland, because no web view can be made on Wayland (decision 0146). One thing is known to be open where there is Wayland alone: the windows in which one chooses a part of the screen, and the bar of a recording, are ordinary windows. The desktop places them and may put a bar of its own over them. On X11 it leaves them alone.

## Pages in the client

`ows-web` shows what is made of web content ([decision 0146](../../docs/decisions/0146-web-views-in-the-desktop-client.md)): `WebPage`, a place of the workspace's own page for the editors, Sites and the company home, and `WebText`, given text such as a complex mail. macOS is in `mac/`, Windows and Linux in `other.rs`. `WebText::print` gives such a text to the system's print dialog, as Contacts does; it stays on the screen until the printing is over.

- **A file opens in the client's window** and can have one of its own ([above](#windows-of-their-own)).
- **The client draws an editor's frame** where it can: the name, which is renamed there, with the menus under it, who is there, comments and Share at the other end, and the toolbar below. In a window of its own the first two lines are the bar of the window. The page draws the document and everything in it. `platform/core/src/editor-chrome.ts` holds what the two say to each other, `platform/client-core/src/editor/outside.tsx` the page's side, `web/src/frame.rs` and `apps/files/src/editor/` the client's ([decision 0142](../../docs/decisions/0142-the-client-draws-the-editors-frame.md)).
  - The page says what there is: names in the person's language, icons, keys, what is on, what is off and why. The client asks for a menu's entries when it is opened and sends back which one was chosen. It knows no command of an editor.
  - What only the page can draw, such as the gallery of shapes, stands in the page under the client's button.
  - A press in the frame leaves the keyboard in the document, so that typing, an input method and the selection go on.
  - It has the page's measures (`interfaces/slack/skin/editor.css`): 57 for the name and the menus, 36 for the tools, every icon in the page's own drawing for its size, which comes with the page and not from the client's icons. A walk (`apps/files/tests/pages/bars.rs`) takes the pictures of all seven editors that are laid beside the page's. A Base has its tools in the page and one button for all menus, and a board opens its menus at the mark of the file.
  - Alt+/ searches the menus and Ctrl+Shift+F (⌘+Shift+F) puts the name and the menus away and leaves the tools, also while the document has the keyboard: the page passes these two on.
  - With a server whose page says nothing of its frame, the page's own rows are shown. So they are on Linux, where the page lies over the client's menus.
  - **Nothing stands twice.** Where the page has a head of its own, as there and in a site, the client draws none. The page says so (`Part::heads`), and the buttons of the window and of the file stand in the client's bar instead (`Page::aside`).
- **The last files keep their pages** ([above](#windows-of-their-own)), and one page more is made ahead, with everything an editor consists of already read, so that the next file only has to fetch its content. On an Apple M-series computer with a workspace of its own, going back to a file takes 40 ms, a file that was not open yet takes 0.7 to 1.1 s, of which 0.3 s is a fixed wait in the editor, and taking a file into its own window 0.2 s. Such a page holds 340 to 450 MB. It is let go when nobody has looked at it for ten minutes.
- **A file opens in stages.** Its name comes at once with an outline of the document in the shape of its kind (`apps/files/src/outline.rs`). The menus and the toolbar are those the last file of the kind had, kept on the computer without anything of that file, and cannot be pressed until the page has said what is on. The page is shown when its document has been drawn (`Part::until`), under the outline, which fades away.
- **The page's files stay on the computer**: on macOS 14 and later in a store for each address (`web/src/mac/kept.rs`), on Windows with the client's own door, [below](#documents-without-a-network). Every file has its version in its name, so a new version of the workspace asks for new files and an old one is never shown. Cookies, databases and everything else a page keeps are cleared when the client starts, and all of it when the person signs out. The server marks what holds a person's content `no-store`, and that is not kept.
- **Editors work without a network** on macOS and Windows ([decision 0150](../../docs/decisions/0150-the-desktop-client-without-a-network.md)): [below](#documents-without-a-network).
- **The editors are fetched ahead** (`web/src/ahead.rs`): 20 seconds after the start, once for each version of the page, a view nobody sees opens the place `#/prepare`, which loads what each editor is made of, and goes.
- **What the client lays over a page is seen.** On macOS the view is beneath the client. On Windows it is a window over it, and leaves out of itself what lies there: a menu, a hint, a toast (`web/src/room.rs`). Under a dialog, which dims everything, a picture of the page takes its place. On Linux the view covers the client and is hidden while something lies over it.
- **The keyboard is where the client has its focus.** On Windows a view takes the keys for itself, so it is given them when the client's focus comes to it and gives them back when that goes. A page that nobody sees, as one made ahead, never has them.
- **Mail** draws the conversation in GPUI, including newsletter columns, colored panels and linked pictures. “Show the layout” opens the cleaned HTML over the conversation only on request. This keeps wheel events in the conversation and leaves remote pictures blocked until the reader separately asks for them. The Mail window can reuse approved pictures for up to six recent messages in the same personal connection, with a 16 MiB budget for encoded pictures and HTML. The source and cleaned HTML must match. Closing the window drops this history.
- **Before the client goes**, `offer::leave` in `ows-ui` asks everything that was registered with `before_leaving`. Closing the window, quitting, taking an update and signing out go through it.
- **Offers.** An app that is there for some people alone, as the company home, names the capability that answers it (`offer::asks`). The shell asks before it lists the app, and starts on it where the answer says so.

## Local Office preview

[Local preview](../../docs/decisions/0156-local-office-preview.md) uses the [desktop publisher](../../docs/decisions/0158-preview-download.md). Opening a local Office file checks the account cache first. On a cache miss the client fetches `converter.json` and `converter.json.sig` at `/v<desktop-version>/` under the build's `OWS_DOWNLOADS` locations. The official build uses the project's GitHub releases. Only the signed inventory determines which `import-*.br` and `viewer-*.pack` files to request. The release client follows HTTPS redirects without a workspace session. No local file name or bytes go to the publisher. The original is read after the components are ready.

Multiple file windows share an installation lock and recheck the cache after waiting. A download failure leaves the window open for manual retry. A local viewer must signal ready within the same 60-second interval allowed for conversion. A missing entry script, viewer error, process failure or timeout releases the failed view and exposes the recovery actions.

Older clients still read `GET /workspace-api/desktop/converter` and the listed assets from the workspace. A workspace without those routes or assets can serve current clients without any preview-specific configuration.

The desktop's `computer` crate checks the release signature, product, preview protocol, SDK pairing, minimum version, architecture, lengths and digests. Client and workspace build numbers may differ. Protocol 1 requires matching viewer and importer versions at or above 1.7.0. A client rejects older releases than the active pair. It tries the importer on a bundled workbook and checks the viewer index before switching. A missing endpoint, incompatible release or interrupted update leaves the current pair usable. A previous valid pair can recover from an unusable current installation. A client with neither pair explains when an update is needed. No fallback sends a document to the server.

Signing in starts no preview downloads. A cold open downloads the native importer and viewer in parallel. A machine shares the importer by executable digest. An account keeps the current and preceding releases, compressed viewer packs, and optional language packs. English and Simplified Chinese are in the common pack. A missing optional language falls back to English offline. Each window keeps the language of its pack. Signing out removes that account's viewer. Components have a separate size and clear action. Clearing them leaves the cache empty until the next local preview.

The child reads the file on standard input and writes a UWIR v1 frame on standard output. Input is limited to 128 MiB, output to 256 MiB and conversion to 60 seconds. Linux limits the address space and Windows uses a job object. macOS monitors resident memory on each cancellation tick. Two dedicated workers process the queue. Closing the window cancels waiting or running work. A content-addressed executable is expanded to a private temporary file, verified and atomically installed once. Each launch checks the installed bytes. A batch shares verified viewer code across live windows. The local preview keeps a digest of the input and uploads only a matching in-memory snapshot after the person chooses to upload. A new loopback listener per window serves compressed assets and the in-memory frame under a random identifier. Its lifetime follows the window. No route proxies requests to the workspace.

### Check a preview release

The package workflow runs `node scripts/desktop-preview.ts helper <folder>` on each native target using the compiler pinned in this directory. It verifies the archive against `preview/SHA256SUMS`. Build the viewer from the repository root with `node node_modules/vite/bin/vite.js build -c vite.local-preview.config.ts`. With the same signing variables as [desktop releases](README.md#releases), run `node scripts/desktop-preview.ts manifest <folder> .data/local-office/viewer`. It checks for all six helpers. For a single test platform, use `test-manifest` and a disposable key pair. Keep the private key outside the served directory.

Set `OWS_RELEASE_KEY` to the matching public key at client build time. Serve the signed release files under `/v<desktop-version>/` and set `OWS_TOUR` to the publisher base URL. Set `OWS_PREVIEW_SAMPLE` to the absolute path of a fixture. Run `cargo test -p ows-computer signed_preview_cold_offline_and_tampered -- --ignored` and `cargo test -p ows-computer signed_publisher_download_works_with_the_workspace_offline -- --ignored` here.

For the macOS window tests, use `OWS_PREVIEW_PUBLISHER` for that publisher URL, `OWS_TOUR` for the test workspace and `OWS_TOUR_COOKIE` for the tour cookie file. Run `cargo test -p ows-desktop --test pages -- local-preview` to exercise a failed download, retry, offline reopen and viewer recovery in WebKit. Run `cargo test -p ows-desktop --test pages -- cached-preview` to open an uploaded workbook online, cut the connection, preview the cached original twice and reconnect in the same window.

## Documents without a network

The page of an editor asks the client's own door, `client/src/gate/`, at a free port of `127.0.0.1` that stays the same as long as it is free. The door gives what is kept and passes on the rest. `web/src/gate.rs` decides for each page whether it comes from there or from the workspace.

| What the page asks for | Answer |
| --- | --- |
| The files the page is made of, and a sheet's blocks of cells | From the store, once they were fetched: their names change with their content |
| The content of a document | By its version (`gate/documents.rs`): the one here, the one here with the changes since, or a new one. More than 1000 changes behind, or ahead of the workspace, it is fetched anew |
| Other reads, such as the file's name and rights | From the workspace, and the last answer where it does not answer |
| Anything that changes something | From the workspace, once. Without one it fails at once, and the page knows |
| The live lines | Passed on (`gate/relay.rs`), and ended as soon as the workspace is gone |
| What waits to be sent | On the page's own line to the client (`gate/unsent.rs`, `modules/office/client/client-store.ts`), written to the disk before the page hears that it is kept |

- **Only the client's own pages are let in.** They bring a cookie with a word of this run, name the exact address, and come from no other origin. The door adds the session itself.
- **The editor entry page** is requested without compression. The door also decodes gzip, deflate and Brotli entries from older caches or proxies before inserting the workspace address. Invalid entries cannot replace a good copy. Scripts, styles and other assets retain the web view's encoding.
- **Cloud files** keep the original bytes and response headers together. The client decodes compressed catalog entries and snapshots before storing the JSON it reads offline. Returning to a failed file after disabling offline editing retries the page with the current setting. Active editors and pending changes stay in place.
- **Office uploads in Drive** use the workspace preview online. Once the workspace allows the client to keep a complete original, the client prepares the signed local preview components in the background. If the workspace is unreachable, a preview worker reads the current account's cached bytes directly into the local importer. The isolated viewer is read-only and offers no upload. Historical versions, ranges, protected files and documents with changes waiting to be sent are excluded. Clearing the original or learning that Drive no longer permits the preview ends it. Reconnecting restores the Drive page. If the entry itself returns 503 while the API is available, open previews share a check of the entry until it recovers.
- **There, slow or gone** (`gate/reach.rs`). A workspace that says nothing for 4 seconds is slow, and what is kept is given at once. One that refuses, or says nothing for 12 seconds more, is gone, and everything that waits is answered. Bytes that move count as there. After the computer slept, every line begins anew.
- **What waits is one page's alone.** Two windows with the same document have a place each. What a window left that is gone goes to the next one, or to a page that nobody sees (`web/src/send.rs`), which opens the document, sends and closes. A document can be closed at once without a network; with one it has 3 seconds to send first.
- **Back again.** The page is told to connect at once, where the editor would wait for up to 80 seconds. A page in which nothing could be edited yet is loaded again. One with an editor never is.
- **Nothing of a protected file** is kept, as in [the store](#calls): the server marks what may be.
- **Away from the door.** A page that never gets to it, or asks nothing of it for 8 seconds after it was opened, is loaded from the workspace, and so are all others until the client starts again.
- **Tested** by `gate/tests.rs` with a workspace that breaks at chosen moments, and in real windows by `apps/files/tests/pages/offline.rs`.

## On the computer

- **One client.** The first one locks a file in its folder and listens on a free port of `127.0.0.1`; the port and a random key stand in a file only its person reads. A later start hands over the link it was opened with and ends, and the first comes to the front.
- **Closing the window** leaves the client running for notices, on macOS by default as applications do there, and on Windows and Linux when the person turns it on. Quitting ends it.
- **Starting with the computer** and **the command line** are off until the person turns them on, at the first run or in Settings › This computer. Both change only what belongs to the person: a login item of their own (a LaunchAgent, the `Run` key, an autostart entry), and one link in a folder the terminal already looks in. A file of that name which the client did not put there is left alone.
- **Less motion.** For whoever asked the system for less of it, the agents' faces, the bars of what loads and the moving emoji stand still, as the page has it. `ows_computer::motion` reads the setting where browsers do: Reduce motion on macOS, Animation effects on Windows, and on Linux the desktop's portal, by GNOME's `enable-animations` and the portal's own `reduced-motion`. GPUI does not ask the system for it. The client asks at its start and when the person comes back to its window. A system that does not answer within seconds leaves it as it was.
- **The command line** is the `ows` of [apps/cli](../cli/README.md), written again in Rust so that the package needs no Node.js ([decision 0140](../../docs/decisions/0140-command-line-in-rust.md)). It signs in for itself, as a program: the person's session is not handed to scripts. Both keep the sign-in in the same file, so whoever has both signs in once.
  - The commands come from the workspace's catalog, as in `apps/cli`. The help and the media types are one text, which `pnpm desktop:command` writes to `command/src/shared.json` and `pnpm check` compares.
  - The tests of `apps/cli` hold it: `OWS_COMMAND=<program>` runs `apps/cli/src/cli.test.ts` and `tests/cli.spec.ts` against it.
  - What runs a server (`install`, `backup`, `upgrade` and their like) is not in it, and it says which package has it.
- **An unexpected end** writes a report on the computer: the version, the system, the thread and the functions that were running, with the person's folder taken out, at most 16,000 characters. It holds nothing the client showed. The client then starts again by itself and shows one page before anything else: that it ended, what may have to be done again, and what was written down. The person goes on, or goes on and sends the report to the workspace or the project after reading all of it. A client that came back and fails before the person went on does not start again, so nothing repeats by itself (`ows_computer::again`, `ows_shell::fell`). On macOS and Linux it comes back from the signals that end a program, too, so also after a failure inside a library; the system alone keeps a record of that, and the page then offers no report. A failure that a part of the client takes, such as a PDF that cannot be read, ends nothing. A web page that ends says so in its own place. `identity.desktop.report` takes it to the server's log and the event `identity.desktop.ended`.

## The sync folder

`ows-sync` keeps folders of Drive that the person chose as ordinary files in one folder of the computer. It is a part of Drive and no app of its own: Drive's side has the place "This computer" (`apps/drive/src/computer`), its lists say of each file whether it is here, its menus keep one here or free its space, and its settings hold what is rarely changed. The sign beside the system's clock (`computer/src/tray`, `app/src/tray.rs`) says the same while no window is open. It is there while something is synced, and on Windows and Linux the client then goes on when its last window is closed, unless the person chose otherwise. The engine compares three states of every entry: what Drive has, what the computer has, and what both last agreed on. The rules are one pure function with a table of all combinations (`decide.rs`).

- **Nothing is lost.** Changed on both sides, a file is kept twice: Drive's version keeps the name, and the computer's becomes a copy beside it whose name says whose it is. The last part of an upload names the version it was made from (`Upload-If-Revision`), and the server refuses it where someone saved another in between. The two versions are listed until the person says which one has the name: theirs, Drive's or both. What a newer version from Drive took the place of is put by for 30 days in the folder's own hidden folder, at most 2 GB of it, since Drive keeps no earlier versions of an uploaded file.
- **A first sync with files on both sides** reads them and moves only what differs: a file of the same name, place and bytes is agreed on without being sent. Before it begins, the person sees how many files are alike, differ, go to Drive, come here and stay as they are.
- **Removals** go to the other side's trash. Syncing stops and asks when more than 200 files are gone, or more than 10 that are over half of all, or when a chosen folder, the synced folder or its disk is not there.
- **Every step can break.** What is about to happen is written down before it happens, and a file takes its place in one move. After a break the engine finds out from the bytes themselves what is left to do. Its tests stop it at each step, over a Drive and a file system in memory, in random orders.
- **Documents without bytes**, such as a sheet or a form, stand in the folder as a small `.owlink` file that opens them in the client. The package registers that type on each system, and a file of another workspace says which one it belongs to. A file the person may only view is read-only, and a protected one is listed and never written.
- **Names a system cannot have** are written in a form that reads back to the same name. What cannot be kept here is listed with its reason. Links are never followed, and temporary files are passed over.
- **Told by both sides.** The system's notices of changed files and the workspace's live channel are hints. A change in Drive is looked at 300 ms after the last one of its kind, a change here once the file has rested for a second, or two from 1 MB on. Both sides are compared whole at the start, after a break and every hour, so a missed hint costs time and no change. Beside a workspace on the same computer (2026-12-27, a busy MacBook), a change in Drive was here after 0.3 to 0.7 s, one made here was in Drive after 1.3 to 2.8 s and on a second computer after 2.0 to 3.5 s; `sync/tests/workspace/days.rs` measures it.
- **On the way** are six files at once, at most three of them of 8 MB and more, so small files do not wait for large ones. A transfer goes on where it stood after a break. Of a file of 8 MB and more that Drive has already, only the blocks that changed are sent: the client keeps the SHA-256 of each block of the last agreed bytes, and names what the server can take from its own copy (`Upload-Reuse`). The whole is still verified by its SHA-256. A server that does not know this gets the whole file.
- **What arrives is compared with Drive's hash** before it gets its name. Drive's versions have none of a file that nobody changed since it was made, so the hash of the whole comes with the bytes (`Repr-Digest`, RFC 9530). Two cases have none: a workspace from before that header, and a file saved before Drive kept hashes. There the connection's encryption and the length are what protects it.
- **What the person decides**: which folders are kept, and which of the folders in them are not (`without`); names that are not synced (`ignore.rs`), which keep new files on their side and remove nothing that is synced already; the fastest upload and download; and a pause for an hour, until the next morning, or until they go on.
- **What moves waits for an answer of now.** The engine asks through `api.fresh()`: an answer the client kept from before never decides that a file is gone or unchanged.

### Files that are fetched when they are opened

A person chooses it for a folder that is kept, or for a folder or file in it: always on this computer, or fetched when it is opened. There is one question, at the first sync, and its answer is chosen beforehand: always here, unless more than 500 MB would come (the measure at which Nextcloud's client asks) and the system has files of its own for this, or the disk has no room for it. Everything else stands in the row's menu. The rules are `sync/src/stand.rs`, and what a program that opens such a file waits for is `sync/src/opening.rs`.

- **A stand-in is a state of its own.** It is never read as an empty file, never sent, never part of a conflict and never put by. New versions, names, places and removals follow Drive without its bytes, and what the person renames, moves or removes goes to Drive as it does for any file.
- **Space is freed only for what Drive has.** Drive is asked for the version at that moment, and the file must be unchanged and open in no program. Whether one has it open the system says: Windows by the sharing it refuses, macOS by its list of who has a path open, Linux by `/proc`, which shows the person's own programs and no others. On macOS and Linux it is asked once more after the file was set aside, and whoever opened it in between gets it back.
- **A small file that stands for one is not the file.** A `.indrive` and the `.owlink` of a document hold nothing, so Drive's file goes to Drive's trash only when its link is found in the system's: by the file's number on macOS and Windows, by looking through the trash on Linux. Taken elsewhere, or removed by a program without the trash, the link comes back and Drive stays as it is. One line says so for all of them and offers to move the files to Drive's trash.
- **No byte that was not compared.** What comes for a program is compared with Drive's hash of its block first. Where it does not come the program hears an error, after three more tries within about five seconds. Whoever opens a large file waits until all of it is here.
- **Windows** has files for this (Cloud Files; `sync/src/placeholder.rs`). The folder is registered for the person, so Explorer shows it at the left with its signs and has "Always keep on this device" and "Free up space". What is chosen there and in the client is one choice. A file has its name, size and time before its bytes are here. While the client does not run Windows says so to whoever opens one. A program that reads waits for the whole file (`Full`). With the other way Windows has, where it goes on with the first bytes (`Progressive`), a program that read some and wrote at once, as `echo >>` does, left zeros in place of what was there, in up to 17 of 40 files (`sync/tests/disk/placeholders.rs`). Whoever writes, shortens or replaces the file is held back until all of it is here (`sync/tests/disk/parts.rs`), and what arrived is compared with Drive's hash once more, so an edit is never taken for Drive's version. The registration ends with the folder and with the client: `--forget-folders`, which the uninstaller calls. As with every such folder, Windows gives a stand-in's bytes only to programs of a person who is signed in at a desktop, so a service or a session over SSH hears "access denied" from it.
- **macOS and Linux** get a small file whose name says it, `Report.pdf.indrive`. The package registers that kind, and opening it fetches the file, which takes its place and opens. A copy of one is told apart by what is in it, also under a name without `.indrive`, and is never sent as a file or as a new version. Windows uses these too on a disk without NTFS. A real stand-in in the Finder, and signs there, need a File Provider extension and a Finder Sync extension, which macOS runs only with an app group from a provisioning profile, and so with the project's signing. What touches the disk is behind the traits `Files` and `Stands`, where one would take its place.
- **Signs in the file manager** of GNOME, Cinnamon and MATE are emblems that GVfs keeps (`sync/src/emblems.rs`): one at each folder that is always here and in step, another at what waits for the person, for at most 200 files. They go with the client, the person's own emblems stay, and where there is no GVfs nothing is shown.

### Nearby computers

A file that Drive has may come from a colleague's computer in the same network ([decision 0151](../../docs/decisions/0151-files-from-nearby-computers.md)). `sync/src/nearby.rs` gives and takes, and [the contract](../../modules/drive/contracts/transfer.ts) says what the two computers tell each other. Only the server is trusted: it says who may read a file, and what its blocks are.

| What could go wrong | What stands against it |
| --- | --- |
| Somebody without the right asks for a file | Only who may download it now gets a ticket. Without a valid one the giver says nothing at all |
| A ticket is overheard, or used again | It is worth nothing without the key both derive, holds for a minute and for one connection |
| Another program pretends to be the giver, or gives wrong bytes | Every frame is sealed with the key, and every block is compared with Drive's SHA-256 before it is kept, the whole file after it |
| A right is withdrawn | There are no new tickets from then on. One that was given ends within a minute, but for the 8 MB at most that were asked for before |
| The file changes while it is given | It is looked at before and after each read. Only what is exactly as both sides last agreed goes out |
| Names or lists get into the network | None are sent: no broadcast, no name and no id. A colleague's computer is named only to who may read the same file |
| A file may not leave its place | A protected file has neither blocks nor tickets, and a program with the person's permission gets none |
| A computer nearby is slow, silent or gone | It has 0.4 seconds to answer, 1.5 to send its first bytes, and must keep 1 MB a second. Otherwise Drive goes on from the same block, and that computer is left alone for ten minutes |
| Many ask at once | Eight are given to at once, 8 MB for each request and within the person's own limit for uploads. Whoever connects has three seconds to show a ticket and takes none of the eight places before: 32 may wait so, four of one address |
| A member names a wrong address, to draw others there or to learn theirs | The server tells two computers of each other only where it sees both at one public address, in one /64 of IPv6, or both in its own networks |
| The computer is reached from outside | It listens only while the person has this on, at a private IPv4 address. A pause, signing out and turning it off close the port |

What remains: the sizes and times of exchanges can be seen in the network, a colleague who may read a file can learn the private address of a computer that has it, and Windows may ask about its firewall once.

## Sharing

One button shares a thing in every app, as on the page since #1816: `ui/src/share.rs` has its two halves and what stands behind the arrow (manage access, copy the link, send it to a conversation or by mail), and Drive has the dialog, which opens over the place one is at (`apps/drive/src/share`).

- **A kind that is no file** says how it is handed on, with `share::delivers`: a form is answered by one address and edited by another.
- **A letter to Mail** waits under a key in Mail's address, for the account and the mailbox it was prepared for. Mail asks who of its readers can open the file before it sends, and nothing is granted before.
- **A link for people without an account** is made here: the workspace is told the hash of what proves it, and the address is shown once.
- **A file that is read for a decision** opens through `ows_ui::review::Reading`, which names the version of each file that was submitted. No app builds that address itself.

## Agents on the person's computer

Codex, Claude Code, Antigravity or one of thirteen more answers as the person's assistant, or does work the assistant hands it. [Decision 0152](../../docs/decisions/0152-agents-on-own-computers.md) says why the run stays on the server; [the contract](../../modules/copilot/contracts/devices.ts) says what passes between the two. Here the program is found, started as in the person's own terminal or held to less where they chose that, and heard.

- **Nothing is looked for before the person asks.** Settings › Model service has one button for it, and looking asks a program only for its version. What is there is listed, and nothing else; where nothing is there the client names what it could work with. Connecting one asks more: whether it is signed in and which models it has. The person may choose a folder and less than their terminal, and it answers one short question. Only then does the workspace hear of it. The client never signs in for the person: it shows the program's own command for that.
- **What was installed while the client runs is found at the next look.** The PATH is asked for each time, as a terminal that is opened now would have it: of the person's shell on macOS and Linux, of the system on Windows. A first start gets 90 seconds, since a system looks through a program that is new to it and some unpack themselves then: on a busy Windows goose took 10 seconds, GitHub Copilot 34 and Cursor 54. One that has not answered by then is said to be slow, and not to be of a version that does not fit. Claude Code before 2.1.41 takes the question whether somebody is signed in for a prompt, so it is not asked and its person is told to update it.
- **The connected program beside Chat** receives the current room or thread through the checked Chat context. The composer shows the room above the field and lets the person remove it. An implicit selection follows navigation. Explicit sources and text-only rules take precedence. When Codex names a configured model outside its catalog, the connection shows that model as the default and leaves the choice to Codex. Only its model identifier is needed from the configuration.
- **`ows-harness` starts a program from a fixed list with fixed arguments** (`kinds.rs`: the name, where makers put it, what starts it, how one signs in), never through a shell and never with a text among them. It speaks `codex app-server`, Claude Code's stream of JSON, or the Agent Client Protocol, which Antigravity and every other one of the list has.
- **There are two ways to run one.** `terminal` is the usual one: the person's environment, settings, sign-ins, MCP servers and skills, no sandbox and no rule of ours. The program gets the workspace's tools for the turn and nothing else is added. Whatever it asks goes to the person. The other way holds it: a small environment without keys, none of the person's own rules that allow something, hooks or MCP servers, and the sandbox below. `Kind::holds` names the three that can be held. The workspace says which way it is with each answer to `seen` and with each turn, by the person's choice and the administrator's rule, and a program is looked at again when that changes. A turn that is to be held never begins before it is known that the program can be: one that still ran as in the terminal is looked at first.
- **What a held program cannot be kept to is not offered** (`Can`). When somebody chooses less than the terminal, and from time to time after that, the crate finds out what holds on this computer. Every newer Codex counts as tried, since its sandbox is tried on this very computer. A version of the others that nobody looked at only reads until an administrator allows it (`Ruling`, `Program::trusted`), and one they stopped is not used. The workspace says both with every answer to `seen`, so they hold within a minute and without an update. One that cannot be held to reading is not used at all.
- **Each change and each command is said by itself**, and the server answers: it asks the person, or says yes where they were asked before ([decision 0152](../../docs/decisions/0152-agents-on-own-computers.md)). No program gets a yes for its session. The question shows all of it: a command of more than 3,500 bytes, or with letters that cannot be seen, is refused without asking, and the program hears why. A change of more than 4,000 characters begins with how many of them are not shown. A change that a program does not describe is refused in the same way. A command that runs in another folder than the program's begins with `cd` and that folder, so a yes for the conversation is one for that place too, as far as the program says where it runs one. A second question about the same step is a question of its own. The question names every place as it is; only the home is `~`, and `…/plan` is the folder the program works in. Nobody's answer is a no, and so is that of a workspace that took the permission back in the meantime.
- **What was written around a request is material** (`Task::material`), as the messages before a mention in Chat. Each program gets it in the person's part and never among its instructions, in a block of its own that says so, and none of it can end that block. The person's words follow in a block that is called the request.
- **A program ends with everything it started**, also with what let go of its parent or stayed when the program fell over. The processes are noted while it runs, each with when it began, so that nobody else's is ended. On Windows a job object holds them.
- **The workspace's tools are at an address on this computer** that has a secret in it. A program is not asked about them here, since the workspace asks itself where its rules say so. A call counts as one of them only by the server's name and the name of a tool of that turn, with nothing else beside them, and never where it is a command, an address or a change of a file. A connection that does not say the secret within five seconds is closed, and one of many that wait makes room for the next.
- **Programs with one protocol still have their own words for things**, and the tests in `acp.rs` hold what each really said. Some name a step before they know what it does, so a bare name waits for the next word. Kimi Code asks for "Bash" and puts the command beside it: a question shows the command, and without one everything the program said. Some call a tool of the workspace through one of their own, or leave the server's name out of the question; then the step it began as says whose it is. goose and Kiro say in their own way that nobody is signed in. Gemini CLI leaves out every MCP server in a folder that it does not trust, without a word, so it is told for each run that its person chose this one.
- **DeepSeek Harness says less than the protocol has room for** (`dsh.rs`): a step is the name of a tool, of no kind, and a question is the number of the step and nothing else. What the step was given goes into the places the others fill, so a question shows the command, or the file and what changes in it. It counts a command that failed as completed and says so in its last line. It has a key instead of a sign-in and misses it only at the first prompt, which is the question before connecting; the person is then told of a key (`Kind::has_key`). A picture would make it refuse the whole message, so a program that says it takes none hears that there was one. Its app brings the command along without putting it on the PATH, so it is looked for in the app too, on macOS and on Windows. On Windows the place is the one its maker's installer uses; the app itself was not installed there. An older program for running a command on many computers is called `dsh` as well, and is told apart by what it answers to `--version`.
- **For a held program a command that leaves the sandbox is asked by itself** (`outside`), for `git push` and the like, where the administrator has everybody asked every time. Codex gets a tool for it and its own way out stays closed; Claude Code and Antigravity say of a call that it leaves. The question says that the command uses the network and the person's sign-ins. Whatever gives a program more, as this, changes to files, or work from the web, the phone and the assistant, is turned on at its computer alone, with the key of the connection.
- **The folder's path and the connection's key stay here.** The path lies in the client's own files, the key in the system's keychain, and neither is written to a log or the store. What a program says goes out without what looks like a key, and without the path of the folder, of the home and of what the folder lies in. Only a question names those, and any other place.
- **The runner** (`ows_harness::runner`) does one turn at a time for each program, the others wait. It says every minute that the computer is there, and when the client ends, that it is not. A computer that sleeps is not heard of, which comes to the same after 150 seconds. A turn that was stopped, or a workspace that was not heard of for 150 seconds, ends the program and what it started.
- **The composer's button** (`apps/copilot/src/computer/answerer.rs`) is there only where a program is the source of the assistant. It names the model, the effort and the speed, only the model where there is less room, and is the icon alone where there is none. When the program cannot answer, the line above says which computer and what to do, and the person may send that one message to the organization's model. Nothing changes the source by itself.
- **The window in Chat** (`apps/copilot/src/at_work.rs`) shows a piece of work under the message that asked for it: the last two steps, the question, Stop, and the way to the conversation. A question about the workspace, as a message it would send, shows the words and what they change, and does not speak of the computer. Chat draws it through `ows_ui::program`, since no app depends on another. While its question is in sight nothing else tells of it (`ows_ui::announce::InPlace`); scrolled away, or with the client behind another program, the notice comes.

As in the terminal, tried on macOS on 2026-12-29 with the person's own accounts: Codex 0.172.0, Claude Code 2.1.337 and Antigravity 1.6.4 each committed, pushed to a repository beside the project, asked GitHub through `gh` without a new sign-in, followed the project's own instructions and called a tool of the workspace. Codex did the same on Windows 11. It notes the folder it worked in as trusted among its settings, as it does in a terminal.

The other twelve were tried the same day on macOS with their makers' own programs and without an account, against a made-up model on the same computer where they take one. Gemini CLI 0.74.1, GitHub Copilot 1.0.129, Qwen Code 0.34.0, Kimi Code 2.11.1, CodeBuddy 2.192.0, Grok 1.0.122, goose 1.64.0 and Kilo Code 7.11.3 each ran a command, called a tool of the workspace and went on with the conversation. OpenCode 1.19.6 did so with one of its own free models. Cursor 2026.12.23, Droid 1.42.0 and Kiro 3.14.0 start, answer and say that somebody has to sign in; what they do after that was not seen.

DeepSeek Harness 0.2.2 was tried the same day on macOS as the thirteenth, with the person's own key and the command inside its app: it committed and pushed to a repository beside the project, asked before the push, asked GitHub through `gh`, called a tool of the workspace, and went on with the conversation in another model and with a picture it could not see. Of 0.4.0, the newest, the start and the refusal without a key were seen, which are the same. 0.1.1 cannot speak the protocol yet; its person is told to update it.

The same was tried on Windows 11 and in a Linux container on 2026-12-29, against a made-up model on the same computer. Done means that the client found the program, that it ran a command, called a tool of the workspace and went on with the conversation:

| | Windows 11 | Linux |
| --- | --- | --- |
| Claude Code 2.1.358, Gemini CLI 0.74.1, GitHub Copilot 1.0.129, OpenCode 1.19.6, Qwen Code 0.34.0, Kimi Code 2.11.1, CodeBuddy 2.192.0, Grok 1.0.122, goose 1.64.0, Kilo Code 7.11.3, DeepSeek Harness 0.4.0-rc.1 | Done | Done |
| Codex | Done with an account, 0.172.0 and 0.177.3 | Done, 0.177.3 |
| Antigravity 1.6.2, Cursor 2026.12.23, Droid 1.42.0 | Say that somebody has to sign in | The same |
| Kiro 3.14.0 | Its maker has none for Windows | Says that somebody has to sign in |

In three runs on Windows OpenCode did not reach the workspace's tools in its second turn and waited a minute for them; in the three after that it did. That computer refused connections to itself now and then while the tests ran (`WSAEADDRINUSE`), which may be the reason and was not proven to be.

What each can be held to, tried on macOS on 2026-12-28:

| | Codex 0.172.0 | Claude Code 2.1.337 | Antigravity 1.6.4 |
| --- | --- | --- | --- |
| Tried with | Its own account | A pretended service of its maker, since it was not signed in | Its own account |
| Reads | Its folder. The home is closed to its commands | Its folder. The home is closed to its commands but for tools and what a build needs | Its folder. Keys and documents in the home are closed to its commands; tools, their caches and Git's settings are not |
| A command after a yes | Writes in its folder alone, no network | The same, macOS only | Writes in its folder and the system's temporary one, no network; macOS only |
| A command after a no | Does not run | Does not run | Does not run |
| Outside the sandbox after a yes | A push and a call of `gh` arrived | The same | The same |
| Does not work inside | `npm` and `pnpm`, and `git` where the folder is only a part of a repository | A command leaves an empty `.claude` in the folder | |

On Windows and Linux the tests with a pretended program pass on real computers. Of the real ones Codex 0.172.0 was tried there:

- **Windows 11 26H2.** Its ordinary sandbox closes no folder to reading and refuses every command. The other one, with accounts of its own, leaves what it closes written in the permissions of the person's home, where it would hold for their own use of Codex as well. The client starts it with Microsoft's sandbox, `windows.sandbox="mxc"`, for its own runs alone: no administrator, no account and no changed permission. Writing is held to the folder and nothing is reached over the network. For a project in the home the profile names what may be read, so the rest of the home and every other drive are closed. A project on another drive leaves that drive readable, because Git does not start where the folders above it are closed; the home is closed there too. Where Windows has no such sandbox, Codex is not offered.
- **Linux.** Inside a folder that is closed, one that may only be read stays closed as well. So nothing is closed there: the profile names what may be read, which is the system, Codex itself, the tools and the folder. It needs user namespaces. The sandbox was tried in a container, without a sign-in and so without an answer of the model.

Claude Code and Antigravity change files there after a yes and run no commands, since their sandbox was tried on macOS alone.

`ows-pretended-agent` speaks the three protocols as badly as a test asks for. `harness/tests` and the walks `apps/copilot/tests/tour/computers.rs` and `app/tests/at_work.rs` use it or a computer of their own making; `harness/tests/real.rs` and `OWS_TOUR_REAL=codex,antigravity` ask the real ones, which costs the person's own allowance.

## Talking to the agent, and sounds

A person holds a key or the star in the client's bar, says what they want, and lets go: their agent has it. The rules are the page's `createVoiceHoldController`, written again without a window and a clock (`ui/src/voice/hold.rs`) and held to the page's own tests.

- **The key is heard in the client's windows alone.** No other program's keys are read, and the system is asked for nothing. On macOS the client looks at its own events before they reach a window (`sound/src/keys.rs`): it tells the right Option key from the left one, and hears the key while an editor has the focus. On Windows the side is asked of the system. On Linux either key of a pair counts. On these two an editor keeps its keys, and the settings say so.
- **Every way out drops what was said, except letting go**: Escape, another window in front, a client that is hidden. Only the system's question for the microphone may take the focus.
- **The capsule** (`apps/copilot/src/summon.rs`) shows the words as they are understood and names what is open, which goes to the agent with them. The words are tidied, sent, or left in the field for the person, as they chose.
- **A page inside the client leaves this to it**, as it leaves ringing and urgent notices: the client tells the page before it starts that it stands in the client (`inDesktop` of `platform/client-core/src/desktop.ts`).
- **Where the workspace has no speech model**, answers are read by the computer's own voice (`sound/src/voice.rs`), and dictation goes to the browser.
- **The sounds are made, not kept.** The three packs are the scores of the page's `sound.ts`, put together in Rust (`ui/src/voice/cues`). The organization chooses the pack; whether it sounds is the person's choice on this computer.

## Mail

- **A mailbox** is added and signed in to again in Mail itself: Gmail, Microsoft 365, IMAP with the services the page knows and those the organization recommends, and shared or delegated ones. Where a service has a sign-in of its own, the browser opens for it, and the client waits up to ten minutes for the mailbox.
- **Starting on Mail (DAT-13)** overlaps restoring the last workspace with creating its window. The worker checks the session and resolves the start page. Only the chosen, available app can use its prepared page. The inbox may restore the first versioned page of a readable personal connection within the current workspace, organization and user. Shared mailboxes, merged lists and pages with Drive cards still need fresh checks. If the result is ready, the first draw includes the list. A slow check leaves the opening screen responsive. Live updates and the connection timeout share one initial delta read.
- **An address with `part`, `offset` and `quote`** leads to the paragraph of a mail and marks it. The workspace is asked first, and a mail that may not be read shows only the reason.
- **Reading a newsletter (DAT-13)** parses the cleaned HTML once. The reader keeps ordinary paragraphs and data tables, or uses bounded rows and columns for presentation tables, simple flex rows, backgrounds and padded links. Flexible cells wrap in a narrow pane. The same text, picture and link elements handle citations, inline files and hover destinations. Offscreen panels keep their exact layout but skip hit testing and painting, except when locating a cited passage. Reply and forward actions copy the message when invoked. Unsupported positioning, direction, background images, row spans or excessive nesting fall back to the readable body with the original layout available on request. The composer retains its own stricter check.
- **What the composer cannot edit** in a draft, a table or a layout, is a block that is kept and sent as it came.
- **A whole old mailbox** is copied by the workspace's import worker. The client shows the counts of every folder and asks how it stands every 1.5 seconds while something is pending. The password goes into one call and is kept nowhere.

## Calls and meetings

`ows-calls` is the page's side of a call (`modules/meet/client/call`), rule by rule, against the same media server and the same signaling. `ows-engine` gives it devices, encoders and connections. The call goes on while the person works in other apps.

- **The library** is Google's WebRTC, prebuilt by LiveKit and used through its crate `libwebrtc` ([decision 0139](../../docs/decisions/0139-native-desktop-client.md)). `scripts/desktop-webrtc.ts` fetches it and compares its checksum. It adds 6 to 9 MB to a package.
- **The speaker** follows the system only while the person chooses the system default. If a chosen speaker disappears, the client pauses local playback until it returns or the person picks another one. On a Mac the library would switch to the default on unplug. For a named speaker the library therefore mixes silently and the client plays decoded tracks through one Core Audio stream bound to that device's persistent identifier. A format change restarts active playback. Muting the microphone leaves reception alone.
- **What the program leaves out of it**: FFmpeg, whose license the project does not take, and OpenH264, whose patent fees are paid only for the build its maker hands out. The program defines the functions the library calls them by, so the linker takes neither, and a test looks through the program for both.
- **H.264 where the system has it**, as on a Mac. Nothing on the way converts a picture, so everyone sends a format that each receiving device of the call can show. The server says which those are, and says it again when someone comes or goes.
- **Sharing** goes through the system's own picker on macOS 14 and in a Wayland session, which hands over what the person chose there and nothing else.
- **A blur or a picture behind the person** is put there by `ows-backdrop`, before the library takes the camera's pictures. It runs the page's own network, a file of 250 KB, without a runtime for it; its test compares three pictures with what MediaPipe answers. Where the person is not known, a dark ground is sent and never the room. On a slow computer the pictures become fewer and smaller, and the person is told.
- **The check of the network** before a call gathers the library's own ways out for 1800 ms with the servers the workspace names, opens no device and calls nobody. It says how the media service, the direct way and the relay stand, by the page's rules.
- **A presented file** is the page's own stage at `#/meet/present/<call>`, between the client's bars, so nobody needs access of their own to it. The client leads it by the address (`presenter`, `own`, `dark`, `turn`, `slide`, `play`, `at`) and hears there when the person goes by themselves. During a slideshow it can fill the screen.
- **The call floats** in its small window when the person goes to another app of the client or shares their screen, as chosen in Meet's settings and kept on the computer.
- **Without the feature `webrtc`** the client builds without the library. It follows a call then, without sound and pictures.

## Pictures and recordings

`ows_ui::capture` says what a computer can show and record, and `ows-capture` does it. Chat makes screenshots, recordings of the screen and video messages with it, and the annotator in `ows_ui::annotator` draws on a picture. A walk is given a computer that is made up, so that no test sees a screen, a camera or a microphone.

- **A picture of the screen** is taken first and chosen from afterwards: a window over each display shows it as it was, and the person draws a part, clicks a window or takes all of it. macOS leaves the client's own windows out where that is wished. Elsewhere the window is put away first. A Wayland session shows its screen to no program, so its own window asks (`org.freedesktop.portal.Screenshot`).
- **The annotator** keeps the marks as data over the picture. What is drawn on the screen and what is written into the file come from the same drawing, the file in the picture's own points. Nothing is left of what a mosaic covers.
- **A recording** takes its pictures from the engine of calls, which knows every camera and screen, and its sound from the system's library. The system's encoders write it: AVFoundation on macOS, Media Foundation on Windows, in H.264 and AAC, at the page's rates and at most 1920 × 1080. On Windows the client turns the colors itself (`film/nv12.rs`), because the step the system has for it also counts the pictures of a second anew. It goes to a file as it is made, in a folder of its own that is gone with it, so that its length costs no memory.
- **On Linux it is VP9 with Opus, in MP4.** No encoder for H.264 or AAC can be counted on there, and none may be shipped. VP9 and Opus are in the WebRTC library the client brings anyway, and Chrome, Edge and Firefox play them. The small writer and reader of MP4 files are in `capture/src/mp4`.
- **A film plays where it stands**, by the system's own decoders. What they cannot read opens as any other file.
- **One recording at a time**, and none during a call, which has its own that tells everybody. A small window stays on top while the screen is recorded, and the recording leaves it out where the system can.
- **The sound of the computer** can be recorded on macOS from 14.6 on, on Windows, and on Linux where `parec` is there. macOS wants a reason in the package (`NSAudioCaptureUsageDescription`). Without one the client does not offer it.

## Packages and updates

`scripts/desktop-package.ts` makes a package on the system it is for.

| System | Package | Installs | Replaces itself |
| --- | --- | --- | --- |
| macOS | Disk image, signed and notarized | By dragging | Yes: the new bundle is checked, put beside the old one and takes its name |
| Windows | NSIS installer, signed | For the signed-in user, without administrator rights | Yes: the installer runs silently and starts the client |
| Linux | Debian package | Through the package manager | No: Settings leads to the page's download |
| Linux | Archive | By unpacking; the client registers the scheme and its icon at its start | Yes: the folder is replaced |

A package holds the client, `ows` and the licenses of what both are made of, and no runtime. It should stay near 30 MB. That is a goal, and `scripts/desktop-package.ts` prints the size of each package it makes. With every app and with calls it is 34.4 MB for macOS on Apple silicon, measured on 2026-12-28. On 2026-12-24 it was 32.6 MB for Windows, and for Linux 35.0 MB as a Debian package and 48.9 MB as an archive, which is compressed less so that every system can unpack it.

What keeps it small:

- The client is built for size, and what draws, reads pictures or carries a call for speed (`[profile.release]`).
- What carries an answer, a dialog or a choice is written once, and does not know the type it carries (`ows_ui::work::Found`). Written for each type, the same functions made up a third of the program.
- The program names nothing to others, and holds no names of functions. `scripts/desktop-package.ts` keeps them beside each package as `open-workspace-<version>-<system>-<arch>.names.gz`. A report of an unexpected end says in which file and how far from its beginning each call was, and `node scripts/desktop-names.ts <report> <names>` puts the names there.

A release has a description, `desktop.json`, with each package's name, size and SHA-256, and an Ed25519 signature over its bytes. The server gives both out at `GET /workspace-api/desktop/release` and the packages at `/workspace-api/desktop/packages/<name>`: from `WORKSPACE_DESKTOP_PACKAGES`, or as a redirect to the project's release.

The client asks the workspace it is connected to twenty seconds after its start and every four hours. It takes a description that

1. is signed with the key the client was built with,
2. names the client's product, and
3. has a newer version than its own.

It then fetches the package, compares its size and hash, and waits for the person to restart. A workspace, or whoever stands between, can hold an update back and cannot make one or lead the client back to an old version. A build without a key takes no updates, and says so. The signatures of macOS and Windows are for the package a person fetches by hand; the client itself goes by the description's. The folder of an archive is replaced as a whole, so one that holds a person's own files too is left alone, and the client says why.

TLS stays with `ring`: `aws-lc-rs` offers a post-quantum key exchange and needs CMake and NASM on every computer that builds the client.

## Colors and texts

`build.rs` reads the token files of the installed packs and writes one table of colors per palette and mode. The client knows the packs' roles, not their values.

**The client's own colors lie over the packs'**, in `ui/tokens/<palette>.{shared,light,dark}.tokens.json`, as many files as a palette needs. `clear` is the first palette: its frame is pale, what is open is white on the rail and a pale blue in a list, and in dark its grounds are neutral and rise towards the content. `slate`, `emerald` and `plum` replace the ramp of the primary color, so that a green frame has green buttons. Two roles are the client's own, `side-selected` and `on-side-selected`: what is open in a list on the left, which is the rail's `chrome-selected` where a palette says nothing else. A field on the frame or in such a list (`Paint::field`) is white on a pale ground and a lighter shade of a deep one. A test holds every pair of text and ground at 4.5:1.

**The organization's look and words** lie over both. Its color takes the place of the palette's main one by the page's rule, which `ui/build.rs` writes for each role, and `palette.rs` tests that every pair can be read over the whole range of colors the server allows. Its wording (`wording.rs`) is a layer over the packed texts, matched by the English source and kept on disk, for the client's own language alone: 6,900 of 9,200 texts have the page's words and can be renamed so far, and a whole language could come the same way. The client asks for both again when a person returns after 15 minutes, since only administrators hear of a change live. Corners and typeface stay the client's.

The components of `gpui-component` get these colors by role in `look.rs`; nothing else names a color. Texts are `texts/en.json` and `texts/zh-CN.json`, with the same ids; a test refuses an id that one of them lacks, or whose arguments differ. The first of the system's languages that has texts is used, and English where none has.

**The other 17 languages come from the workspace** ([decision 0155](../../docs/decisions/0155-the-desktop-clients-languages.md)). `ui/src/tongue.rs` asks for `/desktop-texts/<language>.json` when the client starts and when the person chooses another language in the settings, keeps it, and asks again only for what changed. `scripts/desktop-texts.ts` makes these files with the page: it takes the page's translation where both say the same in English and in Chinese, and what the client alone says from `texts/<language>.json` in this folder. Thousands of texts a crate takes straight from the page's catalogs when it is built: its `page.json` names them, and `ows_page::taken` and the script both read it. The names of a flow's steps are a file of their own, which `tongue::also` asks for once Flows is opened. Each text goes with the English it was made for, and one whose English is another here is shown in English. The first window has its texts in all languages in `app/texts/`, for it comes before any workspace.

**Dates, times, numbers and lists** are written by the patterns in `ui/formats.json`, which `scripts/desktop-formats.ts` takes from `Intl` for the 19 languages, together with the examples that `ui/src/formats.rs` is tested by. `Clock` writes with those of the person's format region, `money` and `percent` too. A field in which a date is chosen can name the months in English alone, so elsewhere it shows numbers.

**Arabic and Persian** begin at the right, as the page does for them. GPUI 0.3 has no direction of layout, so nothing in the client says "left" and "right" where it means the beginning and the end of a line: `ui/src/sides.rs` has `ps`, `me`, `starts_at`, `justify_to_end` and the rest by the language that is spoken, `parts::row` turns by itself, symbols that point along the line are exchanged, and the components take the same direction from `LayoutDirection`. What stands on a scale or is laid by a drawing, as the timeline, the table, the board and the map of a project, the chart of a flow and the desk of the Workbench, keeps the arrangement of a language from the left, and so does the body of a letter. A line that scrolls across begins at the left too, for GPUI scrolls from there, except where it is drawn by `sides::across`, as the templates of a first page: that one is shown from its end.

GPUI breaks a text into lines where its letters stand, from left to right, so that a text from the right has its end in the first line. `ui/src/flow.rs` breaks such a text in the order it is read and has each line laid out by itself. A break takes the place of the space that was there, so a link, a mark and a selection keep their places. It is behind `Sides::says`, `cut::cut_in`, `prose::Prose` and the messages of Chat. What the components draw themselves is left: the answers of an agent, which are Markdown, still have their lines in the framework's order.

Windows begins a line at the left whatever its letters are, and Linux leaves out a number that begins one (cosmic-text 0.19; its main branch has the repair). So `says` and `cut_in` draw each line between two marks that say from where it is read, and a date, a time or a text of the client's own that begins with a number has the sign for it before it (`flow::led`). A `flow::Rich`, as a message in Chat, has none: links and the selection count its letters. There a number at the beginning is still lost on Linux.

**The measures are the Slack pack's** ([docs/ui/](../../docs/ui/README.md)), since the arrangement is fixed: a bar of 40, a rail of 70 whose apps begin 68 apart, a list of 260, heads of 49 on one line, rows of 28, controls of 36 and 28, radii of 4, 6, 8 and 12, text of 14 on 20. They stand once, in `parts.rs` (controls, heads, rows) and `pieces.rs` (tabs, segments, tiles, cards, groups of lines). Pages made of cards lie on the grey ground, lists and conversations on white. One color is the client's own: `soft_line`, the outline of a button, is quieter than that of a field, which has to reach 3:1.

**The medium weight is `ows_ui::MEDIUM`**, and never `FontWeight::MEDIUM`. The system font of macOS says 530 for that face, and the rules for a missing weight look for 400 before anything over 500: who asks for 500 there gets the weight of the text.

**What the page has taken away the client does not carry.** Some addresses of the page serve old bookmarks alone, with nothing that leads there, such as the research notebooks. This client has no old bookmarks: it opens such an address in the browser.

The window opens where it stood last on this computer, as large as it was and maximized if it was, while the display it stood on is there. Light or dark follows the system until the person chooses. The choice is the computer's, and a document inside the client has it too, whatever the account says for the page. The language is the one the person chose in the workspace, then their organization's, and the computer's where neither did. Where the workspace cannot give its texts, the client speaks English, and the settings say so. Times follow the account's time zone and format.

## Acceptance

| Scenario | Given and expected |
| --- | --- |
| DAT-01 | A person connects from a request of the desktop. The desktop's calls are the person's own: an act that is refused to an app acting for them is taken from it |
| DAT-02 | A code works once, within five minutes, and only with the secret it was bound to. A code that is used, late, altered or made for the other way gets the same refusal and starts nothing |
| DAT-03 | A hand-over neither lengthens a session nor stands in for a second step. An administrator's sign-out and `identity.desktopAccess` end the desktop's session at its next call |
| DAT-04 | From the page, at a domain or an IP address with a port, "Open in the desktop app" opens the same place after one click. Before the click nothing is sent to the address the link names |
| DAT-05 | The client builds, starts and shows its first window on macOS, Windows and Linux, in English and in Chinese, in a light and a dark palette |
| DAT-09 | The client calls the capabilities of its list with types made from the description, says a refusal in the person's language, and shows a change made elsewhere without being asked to |
| DAT-10 | With the workspace out of reach, the client opens with what it last read and says that it is not connected; when it is back, what is shown is read again. Signing out leaves nothing on the computer but the sync folder and what the client knows about it, so that no unsent work is lost |
| DAT-11 | The person goes from a notice, a search result and a link to its place and back, by mouse and by keyboard, in English and in Chinese, in light and in dark, and finds the look and language they chose at the next start |
| DAT-12 | Two people write to each other in Chat, one in the client and one on the page: messages, threads, reactions, files, edits and unread counts agree on both sides, and what was typed without a connection is sent when it is back |
| DAT-13 | A person reads, writes, answers and files mail, with drafts, attachments and an undone sending. A mail made of a complex layout runs no script and fetches no picture before they allow it |
| DAT-14 | A person makes, moves and answers an event, in their own time zone and in another, sees when others are free, and finds people in the address book. To-dos of the calendar and of the list are the same |
| DAT-15 | A person finds, uploads, moves, shares and brings back files in Drive. A document, a sheet, a slide, a base and a board open in the client, and what was typed right before closing is in the workspace |
| DAT-16 | Sites and the company home open in the client. The page inside reaches neither the client nor another address, and a link out of it opens the browser |
| DAT-17 | A person chooses folders of Drive and finds them as ordinary files; nothing else is fetched. What is added, changed, moved or renamed on either side is so on the other, and a moved file keeps its id, its history and its sharing. A transfer that broke off goes on where it ended |
| DAT-18 | When a file changes on both sides, both versions stay: Drive's under its name, the computer's as a copy whose name says so in the person's language, and the person is told. An upload does not finish when Drive has a version this computer has not seen |
| DAT-19 | Nothing is deleted silently. A removal goes to the other side's trash; many at once, or a synced folder that is not there, are asked about first. After a crash at any step, a lost right or signing out, every byte that was written still exists |
| DAT-20 | The Workspace Agent answers in the client and shows what it does, and what needs a yes waits for the person's |
| DAT-21 | A person answers an approval, follows a project, and draws, tries and publishes a flow, by the rules of the page |
| DAT-22 | An administrator is offered Admin in the account menu and among all apps, and it opens in the browser. Who is none is not offered it. A person changes their own ways of signing in, second step and sessions in the client |
| DAT-23 | A person calls from the client someone on the page: voice, cameras and a shared screen go both ways, with the layers the page uses |
| DAT-24 | A lost connection comes back without a new call. Changing the microphone, the camera or the loudspeaker does not end it, and leaving frees all three |
| DAT-25 | A person makes, joins and hosts a meeting: the waiting room, hands, captions, recording and the notes, as on the page |
| DAT-26 | On each system a person installs the package, starts it, opens it from the page's link, uses `ows` in a terminal, and takes a newer version. A package or a description that was altered, or is older, is refused, and the client that runs goes on |
| DAT-27 | A workspace without the internet gives out the client and its updates from a folder of the server |
| DAT-28 | After an unexpected end the client comes back by itself, with a page that says so and shows the report. Nothing leaves the computer before the person sends it, and it names neither their folder nor what they were reading |
| DAT-29 | Where an administrator allows it, a person connects a program of this computer: nothing is looked for before they press, a program that is not signed in says how to, and after one answered question it is among their agents. The workspace learns the folder's name and never its path. Where it is not allowed nothing is offered |
| DAT-30 | The program answers in the client, with the model, effort and speed chosen at the composer. Its steps are shown, a change or a command waits for a yes, and after a no nothing has run. With the computer away the composer says so and sends nothing elsewhere by itself |
| DAT-31 | A program works as in the person's own terminal, with their settings, sign-ins, MCP servers and skills, and what it asks there is asked in the conversation. Where the person or the administrator chose less it is held to that, and one that cannot be held is not offered |
| DAT-32 | In Chat a person hands a program work with a mention. They see its steps, answer its questions and stop it under their message, and nobody else sees any of it. The answer waits as their draft, drawn as the message it will be. While their assistant prepares a reply itself, dots beside its face open the same window |
| DAT-33 | Removing a connection, here or elsewhere, and signing out end its work and leave no key on the computer |
| DAT-34 | A person who installed the client from their workspace's page, or whose organization set the address, sees that address and presses one button. Nothing is sent before. They can enter another |
| DAT-35 | A person finds their workspace from an address pasted with words and marks around it, sees how it was read, and goes on with one press where it leads to another address |
| DAT-36 | A person is signed in to two workspaces, goes from one to the other and back without signing in, and signing out of one leaves the other as it was |
| DAT-37 | A person without an address has a workspace with a sample company on their own computer after one press. A broken transfer goes on, an altered archive is refused, and nobody else reaches it |
| DAT-38 | Deleting that workspace takes its program and, when they say so, its content, and nothing of another workspace or of the sync folder |
| DAT-39 | The first window has every text in all 19 languages and opens in the computer's. A person who chooses Japanese after signing in reads the client in Japanese, with its dates and numbers, also at the next start without a network. Where the texts cannot be had, everything stays as it is and one press tries again |
| DAT-40 | In Arabic the list stands at the right, a line begins there, and an edge is dragged and a day of the calendar pressed where they are drawn |

The scenarios of the other packages are written here when their package starts.

## Open

- The project's own signing: a Developer ID and a notary key for macOS, a certificate or a signing service for Windows, and the release key. Until the owner sets them, releases carry no desktop packages ([README](README.md#releases)).
- A notice to the person when a computer was connected, and a list of their own computers on the account page. Until then an administrator lists and ends sessions in Admin › Security › Session control.
- Where the archives of [the workspace on this computer](#a-workspace-on-this-computer) are fetched from in places that reach GitHub slowly. `OWS_DOWNLOADS` takes several addresses, and the project has named one.
- What Windows and Linux need to draw video without converting each picture on the processor. DT2 measures it.
- Antigravity, Cursor, Droid and Kiro were seen on Windows and Linux only up to the sign-in, and Codex has not answered on Linux with an account. What Claude Code and Antigravity can be held to there has not been tried, so held they change files and run no commands.
- A client on Windows does not find a program that is installed in WSL.
- Holding a key to talk on Windows and Linux: the code for both is there and has not run. A window without room for the assistant's panel, as one of a conversation or a letter, has neither the star nor the capsule.
