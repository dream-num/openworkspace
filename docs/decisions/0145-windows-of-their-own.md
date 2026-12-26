# 0145 Files, conversations and apps can have windows of their own

Date: 2026-12-25. Status: accepted.

## Context

The desktop client kept every open file in an app "Open files", as tabs in its one window ([decision 0139](0139-native-desktop-client.md)). A tab hides the conversation or the to-do a person came from, two files cannot stand side by side, and the strip repeated what the system's own window list does. Microsoft Teams and Lark open a window by a double click. A first version here gave every file a window at once: whoever reads one file after another then has windows to put away. In a second version the file covered the app it was opened from, and each next file took a way back to the list first.

| Way | For | Against |
| --- | --- | --- |
| Tabs in the client's window | One window. A sleeping tab costs little memory | One thing in sight at a time, and a second list of what is open |
| A window for each file, always | The system's own ways to arrange, find and close them | A window to close after every look at a file |
| In the client's window, in the place of the app | The file has the whole window | The list is gone, and each next file takes a way back first |
| In the client's window beside the list, and in one of its own when asked | Reading goes on in one place, the next file is one click away, and two things stand side by side when that is wanted | The list takes 260 of the width. Two places in which a file can be, with a way between them |

## Decision

- **A file, a conversation, a mail and an app open in the client's window.** There is no app for open files and no strip. A file stands at the right of what it was opened from: of Drive's list, or of the conversation it was sent in. Elsewhere Drive's list stands beside it. Its head closes it.
- **They get a window of their own when the person asks**: by a double click where a click opens them, or from the menu of the line or of the app on the rail. Their head has no button for it. The window is closed as every window is, and has no button of its own that does it: one that brought the place back into the client looked like the button for the whole screen.
- **In Drive a click opens**, where the page's click chooses and a double click opens. Files are chosen by the box before their names, or by a click with the main modifier or Shift.
- **What has a window is not opened twice.** Whoever asks for it brings that window to the front.
- **The first click of a double click opens the thing in the client**, without waiting for a second. With the second it moves into its window, and the room it had goes back to the list. What stood there before does not come back.
- **Nothing stands twice.** What a page has in its head, the name, the menus and the buttons, stands in the bar of its window beside the system's buttons. In the client's window it is the one head over the document.
- **The client's window leads.** What a window cannot show itself opens there. Closing it leaves the others open, and signing out closes all.
- **A file is saved before it is left**, whether its window closes or the client goes to another place.

## Consequences

- A page with an editor holds 360 to 570 MB on macOS, as in the browser, for as long as its window is open. In the client's window the pages of the last two to four files stay as they are, by the memory of the computer, so that going back to one shows it at once.
- Two windows of one app each read for themselves. What one changes reaches the other over the live channel.
- A call keeps the small window it had.
- **What is opened out of a list stands beside it in every app** (added on 2026-12-27): categories, list and content, as in Chat. A form, a site, a project, a flow, a request, a group, a mail and a contact open so, each within limits that keep the content readable, and a double click takes it out. An app without a list of things, such as the calendar or the settings of an agent, has no third column.
- How this is used in an app is in [AGENTS.md](../../apps/desktop/AGENTS.md), how it is built in [DESIGN.md](../../apps/desktop/DESIGN.md#windows-of-their-own). Evidence: `apps/desktop/apps/files/tests/pages.rs`, and the tours of Chat, Mail and the whole client.
