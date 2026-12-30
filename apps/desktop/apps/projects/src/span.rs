//! From when until when: two days and two times. Moving the beginning keeps how long it takes.

use gpui::{
    App, Context, Entity, EventEmitter, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    calendar::Date as Chosen,
    date_picker::{DatePickerEvent, DatePickerState},
    menu::DropdownMenu,
};
use jiff::{
    SignedDuration,
    civil::{Date, DateTime, Time},
};
use ows_ui::{
    Named, Paints, When, Words,
    parts::{button, column, holds, menu_choice, quiet, row},
    pick::{Day, date_field},
};

/// Another time is chosen.
pub struct Moved;

pub struct Span {
    /// Said in the names of its fields, so that two of them on one screen can be told apart.
    name: &'static str,
    first: Entity<DatePickerState>,
    last: Entity<DatePickerState>,
    start: Option<Time>,
    end: Option<Time>,
    /// How long something takes that had no time before.
    hours: i64,
    /// What stood here before the last choice: a field that says it changed holds the new day already.
    before: Option<(DateTime, DateTime)>,
    /// Nothing can be chosen at this moment.
    pub closed: bool,
    _heard: [Subscription; 2],
}
impl EventEmitter<Moved> for Span {}

/// Where the end goes when the beginning moves.
pub fn moved(before: Option<(DateTime, DateTime)>, start: DateTime, hours: i64) -> DateTime {
    let long = before
        .filter(|(start, end)| end > start)
        .map(|(start, end)| end.duration_since(start));
    let long = long.unwrap_or_else(|| SignedDuration::from_hours(hours));
    start.checked_add(long).unwrap_or(start)
}

impl Span {
    pub fn new(
        name: &'static str,
        value: Option<(DateTime, DateTime)>,
        hours: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = date_field(None, window, cx);
        let last = date_field(None, window, cx);
        let heard = [
            cx.subscribe_in(
                &first,
                window,
                |this, _, event: &DatePickerEvent, window, cx| {
                    let DatePickerEvent::Change(day) = event;
                    let day = day.start().map(|day| day.date());
                    let time = this.start.unwrap_or(Time::constant(9, 0, 0, 0));
                    this.begin(day.map(|day| day.to_datetime(time)), window, cx);
                },
            ),
            cx.subscribe_in(&last, window, |this, _, _: &DatePickerEvent, _, cx| {
                this.end = this.end.or(Some(Time::constant(18, 0, 0, 0)));
                this.before = this.value(cx);
                cx.emit(Moved);
                cx.notify();
            }),
        ];
        let mut span = Self {
            name,
            first,
            last,
            start: None,
            end: None,
            hours,
            before: None,
            closed: false,
            _heard: heard,
        };
        span.set(value, window, cx);
        span
    }
    fn day(state: &Entity<DatePickerState>, cx: &App) -> Option<Date> {
        state.read(cx).date().start()
    }
    fn begins(&self, cx: &App) -> Option<DateTime> {
        Some(Self::day(&self.first, cx)?.to_datetime(self.start?))
    }
    fn ends(&self, cx: &App) -> Option<DateTime> {
        Some(Self::day(&self.last, cx)?.to_datetime(self.end?))
    }
    pub fn value(&self, cx: &App) -> Option<(DateTime, DateTime)> {
        self.begins(cx)
            .zip(self.ends(cx))
            .filter(|(start, end)| end > start)
    }
    /// Nothing is chosen at all, which is an answer as well.
    pub fn is_empty(&self, cx: &App) -> bool {
        Self::day(&self.first, cx).is_none() && Self::day(&self.last, cx).is_none()
    }
    pub fn is_wrong(&self, cx: &App) -> bool {
        !self.is_empty(cx) && self.value(cx).is_none()
    }
    pub fn set(
        &mut self,
        value: Option<(DateTime, DateTime)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (state, day) in [
            (&self.first, value.map(|(start, _)| start.date())),
            (&self.last, value.map(|(_, end)| end.date())),
        ] {
            state.update(cx, |state, cx| {
                state.set_date(Chosen::Single(day), window, cx)
            });
        }
        self.start = value.map(|(start, _)| start.time());
        self.end = value.map(|(_, end)| end.time());
        self.before = value;
        cx.emit(Moved);
        cx.notify();
    }
    fn choose(&mut self, last: bool, time: Time, window: &mut Window, cx: &mut Context<Self>) {
        if last {
            self.end = Some(time);
            self.before = self.value(cx);
            cx.emit(Moved);
            cx.notify();
        } else if let Some(day) = Self::day(&self.first, cx) {
            self.begin(Some(day.to_datetime(time)), window, cx);
        }
    }
    pub fn begin(&mut self, start: Option<DateTime>, window: &mut Window, cx: &mut Context<Self>) {
        let value = start.map(|start| (start, moved(self.before, start, self.hours)));
        self.set(value, window, cx);
    }
}
impl Render for Span {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let edge = |last: bool, cx: &mut Context<Self>| {
            let (day, time, label) = if last {
                (&self.last, self.end, "projects.plan.to")
            } else {
                (&self.first, self.start, "projects.plan.from")
            };
            let this = cx.entity().downgrade();
            let choose = move |time: Time, window: &mut Window, cx: &mut App| {
                let _ = this.update(cx, |this, cx| this.choose(last, time, window, cx));
            };
            let (end, spoken) = if last {
                ("end", ["projects.plan.endDate", "projects.plan.end"])
            } else {
                ("start", ["projects.plan.startDate", "projects.plan.start"])
            };
            // A time belongs to a day, and is chosen after it.
            let is_off = self.closed || Self::day(day, cx).is_none();
            let field = Day::new(day)
                .cleanable(!self.closed)
                .disabled(self.closed)
                .accessibility_label(cx.text(spoken[0]));
            let id = format!("{} {end} time", self.name);
            row()
                .gap(px(8.))
                .child(quiet(cx.text(label), cx).flex_none().w(px(36.)))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(field)
                        .named(format!("{} {end} day", self.name)),
                )
                .child(
                    div()
                        .relative()
                        .w(relative(0.36))
                        .flex_none()
                        .child(times(&id, time, is_off, cx.text(spoken[1]), choose, cx))
                        .named(id),
                )
        };
        column()
            .gap(px(8.))
            .child(edge(false, cx))
            .child(edge(true, cx))
    }
}
/// A field that holds a time of the day and offers the half hours.
fn times(
    id: &str,
    value: Option<Time>,
    is_off: bool,
    spoken: SharedString,
    chosen: impl Fn(Time, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> impl IntoElement {
    let shown = value.map_or_else(|| "--:--".into(), |time| cx.clock().time_as(time));
    holds(button(SharedString::from(format!("choose {id}"))), shown)
        .w_full()
        .justify_between()
        .bg(cx.paint().surface)
        .accessibility_label(spoken)
        .disabled(is_off)
        .dropdown_menu(move |menu, _, cx| {
            let half_hours = (0..48).map(|half| Time::constant(half / 2, half % 2 * 30, 0, 0));
            half_hours.fold(menu.scrollable(true).max_h(px(280.)), |menu, time| {
                let (chosen, words) = (chosen.clone(), cx.clock().time_as(time));
                let name = format!("time {}", time.strftime("%H:%M"));
                menu.item(
                    menu_choice(name, words, Some(time) == value)
                        .on_click(move |_, window, cx| chosen(time, window, cx)),
                )
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    #[test]
    fn moving_the_beginning_keeps_the_length() {
        let start = datetime(2026, 3, 2, 9, 0, 0, 0);
        let end = datetime(2026, 3, 3, 10, 30, 0, 0);
        let later = datetime(2026, 3, 9, 14, 0, 0, 0);
        let until = datetime(2026, 3, 10, 15, 30, 0, 0);
        assert_eq!(moved(Some((start, end)), later, 1), until);
        // Without an end before, it takes as long as such a thing does.
        assert_eq!(moved(None, later, 1), datetime(2026, 3, 9, 15, 0, 0, 0));
        assert_eq!(
            moved(Some((end, start)), later, 2),
            datetime(2026, 3, 9, 16, 0, 0, 0)
        );
    }
}
