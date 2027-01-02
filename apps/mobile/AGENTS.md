# Working in `apps/mobile/`

This applies together with the [repository guide](../../AGENTS.md). [README.md](README.md) says what the clients are, [the design](../../docs/design/mobile.md) how they work.

- **Both systems in one package.** A function is done when iOS and Android have it, on a phone and on a tablet. Where one has to wait, the package says so.
- **Swift only in `ios/`, Kotlin only in `android/`.** What neither needs to draw goes into `core/`. Nothing here is built by `pnpm verify`.
- **The client calls what every client calls.** A capability it lacks is added to its module, for every client.
- **It is the person's own session and never an app's grant.**
- **The system's own controls first**: lists, sheets, menus, date pickers, the way back, selecting text. A control is drawn by hand where the system has none.
- **Colors by role** from the packs' tokens. Nothing names a color.
- **Sizes of text come from the system's setting.** A page is looked at in the largest step.
- **What is touched is at least 44 points or 48 dp** in each direction, has a name for the screen reader, and is reached by a keyboard.
- **Beginning and end, not left and right.**
- **Texts are messages** with the ids and the wording of the page, in English and Chinese, and the page's other languages.
- **Every read shows waiting, nothing, failure with "Try again", and the content.** What was kept is shown first.
- **Nothing blocks the main thread.**
- **A web view opens only the workspace's own address** and hears only the page's own window. It never gets the client's functions.
- **What is wrong in Univer is repaired there**, with a test. A detour here names the issue and the release that ends it.
- **A token, a code or the content of a message is never written to a log or a report.**
- **Versions are pinned.** A dependency needs a reason and a license [the rule](../../docs/decisions/0019-licenses.md) allows.
- **References from other products stay out of the repository.** Measures taken from them are written down with their source.
