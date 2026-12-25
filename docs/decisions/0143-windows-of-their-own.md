# 0143 Files, conversations and apps open in windows of their own

Date: 2026-12-25. Status: accepted.

## Context

The desktop client kept every open file in an app "Open files", as tabs in its one window ([decision 0139](0139-native-desktop-client.md)). A tab hides the conversation or the to-do a person came from, two files cannot stand side by side, and the strip repeated what the system's own window list does. The owner asked for windows: a file in one, and a conversation, a mail or an app in one by a double click, as Microsoft Teams and Lark do it.

| Way | For | Against |
| --- | --- | --- |
| Tabs in the client's window | One window. A sleeping tab costs little memory | One thing in sight at a time, and a second list of what is open |
| Tabs in a second window for files | The client stays free | Still one file in sight, and a strip to look after |
| A window for each | The system's own ways to arrange, find and close them | Each file keeps its page awake |

## Decision

- **A file always has a window.** Whoever asks for a file that is open brings its window to the front. There is no app for open files and no strip.
- **A conversation, a mail and an app have one when the person asks**, by a double click in the list, from the head or from the app's menu on the rail. They open in the client's window otherwise. A button in the window's bar takes them back.
- **The first click of a double click still opens the thing in the client**, without waiting for a second. With the second, the client shows again what it showed before.
- **A window has one bar.** What a page has in its head, the name, the menus and the buttons, stands in the bar beside the system's buttons.
- **The client's window leads.** What a window cannot show itself opens there. Closing it leaves the others open, and signing out closes all.
- **A window saves before it closes**, as a tab did.

## Consequences

- A page with an editor holds 360 to 570 MB on macOS, as in the browser, for as long as its window is open. Before, four tabs at most were awake.
- Two windows of one app each read for themselves. What one changes reaches the other over the live channel.
- A call keeps the small window it had.
- How this is used in an app is in [AGENTS.md](../../apps/desktop/AGENTS.md), how it is built in [DESIGN.md](../../apps/desktop/DESIGN.md#windows-of-their-own). Evidence: `apps/desktop/apps/files/tests/pages.rs`, and the tours of Chat, Mail and the whole client.
