//! Where a to-do is written down: one line, and while it is written in a field for its details, and the day and the time
//! it is due. Enter adds it and waits for the next one. The page's is in `ListCard` of `Tasks.tsx`.

use crate::{detail::time, filter::day_text};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, Render, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
};
use jiff::{
    ToSpan,
    civil::{Date, Time},
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    parts::{
        Worded, bare, bare_input, column, held, icon_button, row, small_button, symbol,
        tiny_icon_button,
    },
    pick::{Day, date_field},
    pieces::pill,
};

/// What was written.
pub struct New {
    pub title: String,
    pub notes: Option<String>,
    /// As the server takes it: a day, or a day and a time.
    pub due: Option<String>,
}
pub enum Wrote {
    Add(New),
    /// Nothing more is written.
    Closed,
}

/// The due date as the server takes it.
pub fn due(date: Date, time: Option<Time>) -> String {
    match time {
        Some(time) => format!("{date}T{}", time.strftime("%H:%M")),
        None => date.to_string(),
    }
}

pub struct Composer {
    title: Entity<InputState>,
    details: Entity<InputState>,
    day: Entity<DatePickerState>,
    date: Option<Date>,
    time: Option<Time>,
    /// More than the line is shown.
    is_open: bool,
    /// The day and the time are chosen in their fields.
    picks: bool,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Wrote> for Composer {}
impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.title.focus_handle(cx)
    }
}

impl Composer {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |hint: &str, cx: &mut Context<Self>| {
            let hint = cx.text(hint);
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let (title, details) = (field("todos.add", cx), field("todos.details", cx));
        let day = date_field(None, window, cx);
        let hear = |this: &mut Self,
                    _: &Entity<InputState>,
                    event: &InputEvent,
                    window: &mut Window,
                    cx: &mut Context<Self>| match event {
            InputEvent::PressEnter { .. } => this.add(true, window, cx),
            InputEvent::Focus => {
                this.is_open = true;
                cx.notify();
            }
            // Left with nothing in it, it is a line again. A press elsewhere leaves it as it is until the button is let
            // go: what was pressed must not move away from under the pointer.
            InputEvent::Blur if window.last_input_was_keyboard() && !this.is_used(window, cx) => {
                this.close(window, cx);
            }
            _ => cx.notify(),
        };
        let heard = vec![
            cx.subscribe_in(&title, window, hear),
            cx.subscribe_in(&details, window, hear),
            cx.subscribe_in(&day, window, |this, _, event, _, cx| {
                let DatePickerEvent::Change(value) = event;
                this.date = value.start().map(|start| start.date());
                if this.date.is_none() {
                    this.time = None;
                }
                cx.notify();
            }),
        ];
        Self {
            title,
            details,
            day,
            date: None,
            time: None,
            is_open: false,
            picks: false,
            _heard: heard,
        }
    }

    fn written(field: &Entity<InputState>, cx: &App) -> String {
        field.read(cx).value().trim().to_owned()
    }
    /// Whether closing it would lose something, or take it from under somebody's hands.
    fn is_used(&self, window: &Window, cx: &App) -> bool {
        let writes = |field: &Entity<InputState>| {
            field.focus_handle(cx).is_focused(window) || !Self::written(field, cx).is_empty()
        };
        self.picks || self.date.is_some() || writes(&self.title) || writes(&self.details)
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.focus_handle(cx).focus(window, cx);
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.title, &self.details] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.choose(None, window, cx);
        self.picks = false;
    }
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        if self.is_open {
            self.is_open = false;
            // The field would open it again.
            for field in [&self.title, &self.details] {
                if field.focus_handle(cx).is_focused(window) {
                    window.blur(cx);
                }
            }
            cx.emit(Wrote::Closed);
        }
        cx.notify();
    }
    fn choose(&mut self, date: Option<Date>, window: &mut Window, cx: &mut Context<Self>) {
        self.date = date;
        if date.is_none() {
            self.time = None;
        }
        self.day.update(cx, |day, cx| {
            day.set_date(Picked::Single(date), window, cx);
        });
        cx.notify();
    }

    fn add(&mut self, goes_on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let title = Self::written(&self.title, cx);
        if title.is_empty() {
            return;
        }
        let new = New {
            title,
            notes: Some(Self::written(&self.details, cx)).filter(|notes| !notes.is_empty()),
            due: self.date.map(|date| due(date, self.time)),
        };
        cx.emit(Wrote::Add(new));
        if goes_on {
            self.clear(window, cx);
            self.focus(window, cx);
        } else {
            self.close(window, cx);
        }
    }

    /// Today and tomorrow at once, or the day that was chosen, and the fields for any other.
    fn draw_when(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let paint = cx.paint();
        let picks = held(
            icon_button("date-time", "schedule", cx.text("todos.addDateTime")),
            self.picks,
            cx,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.picks = !this.picks;
            if !this.picks {
                this.focus(window, cx);
            }
            cx.notify();
        }))
        .named("date-time");
        let mut parts = vec![];
        if self.picks {
            let this = cx.entity();
            let day = Day::new(&self.day)
                .small()
                .cleanable(true)
                .placeholder(cx.text("todos.dueDate"))
                .accessibility_label(cx.text("todos.dueDate"));
            let day = div().relative().w(px(168.)).child(day).named("new-day");
            let none = Some(cx.text("todos.noTime"));
            let time = time("new-time", self.time, none, move |time, window, cx| {
                this.update(cx, |this, cx| {
                    // A time alone is meant for today.
                    if time.is_some() && this.date.is_none() {
                        this.choose(Some(cx.clock().now().date()), window, cx);
                    }
                    this.time = time;
                    cx.notify();
                });
            });
            parts.extend([day.into_any_element(), time.into_any_element()]);
        } else if let Some(date) = self.date {
            let when = day_text(date, self.time, cx);
            let clear = tiny_icon_button("clear-due", "close", cx.text("todos.clearDue"))
                .size(px(20.))
                .on_click(cx.listener(|this, _, window, cx| this.choose(None, window, cx)))
                .named("clear-due");
            let chosen = row()
                .relative()
                .h(px(28.))
                .ps(px(10.))
                .pe(px(4.))
                .gap(px(4.))
                .rounded(px(14.))
                .bg(paint.secondary_container)
                .text_color(paint.on_secondary_container)
                .text_size(px(12.))
                .says(when)
                .child(clear)
                .named("new-due");
            parts.push(chosen.into_any_element());
        } else {
            let today = cx.clock().now().date();
            let days = [
                ("today", today),
                ("tomorrow", today.saturating_add(1.day())),
            ];
            parts.extend(days.map(|(name, date)| {
                pill(name, false, cx)
                    .h(px(28.))
                    .worded(cx.text(&format!("todos.{name}")))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose(Some(date), window, cx);
                    }))
                    .named(format!("due {name}"))
                    .into_any_element()
            }));
        }
        parts.push(picks.into_any_element());
        parts
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let field = |state, cx: &App| bare_input(state, cx).appearance(false);
        let writes = [&self.title, &self.details];
        let writes = writes.map(|field| field.focus_handle(cx).is_focused(window));
        let line = row()
            .relative()
            .h(px(38.))
            .ps(px(17.))
            .pe(px(4.))
            .gap(px(1.))
            .child(symbol("add").size(px(20.)).text_color(paint.primary))
            .child(
                field(&self.title, cx)
                    .text_size(px(14.))
                    .when(self.is_open, |field| field.font_weight(MEDIUM)),
            )
            .named("add");
        let more = self.is_open.then(|| {
            let empty = Self::written(&self.title, cx).is_empty();
            let end = row()
                .flex_1()
                .justify_to_end()
                .gap(px(6.))
                .child(
                    bare(small_button("add-cancel"), cx)
                        .worded(cx.text("ui.cancel"))
                        .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                        .named("add-cancel"),
                )
                .child(
                    small_button("add-save")
                        .primary()
                        .disabled(empty)
                        .worded(cx.text("todos.save"))
                        .on_click(cx.listener(|this, _, window, cx| this.add(false, window, cx)))
                        .named("add-save"),
                );
            let details = field(&self.details, cx).text_size(px(13.));
            column()
                .pb(px(8.))
                .child(
                    row()
                        .relative()
                        .h(px(30.))
                        .ps(px(20.))
                        .pe(px(4.))
                        .gap(px(4.))
                        .text_color(paint.on_surface_variant)
                        .child(symbol("notes").size(px(14.)).flex_none())
                        .child(details)
                        .named("add-details"),
                )
                .child(
                    row()
                        .flex_wrap()
                        .pt(px(4.))
                        .ps(px(48.))
                        .pe(px(8.))
                        .gap(px(6.))
                        .children(self.draw_when(cx))
                        .child(end),
                )
        });
        column()
            .id("composer")
            .w_full()
            .rounded(px(6.))
            .border_1()
            .map(|frame| match writes.contains(&true) || self.is_open {
                true => frame.border_color(paint.focus_ring),
                // It is what is done here most: a field, though a quiet one.
                false => frame
                    .border_color(gpui::transparent_black())
                    .bg(paint.surface_container)
                    .hover(|frame| frame.bg(paint.surface_container_high)),
            })
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close(window, cx);
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.is_open && !this.is_used(window, cx) {
                        this.close(window, cx);
                    }
                }),
            )
            .child(line)
            .children(more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, time};

    #[test]
    fn a_day_is_sent_with_its_time() {
        let day = date(2026, 12, 25);
        assert_eq!(due(day, None), "2026-12-25");
        assert_eq!(due(day, Some(time(9, 30, 0, 0))), "2026-12-25T09:30");
    }
}
