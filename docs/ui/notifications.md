# Notifications

What the bell, its panel and the Notifications page do and what they follow. Built with K3 ([modules/notifications](../../modules/notifications/README.md)); checked by `tests/notifications.spec.ts`.

## What it follows

| Part | Follows | State |
| --- | --- | --- |
| The bell in the header | The round icon buttons of Google's header, where the launcher and the account picture stand: 40px across, a 24px glyph, the hover and pressed tints of the launcher ([home.md](home.md)) | Built on the launcher's measured values. Google Workspace's own products have no bell in this header to measure: Drive, Docs and Calendar tell by mail and by the browser, and Chat counts on its launcher tile |
| The panel under the bell | The notification panels Google does have, in the Admin console and in the Cloud console: a title row with an action, entries with a mark, two lines of text and a time, a link to everything | The Admin console's Alerts panel was read on 2026-11-23 in the Plus test organization: 448px wide, white, radius 4px, a shadow, a title with a text button at the right, and when empty an illustration over a line of 22px/28px ([admin.md](admin.md#measured-on-2026-11-23)). The measures below are the workspace's menu and list values |
| Desktop notifications | Gmail › Settings › General › Desktop notifications: the browser asks once, and a switch turns them on and off | Follows its behavior: off until the person allows it, blocked said with the reason |
| Settings per app | The notification settings each Google product keeps for itself (Drive's Settings › Notifications, Chat's, Calendar's), brought into one table | Chat's and Gmail's were read on 2026-11-23 in the Plus test organization. Chat: Settings › Notifications in its 800×600 dialog, cards 527px wide with rows 54px apart, a label, an explanation and a 39×24 switch ([chat.md](chat.md)). Gmail: Settings › General › Desktop notifications, one row of the older form with radios ([mail.md](mail.md)). Drive's and Calendar's were not read |
| Phones | Google Account › Security › Your devices: each device with what it is, when it was last used, and a way to remove it | Not measured on 2026-11-24. The page required reauthentication. |

## Measures

Taken from the workspace's tokens, which hold Google's measured values for the header and menus (`interfaces/google/tokens`).

| What | Value |
| --- | --- |
| Bell button | 40 × 40, round, glyph 24, color on-surface-variant; hover and open as the launcher |
| Unread count | 16 high, at least 16 wide, radius 8, 11/16 medium, on the error color, at the button's upper right; "99+" beyond 99 |
| Panel | 420 wide, at most the window less 16. Radius 16 in Google and 12 in Slack. Popup elevation, at most 560 high with a scrolling list |
| Title row | 56 high, title 18/24, a text button "Mark all as read", a 40px settings button |
| Entry | At least 72 high with a 40px mark and a 12px gap. Google uses 14 × 18 padding. Slack uses 10 × 16 padding and a 1px divider. A personal agent's entry shows its owner's chosen Open Bot Avatar. Other entries show the sender's picture or initial, or the app's mark. |
| Entry text | Title 14/20, medium in Google and bold in Slack while unread. Text 13/18, app and time 12/16 with the priority label vertically centered alongside. An 8px dot in the primary color marks unread items. |
| Entry actions | Two 36px round buttons at the entry's right, shown on hover and on focus, always on a phone. A 20px open envelope marks the entry read, a closed envelope marks it unread and an archive box dismisses it. |
| Page | A column up to 840 wide with 24px desktop insets and edge-to-edge phone cards, tabs 48 high with a 3px underline; cards with radius 16 and a 1px outline; table rows 48, device rows at least 56 |

The bell opens on All. Google uses 36px rounded filter buttons with a filled selection. Slack uses 40px tabs with a 2px underline. The controls take their colors from the popup surface even on a dark top bar. On phones the bell stacks the two row actions vertically. The full inbox keeps them side by side. Checked at 1440 × 900 and 375 × 760 in both packs.

## Behavior

The desktop notification kinds can be filtered by their displayed name. Escape clears the filter and selections persist across searches. Digest times have individual remove buttons. The add action is disabled for duplicate or empty times. The collapse timeout waits for blur or Enter before saving a complete value from 5 to 300 seconds. Escape and invalid input restore the previous value.

Delegate results open in the shared people popup above the card. The list follows the width of the field and can open upward near the bottom of the viewport. Typing keeps the field in place. The [settings test](../../tests/notifications.spec.ts) checks that the result can receive a pointer event before scrolling it into view.

The full inbox scrolls independently of the account navigation. The page tabs stay at the top of the content pane, with the status filters directly below them. Changing a filter returns the list to the top.

The header reserves a place for the bell while its unread count loads. In the bell and the inbox, the selected filter keeps the same width. The previous result remains visible and inert until the new filter finishes loading. A new filter starts with its first page and manual pagination.

Attention preferences respond immediately and save in click order. The confirmation appears 24px above the bottom of the viewport for four seconds, leaving the switches in place. The digest time and its actions share a vertical center.

In the full page, date-ordered lists group entries under Today, Yesterday and Earlier in the reader's time zone. To do keeps priority order and includes only pending decisions and tasks. Ordinary mentions and announcements appear in All and, until read, Unread. Urgent and important entries carry a label beside the time. Other priorities are quiet. The More actions menu holds Build digest. Dismissed omits that menu and Mark all as read.

Dismissing from a row or a floating card offers Undo in the workspace snackbar for eight seconds. Undo and Restore use the same operation. Reading or dismissing a notification leaves any underlying decision pending. Open an approval notification to review the request and choose **Approve** or **Reject**. If a decision is made while the notification is dismissed, restoring it shows the outcome and keeps it out of **To do**.

The bell and full list show the employee's current agent name beside its private messages, reminders, drafts awaiting review and approval requests. Renaming the agent or changing its face updates open lists. Its face waits for the employee, shows completed work, or shows a blocked run. Reduced motion keeps the corresponding still. The browser can show the same still in a desktop notification, while phone push carries the name and localized message.

A personal suggestion (BP54, BP59, WA4) opens only on request. The Google pack uses the bell panel's 420px width with 20px corners and a 16px end inset. The header identifies the source and time. The current preview replaces the inbox summary, so there is one schedule and one set of choices. The first run stays visible when details collapse. Declining is a text action and saving an inactive draft is the primary action. At 390px the card sits 12px from each side and the bottom. The body scrolls independently of the close button. Urgent, delegated and consequential decisions keep the full review drawer.

The workspace's attention card uses a 32px source mark, a 16px/24px title and 14px/20px supporting text. The floating card is up to 384px wide and has a 20px corner radius. In a desktop browser it sits 16px from the trailing edge of the page and 144px above the bottom of the viewport. When a side panel is docked, the card fits in the remaining page width and follows the [resizable panel](README.md#panels-that-can-be-drawn-wider). Its buttons and the [Copilot Tools menu](../../tests/__tests__/copilot.spec.ts) remain reachable together, even with **Later** expanded. This arrangement is specific to the workspace. The native desktop client draws its own notifications.

Only controls in the page can raise the floating card. A tall composer or call bar uses the shared CSS anchor `--ow-attention-dock`. The shared `--ow-attention-review` anchor keeps the overlay above visible Chat drafts, what an agent program asks there, [agent approval actions](../../tests/agent.spec.ts) [pinned decisions in Approvals](../../tests/groups-business.spec.ts), the template designer and the language settings Save button. Opening, expanding and dismissing a card never resizes the page underneath. Google and Slack share the same overlay. On phones the workspace places it above the page and the Slack top bar on a low container surface without elevation. It stays there while joining and leaving a call. A separate mute icon leaves **Later** and **View details** together at the end of the 40px Material action row. Urgent and important notices name their priority. Escape closes the snooze choices first.

Chat keeps publication decisions with the original question. A private draft creates no notification. Access requests and other permissions keep their existing review rules. A personal agent update that links to its private conversation and requires no decision offers **View result** or **Open conversation** alongside **Later**. Opening it marks the update read. It never publishes a message.

- The bell stands before the launcher in every header that has one: Drive's, the products' home pages, and every app's bar. It shows only where the workspace server answers and the organization has notifications on.
- The count follows the live channel: a new notification raises it without a reload, and reading on another device lowers it.
- Mark all as read shows the full unread count across filters and pages, including rows that have not loaded. Opening an entry marks it read and goes where it leads. The archive box on an active entry and the × on the floating card dismiss it and clear its unread mark. Only Dismissed shows these entries. Restore keeps the original timestamp and read mark without showing the card again. Marking read or unread, dismissing and restoring keep the panel open.
- "See all notifications" opens `#/notifications` with the current status and kind. The bell and full page share All, Unread, To do, Done and Dismissed. Its filters travel in the URL so that reload and Back keep the chosen view. Settings are at `#/notifications/settings`.
- A desktop notification is shown for each new notification while the workspace is open in the browser and the person turned them on there; choosing it brings the window forward, marks it read and opens it.
- An app turned off for the list cannot be on for phones, and its box says so. Where the organization turned push off, the phones' boxes are off with that reason.
- A removed phone stays in the list with who removed it: the person, the app's access, its push service, or leaving the organization.

## Chat Apps, Mentions and Drive Activity

Google Chat keeps previously opened messages under Mentions and offers Google Drive as an app conversation. Opening its document link or double-clicking an online document in Drive leaves the original desktop tab available. The workspace uses the same navigation for the bell and app cards. Folders and previews stay in Drive.

The workspace extends the existing Chat drawer with installed apps. The stream header uses the bell's filter controls and the workspace select. Each card uses a 24 px product mark and an 8 px unread dot, with the existing type, surface, border and focus tokens. The list caps the reading column at 760 px. Below 540 px the heading takes its own line and the side padding falls from 24 px to 12 px. These are workspace layout choices. Both interface packs use the same structure.

File links keep their natural width up to the card's inner edge. Only the file name shortens with an ellipsis. The full name remains the accessible label. Even at the desktop Chat list's minimum width of 280 px, the file button keeps the card's 12 px padding on both sides. The file mark stays 16 px in Chat, 18 px in Drive Activity and 20 px on the web.

The bell loads 10 entries at a time and its full page loads 20. Chat Apps, Mentions and Drive Activity each load up to 30 rows at a time. Show more continues from each source's cursor. In the app view, an unread entry at least half visible for 600 ms in a foreground tab becomes read. The Unread filter, Mentions and Activity wait for a deliberate action, so scanning them keeps the list in place. Read entries remain available until dismissed, removed or expired under the organization's retention setting. Activity shows the recent 30-day window within that history. The bell's See all link opens the full inbox.

## Differences from Google, and why

| Difference | Why |
| --- | --- |
| One bell and one list for every app | The workspace has one notifications module that every app tells through (K3, PEO-006: told once); Google's products each tell on their own |
| Settings of all apps in one table | The same module keeps every app's choice |
| Phones listed with notifications, not with the account | A device here is a push registration, removed without signing the app out; signing an app out is "Disconnect" in My agents, from the account menu |
| Desktop notifications also while the window has the focus | As Gmail; Google Chat holds them back while its window is in front. Written under "Open" in the module's design |

## The references issue #60 asks for

Issue #60 asks for the signed-in Google Chat and Gmail notification settings and for browser notifications. The settings are measured, as the table at the top says. A browser notification is drawn by the browser and the operating system from a title, a text and an icon; a page cannot style it and there is nothing of it to measure. Neither Chat nor Gmail's settings has a page for a phone browser that could be read; the phone width follows the design standard ([decision 0062](../decisions/0062-phone-layouts-follow-the-design-standard.md)).

Set beside them, the workspace differs as the table above says and in two measures. Its panel is 420px wide with 16px corners, the workspace's own popup, where the Admin console's Alerts panel is 448px with 4px corners in that console's older style. Its settings are one switch for desktop notifications and one table of apps by channel with checkboxes, where Chat has cards of labelled switches and Gmail a form of radios, because one module keeps every app's choice.
