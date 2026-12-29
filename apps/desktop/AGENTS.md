# Working in `apps/desktop/`

This applies together with the [repository guide](../../AGENTS.md). [README.md](README.md) says what the client is, [DESIGN.md](DESIGN.md) how it is built. This page says how an app of it is written. `apps/todos` is the example to read first: it is small and has a list, a detail, forms, menus, people, dates, a tour and texts.

## Where things are

| Crate | Holds |
| --- | --- |
| `api` (`ows-api`) | The types of the capabilities the client calls, made from the server's own description. Never written by hand |
| `client` (`ows-client`) | The address, the session, calls, the live channel, uploads and downloads, the store on the computer, and the editors' door to the workspace (`gate/`). No window |
| `page` (`ows-page`) | Reads the page's sources, for build scripts and for tests that hold both together |
| `ui` (`ows-ui`) | What every app is drawn with: colors, texts, times, faces, fields for people, parts, routes, the workspace as a global, the tour |
| `shell` (`ows-shell`) | The bar, the rail, search, notices, settings, and going from place to place |
| `web` (`ows-web`) | Pages of the workspace and given text in the system's web view. The only place that opens one |
| `computer` (`ows-computer`) | What the client does with the computer it runs on: starting with it, links and file types, notifications and the number on the icon, updates, reports. No window |
| `sync` (`ows-sync`) | The sync folder without a window. `apps/drive/src/computer` shows it |
| `harness` (`ows-harness`) | The agent programs on the person's computer: found, started and held to what was allowed. No window and no network. `apps/copilot` shows them |
| `sound` (`ows-sound`) | The microphone and the speaker for a voice message. Only `app` names it: everything else speaks to `ows_ui::voice` |
| `backdrop` (`ows-backdrop`) | What stands behind a person in the picture of their camera. No window and no camera. `calls`, `engine` and `apps/meet` use it |
| `capture` (`ows-capture`) | Pictures of the screen, recordings of it and of the person, and the films that are played. No window of its own. Only `app` names it, and a walk its made-up computer: everything else speaks to `ows_ui::capture` |
| `calls` (`ows-calls`), `engine` (`ows-engine`) | A call without a window, and the devices, formats and connections it runs on. `apps/meet` shows it |
| `apps/<name>` (`ows-<name>`) | One app each. It depends on `ows-ui` and `ows-api`, on `ows-client` for files, on `ows-web` for web content, and on no other app |
| `command` (`ows-command`) | The command line `ows`. Change `apps/cli` with it: its tests hold both |
| `app` (`ows-desktop`) | The program: the first run, the window, the list of apps |

What two apps need goes into `ui`. An app opens another only by a route: `open(Route::of(["file", id]), window, cx)`.

## An app

```rust
pub fn entry() -> Entry {
    ows_ui::texts::add(include_str!("../texts/en.json"), include_str!("../texts/zh-CN.json"));
    Entry { id: "tasks", name: "todos.name", module: "todos", routes: &["tasks"], pinned: false,
        page: page!(Todos) }
}
```

- `routes` are the first parts of the page's own addresses for the app, and `Page::go` takes the same addresses as the page does: a notification, a search result and a link in a message all lead there. `id` is the page's app id and `module` the server's.
- `Page::waiting` answers the number on the app's icon.
- An app that is there for some people alone calls `offer::asks` in `entry`. One that is worth setting up on a new computer adds a `SetupPart`. One that shows something over every app, as a ringing call, adds it with `workspace::over`.
- `app/src/apps.rs` lists the apps, `app/Cargo.toml` depends on them. Both are shared: change them in a commit of its own.

## Rules

- **The arrangement is fixed**: `side(cx)` on the left in the palette's color with `side_head`, `side_section`, `side_row` and `side_button`; `main_head(cx)` over the content; details in a `pane::Pane` on the right of the content, never in a width of your own. An app that has no list starts with `main_head`. Every head, in the client and over a window, is `parts::HEAD` high.
- **What opens out of a list stands beside it**: categories, list and content, as in Chat. The app keeps its page for the categories and the list, `lists::Lists` with `Page::beside` and `Page::keeps`, and the thing that is open is a page of its own that `apart::alone` registers, or `alone_in` where some addresses under it are the app's. Its head is `place::Head`, which gives it the button for the browser and, in the client, the one that closes it, and which is the bar of its window. A `Board` is told `stands_alone`. A double click takes it out without a line of code, as long as a click opens it by its route. `apps/groups` is the short example, `apps/sites` one with a page of the workspace in it. An app that draws a kind of file itself says so with `apart::draws`, as Forms does.
- **Colors by role, from `cx.paint()`.** Nothing names a color. Both modes and every palette come from there. In a list on the left what is open is `side_selected`, not the rail's `chrome_selected`, and a field takes its ground and line from `paint.field(…)`.
- **Every button has a name**: an icon alone is `icon_button(id, icon, label)`, whose label is read aloud and shown on hover. What else says something under a resting pointer has `.tip(words)` of `ows_ui::tip`, the page's dark strip under the control, and never the components' `.tooltip(…)`. A control has one: `hinted_button(id, icon, label, hint)` where more than the name is shown. What else is pressed, such as a line or a card, takes `.pressed(ring)` and never `.cursor_pointer()` alone: Tab reaches it and it is a button to a screen reader, unless it has a `Role` of its own before. Words that are only drawn are not read, so what has a role says its name with `.aria_label(…)` in the same chain, and `every_control_has_a_name` finds the ones that do not. Everything works by keyboard.
- **Sizes come from the constructors**: `button`, `input(…, cx)` and `pick::Day::new` are 36 high, `small_button`, `small_input(…, cx)`, `small_choice_button` and `.small()` 28, for heads, toolbars, cards and lines. The words on a small button are `.worded(…)`, 13 as on the page: `.label(…)` has 14 and hears no other size. A button gets its words once: a second time puts more beside the first, so `board::press_said` takes words of its own. `tonal(button, cx)` is the quieter second to `.primary()`, `bare(button, cx)` words in the palette's color without a line, which every Cancel is, `holds` a button that shows one of several values, `held` one of a toolbar that is pressed, `switch` what is on or off at once. `icon_button` and `tiny_icon_button` for an icon alone, `glyph` for one inside a button, `side_input` for the search of a list on the left. `area(…, cx)` is a field of several lines, `pick::choice_field` a choice as wide as the fields around it. Never `.h(…)` of the component on a field of one line: it does nothing there.
- **Radio buttons and check boxes** are `ows_ui::radio`, `Radio` and `RadioGroup`, and `ows_ui::checkbox::Checkbox`, which look as the page's. The components' have another ring, another tick and another size.
- **The first page of an app whose files begin with a template** is `ows_ui::start::Start` over the lines and cards of `start::recent`, as Office and Sites have it: the blank one, the templates with their gallery and preview, those of the organization, and the person's files under them.
- **Medium text** is `.font_weight(ows_ui::MEDIUM)`. `FontWeight::MEDIUM` is drawn in the weight of the text on macOS.
- **A widget for the Workbench's desk** is a view with `ows_ui::desk::Tile`, said in `entry` with `desk::offer(&[…])` under the server's id. Its `icon` is the one the page's gallery shows for it. It is built from `ows_ui::desk` alone, with every measure in `u(…)` and none in `px(…)`, a face as `person(…).on_card(scale)`, and a mix of colors as `desk::mixed`, and follows its page's side for each size. Where `Frame::sample` is set it shows the page's made-up content, reads nothing and does nothing. The app's `tests/desk.rs` draws each size.
- **A page of cards** is `Board`, or `pieces::ground(cx)` with `pieces::page(width)`, whose content begins under the title in the head; `pieces::middle(width)` is for a place without such a title. `pieces::group` with `pieces::choice` for lines of settings, `cards::listed` for a list of things, `pieces::tab` for tabs, `pieces::segment` for two to four choices, `pieces::app_tile` for an app, `pieces::tile` and `soft_tile` for another icon on a ground of its color. Look there before drawing one.
- **The page and the client change together**, as the [frontend standards](../../docs/ui/frontend-standards.md#the-page-and-the-desktop-client) say.
- **What reads the page's sources**, as a build script or a test that holds both together, does it through `ows-page`. The page's formatter decides how lines break, which quotes stand around a text and whether a comma ends a list, and a checkout on Windows ends its lines another way. `ows_page::flat` gives one form for all of them.
- **Look at the page before drawing a function**: what no button, link or menu of the newest page leads to is not carried over.
- **Over the list on the left** the one filled button is `side_main(id, cx)`, which stands out on every palette's color. A row's own menu is `on_row(id, group, …)`: it is seen under the pointer and with the keyboard's focus. A search in the head of the content is `pieces::finder`.
- **A button of no variant is the outlined one**, `.primary()` the one action of a place, `.danger()` what destroys. Never `.outline()`: the components mix its colors too dark. A field that cannot be written in is `field.off(…, cx)`, not `.disabled(…)`.
- **A list that scrolls inside something that scrolls** ends in `.overflow_y_scrollbar()`, not in `.overflow_y_scroll()`. On macOS the scroller around it, a page or the body of a dialog, takes the wheel first and leaves it only to another of its kind: the list would stand still. A ground, a border and round corners go on something around the list, or they scroll with it.
- **A button in the palette's color without a ground** is `bare(button, cx)`. `.text_color(…)` on a button keeps its color while the button is off, so that it looks as if it could be pressed.
- **Text that may take several lines** ends in `.line_clamp(n).text_ellipsis()`: without the second it is cut in the middle of a letter, without a sign that there is more.
- **A line that may be longer than its room** is `ows_ui::cut::cut(text)` in something `.truncate()` or `.min_w_0()`: the framework alone ends Chinese in the middle of a letter. A date is asked for with `pick::date_field` in a `pick::Day`.
- **What is dragged** (`on_drag`) is laid out at its least width, where `cut` shows nothing: it has plain text.
- **What an agent prepares** goes into what the person writes, or into a review they confirm. No card of its own sends it.
- **What waits for something else first** is `.waits(waits, cx)` on its button, as Save before anything changed: the page draws such a main button at two fifths of its color, and the components' `.disabled(…)` leaves a pale trace of it. `.disabled(…)` is for every button that is not filled.
- **A menu** is made of `parts::menu_item(name, icon, label)`, `menu_choice(name, label, is_chosen)` for one of several, which has the check at the left, and `menu_danger(…)` for what destroys. An item without a sign keeps the place of one where another in the menu has it, so that the words stand under each other. What a line holds besides its words begins with `menu_line()` and `check(…)`. Never `PopupMenuItem::new(…)` nor its `.checked(…)`, which put the words of one menu at two places.
- **A dialog** is `parts::Ask`, `fields::panel` or, where it does more, `parts::framed(dialog, title, width)`: all have the same title, cross and room, and stand in the middle of the window. Enter in one of its fields does nothing in a `framed` one, unless it sets `.on_ok(…)` of its own. **A kind of file** is `ows_ui::kind::look` or `mark` everywhere.
- **What was changed stays when somebody presses beside it**, as on the page; Escape, the cross and Cancel give it up. A `framed` dialog does this by itself once a field, a choice or a box in it was changed. One that decides itself when it may close says so with `written::Keeps::leaves`, never with `.on_cancel(…)`, and one with a frame of its own has `written::Mark` in it. A field that only searches is drawn from `written::seeks(&field, cx)`. A `Popover` with a small form says `.overlay_closable(!is_changed)`. A new line of a list and a cell of a table wait for Enter and are not saved because they lost the focus.
- **`.named("…")`** names what the tour clicks. It needs a parent that is `.relative()`.
- **Texts** are `texts/en.json` and `texts/zh-CN.json`, ICU messages whose ids begin with the app's name. Take the page's wording from `modules/<module>/client/messages.ts` and its Chinese catalog. A test calls `ows_ui::texts::check`. `every_text_is_there` in `app` looks for every id the code asks for, and a tour fails when a screen asked for one that is in no catalog, or without the values it takes. A message in Chinese gets the space between its characters and a name or a number it is given by itself, as on the page. The Chinese says 你.
- **What an action came to is a toast, a notice of the workspace is the system's.** `toast`, `toast_with` for Undo, `toast_note` and `toast_problem` say what came of something the person did, and `ows_ui::said` whatever is more. A dialog as high as the window calls `said::done` first: what would go by itself lies over its buttons. Never `push_notification` of the components: each would take the place of the others and go after its own time. Something that happened elsewhere is never drawn in the window: the server makes a notice of it, and the shell gives that to the system. An app whose notices say too little, or can be answered, adds `ows_ui::announce::tells` in its `entry`.
- **Ask before what destroys or reaches others**: `parts::confirm`, and `parts::Ask` for a small form.
- **Every read shows waiting, nothing, failure with "Try again", and the content.** `Loaded<T>`, `parts::{waiting, waiting_rows, empty, failed}`. What waits has the page's bar, which `ows_ui::loading` draws in the colors of every palette: it stands right under the head, over the whole width of what is read, and shows after 180 ms. So nothing with a ground of its own lies over it, and it is in no column that is narrower than its place. `Spinner` is for a line that works, never for a place.
- **A window of its own**, beside the client's, is `ows_ui::apart`: `open_apart` with a `Kind` for a place such as a conversation, `alone` for a place of no app, as a file, which opens in the client's window first. Its head has `apart::leave` at the right, and no button for the window: a double click and the menu of the list are the way in, and the system's own button closes it. An app that stays at the left of such a place, as Drive's list and a conversation do, says so with `Page::beside` and `Page::keeps`. The shell hears the second press of a double click and takes out what the first one opened. In such a window the page's head is its bar, `Page::bar`, and not a second row under one, and `Page::leave` saves before it closes. A page inside that draws a head of its own has no other over it: what the client adds is `Page::aside`, in the client's bar. A route that the window does not hold opens in the client's.
- **The bar over a window moves the window.** It is `apart::bar`, or `frame::window_bar` for one of its own color, and what can be pressed on it, or the row that holds it, says `.occlude()`. Without it Windows moves the window and the button hears nothing. A tour that clicks such a button fails and names it.
- **Voice** is `ows_ui::voice`: a `Recorder` in a composer and a `Player` for a recording. A tour has a pretended microphone, and no app opens a real one. What is heard when something begins or ends is `voice::cues::play` with a `Cue`, in the organization's sounds.
- **Whoever is named has their card.** `people::person(…)` opens it under a pointer that rests on the face, and leaves a press to the row. Where the page has a `PersonChip` it is `who::chip(id, Card::person(id, name), size, cx)`, where it has a `PersonName` `who::name(…)` or `who::known(…)` around something else: a press opens the card and keeps it. A row with a press of its own says `.knows(card)`, a line of a list that lies over the rest `who::rests_beside(…)`, and such a list asks `who::is_on(…)` before it closes for a press elsewhere. Somebody known by an address alone is `Card::person("", name).email(…)`. `.plain()` is for the face on a person's own page, in a chooser, on a tile of a call and on what is dragged. A sentence with somebody in it, as "Requested by Ada", is `who::told(id, name, who, more, cx)`. A walk checks one with `Tour::knows`.
- **An urgent notice keeps clear** of what a person writes in or answers with: `ows_ui::clear` says where that is. What stands at the foot of a page or at its side, as a composer, a bar of decisions or a panel, is marked with `clear::foot()`, `side()` or `beside()`.
- **The assistant beside an app** is `ows_ui::beside::ask(Route::of(["copilot"]), window, cx)`, where the page opens its panel. An app that has a tool or first questions of its own for it gives them with `beside::offer`, as Mail does: they show in the panel for as long as the app is open. A place that shows the same as the panel, and more, is named by its `Beside::whole`: there the star is not drawn. Pages of another app that stand in the settings, as those of the agents, draw no list of their own while `beside::Now::listed` says that the settings' list is at the left. A part that stands in another app's page is `ows_ui::inside`.
- **What is shared** is an `ows_ui::share::Shared`: `share::split` draws the button with its two halves, `share::entries` its actions in a menu, and `share::manage` opens Drive's dialog over the place it is shared from. A kind that is no file, as a form, says with `share::delivers` what is handed on.
- **Until when nothing is to disturb the person** says `ows_ui::quiet::Quiet`.
- **What cannot be done here** opens in the browser with `open_in_browser(&route, cx)`, and says so. Nothing pretends.

## Calls

- Add a capability's id to `api/used/<module>.txt` and run `pnpm desktop:api`. Its types are then `ows_api::<module>::<Noun><Verb>` with `Input` and `Output`, and what is inside of those stands in a module of the capability's own: `drive.file.search` answers `ows_api::drive::file_search::File`. No name changes when the client calls something else.
- `cx.read::<C>(name, input, …)` for what a view shows: the kept answer first, then the new one. `cx.call::<C>` and `cx.call_in::<C>(window, …)` for everything else. `cx.work(|api| …, |view, answer, cx| …)` for several calls or files.
- **Every read is kept for the time without a network**, by itself: an app shows what comes and does nothing else for it. An input that holds the time of now is another question each time, so such a read has a name of its own in `cx.read`. A capability whose answer must not lie on the computer, or misleads when it is old, goes into `api/not-kept.txt` with the reason. What acts on an answer, instead of showing it, asks with `api.fresh()`.
- **What the person wrote and did not send** is `Workspace::keep_own`, under a name that begins with `workspace::UNSENT`, and `drop_own` once it is sent: signing out then warns of it, and clearing leaves it. `store.choose` is for what belongs to the computer, whoever is signed in.
- `cx.follow(&["todos."], Self::read)` reads again when something changed. The kinds are the events' types or their beginnings, and `pnpm check` names one that no event of the server has.
- A field that `null` clears is `Option<Option<T>>` in an input: `None` leaves it, `Some(None)` clears it.
- Nothing blocks the main thread. Long blocking work, such as a file, is `work::apart`.
- A capability whose answer has a type of the app's own names it in an `impl Capability`, or is asked with `call_value`. `pnpm check` names an id that the server has not.
- A refusal's `message` is in the person's language already: `cx.problem(&error)`.

## The tour

`tests/tour.rs` of an app walks through all of it as a person, against a workspace that runs, and takes a picture of each step. It clicks what `named` names, types, and waits for what must appear. It leaves the workspace as it was. It finds people with `testing::colleague`, since every workspace has others in it.

```bash
OWS_TOUR=http://127.0.0.1:3010 OWS_TOUR_COOKIE=<a file with the session cookie> OWS_PICTURES=<directory> \
  cargo test -p ows-todos --test tour -- --include-ignored
```

On a busy computer `OWS_TOUR_PATIENCE=60` lets a walk wait that many seconds for what must appear, instead of 20. Whether a text is there is asked with `Language::has`: `text_if` takes the text, and one that needs values then counts as shown without them.

A function is done when the tour has done it, the server has it, and someone has looked at its picture: in a light and in a dark palette, in English and in Chinese.

## Icons

**A place has the icon that the page has in the same place.** The page's names are those of `scripts/icons.mjs`, and the comment over each file in `platform/client-core/src/ui/icons` says the symbol. Where the page has no icon the client takes the one that the page uses for the same thing elsewhere. A symbol that the page never draws is for what the client alone has, such as being offline or windows. `pnpm check` cannot see this: compare the two pictures.

Names of Google Material Symbols: those every app uses in `ui/icons/names.txt`, an app's own in `apps/<name>/icons.txt`. `node scripts/desktop-icons.mjs` copies them. A symbol that the page draws has the page's form, which is the one for small sizes with a firmer line; every other has the form of the package, which is thinner at 20. A name that ends in `-mirrored` or `-upright` is a symbol that the page's style sheet turns: what is forwarded is `reply-mirrored`, a screenshot `content_cut-upright`. A filled form that code puts together, as `format!("{icon}-fill")`, stands in the list like any other. What is drawn larger than 20 is `parts::large(name)`, and `parts::sized(name, size)` where the size is given: it has the page's own finer form for that size, which the same script writes to `ui/icons/large.txt`.

`cards::block_with` draws a card's heading with its icon, `parts::signed` a chip, a tab or a pill with a sign before its words, and `Ask::icon` puts one on the button of a dialog.

**An app and a kind of file have the page's own artwork**, never a symbol: the same script cuts it out of the page's sources into `ui/icons/app-*.svg` and `file-*.svg`. `pieces::app_mark` draws it in its colors, `app_tile` on a ground, `app_shape` names its one-color form for the rail and the lists on the left, and `kind::mark` is a file's. The four-pointed star, `pieces::star`, is the agents' and stands for nothing else.

**The emoji that the page draws itself** are in `apps/chat/moving-emoji.json`, with their motions. `node scripts/desktop-emoji.mjs` writes it from `AnimatedEmoji.tsx` and `animated-emoji.css` of the page's Chat, and `pnpm check` says when it is out of date. `stickers::emoji` draws one in a row or on a button.
