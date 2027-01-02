# 0159 Native clients for phones and tablets, in this repository, signed in as the person

Date: 2027-01-02. Status: proposed. Changes [decision 0013](0013-clients.md), items 3 and 5, for where the iOS and Android clients live and how they sign in, and [decision 0015](0015-calls-meetings-and-minutes.md), item 4, for the calls' engine, if the trial in MB2 confirms it.

## Context

The workspace has a page with a phone form and a [native desktop client](0139-native-desktop-client.md). A phone needs more than a page can give: notices and calls that arrive while it is locked, work that goes on without a network, files and text shared from other apps, the camera and the scanner (MOD-01, RTC-055, RTC-056).

Decision 0013 planned the iOS and Android apps in repositories of their own, signed in with an app's grant. The desktop client has since shown two things:

- One change often touches the server, the page and the client. In one repository one pull request holds them together and the same checks see all of it.
- More than 200 places in the server refuse a program what only a person does, such as answering an approval, hosting a meeting or reading captions. A person on their own phone is not a program acting for them.

Univer draws every document and has no native SDK. Its mobile interface runs in a web view. Trials in the iOS Simulator and the Android emulator on 2027-01-01 edited documents and PDFs there with the system's keyboards, a Chinese input method, the loupe and the selection menu.

## Decision

1. **`apps/mobile` is one part of this repository**: `ios/` in Swift with SwiftUI, `android/` in Kotlin with Jetpack Compose, and `core/` for what both share. It is a third place, beside `engines/` and `apps/desktop`, where code is not TypeScript, because the two systems' own interface kits are in these languages. Each has its own build and its own workflow, so that `pnpm verify` needs neither Xcode nor the Android SDK.
2. **One design, two clients.** Pages, steps, names and what an act does are the same on iOS and Android. Controls, motion, the way back and the system's dialogs are those of each system. A package is done when both have it.
3. **Phones and tablets are both first-class.** A phone shows one page at a time. A tablet shows categories, list and content side by side. The arrangement follows the width of the window, so a folded phone that opens and a tablet beside another app change with it.
4. **The interface is native. A web view shows only what is made of web content**: the document inside an editor, Sites, and mail whose layout ordinary text cannot carry. An editor's menus, toolbar, input field, panels and dialogs are native.
5. **Phones and tablets use Univer's mobile interface.** The page says what an editor can do and how it stands, and the client draws it, as [decision 0142](0142-the-client-draws-the-editors-frame.md) does for the desktop. The messages are extended for what a phone needs, in `platform/core/src/editor-chrome.ts`, for every client.
6. **Text is written where the person looks.** A cell, a formula, the text of a shape and a field of a record are written in a native field and put into the document when they are finished. Documents and PDFs are written on the page itself, through Univer's own input.
7. **What is wrong in Univer is repaired in Univer.** A fix for input, touch or a missing mobile feature goes to its repository with a test, and the page on a phone gets it with the same release. The client works around nothing silently.
8. **The client is signed in with a session of the person, as the desktop is.** Signing in happens in the system's browser. A one-time code, bound to a secret of the client with PKCE, hands the session over, and the system's keychain keeps it. An organization can turn this off for phones apart from computers.
9. **Published protocols only.** No capability exists for these clients alone. What they need and the server lacks is added for every client.
10. **Calls, the store on the device and the connection are shared if they can be.** The desktop has both without an interface, in Rust: `ows-client` and `ows-calls`. MB2 tries them on phones through UniFFI, for their size, for what happens when the system stops the app and returns, and for the keychains. Where they do not hold, each client writes its own from the published description, and calls use `libmediasoupclient` as decision 0015 planned.
11. **Administration stays on the page**, as in decision 0139, item 13. The client opens it in the browser.

### Alternatives

- **The page in a shell.** The least work, and it gives neither the system's own lists, fields and gestures nor a start without a network. App stores refuse apps that are only a page.
- **One interface for both systems** (Flutter, React Native, Compose Multiplatform). It saves one of two interfaces. Long lists, text fields with input methods, calls, widgets and extensions need native code on both systems anyway, and a third runtime would lie between the person and the web view that holds the document.
- **Two repositories.** Each change of a contract would be three pull requests, and the two clients would drift apart.
- **An app's grant with an exception for phones.** Any program could register itself under that name, as decision 0139 says.
- **The client draws the document itself.** It would be a second Univer.

## Consequences

- Decision 0013's form factors, links, compatibility rules and its sign-in for other apps stay. Apps by others still use OAuth and the embedded editor (K1, K5).
- RTC-055 speaks of repositories of their own. Its rules on the protocol hold here unchanged.
- Opening a document costs the memory of a web view. One is kept at a time; it saves before it goes and comes back where it was.
- A Univer fix reaches the clients with a release the workspace takes ([decision 0005](0005-public-releases-only.md)).
- A feature for which Univer has no mobile interface is shown as unavailable with the reason, until it has.
- App stores decide when an update reaches people, so a client meets servers that are newer and older. The client says which side is older, and both follow decision 0013, item 4.
- The design is in [design/mobile.md](../design/mobile.md), the packages MB1 to MB12 in the [roadmap](../roadmap.md#the-phone-and-tablet-clients), and how far they are in [apps/mobile](../../apps/mobile/README.md).
