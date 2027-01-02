# Phone and tablet clients: design

The design of both clients is one document, [design/mobile.md](../../docs/design/mobile.md). What belongs to the code of one system or of the shared core is written here as it is built.

## Folders

| Folder | Language | Holds |
| --- | --- | --- |
| `core/` | Rust, with Swift and Kotlin made from it by UniFFI, if MB2 confirms it | The session, calls, the live channel, the store, moving files, documents without a network, media calls |
| `ios/` | Swift, SwiftUI | The app for iPhone and iPad, and its extensions |
| `android/` | Kotlin, Jetpack Compose | The app for phones, tablets and foldables |
