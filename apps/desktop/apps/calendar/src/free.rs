//! Finding a time alone: the hours of a day or a week with what is taken in them. A press puts the event there, and a
//! drag draws another length.

use crate::{
    calm::inner_first,
    hours::noted,
    lanes::SlotChosen,
    layout::{DAY, SHORTEST, View, add_days, days_of, minutes_from, snap, step},
    model::{instant, iso},
    slot::{Slot, minutes_of},
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, EventEmitter, FontWeight, Hsla, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Role, ScrollHandle,
    Window, canvas, div, pattern_slash, point, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, scroll::ScrollableElement};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ows_api::calendar::{FreebusyQuery, FreebusyQueryInput};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, When, Words,
    parts::{button, column, held, icon_button, quiet, row},
    texts::Language,
    when::offset,
};
use std::{cell::Cell, rc::Rc};

const HOUR: f32 = 48.;
const GUTTER: f32 = 64.;
/// The room for the scroll bar beside the last day.
const BAR: f32 = 12.;

pub struct Free {
    slot: Slot,
    zone: TimeZone,
    calendar: String,
    view: View,
    day: Date,
    busy: Vec<(Timestamp, Timestamp)>,
    /// The busy times could not be read.
    unknown: bool,
    asked: String,
    /// The day that is drawn on, and where the drag began and is.
    pull: Option<(usize, i32, i32)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
}
impl EventEmitter<SlotChosen> for Free {}

/// The days from one to another with their year, as a heading has them.
fn heading(first: Date, last: Date, language: Language) -> String {
    let chinese = language == Language::Chinese;
    let write = |day: Date| {
        let pattern = if chinese {
            "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}"
        } else {
            "%B %-d, %Y"
        };
        day.strftime(pattern).to_string()
    };
    let same_month = (first.year(), first.month()) == (last.year(), last.month());
    if first == last {
        write(first)
    } else if chinese {
        format!("{} \u{2013} {}", write(first), write(last))
    } else if same_month {
        let end = last.strftime("%-d, %Y");
        format!("{} \u{2013} {end}", first.strftime("%B %-d"))
    } else if first.year() == last.year() {
        format!("{} \u{2013} {}", first.strftime("%B %-d"), write(last))
    } else {
        format!("{} \u{2013} {}", write(first), write(last))
    }
}

impl Free {
    pub fn new(slot: Slot, _: &mut Context<Self>) -> Self {
        let this = Self {
            slot,
            zone: TimeZone::UTC,
            calendar: String::new(),
            view: View::Day,
            day: slot.first,
            busy: vec![],
            unknown: false,
            asked: String::new(),
            pull: None,
            bounds: Rc::default(),
            scroll: ScrollHandle::new(),
        };
        this.show_time();
        this
    }
    /// Takes the time and the calendar of the form.
    pub fn follow(&mut self, slot: Slot, zone: TimeZone, calendar: String, cx: &mut Context<Self>) {
        if slot.first != self.slot.first {
            self.day = slot.first;
        }
        let moved = slot.start != self.slot.start;
        (self.slot, self.zone, self.calendar) = (slot, zone, calendar);
        if moved {
            self.show_time();
        }
        self.read(cx);
        cx.notify();
    }
    /// The minutes of the event on its first day, and how long it is. A whole day offers an hour in the morning.
    fn span(&self) -> (i32, i32) {
        let range = self.slot.range().filter(|_| !self.slot.all_day);
        let (start, end) = range.unwrap_or((9 * 60, 10 * 60));
        (start, (end - start).max(SHORTEST))
    }
    fn show_time(&self) {
        let top = (self.span().0 as f32 / 60. - 2.).max(0.) * HOUR;
        self.scroll.set_offset(point(px(0.), px(-top)));
    }
    fn days(&self, cx: &App) -> Vec<Date> {
        days_of(self.view, self.day, cx.clock().first_day, true)
    }
    fn turn(&mut self, day: Date, cx: &mut Context<Self>) {
        self.day = day;
        self.read(cx);
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let days = self.days(cx);
        let start = |day: Date| iso(instant(day.at(0, 0, 0, 0), &self.zone));
        let (from, to) = (start(days[0]), start(add_days(days[days.len() - 1], 1)));
        let asked = format!("{} {from} {to}", self.calendar);
        if self.asked == asked {
            return;
        }
        self.asked = asked.clone();
        self.busy.clear();
        let input = FreebusyQueryInput {
            calendars: Some(vec![self.calendar.clone()]),
            from,
            to,
            time_zone: self.zone.iana_name().map(str::to_owned),
            ..Default::default()
        };
        cx.call::<FreebusyQuery>(input, move |this, answer, _| {
            if this.asked != asked {
                return;
            }
            let known = answer.ok();
            let known = known.and_then(|answer| answer.calendars.into_iter().next());
            let known = known.filter(|one| one.error.is_none());
            this.unknown = known.is_none();
            let spans = known.and_then(|one| one.busy).unwrap_or_default();
            let spans = spans.iter();
            this.busy = spans
                .filter_map(|span| Some((span.start.parse().ok()?, span.end.parse().ok()?)))
                .collect();
        });
    }

    fn choose(&mut self, day: Date, range: (i32, i32), cx: &mut Context<Self>) {
        cx.emit(SlotChosen(Slot::of(day, range)));
        cx.notify();
    }
    fn minute(&self, y: Pixels) -> i32 {
        snap(f32::from(y - self.bounds.get().top()) / HOUR * 60.)
    }
    /// What a drag comes to. One that stays where it began keeps the length.
    fn pulled(&self) -> Option<(usize, (i32, i32))> {
        let (at, from, to) = self.pull?;
        let to = if to == from { from + self.span().1 } else { to };
        Some((at, (from.min(to), from.max(to))))
    }
    fn key(&mut self, day: Date, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let by = match event.keystroke.key.as_str() {
            "up" => -SHORTEST,
            "down" => SHORTEST,
            "enter" | "space" => 0,
            _ => return,
        };
        cx.stop_propagation();
        let (start, long) = self.span();
        let start = (start + by).clamp(0, DAY - SHORTEST);
        self.choose(day, (start, start + long), cx);
    }

    fn draw_day(&self, at: usize, day: Date, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let block = |(top, bottom): (i32, i32)| {
            div()
                .absolute()
                .left_0()
                .right(px(8.))
                .top(px(top as f32 * HOUR / 60.))
                .h(px((bottom - top) as f32 * HOUR / 60.))
                .rounded(px(6.))
                .overflow_hidden()
        };
        let within = |(from, to): (i32, i32)| (from.max(0), to.min(DAY));
        let busy: Vec<_> = minutes_of(self.busy.iter().copied(), day, &self.zone)
            .into_iter()
            .map(within)
            .filter(|(top, bottom)| bottom > top)
            .map(|range| {
                let hatch = pattern_slash(paint.surface_container_highest, 6., 6.);
                block(range)
                    .bg(paint.surface_container)
                    .child(div().absolute().inset_0().bg(hatch))
                    .child(
                        div()
                            .relative()
                            .px(px(6.))
                            .py(px(2.))
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .font_weight(MEDIUM)
                            .text_color(paint.on_surface_variant)
                            .child(cx.text("calendar.busy")),
                    )
            })
            .collect();
        let chosen = match self.pulled() {
            Some((pulled, range)) => (pulled == at).then_some(range),
            None if self.slot.all_day => None,
            None => {
                let from = minutes_from(day, self.slot.from());
                Some((from, minutes_from(day, self.slot.to())))
            }
        };
        let chosen = chosen.map(within).filter(|(top, bottom)| bottom > top);
        let chosen = chosen.map(|range| {
            block(range)
                .bg(paint.on_surface.opacity(0.25))
                .border_t_2()
                .border_color(paint.outline)
                .relative()
                .absolute()
                .named("free-time")
        });
        let date = heading(day, day, cx.clock().language);
        let label = cx.text_with("calendar.chooseTime", &[("date", date.as_str().into())]);
        let ring = paint.primary;
        div()
            .id(at)
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .border_l_1()
            .border_color(paint.divider)
            .cursor_crosshair()
            .focus_visible(|column| column.border_1().border_color(ring))
            .on_key_down(cx.listener(move |this, event, _, cx| this.key(day, event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    let from = this.minute(event.position.y).min(DAY - SHORTEST);
                    this.pull = Some((at, from, from));
                    cx.notify();
                }),
            )
            .children(busy)
            .children(chosen)
            .named(format!("free {day}"))
            .into_any_element()
    }
    /// Puts it where the press began, or on what was drawn, once the button is let go.
    fn release(&mut self, days: &[Date], cx: &mut Context<Self>) {
        if let Some((at, range)) = self.pulled() {
            self.pull = None;
            self.choose(days[at], range, cx);
        }
    }
    /// Follows a drag wherever the pointer goes.
    fn draw_heard(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.pull?;
        let this = cx.entity();
        let heard = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        this.update(cx, |this, cx| {
                            let at = this.minute(event.position.y);
                            if let Some(pull) = &mut this.pull {
                                pull.2 = at;
                            }
                            cx.notify();
                        });
                    }
                });
            },
        );
        Some(div().absolute().child(heard.size_0()))
    }

    fn draw_head(&self, days: &[Date], today: Date, cx: &mut Context<Self>) -> Div {
        let week = self.view == View::Week;
        let turn = |by: i32| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
                this.turn(step(this.view, this.day, by), cx);
            })
        };
        let (before, after) = (turn(-1), turn(1));
        let to = |name: &str| {
            cx.text(&format!(
                "calendar.{name}.{}",
                if week { "week" } else { "day" }
            ))
        };
        let views = [
            (View::Day, "free-day", "calendar.view.day"),
            (View::Week, "free-week", "calendar.view.week"),
        ];
        let ink = cx.paint().on_surface_variant;
        let views = views.map(|(view, name, text)| {
            let chip = button(name).ghost().text_color(ink).min_w(px(80.));
            held(chip.label(cx.text(text)), self.view == view, cx)
                .rounded(px(8.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view = view;
                    this.turn(this.day, cx);
                }))
                .named(name)
        });
        row()
            .flex_none()
            .flex_wrap()
            .min_h(px(48.))
            .pb(px(8.))
            .gap(px(4.))
            .child(
                button("free-today")
                    .min_w(px(80.))
                    .label(cx.text("calendar.today"))
                    .on_click(cx.listener(move |this, _, _, cx| this.turn(today, cx)))
                    .named("free-today"),
            )
            .child(
                icon_button("free-before", "chevron_left", to("previous"))
                    .on_click(before)
                    .named("free-before"),
            )
            .child(
                icon_button("free-after", "chevron_right", to("next"))
                    .on_click(after)
                    .named("free-after"),
            )
            .child(
                div()
                    .ml(px(12.))
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .child(heading(days[0], days[days.len() - 1], cx.clock().language)),
            )
            .child(row().flex_none().ml_auto().children(views))
    }
}

impl Render for Free {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let clock = cx.clock().clone();
        let days = self.days(cx);
        let now = clock.now().timestamp();
        let today = self.zone.to_datetime(now).date();
        let midnight = instant(days[0].at(0, 0, 0, 0), &self.zone);
        let whole =
            |day: &Date| self.slot.all_day && (self.slot.first..=self.slot.last).contains(day);
        let names: Vec<_> = days
            .iter()
            .map(|day| {
                let on = *day == today;
                let (ground, ink): (Hsla, Hsla) = if on {
                    (paint.primary, paint.on_primary)
                } else {
                    (gpui::transparent_black(), paint.on_surface_variant)
                };
                let number = row()
                    .size(px(46.))
                    .justify_center()
                    .rounded_full()
                    .bg(ground)
                    .text_color(ink)
                    .text_size(px(26.))
                    .font_weight(FontWeight::NORMAL)
                    .child(day.day().to_string());
                let weekday = clock.weekday(day.weekday(), false).to_uppercase();
                column()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .when(on, |name| name.text_color(paint.primary))
                    .child(weekday)
                    .child(number)
                    .children(whole(day).then(|| cx.text("calendar.allDay")))
            })
            .collect();
        let names = row()
            .flex_none()
            .items_end()
            .pt(px(6.))
            .pb(px(8.))
            .pr(px(BAR))
            .border_b_1()
            .border_color(paint.divider)
            .text_size(px(11.))
            .line_height(px(16.))
            .font_weight(MEDIUM)
            .text_color(paint.on_surface_variant)
            .child(
                row()
                    .w(px(GUTTER))
                    .flex_none()
                    .justify_center()
                    .text_size(px(10.))
                    .child(offset(&self.zone, midnight)),
            )
            .children(names);
        let hours = (1..24).map(|hour| {
            div()
                .absolute()
                .right(px(8.))
                .top(px(hour as f32 * HOUR - 8.))
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .child(clock.hour(hour))
        });
        let lines = (1..24).map(|hour| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(hour as f32 * HOUR - 1.))
                .h(px(1.))
                .bg(paint.divider)
        });
        let columns: Vec<_> = days
            .iter()
            .enumerate()
            .map(|(at, day)| self.draw_day(at, *day, cx))
            .collect();
        let head = self.draw_head(&days, today, cx);
        let (bounds, beyond) = (self.bounds.clone(), days.clone());
        let grid = row()
            .items_stretch()
            .h(px(HOUR * 24.))
            .pr(px(BAR))
            .child(div().relative().w(px(GUTTER)).flex_none().children(hours))
            .child(
                row()
                    .relative()
                    .flex_1()
                    .items_stretch()
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseUpEvent, _, cx| this.release(&days, cx)),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseUpEvent, _, cx| {
                            this.release(&beyond, cx);
                        }),
                    )
                    .child(noted(move |at| bounds.set(at)))
                    .children(lines)
                    .children(columns),
            );
        let hours = div()
            .id("free-hours")
            .role(Role::Region)
            .aria_label(cx.text("calendar.timeGrid"))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(inner_first(&self.scroll))
            .child(grid);
        let hours = div().relative().flex_1().min_h_0().child(hours);
        let trouble = self.unknown.then(|| cx.text("calendar.schedule.busyError"));
        column()
            .relative()
            .size_full()
            .child(head)
            .child(names)
            .child(hours.vertical_scrollbar(&self.scroll))
            .children(trouble.map(|text| quiet(text, cx).px(px(8.)).pt(px(6.))))
            .children(self.draw_heard(cx))
            .named("free")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_heading_says_the_year_once() {
        let say = |first, last| heading(first, last, Language::English);
        let (sunday, saturday) = (date(2026, 12, 20), date(2026, 12, 26));
        assert_eq!(say(sunday, sunday), "December 20, 2026");
        assert_eq!(say(sunday, saturday), "December 20 \u{2013} 26, 2026");
        assert_eq!(
            say(date(2026, 11, 29), date(2026, 12, 5)),
            "November 29 \u{2013} December 5, 2026"
        );
        assert_eq!(
            say(date(2026, 12, 27), date(2027, 1, 2)),
            "December 27, 2026 \u{2013} January 2, 2027"
        );
    }
}
