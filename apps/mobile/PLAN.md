# Phone and tablet clients: plan

The packages and their order are in the [roadmap](../../docs/roadmap.md#the-phone-and-tablet-clients). This page holds the steps of the package that is being built.

## MB1, the foundation

1. **The decision and the design.** Decision 0159, [design/mobile.md](../../docs/design/mobile.md), the packages and their scenarios.
2. **Drawings.** The shell, a conversation and a sheet, each on a phone and on a tablet, with the keyboard open and closed. They settle the bar, the columns, the sheets from below and the field of a cell for every other app. The other apps are drawn in their own packages.
3. **The projects.** One for each system with the first page in English and Chinese, the packs' colors in light and dark, a test that takes its picture on a phone and a tablet, and a workflow that builds both. MAT-01.

## MB2, the trials

Each ends with what was measured, the device, the versions and the date, written here.

1. **The shared core.** `ows-client` called from Swift and Kotlin: signing in, a list, the live channel, and the same after the system stopped the app. The size it adds, the time to start, and the two keychains. MAT-02. If one of these does not hold, each client writes its own from the server's description.
2. **The editor.** A sheet and a document in a web view with the client's toolbar, cell field and formula field. It settles what is added to `editor-chrome.ts`. MAT-03.
3. **Calls.** `ows-calls` with a WebRTC library on both systems, against the same with `libmediasoupclient`. Needs real phones. MAT-04.

## Beside them, in Univer

UH1 and UH2 of [the design](../../docs/design/mobile.md#writing) come first, because MB8 needs them.
