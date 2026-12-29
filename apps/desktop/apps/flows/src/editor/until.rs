//! The moment a step waits until: a day and a time, which the definition keeps in UTC.

use super::{Editor, form::labeled};
use crate::{
    draw::{FIELD, INSET, ROUND},
    model::expression::is_expression,
};
use gpui::{
    AppContext, Context, Div, Entity, Focusable, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    calendar::Date as Picked,
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    time_field::{HourCycle, TimeField, TimeFieldEvent, TimeFieldState, TimePrecision},
};
use jiff::civil::{Date, DateTime, Time};
use ows_ui::{
    Named, Paints, Sides, When, Words,
    parts::{row, symbol},
    pick::date_field,
};
use serde_json::{Value, json};

/// What a day that was just chosen begins with: the start of a working day.
const MORNING: Time = Time::constant(9, 0, 0, 0);

pub struct Until {
    /// The place in the definition, by which a step's fields are told from another's.
    at: String,
    day: Entity<DatePickerState>,
    time: Entity<TimeFieldState>,
    /// The time that the field and the definition had last.
    shown: Time,
    _heard: [Subscription; 2],
}

fn read(value: &Value) -> Option<DateTime> {
    value.as_str()?.trim_end_matches('Z').parse().ok()
}

impl Editor {
    pub(super) fn wait_until(
        &mut self,
        base: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = format!("{base}/at");
        let value = self.at(&at);
        let label = cx.text("flows.panel.waitUntil");
        let fault = self.fault_at(&at, cx);
        let words = json!({ "type": "string" });
        if value.as_str().is_some_and(is_expression) {
            let typed = self.words(&at, &words, None, window, cx);
            return labeled(label, typed).children(fault);
        }
        let moment = read(&value);
        let fields = self.moment(&at, moment, window, cx);
        labeled(label, fields)
            .children(self.whole(&at, &words, cx))
            .children(fault)
    }

    fn set_moment(&mut self, at: &str, day: Option<Date>, time: Time, cx: &mut Context<Self>) {
        let written = day.map(|day| {
            let moment = day.to_datetime(time);
            Value::from(format!("{}Z", moment.strftime("%Y-%m-%dT%H:%M:%S")))
        });
        if written.as_ref() != Some(&self.at(at)) {
            self.put(at, written, cx);
        }
    }

    /// The day and the time beside each other. There is no time before there is a day.
    fn moment(
        &mut self,
        at: &str,
        moment: Option<DateTime>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (date, time) = (
            moment.map(DateTime::date),
            moment.map_or(MORNING, DateTime::time),
        );
        if self.until.as_ref().is_none_or(|until| until.at != at) {
            let cycle = if cx.clock().twelve_hours {
                HourCycle::H12
            } else {
                HourCycle::H23
            };
            let day = date_field(date, window, cx);
            let field = cx.new(|cx| {
                let mut field = TimeFieldState::new(window, cx).hour_cycle(cycle);
                if time.second() != 0 {
                    field = field.precision(TimePrecision::Second);
                }
                field.set_time(time, window, cx);
                field
            });
            let (place, kept) = (at.to_owned(), at.to_owned());
            let heard = [
                cx.subscribe(&day, move |this, _, event, cx| {
                    let DatePickerEvent::Change(picked) = event;
                    let day = picked.start().map(|start| start.date());
                    let time = read(&this.at(&place)).map_or(MORNING, DateTime::time);
                    this.set_moment(&place, day, time, cx);
                }),
                cx.subscribe(&field, move |this, _, event, cx| {
                    let TimeFieldEvent::Change(time) = event;
                    if let Some(until) = &mut this.until {
                        until.shown = *time;
                    }
                    let day = read(&this.at(&kept)).map(DateTime::date);
                    if day.is_some() {
                        this.set_moment(&kept, day, *time, cx);
                    }
                }),
            ];
            self.until = Some(Until {
                at: at.to_owned(),
                day,
                time: field,
                shown: time,
                _heard: heard,
            });
        }
        let Some(until) = &mut self.until else {
            return div();
        };
        let (day, clock) = (until.day.clone(), until.time.clone());
        // Undo and another person's change come from outside the fields.
        if day.read(cx).date().start() != date {
            day.update(cx, |day, cx| day.set_date(Picked::Single(date), window, cx));
        }
        if until.shown != time {
            until.shown = time;
            clock.update(cx, |clock, cx| clock.set_time(time, window, cx));
        }
        let paint = cx.paint();
        let editable = self.is_editable();
        let line = |focused: bool| {
            if focused {
                paint.focus_ring
            } else {
                paint.line()
            }
        };
        let chosen = row()
            .relative()
            .flex_1()
            .w_0()
            .h(px(FIELD))
            .rounded(px(ROUND))
            .border_1()
            .border_color(line(day.focus_handle(cx).contains_focused(window, cx)))
            .bg(paint.surface)
            .child(
                DatePicker::new(&day)
                    .appearance(false)
                    .cleanable(true)
                    .placeholder(cx.text("flows.until.day"))
                    .accessibility_label(cx.text("flows.until.day"))
                    .disabled(!editable),
            )
            .named("until-day");
        let field = TimeField::new(&clock)
            .disabled(!editable || date.is_none())
            // Whoever only reads it reads it as well as what is typed.
            .when(!editable && date.is_some(), |field| {
                field.opacity(1.).text_color(paint.on_surface)
            })
            .w_full()
            .h(px(FIELD))
            // The parts of the time have a little room of their own.
            .ps(px(INSET - 6.))
            .text_size(px(14.))
            .rounded(px(ROUND))
            // Without a day it waits: its letters say so, on the ground of every field.
            .bg(paint.surface)
            .border_color(line(clock.focus_handle(cx).is_focused(window)));
        let sign = row().absolute().top_0().ends_at(px(INSET)).h_full();
        let sign = sign.child(symbol("schedule").size(px(18.)));
        let timed = div().relative().flex_1().w_0().child(field);
        let timed = timed.when(editable, |timed| timed.child(sign));
        row()
            .w_full()
            .gap(px(8.))
            .child(chosen)
            .child(timed.named("until-time"))
    }
}
