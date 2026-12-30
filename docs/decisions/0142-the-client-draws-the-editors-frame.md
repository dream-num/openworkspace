# 0142 The desktop client draws the editors' frame

Date: 2026-12-25. Status: accepted.

## Context

[Decision 0146](0146-web-views-in-the-desktop-client.md) shows the Univer editors in a web view. Their name, menus and toolbar came with the page. In the client they stood under its own bar as a second program with other buttons, menus and focus, and an editor was slow to appear: with the view's files in memory alone, each start fetched 363 files, 22 MB, again.

Univer draws the document. The workspace's page has always drawn the frame around it, from lists of commands (`platform/client-core/src/ui/menu.ts`, `modules/office/client/*.menus.ts`).

Four questions had to be answered: who draws the frame, how the client learns what is in it, where the files of an editor lie, and where Office files are converted.

### The frame

| Way | For | Against |
| --- | --- | --- |
| The page draws it, in the client's colors | Nothing to build | Menus end at the view's edge, and the bar, menus and dialogs keep looking like two programs |
| The client has the lists of commands itself | No talk between the two | Every command twice, in two languages and two programming languages, and a client that is older than its server shows the wrong ones |
| The page says what is in the frame, the client draws it | One list. An editor in the client is as new as the server | A protocol of a version |

### The files

The sample workspace's sheet "Inventory" in WebKit on one Apple computer, from asking for it until it can be written in:

| Way | On the same computer | With 30 ms and 50 Mbit/s |
| --- | --- | --- |
| In memory, as before | 4.6 to 4.9 s | 8.6 s |
| Kept on the computer by version | 1.2 to 1.6 s | 2.2 s |
| Another file of a kind that is loaded already | 0.16 to 0.28 s | 0.3 s |

Files built into the package would open no faster than kept ones. They would add 10 to 14 MB to a package of about 30, fit the page of one version of the server alone, and macOS has no public way to put them in front of an `https` address.

### Converting

Univer's converters for Office files and PDF are add-ons for Node. The client has no Node ([decision 0139](0139-native-desktop-client.md)). With them it would grow by 33 MB, compressed, and hold programs whose license the project may not pass on ([decision 0007](0007-development-license.md)). They would save little: converting 240,000 cells takes 0.7 s of the 6 to 11 s an export took through the server, and the rest is the server's way around it.

## Decision

- **The page describes an editor's frame, and the client draws it.** The words are in `platform/core/src/editor-chrome.ts`, with a version. A client that speaks another version, or none, gets the page's own frame.
- **The page gives the drawing of every icon**, also of those that no message names, such as the star and the search of the menus. The frame looks the same on both sides because it is the same drawing in the same measures.
- **Only the page's own window is heard**, on both sides, and the client passes nothing on but the commands of this list. A frame inside the page cannot give one.
- **The page's files are kept on the computer by address and version**, and fetched ahead when the client is idle. What a page stores besides them is cleared at each start. Signing out clears everything.
- **Converting stays on the server.**

## Consequences

- An editor's new command appears in the client without a new client, as long as it is of a kind the protocol has. A new kind of control needs both.
- On Linux the page lies over what the client draws, so the page's own frame stays there. On Windows it lies over it too, and leaves out the part where the client has something open, so the client draws the frame there as on macOS.
- On macOS 13 a store of its own for each address does not exist. The files stay in memory there, as before.
- Evidence: `tests/editor-outside.spec.ts` for the page, `apps/desktop/apps/files/tests/pages.rs` for the client.
