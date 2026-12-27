# 0150 The desktop client without a network

Date: 2026-12-27. Status: accepted.

## Context

[Decision 0139](0139-native-desktop-client.md) calls what the client keeps on the computer a cache, and each app decided for itself what to keep. Most apps kept nothing, so that a client without a network showed errors where it had shown content a minute before. People expect of a program on their computer that what they opened is still there, that what they wrote goes out later (CHT-BP-011), and that it does not fill their disk.

## Decision

**One store for every app.** The client keeps the answer to every capability that only reads, at the one place every call goes through. The server's description says which ones only read. A short list names the exceptions, each with its reason. The alternative, a store that each app fills, was what we had: every new app and every new read had to remember it.

**SQLite, and answers as they came.** The answers lie in one SQLite file as the server sent them, by account and by what was asked. Tables with the workspace's own records would be a second model of every module in the client, to be moved with each release of any server the client meets. The sync folder has a database of its own, since it works on single files among many.

**The server says what may be kept.** The content and the cover of a file are kept only if the answer carries `X-Content-May-Keep`. A protected place's content never has it ([decision 0044](0044-protected-files-in-approved-browsers.md)). The client could only guess from other answers, which may be older.

**What was not sent is something else than a cache.** It has a table of its own, survives clearing, and is named before a person signs out.

**Editors reach the workspace through the client.** An editor is the workspace's page in a web view ([decision 0139](0139-native-desktop-client.md)), and a page asks an address. So the client answers at one of its own, on `127.0.0.1`: it gives what it kept where there is no network, passes everything else on, and keeps what a person changed until it was sent. The page's own storage was tried first and is not used in the client. A browser empties it when it wants to, a protected file could end up in it, and changes would wait in two places and go out twice. A scheme of the client's own (`WKURLSchemeHandler`) carries no WebSocket, which live editing needs, and a service worker does not run in such a view. A trial with all seven kinds of documents came before this decision.

**A document opens by its version.** The client asks which version the workspace has. With the same one it takes the content from the computer. With a newer one it fetches the changes in between and adds them, and where there are too many of them, or the workspace has an older version than the computer, the whole document anew. What the page shows is always what the workspace would have given.

**Documents without a network can be turned off** in the settings of the computer, for one that others use too. It is on at first, for everything a person opens and may keep. Turned off, the documents go at once, and what was not sent yet still goes out.

**Where the client's address does not work, the page comes from the workspace**, as before: when a program on the computer keeps the web view from it, when a page shows frames of other origins, and on Windows and Linux until it was tried there.

**Room is limited by itself.** The limits are those of browsers, a tenth of the disk and at most 10 GB, with room left for everything else, and nothing stays that was not looked at for 60 days. The person sees the size and clears it in the settings. There is no setting for the limit.

## Consequences

An app that is added reads without a network from its first day. An answer that is old is on the screen until the workspace answers, and every view that got one reads again then. What a person may no longer see stays on the computer until the client hears of it: at the next list of files, the next time it is asked for, or after 60 days. Anyone who can read the person's own files on that computer can read the store, as they can a browser's.

A document that was opened on this computer can be opened, read and edited without a network, and so can an uploaded file that was opened. One that was not says that the workspace cannot be reached, and opens by itself once it can. Opening a document takes as long as before: the client saves what is fetched, not the time in which an editor starts.

Every program that runs as the same person can reach the client's address, and gets nothing there: a request needs a word that is another one in every run, the exact address, and no other origin. The session stays with the client, and the page never gets it.

How it is built is in the [client's design](../../apps/desktop/DESIGN.md), and its walks without a network in [the apps](../../apps/desktop/app/tests/offline.rs) and in [a file](../../apps/desktop/apps/files/tests/pages/offline.rs).
