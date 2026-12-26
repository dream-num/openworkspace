//! The list of messages: one line each while nothing is open, and three beside an open conversation or in a small
//! window.

mod rows;

use crate::{
    Mail, View,
    act::{Act, acts},
    known::Mailbox,
    mailboxes::{ALL, waits},
    pages::Key,
    side::able,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, IntoElement, SharedString, Window, div, prelude::*,
    px,
};
use gpui_component::{
    Disableable, Selectable, button::ButtonVariants, checkbox::Checkbox, menu::DropdownMenu,
};
use ows_ui::{
    Loaded, Named, Paints, Route, Words,
    pane::Room,
    parts::{
        Worded, banner, button, column, empty, failed, glyph, heading, icon_button, icon_mark,
        main_head, quiet, row, small_button, waiting_rows,
    },
    pieces,
    workspace::open_in_browser,
};

/// The assistant's panel beside the mail.
pub(crate) const PANEL: Room = Room {
    least: 300.,
    usual: 320.,
    most: 560.,
    content: 360.,
};
/// The least in which one line holds the sender, the subject, the files and the time.
const LINE: f32 = 640.;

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
        let narrow = self.reading.is_some();
        let narrow = narrow || self.list_at.room().is_some_and(|room| room < px(LINE));
        let list = column()
            .size_full()
            .min_w_0()
            .children(self.draw_notes(cx))
            .child(self.draw_rows(narrow, cx));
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
        let ways = status.connect.as_deref().unwrap_or_default();
        let connects = ways.iter().any(|way| way.available);
        let (title, lead) = if connects {
            ("mail.web.noMailbox", cx.text("mail.web.noMailboxConnect"))
        } else if status.ready {
            ("mail.web.noMailbox", cx.text("mail.web.noMailboxHint"))
        } else if let Some(reason) = &status.reason {
            ("mail.web.notReady", reason.clone().into())
        } else if status.self_hosted {
            ("mail.web.notSetUp", cx.text("mail.web.serverMissing"))
        } else {
            ("mail.web.notSetUp", cx.text("mail.web.hostingUnavailable"))
        };
        let add = connects.then(|| {
            button("add-first")
                .primary()
                .icon(glyph("open_in_new").size(px(18.)))
                .label(cx.text("mail.add.add"))
                .on_click(|_, _, cx| {
                    open_in_browser(&Route::of(["mail"]).with("setup", "1"), cx);
                })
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
        let many = self.chosen.len();
        let head = main_head(cx).children(self.draw_choose_all(cx));
        // What is chosen takes the place of the list's name, and what can be done with it stands beside it: the rows
        // stay where they are when the first is ticked.
        let head = if many > 0 {
            head.bg(cx.paint().primary_container.opacity(0.4))
                .child(
                    heading(cx.text_with("mail.files.chosen", &[("count", many.into())]))
                        .flex_none(),
                )
                .child(self.draw_acts(cx))
        } else {
            head.child(
                div()
                    .max_w(px(260.))
                    .min_w_0()
                    .child(heading(self.title(cx))),
            )
            .children((self.pages.is_known()).then(|| quiet(self.pages.total().to_string(), cx)))
        };
        head.child(div().flex_1())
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
            .child(
                icon_button("refresh", "refresh", cx.text("mail.web.refresh"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.read(cx);
                        this.refresh(cx);
                    }))
                    .named("refresh"),
            )
    }

    /// The box over those of the rows, which chooses all that are here or none.
    fn draw_choose_all(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.pages.len() == 0 {
            return None;
        }
        let many = self.chosen.len();
        let here = self.pages.here().count();
        let all = Checkbox::new("choose-all")
            .accessibility_label(cx.text("mail.files.selectPage"))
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
        Some(div().relative().flex_none().child(all).named("choose-all"))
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
        let labels = mailbox.is_some_and(|mailbox| able(mailbox, "labels").is_ok());
        let buttons = acts(mailbox, &self.view, unread).into_iter().map(|act| {
            let (name, icon, text) = act.looks();
            icon_button(name, icon, cx.text(text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(this.chosen.iter().cloned().collect(), act, window, cx);
                }))
                .named(format!("all {name}"))
        });
        let buttons: Vec<_> = buttons.collect();
        let mail = cx.entity();
        let label = (labels && self.mailbox != ALL).then(|| {
            let chosen: Vec<_> = self.chosen.iter().map(|key| key.1.clone()).collect();
            let carried = self
                .pages
                .here()
                .filter(|(_, message)| chosen.contains(&message.id));
            let carried: Vec<_> = carried
                .map(|(_, message)| message.labels.clone().unwrap_or_default())
                .collect();
            div().relative().named("all label").child(
                icon_button("label", "label", cx.text("mail.label.labels")).dropdown_menu(
                    move |menu, _, cx| {
                        Self::label_menu(&mail, chosen.clone(), carried.clone(), menu, cx)
                    },
                ),
            )
        });
        row()
            .flex_none()
            .gap(px(4.))
            .children(buttons)
            .children(label)
            .child(
                icon_button("clear", "close", cx.text("mail.files.clear"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.chosen.clear();
                        cx.notify();
                    }))
                    .named("clear"),
            )
    }

    fn draw_notes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        let is_open = |mailbox: &&Mailbox| self.mailbox == ALL || self.mailbox == mailbox.address;
        let mut waiting = self.known().iter().filter(|mailbox| waits(mailbox));
        if let Some(mailbox) = waiting.find(is_open) {
            let given = [("address", (&mailbox.address).into())];
            let strip = banner("error", cx.text_with("mail.web.reconnectSays", &given), cx);
            out.push(
                strip
                    .relative()
                    .child(
                        small_button("reconnect")
                            .icon(glyph("open_in_new").size(px(16.)))
                            .worded(cx.text("mail.web.reconnect"))
                            .on_click(|_, _, cx| {
                                open_in_browser(&Route::of(["mail"]).with("setup", "1"), cx);
                            })
                            .named("reconnect"),
                    )
                    .into_any_element(),
            );
        }
        let note = match self.view {
            View::Trash => Some("mail.web.trashNote"),
            View::Spam => Some("mail.web.spamNote"),
            _ => None,
        };
        out.extend(note.map(|note| banner("info", cx.text(note), cx).into_any_element()));
        out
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
