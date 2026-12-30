//! The list of messages: one line each while nothing is open, and two beside an open conversation or in a small window.

mod files;
mod rows;

use crate::{
    Mail, View,
    act::{Act, acts},
    known::Mailbox,
    mailboxes::{ALL, waits},
    pages::{Key, PAGE},
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, IntoElement, Pixels, SharedString, Size, Window,
    div, prelude::*, px,
};
use gpui_component::WindowExt;
use gpui_component::{Disableable, Selectable, button::ButtonVariants};
use ows_ui::{
    Loaded, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    pane::Room,
    parts::{
        Worded, banner, bare, button, column, empty, failed, glyph, heading, hinted_button,
        icon_button, icon_mark, main_head, row, small_button, waiting_rows,
    },
    pieces,
};
use rows::Rows;

/// The assistant's panel beside the mail.
pub(crate) const PANEL: Room = Room {
    least: 300.,
    usual: 320.,
    most: 560.,
    content: 360.,
};
/// The least in which one line holds the sender, the subject and the time.
const LINE: f32 = 640.;
/// How high the bar over the rows is.
const BAR: f32 = 48.;

impl Mail {
    pub(crate) fn draw_main(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(instead) = self.draw_not_ready(cx) {
            return instead;
        }
        if self.from.is_some() {
            let reading = self.reading.clone();
            let reading = reading.map(|reading| div().size_full().child(reading));
            return reading
                .unwrap_or_else(|| waiting_rows(8))
                .into_any_element();
        }
        let room = match self.reading {
            Some(_) => self.list_at.wide(),
            None => self.list_at.room(),
        };
        let room = room.map_or(LINE, f32::from);
        let narrow = self.reading.is_some() || room < LINE;
        let rows = Rows { narrow, room };
        self.lay_out(rows, cx);
        let list = column()
            .size_full()
            .min_w_0()
            .children(self.draw_waits(cx))
            .child(self.draw_bar(cx))
            .child(self.draw_rows(rows, cx));
        // Without room for both, the conversation stands in the list's place.
        let (content, list) = match self.reading.clone() {
            Some(reading) => (reading.into_any_element(), Some(list.into_any_element())),
            None => (list.into_any_element(), None),
        };
        let content = self
            .list_at
            .draw(|this: &mut Self| &mut this.list_at, content, list, cx);
        column()
            .size_full()
            .child(self.draw_head(cx))
            .child(div().relative().flex_1().min_h_0().child(content))
            .children(self.draw_options(cx))
            .into_any_element()
    }

    /// What stands in place of the list while there is no mailbox to show.
    fn draw_not_ready(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let again =
            |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| this.read(cx);
        match (&self.mailboxes, &self.status) {
            (Loaded::Failed(error), _) => {
                return Some(failed(error, cx.listener(again), cx).into_any_element());
            }
            (Loaded::Waiting, _) => return Some(waiting_rows(8).into_any_element()),
            (Loaded::Ready(all), _) if !all.is_empty() => return None,
            (_, Loaded::Failed(error)) => {
                return Some(failed(error, cx.listener(again), cx).into_any_element());
            }
            (_, Loaded::Waiting) => return Some(waiting_rows(8).into_any_element()),
            _ => {}
        }
        let status = self.status.ready()?;
        let connects = crate::add::offered(status);
        // Where nothing is set up yet, the dialog says what is missing for each way.
        let ways = status.connect.as_ref().is_some_and(|ways| !ways.is_empty());
        let (title, lead) = if connects {
            ("mail.web.noMailbox", cx.text("mail.web.noMailboxConnect"))
        } else if status.ready {
            ("mail.web.noMailbox", cx.text("mail.web.noMailboxHint"))
        } else if status.mode != "off"
            && let Some(reason) = &status.reason
        {
            ("mail.web.notReady", reason.clone().into())
        } else if status.self_hosted {
            ("mail.web.notSetUp", cx.text("mail.web.serverMissing"))
        } else {
            ("mail.web.notSetUp", cx.text("mail.web.hostingUnavailable"))
        };
        let add = (connects || ways).then(|| {
            let (button, words) = if connects {
                (button("add-first").primary(), "mail.web.addMailbox")
            } else {
                let button = bare(button("add-first"), cx);
                (button, "mail.web.setupRequirements")
            };
            button
                .label(cx.text(words))
                .on_click(cx.listener(|this, _, window, cx| this.add_mailbox(None, window, cx)))
                .named("add-first")
        });
        Some(
            empty("mail", cx.text(title), Some(lead), cx)
                .children(add)
                .named("no-mailbox")
                .into_any_element(),
        )
    }

    fn title(&self, cx: &App) -> SharedString {
        match &self.view {
            View::Search(query) => cx.text_with("mail.web.results", &[("query", query.into())]),
            View::Label(id) => {
                let label = self.labels.iter().find(|label| label.id == *id);
                label.map_or("".into(), |label| label.name.clone().into())
            }
            _ if self.mailbox == ALL => cx.text("mail.web.allInboxes"),
            view => cx.text(&format!("mail.folder.{}", view.folder().unwrap_or("inbox"))),
        }
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        // Beside the workspace's assistant the questions open in that one.
        let helps = !self.within && self.asks(cx).is_some();
        main_head(cx)
            .child(
                div()
                    .max_w(px(260.))
                    .min_w_0()
                    .child(heading(self.title(cx))),
            )
            .child(div().flex_1())
            .child(self.draw_search(cx))
            .children(helps.then(|| {
                icon_mark(
                    "assistant-panel",
                    pieces::star(18.),
                    cx.text("mail.ai.panel.open"),
                )
                .selected(self.panel.is_some())
                .on_click(cx.listener(|this, _, window, cx| this.turn_panel(window, cx)))
                .named("assistant-panel")
            }))
    }

    /// The bar over the rows: what is done with those that are chosen, what the folder keeps, and which of all messages
    /// are on the screen.
    fn draw_bar(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let note = match self.view {
            View::Trash => Some("mail.web.trashNote"),
            View::Spam => Some("mail.web.spamNote"),
            _ => None,
        };
        let total = self.pages.total();
        let page = self.page();
        let last = total.saturating_sub(1) / PAGE;
        let range = (total > 0).then(|| {
            let first = page * PAGE;
            let given = [
                ("first", (first + 1).into()),
                ("last", (first + PAGE).min(total).into()),
                ("total", total.into()),
            ];
            cx.text_with("mail.web.range", &given)
        });
        let choose = self.draw_choose_all(cx);
        let blocked = self.outside().and_then(|one| self.unsynced(one, cx));
        let syncs = self.syncing.is_some()
            && self.syncing.as_ref() == self.outside().map(|one| &one.address);
        let off = blocked.is_some() || self.outside().is_some() && self.syncing.is_some();
        let hint = match syncs {
            true => cx.text("mail.web.syncing"),
            false => blocked.unwrap_or_else(|| cx.text("mail.web.refresh")),
        };
        let renew = hinted_button("refresh", "refresh", cx.text("mail.web.refresh"), hint)
            .disabled(off)
            .loading(syncs)
            .on_click(cx.listener(|this, _, window, cx| this.renew(window, cx)))
            .named("refresh");
        let acts = (!self.chosen.is_empty()).then(|| self.draw_acts(cx));
        let turn = |id, icon, text, off, to| {
            icon_button(id, icon, cx.text(text))
                .disabled(off)
                .on_click(cx.listener(move |this, _, _, cx| this.turn_to(to, cx)))
                .named(id)
        };
        row()
            .flex_none()
            .h(px(BAR))
            .ps(px(10.))
            .pe(px(16.))
            .child(choose)
            .children(acts)
            .child(renew)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(8.))
                    .truncate()
                    .text_color(paint.on_surface_variant)
                    .children(note.map(|note| ows_ui::cut::cut(cx.text(note)))),
            )
            .children(range.map(|range| {
                div()
                    .relative()
                    .flex_none()
                    .mx(px(8.))
                    .text_size(px(12.))
                    .text_color(paint.on_surface_muted)
                    .says(range)
                    .named("range")
            }))
            .child(turn(
                "newer",
                "chevron_left",
                "mail.web.newer",
                page == 0,
                page.saturating_sub(1),
            ))
            .child(turn(
                "older",
                "chevron_right",
                "mail.web.older",
                page >= last,
                page + 1,
            ))
    }
    /// The list has no pages to turn: it is read on as it is scrolled. The bar says which fifty are on the screen.
    fn page(&self) -> usize {
        let (down, room) = (-self.scroll.offset().y, self.scroll.bounds().size.height);
        page(&self.heights, down, room)
    }
    fn turn_to(&mut self, page: usize, cx: &mut Context<Self>) {
        let at = (page * PAGE).min(self.pages.len().saturating_sub(1));
        // Set here and not by `scroll_to_item`, which moves the list only after the bar was drawn with the old place.
        let down: Pixels = self.heights[..at].iter().map(|row| row.height).sum();
        self.scroll.set_offset(gpui::point(px(0.), -down));
        cx.notify();
    }

    /// The box over those of the rows, which chooses all that are here or none.
    fn draw_choose_all(&self, cx: &mut Context<Self>) -> Div {
        let many = self.chosen.len();
        let here = self.pages.here().count();
        let all = Checkbox::new("choose-all")
            .accessibility_label(cx.text("mail.files.selectPage"))
            .disabled(here == 0)
            .checked(many > 0 && many == here)
            .indeterminate(many > 0 && many < here)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.chosen.clear();
                if *on {
                    let here = this.pages.here();
                    let keys = here.map(|(mailbox, one)| (mailbox.to_owned(), one.id.clone()));
                    this.chosen = keys.collect();
                }
                cx.notify();
            }));
        row()
            .relative()
            .flex_none()
            .w(px(32.))
            .justify_center()
            .child(all)
            .named("choose-all")
    }

    /// What is done with those that are chosen.
    fn draw_acts(&self, cx: &mut Context<Self>) -> Div {
        let unread = self.pages.here().any(|(mailbox, message)| {
            message.unread
                && self
                    .chosen
                    .contains(&(mailbox.to_owned(), message.id.clone()))
        });
        let mailbox = self
            .chosen
            .iter()
            .next()
            .and_then(|key| self.mailbox_of(&key.0));
        let buttons = acts(mailbox, &self.view, unread)
            .into_iter()
            .filter(|act| *act != Act::Spam);
        let buttons = buttons.map(|act| {
            let (name, icon, text) = act.looks();
            icon_button(name, icon, cx.text(text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(this.chosen.iter().cloned().collect(), act, window, cx);
                }))
                .named(format!("all {name}"))
        });
        row()
            .flex_none()
            .gap(px(8.))
            .px(px(2.))
            .children(buttons.collect::<Vec<_>>())
    }

    /// That a mailbox waits to be connected again.
    fn draw_waits(&self, cx: &mut Context<Self>) -> Option<Div> {
        let is_open = |mailbox: &&Mailbox| self.mailbox == ALL || self.mailbox == mailbox.address;
        let mut waiting = self.known().iter().filter(|mailbox| waits(mailbox));
        let mailbox = waiting.find(is_open)?;
        let given = [("address", (&mailbox.address).into())];
        let strip = banner("error", cx.text_with("mail.web.reconnectSays", &given), cx);
        let waiting = mailbox.clone();
        Some(
            strip.relative().child(
                small_button("reconnect")
                    .primary()
                    .worded(cx.text("mail.web.reconnect"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_mailbox(Some(&waiting), window, cx);
                    }))
                    .named("reconnect"),
            ),
        )
    }

    fn turn_chosen(&mut self, key: Key, cx: &mut Context<Self>) {
        if !self.chosen.remove(&key) {
            self.chosen.insert(key);
        }
        cx.notify();
    }
    /// Chooses everything from the last row that was touched to this one.
    fn choose_to(&mut self, at: usize, cx: &mut Context<Self>) {
        let from = self.cursor.unwrap_or(at);
        for at in from.min(at)..=from.max(at) {
            self.chosen.extend(self.pages.key(at));
        }
        self.cursor = Some(at);
        cx.notify();
    }

    pub(super) fn shortcut(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ows_ui::shortcuts::{Key as Shortcut, Scope};
        let key = &event.keystroke;
        if self.composer.is_none()
            && self.from.is_none()
            && self.focus.is_focused(window)
            && self.key(key, window, cx)
        {
            return cx.stop_propagation();
        }
        if self.composer.is_some()
            || event.is_held
            || key.modifiers.modified()
            || window.has_focused_input(cx)
            || window.has_active_dialog(cx)
            || window
                .context_stack()
                .iter()
                .any(|context| context.contains("Input") || context.contains("WebView"))
        {
            return;
        }
        let Some(&command) = Shortcut::ALL
            .iter()
            .find(|command| command.scope() == Scope::Mail && command.binding() == key.key)
        else {
            return;
        };
        match command {
            Shortcut::Compose => self.compose(crate::compose::Start::New, None, window, cx),
            Shortcut::SearchMail if self.from.is_none() => {
                self.search.update(cx, |field, cx| field.focus(window, cx))
            }
            Shortcut::Archive if !self.chosen.is_empty() || self.reading.is_none() => {
                let keys: Vec<_> = if self.chosen.is_empty() {
                    self.cursor
                        .and_then(|at| self.pages.key(at))
                        .into_iter()
                        .collect()
                } else {
                    self.chosen.iter().cloned().collect()
                };
                if !keys.is_empty()
                    && keys.iter().all(|key| {
                        acts(self.mailbox_of(&key.0), &self.view, false).contains(&Act::Archive)
                    })
                {
                    self.act(keys, Act::Archive, window, cx);
                }
            }
            Shortcut::Reply | Shortcut::ReplyAll | Shortcut::PassOn | Shortcut::Archive => {
                let Some(reading) = self.reading.clone() else {
                    return;
                };
                // Reading asks the mailbox for its rights and may call back into Mail.
                window.defer(cx, move |window, cx| {
                    reading.update(cx, |reading, cx| reading.shortcut(command, window, cx));
                });
            }
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    /// What a key does in the list. Answers whether it was one of the list's.
    fn key(&mut self, key: &gpui::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if key.modifiers.platform || key.modifiers.control || key.modifiers.alt {
            return false;
        }
        let at = self.cursor;
        match key.key.as_str() {
            "down" | "up" => {
                let last = self.pages.len().saturating_sub(1);
                let next = match (at, key.key.as_str()) {
                    (None, _) => 0,
                    (Some(at), "down") => (at + 1).min(last),
                    (Some(at), _) => at.saturating_sub(1),
                };
                if key.modifiers.shift {
                    self.choose_to(next, cx);
                }
                self.cursor = Some(next);
                self.scroll
                    .scroll_to_item(next, gpui::ScrollStrategy::Nearest);
                if self.reading.is_some()
                    && self.view != View::Drafts
                    && let Some(key) = self.pages.key(next)
                {
                    self.open_message(key, window, cx);
                }
            }
            "enter" => {
                if let Some(key) = at.and_then(|at| self.pages.key(at)) {
                    self.open_message(key, window, cx);
                }
            }
            "space" => {
                if let Some(key) = at.and_then(|at| self.pages.key(at)) {
                    self.turn_chosen(key, cx);
                }
            }
            "escape" if !self.chosen.is_empty() => self.chosen.clear(),
            "escape" if self.reading.is_some() => self.close_reading(window, cx),
            "backspace" | "delete" => {
                let under = at.and_then(|at| self.pages.key(at));
                let keys: Vec<_> = if self.chosen.is_empty() {
                    under.into_iter().collect()
                } else {
                    self.chosen.iter().cloned().collect()
                };
                let mailbox = keys.first().and_then(|key| self.mailbox_of(&key.0));
                if acts(mailbox, &self.view, false).contains(&Act::Trash) {
                    self.act(keys, Act::Trash, window, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Opens the message after the one that has just left, or the last one there is.
    pub(crate) fn read_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self
            .cursor
            .map(|at| at.min(self.pages.len().saturating_sub(1)));
        match at
            .and_then(|at| self.pages.key(at))
            .filter(|_| self.view != View::Drafts)
        {
            Some(key) => self.open_message(key, window, cx),
            None => self.close_reading(window, cx),
        }
    }
}

/// Which fifty of the list are on the screen: those of its first row, and the last ones at the end of the list, where
/// their first may never come to the top.
fn page(heights: &[Size<Pixels>], down: Pixels, room: Pixels) -> usize {
    let mut under = px(0.);
    let mut first = None;
    for (at, row) in heights.iter().enumerate() {
        under += row.height;
        // A row that ends where the room begins is not seen; sums of heights are off by less than a pixel.
        if first.is_none() && under > down + px(1.) {
            first = Some(at);
        }
    }
    let ends = down > px(0.) && down + room >= under - px(1.);
    let at = if ends {
        heights.len().saturating_sub(1)
    } else {
        first.unwrap_or(0)
    };
    at / PAGE
}

pub(crate) fn subject(subject: &str, cx: &App) -> SharedString {
    if subject.trim().is_empty() {
        cx.text("mail.web.noSubject")
    } else {
        subject.to_owned().into()
    }
}

/// The star of a message, which says why where the mailbox has none.
pub(crate) fn star(
    on: bool,
    title: SharedString,
    disabled: bool,
    cx: &App,
    turn: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let paint = cx.paint();
    let icon = if on { "star-fill" } else { "star" };
    let ink = if on {
        paint.warning
    } else {
        paint.on_surface_variant
    };
    div()
        .relative()
        .flex_none()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            icon_button("star", icon, title)
                .icon(glyph(icon).size(px(18.)).text_color(ink))
                .disabled(disabled)
                .on_click(turn),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_says_which_fifty_are_seen() {
        let rows = vec![gpui::size(px(0.), px(40.)); 120];
        let page = |down: f32| page(&rows, px(down), px(800.));
        assert_eq!(page(0.), 0);
        assert_eq!(page(1990.), 0);
        // The bar turns to the fifty-first row by the sum of those before it, which is not exact.
        assert_eq!(page(1999.9), 1);
        assert_eq!(page(2000.), 1);
        // The hundredth row comes no higher than here.
        assert_eq!(page(4000.), 2);
        assert_eq!(super::page(&[], px(0.), px(800.)), 0);
        assert_eq!(super::page(&rows[..10], px(0.), px(800.)), 0);
    }
}
