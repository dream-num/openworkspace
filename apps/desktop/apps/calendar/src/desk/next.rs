//! The two smallest: the date with what is left of the day as a column, and the event to be ready for over the day as a
//! ribbon.

use super::{
    agenda::{AgendaDay, HOUR, ribbon},
    ink::mark,
    tile::{Agenda, Scene, day_route},
    words,
};
use gpui::{AnyElement, App, Context, Div, IntoElement, SharedString, div, prelude::*};
use jiff::civil::Date;
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    desk::{does, figure, kicker, mixed, says, title, u},
    parts::{column, row},
};

/// How wide and high the column of the smallest is.
const COLUMN: (f32, f32) = (44., 68.);

impl Agenda {
    pub(super) fn draw_today(&self, scene: &Scene, cx: &mut Context<Self>) -> Div {
        let (frame, tints) = (self.frame, scene.tints);
        let days = scene.days();
        let day = &days[0];
        let left = day.events.iter();
        let left = left
            .filter(|one| one.all_day || one.end > scene.now)
            .count();
        let label = cx.text_with(
            "calendar.desk.left",
            &[
                ("date", words::day(day.date, cx).into()),
                ("count", left.into()),
            ],
        );
        let blocks = ribbon(day, scene.now).blocks.into_iter().map(|block| {
            let high = (block.length * COLUMN.1).max(4.);
            div()
                .absolute()
                .starts_at(u(5.))
                .ends_at(u(5.))
                .top(u(block.start * COLUMN.1))
                .h(u(high))
                .rounded(u(4.))
                .bg(mark(block.color))
                .when(block.past, |part| part.opacity(0.38))
        });
        // The whole card leads to the calendar, not only what is written on it.
        let whole = self
            .leads("today", label, Route::of(["calendar"]), cx)
            .flex_1()
            .m(u(-10.))
            .rounded(u(16.))
            .flex()
            .items_center()
            .justify_center()
            .gap(u(16.))
            .child(
                column()
                    .items_center()
                    .min_w(u(60.))
                    .child(name_of(day.date, cx))
                    .child(row().w(u(58.)).justify_center().child(figure(
                        day.date.day().to_string(),
                        58.,
                        &frame,
                    ))),
            )
            .when(!frame.compact, |whole| {
                whole.child(
                    div()
                        .relative()
                        .flex_none()
                        .w(u(COLUMN.0))
                        .h(u(COLUMN.1))
                        .rounded(u(12.))
                        .bg(tints.fill)
                        .child(
                            div()
                                .absolute()
                                .size_full()
                                .overflow_hidden()
                                .children(blocks),
                        )
                        // Its corners are round also over a block: nothing cuts one off here but the card's own ground.
                        .child(
                            div()
                                .absolute()
                                .inset(u(-3.))
                                .rounded(u(15.))
                                .border(u(3.))
                                .border_color(tints.tile),
                        ),
                )
            });
        div().along().flex_1().min_h_0().child(whole.named("today"))
    }

    pub(super) fn draw_next(&self, scene: &Scene, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (frame, tints, now) = (self.frame, scene.tints, scene.now);
        let days = scene.days();
        let next = scene.next.as_ref();
        let on = |day: &&AgendaDay| {
            next.is_some_and(|next| next.start < day.end && next.end > day.start)
        };
        let day = days.iter().find(on).unwrap_or(&days[0]);
        let others = days[0].events.iter().filter(|one| {
            !one.all_day && one.start > now && next.is_none_or(|next| next.id != one.id)
        });
        let left = others.count();
        let above = match next {
            Some(next) => words::until(next, now, &scene.zone, cx),
            None => words::weekday(day.date, cx).into(),
        };
        let asked = next.filter(|next| next.invited && next.response.is_none());
        // Above the two answers the title has the lines that fit, and the time is left out before it would touch them:
        // "in 30 min." says it too.
        let told = match asked {
            Some(_) if frame.compact => frame.room().1 - 4. - self.high_of_answers(cx),
            _ => f32::INFINITY,
        };
        let lines = match told {
            _ if !frame.compact => 1,
            ..96. => 1,
            ..118. => 2,
            _ => 3,
        };
        let words = column()
            .flex_1()
            .min_w_0()
            .child(kicker(above, &tints))
            .child(match next {
                Some(next) => row().min_w_0().mt(u(3.)).child(
                    self.title("next", next, cx)
                        .child(title(next.title.clone(), lines, &frame))
                        .named("next"),
                ),
                None => title(cx.text("calendar.desk.none"), 3, &frame).mt(u(3.)),
            })
            .children(next.filter(|_| told >= 74.).map(|next| {
                let more = match &next.location {
                    _ if frame.compact => None,
                    Some(place) => Some(place.clone()),
                    None => (left > 0).then(|| {
                        cx.text_with("calendar.desk.leftToday", &[("count", left.into())])
                    }),
                };
                row()
                    .min_w_0()
                    .gap(u(10.))
                    .child(self.time(next, &tints, tints.soft, cx))
                    .children(more.map(|more| {
                        says(more, 1, 13., 18.)
                            .text_color(tints.soft)
                            .named("next-more")
                    }))
            }));
        let date = self
            .leads("date", words::day(day.date, cx), day_route(day.date), cx)
            .flex_none()
            .w(u(70.))
            .flex()
            .flex_col()
            .items_to_end()
            .gap(u(5.))
            .child(name_of(day.date, cx))
            .child(figure(day.date.day().to_string(), 70., &frame))
            .named("date");
        let top = div()
            .along()
            .flex_1()
            .min_h_0()
            .gap(u(16.))
            .child(words)
            .when(!frame.compact, |top| top.child(date));
        let below = if asked.is_some() || scene.room.is_some() {
            does(&frame)
                .when(asked.is_some() && frame.compact, |below| below.pt(u(4.)))
                .children(asked.map(|next| self.answer(next, false, scene.room.is_some(), cx)))
                .children(scene.room.as_ref().map(|room| self.join(room, false, cx)))
        } else {
            self.draw_ribbon(scene, day, cx)
        };
        vec![top.into_any_element(), below.into_any_element()]
    }

    /// The day over its hours, with the next event standing out.
    fn draw_ribbon(&self, scene: &Scene, day: &AgendaDay, cx: &App) -> Div {
        let (frame, tints) = (self.frame, scene.tints);
        let wide = frame.room().0;
        let shown = ribbon(day, scene.now);
        let next = scene.next.as_ref().map(|next| next.id.as_str());
        let (high, inset, round) = if frame.compact {
            (24., 5., 4.)
        } else {
            (32., 7., 4.)
        };
        // The next one lies over the others.
        let (over, under): (Vec<_>, Vec<_>) =
            (shown.blocks.iter()).partition(|one| Some(one.id.as_str()) == next);
        let blocks = under.into_iter().chain(over).map(|block| {
            let is_next = Some(block.id.as_str()) == next;
            let color = mark(block.color);
            div()
                .absolute()
                .starts_at(u(block.start * wide))
                .w(u((block.length * wide - 2.).max(6.)))
                .map(|part| {
                    if is_next {
                        part.top_0().bottom_0().rounded(u(8.)).bg(color)
                    } else {
                        part.top(u(inset))
                            .bottom(u(inset))
                            .rounded(u(round))
                            .bg(mixed(color, 0.66, tints.tile))
                    }
                })
                .when(block.past, |part| part.opacity(0.38))
        });
        let line = shown.now.map(|now| {
            div()
                .absolute()
                .starts_at(u(now * wide - 1.))
                .top(u(-5.))
                .bottom(u(-5.))
                .w(u(2.))
                .rounded(u(1.))
                .bg(tints.on)
                .child(
                    div()
                        .absolute()
                        .starts_at(u(-3.))
                        .top(u(-3.))
                        .size(u(8.))
                        .rounded_full()
                        .bg(tints.on),
                )
        });
        let hour = |at: i64| (at - day.start + HOUR / 2).div_euclid(HOUR);
        let (first, last) = (hour(shown.from), hour(shown.to));
        let step = match last - first {
            15.. => 4,
            9.. => 3,
            _ => 2,
        };
        let marks: Vec<_> = ((first..=last).step_by(step))
            .map(|hour| {
                let at = (hour - first) as f32 / (last - first) as f32 * wide;
                (at, words::hour(hour, cx))
            })
            .collect();
        let marks = marks.into_iter().map(|(at, name)| {
            // A mark stands in the middle of its place, and at the ends beside it.
            let place = div().absolute().top_0().along();
            if at <= 0. {
                place.at_start()
            } else if at >= wide {
                place.at_end()
            } else {
                place.starts_at(u(at - 40.)).w(u(80.)).justify_center()
            }
            .says(name)
        });
        column()
            .flex_none()
            .gap(u(6.))
            .child(
                div()
                    .relative()
                    .h(u(high))
                    .rounded(u(8.))
                    .bg(tints.fill)
                    .children(blocks)
                    .children(line),
            )
            .child(
                div()
                    .relative()
                    .h(u(16.))
                    .text_size(u(13.))
                    .line_height(u(18.))
                    .text_color(tints.soft)
                    .children(marks),
            )
            .named("ribbon")
    }
}

/// The day of the week over a date.
fn name_of(date: Date, cx: &App) -> Div {
    let name: SharedString = words::short(date, cx).into();
    div()
        .flex_none()
        .text_size(u(13.))
        .line_height(u(18.))
        .font_weight(MEDIUM)
        .text_color(cx.paint().error)
        .says(name)
}
