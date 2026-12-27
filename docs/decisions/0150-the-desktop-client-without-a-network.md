# 0150 The desktop client without a network

Date: 2026-12-27. Status: accepted.

## Context

[Decision 0139](0139-native-desktop-client.md) calls what the client keeps on the computer a cache, and each app decided for itself what to keep. Most apps kept nothing, so that a client without a network showed errors where it had shown content a minute before. People expect of a program on their computer that what they opened is still there, that what they wrote goes out later (CHT-BP-011), and that it does not fill their disk.

## Decision

**One store for every app.** The client keeps the answer to every capability that only reads, at the one place every call goes through. The server's description says which ones only read. A short list names the exceptions, each with its reason. The alternative, a store that each app fills, was what we had: every new app and every new read had to remember it.

**SQLite, and answers as they came.** The answers lie in one SQLite file as the server sent them, by account and by what was asked. Tables with the workspace's own records would be a second model of every module in the client, to be moved with each release of any server the client meets. The sync folder has a database of its own, since it works on single files among many.

**The server says what may be kept.** The content and the cover of a file are kept only if the answer carries `X-Content-May-Keep`. A protected place's content never has it ([decision 0044](0044-protected-files-in-approved-browsers.md)). The client could only guess from other answers, which may be older.

**What was not sent is something else than a cache.** It has a table of its own, survives clearing, and is named before a person signs out.

**Room is limited by itself.** The limits are those of browsers, a tenth of the disk and at most 10 GB, with room left for everything else, and nothing stays that was not looked at for 60 days. The person sees the size and clears it in the settings. There is no setting for the limit.

## Consequences

An app that is added reads without a network from its first day. An answer that is old is on the screen until the workspace answers, and every view that got one reads again then. What a person may no longer see stays on the computer until the client hears of it: at the next list of files, the next time it is asked for, or after 60 days. Anyone who can read the person's own files on that computer can read the store, as they can a browser's.

How it is built is in the [client's design](../../apps/desktop/DESIGN.md), and its walk without a network in [offline.rs](../../apps/desktop/app/tests/offline.rs).
