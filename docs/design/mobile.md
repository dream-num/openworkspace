# The phone and tablet clients

Status: planned. The choices and their reasons are in [decision 0159](../decisions/0159-native-phone-and-tablet-clients.md), what is built in [apps/mobile](../../apps/mobile/README.md). Answers MOD-01, MOD-02, RTC-055 and RTC-056 for iOS, iPadOS and Android.

## 1. Parts

```text
 iOS and iPadOS (SwiftUI)            Android (Jetpack Compose)
 pages, navigation, system           pages, navigation, system
            |                                   |
            +------- core, without interface ---+
            |  session, calls to the server, live channel, store,
            |  uploads and downloads, documents without a network, media calls
            |
            +-- web view: a document's content, a site, a complex mail
            |
      the workspace's published protocols
```

| Folder | Holds | Never holds |
| --- | --- | --- |
| `apps/mobile/core` | What both clients share without an interface | Words, colors, pages |
| `apps/mobile/ios` | The app for iPhone and iPad, and its extensions | A call to the server of its own |
| `apps/mobile/android` | The app for phones, tablets and foldables | The same |

Every app of the workspace is a folder of its own in both clients, with the same name as its module. An app opens another by a route, the same address the page has after `#/`. A notice, a link, a search result and a widget all lead through it.

The least systems are iOS 17 and Android 10. They are checked again before the first release.

## 2. Arrangement

| | Phone | Tablet, and an open foldable |
| --- | --- | --- |
| Going between apps | A bar at the bottom: Chat, Mail, Files, Calendar, Workbench. The person orders it; the other apps are in Workbench | A narrow rail at the start with every app |
| What is open | One page at a time, pushed from the end | Three columns in landscape: categories, list, content. Two in portrait |
| The tools of an editor | One row over the keyboard, more in a sheet from below | One row under the name, more in a panel at the end |
| Pointer and keys | A keyboard works | Shortcuts, a pointer, context menus, dragging between columns and apps, two windows |

- Below 600 points or dp of width the phone's arrangement is used, above it the tablet's. The width of the window decides, not the kind of device.
- Going back is the system's gesture and keeps what was typed and how far the list was scrolled.
- On a tablet a list stays beside what it opened. Nothing that fits in a panel covers the window.
- Right-to-left languages mirror the arrangement and never a document's own direction.
- Colors, in light and dark, come from the packs' tokens, as on the page and the desktop. Text follows the system's size up to the largest step for reading.
- The texts are the page's messages, in its 19 languages.

Each page is drawn once for a phone and once for a tablet before it is built, and both systems build from the same drawing.

## 3. Signing in

1. The person scans a code, opens an invitation or enters the address. The client asks `GET /workspace-api/desktop` what is there.
2. The system's sign-in browser opens the workspace's page. The person signs in by whatever their organization asks for and answers "Connect this phone".
3. The page returns a one-time code to the client. The client exchanges it with its PKCE secret for a session of its own.
4. The keychain keeps the session, each workspace's under its address. Face, finger or the device's code can be asked for at each opening.

The rules of the desktop's hand-over hold: a code works once, for five minutes, and a hand-over neither lengthens a session nor stands in for a second step. The contract gains the systems `ios` and `android`, a return address that the client claims, and a setting that turns phones off apart from computers. A lost phone is signed out from the person's list of sessions or by an administrator.

Adding a passkey, changing a password and adding a second step open the page, because they ask for a fresh sign-in there.

## 4. Without a network

What was opened is there again, and says from when it is. A message, a mail, a to-do, an answer to an event and an edit to a document that was written without a connection wait on the device and are sent once it is back. Each shows that it waits and can be taken back. What needs the server, such as an approval or a payment, is not queued: it says that it needs a connection.

Signing out removes everything from the device, after a warning where something was not sent. Protected files ([decision 0044](../decisions/0044-protected-files-in-approved-browsers.md)) are never kept. Until the workspace has a rule for approved phones, the client says where such a file can be opened.

## 5. Editors

### Who draws what

| Editor | Univer draws | The client draws |
| --- | --- | --- |
| Sheets | The grid, the selection, charts, pictures | The field for a cell and its formula, functions, the sheets' tabs, formats, borders, sort, filter, conditional formats, validation, pivot tables, charts' settings, search, rows and columns |
| Docs, Smart Docs | The text, the caret, the selection | The row over the keyboard, headings, fonts, colors, lists, tables, pictures, links, formulas, references, the outline, headers and footers, search |
| Slides | The page, shapes, pictures | The strip of pages, the field for text, shapes, order, themes, notes, motion, presenting |
| Smart tables | Tables, boards, timelines and the other views | A record as a form, fields, filters, groups, sorting, views, dashboards |
| Whiteboards | The board, lines, mind maps | Tools, styles, shapes, notes, pictures, ink |
| PDF | The pages, marks, text | Pages, marking tools, signatures, forms, printing |

All of them have a name, sharing, who is there, comments, versions, printing, export, undo and redo, and a word on why a file can only be read.

On a phone a smart table opens as a list of cards, a record as a page, and a field is changed in a sheet from below. The grid is one of its views.

### How they speak

The page tells the client the head, the tools, their states and the menus, in the words of [`editor-chrome.ts`](../../platform/core/src/editor-chrome.ts). An editor's new command so appears without a new client. MB2 settles what is added:

| Message | Why a phone needs it |
| --- | --- |
| The form factor is fixed to mobile | A tablet is wide, and the page would choose its desktop form |
| What is selected, with its kind, place on the screen and value | The field and the menu of the selection are native |
| A cell's edit: begin, text, references that were touched, finish, give up | A formula is written in a native field while cells are touched in the document |
| How much of the view the keyboard and the panels cover | The selection stays in sight |
| Panels by their content: a list, steps, colors, fields | Charts, styles and filters are native sheets |
| Saved, and everything is saved | The client may close the view or let the system stop it |

Only the workspace's own page in the client's own view is heard, and it gets nothing but this list.

### Writing

- **In a native field**: cells, formulas, text in a shape, notes on a board, fields of a record. The document changes when the text is finished. A finished text is one step to undo.
- **On the page**: documents and PDFs. Univer's own input takes the keyboard. Composing with an input method, autocorrection, dictation, the loupe, the handles and the system's menu have to work there as in the system's own text.

The workspace takes what Univer releases. What the clients need from it, in this order:

| Step | Content |
| --- | --- |
| UH1 | Input: a touch elsewhere ends composing, a held Backspace goes on deleting, autocorrection and capitals, the mark under what is composed, a long press that lets the keyboard go |
| UH2 | Univer's mobile panels can be left out while its commands, selection, states and cell editing stay open to the page |
| UH3 | The mobile interfaces that are [missing](clients.md#1-form-factors-in-the-page): notes, slicers and pivot charts, references and structured fields, versions, comments in smart tables, ink and formulas on a board |
| UH4 | Zoom, scrolling that runs on, opening large files, memory, coming back after the system stopped the view |
| UH5 | Wide screens, a pointer, a pencil, a keyboard |

Each step is shown on the page on a phone first and kept by a test there.

## 6. Apps

| Package | Apps |
| --- | --- |
| MB3 | Signing in, several workspaces, search, notifications, settings, the person's own security |
| MB4 | Chat, Mail, Contacts, Groups |
| MB5 | Calendar, To-dos, Workbench |
| MB6 | Drive, the homes of the seven kinds of documents, previews, pictures, Sites, Knowledge |
| MB7 | Approvals, Projects, Flows, Forms, Copilot, the Workspace Agent |
| MB8 | The editors |
| MB9 | Calls and Meet |

What a person can do on the page they can do here. The page's own list of functions is the measure, app by app.

### Approvals

The bar at the bottom of the app has **Request**, **Approvals** and, for who may read them, **Analytics**.

- **The list** has Awaiting me, Decided, Copied and Sent by me, a search and two filters: the template and the status. A row says what it is, who asks, the one or two fields that decide it, such as an amount or dates, and how long it waits.
- **A request** is one page. At the top are its title, who asked and when, and its status. Then the fields as they were filled in, with amounts and dates first, files that open in place, and linked requests. Then the route as a line from top to bottom: each step with who decides, what they said and when, the one it waits for marked, those to come in grey. Comments follow.
- **Deciding** is at the bottom and always in reach: **Decline** and **Approve**, with Return, Add a reviewer, Comment and Remind under More. Approve asks for an optional note in a sheet from below, Decline and Return for a reason. The step that was shown is sent along, so that an older page cannot decide a newer step; the page is then read again and says why.
- **On a tablet** the list stays at the start, the request is in the middle, and the route stands at the end.
- **Requesting** shows the templates by category with the person's own first. The form has one field under another, keeps a draft by itself and shows before sending who will decide.
- A notice has Approve and Open. Approve from a notice asks for the device's lock first. Declining opens the request, since it needs a reason.

### A meeting afterward

One page for each meeting, reached from Meet, Calendar, Chat and the notice that the notes are ready.

- **At the top** are the title, the time, who was there and the recording. It plays while the rest is read and can go on in a small player.
- **Summary** holds the points, the decisions and the open questions. Each point has the time it comes from and plays from there.
- **Next steps** holds what to do, with an owner and a date. What the model guessed is marked until the person confirms it. One press sends the confirmed ones to To-dos.
- **Transcript** follows the sound, by speaker, with a search. A touch on a sentence plays it. An unknown speaker is named from there.
- **On a tablet** the recording and the transcript stand at the end, beside the summary.
- What is still being made says which step it is at. A part that failed says so and can be tried again; the others stay.
- Editing opens the minutes as the Smart Doc they are. Sharing offers the minutes alone, or with transcript and recording.

Both pages are drawn and looked at before they are built, like every other.

## 7. The system

| | iOS and iPadOS | Android |
| --- | --- | --- |
| Notices | APNs, with answers on the notice | FCM, and the phone makers' services where it is missing |
| An incoming call | PushKit and CallKit. In mainland China a time-sensitive notification | The system's call screen |
| A call in the background | Sound goes on, picture in picture, a Live Activity | A foreground service, picture in picture |
| Sharing the screen | A broadcast extension | Media projection |
| Sharing into the workspace | A share extension | A share target |
| Files elsewhere | A file provider | A documents provider |
| On the home screen | Widgets, shortcuts, Spotlight | Widgets, shortcuts |
| Links | Universal links | App links |

`notifications.device.register` takes the person's session beside an app's grant.

## 8. What the clients leave out

| On a computer | On a phone |
| --- | --- |
| The sync folder | The system's files app, and files kept for the time without a network |
| Agent programs that run on the computer | They are given work, followed, answered and stopped from the phone |
| The `ows` command line, a workspace on one's own computer | Not offered |
| Updates from the workspace | The app stores |
| Admin | The browser |

## 9. Keeping the two together

- The types of every call are made from the server's description, as the desktop's are.
- A page's pictures are taken by tests on a phone and a tablet, in light and dark, in English, Chinese and Arabic, and compared with the last ones.
- One walk for each app runs on both systems against a workspace that runs, and the other side of it on the page: what one writes, the other reads.
- One set of documents, of each kind, is opened, edited and closed on the page on a phone, on iOS and on Android.
- Input methods, calls, notices and memory are checked on devices. A simulator proves none of them.

## Acceptance

| Scenario | Given and expected |
| --- | --- |
| MAT-01 | Both clients build, start and show their first page on a phone and a tablet, in English and Chinese, in light and dark |
| MAT-02 | With the shared core a client signs in, reads a list, hears a change made elsewhere, and does so again after the system stopped it. Its size and its time to start are written down for both systems |
| MAT-03 | On a phone and a tablet a sheet's cell and a formula with touched cells are written in a native field, and a document on the page, with a Chinese input method. What was typed right before closing is in the workspace |
| MAT-04 | Nine people are in a call with a shared screen on a real iPhone and a real Android phone, which change from Wi-Fi to mobile data without leaving it |
| MAT-05 | A person signs in by a code, an invitation and an address, with a second step, in two workspaces, and signing out of one leaves the other as it was. An act that is refused to an app is taken from the client |
| MAT-06 | A mention reaches a phone whose app is closed and opens its place. A phone that was signed out gets nothing |
| MAT-07 | Without a network the client opens with what was read, and what was written is sent once when the network is back |
| MAT-08 | The window of a tablet is made narrow and wide again, and a foldable is opened, while something is being written. Nothing is lost |
| MAT-09 | Two people write to each other in Chat and by mail, one in the client and one on the page. Messages, threads, reactions, files and unread counts agree |
| MAT-10 | An event is made across time zones, moved once out of a series and answered. To-dos agree with the page |
| MAT-11 | A file is scanned, uploaded through a broken connection, moved, shared and brought back. What the person may not do is refused as on the page |
| MAT-12 | A person decides a request, draws and publishes a flow, fills in a form, and confirms what their agent proposes. An older page of a request decides nothing |
| MAT-13 | Each of the seven kinds of documents is opened, edited by two people and closed, and is edited without a network and sent later |
| MAT-14 | A locked phone rings and is answered, in mainland China as well, and the person's other devices stop ringing |
| MAT-15 | A meeting's page plays a point from its time, sends a confirmed next step to To-dos, and says what is still being made |
| MAT-16 | A picture, a file and a link are shared from another app into a conversation and into Drive |
| MAT-17 | On an iPad and an Android tablet every app is walked through by touch, and by keyboard and pointer |
| MAT-18 | Both stores accept the app, and a client that is too old for its server, or too new, says so |

## Open

- Whether the shared core holds on phones (MB2).
- The names of the apps, their ids and the accounts they are published with.
- How a phone is approved for protected files.
- Publishing in mainland China: the registration of the app and the stores to use.
