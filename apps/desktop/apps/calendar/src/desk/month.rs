//! The month as dots. A press shows that day beside it.

use super::{
    agenda::start_of,
    ink::{Tabular, mark, panel},
    tile::{Agenda, Scene, day_route},
    words,
};
use crate::layout::{add_days, month_days};
use gpui::{BoxShadow, Context, Div, Role, SharedString, Stateful, div, point, prelude::*, px};
use jiff::{ToSpan, civil::Date};
use ows_ui::{
    MEDIUM, Named, Route, Sides, When, Words,
    desk::{title, u},
    parts::{column, row},
};

impl Agenda {
    /// `leads` where there is no room for a day beside it: a press goes to the calendar then.
    pub(super) fn draw_month(&self, scene: &Scene, leads: bool, cx: &mut Context<Self>) -> Div {
        let (frame, tints) = (self.frame, scene.tints);
        let shown = self.month.unwrap_or(scene.today);
        let dates = month_days(shown, cx.clock().first_day);
        let name: SharedString = cx.clock().month_of(shown, true).into();
        let route = Route::of(["calendar", "month", shown.to_string().as_str()]);
        let step = |id: &'static str, icon: &'static str, text: &str, by: i64| {
            let label = cx.text(text);
            self.round(id, icon, label.clone(), label, &tints)
                .on_click(cx.listener(move |tile, _, _, cx| tile.turn(by, cx)))
        };
        let head = row()
            .flex_none()
            .min_h(u(32.))
            .gap(u(4.))
            .child(
                self.leads("month", name.clone(), route, cx)
                    .flex_1()
                    .min_w_0()
                    .ps(u(10.))
                    .hover(|name| name.underline())
                    .child(title(name, 1, &frame))
                    .named("month"),
            )
            .child(step(
                "month-before",
                "chevron_left",
                "calendar.desk.monthBefore",
                -1,
            ))
            .child(step(
                "month-after",
                "chevron_right",
                "calendar.desk.monthAfter",
                1,
            ));
        let letters = dates.iter().take(7).map(|date| {
            row()
                .flex_1()
                .justify_center()
                .text_size(u(13.))
                .line_height(u(18.))
                .text_color(tints.soft)
                .child(words::letter(date.weekday(), cx))
        });
        let letters = row().flex_none().children(letters);
        let weeks: Vec<_> = (dates.chunks(7))
            .map(|week| {
                let days = week.iter().map(|date| {
                    let place = div().along().flex_1().min_w_0();
                    let inside = date.first_of_month() == shown.first_of_month();
                    place.when(inside, |place| {
                        place.child(self.draw_cell(scene, *date, leads, cx).size_full())
                    })
                });
                div().along().flex_1().min_h_0().children(days)
            })
            .collect();
        column()
            .min_w_0()
            .min_h_0()
            .gap(u(6.))
            .child(head)
            .child(column().flex_1().min_h_0().child(letters).children(weeks))
    }

    fn draw_cell(
        &self,
        scene: &Scene,
        date: Date,
        leads: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tints = scene.tints;
        let (from, to) = (
            start_of(date, &scene.zone),
            start_of(add_days(date, 1), &scene.zone),
        );
        let held = (scene.events.iter()).filter(|one| one.start < to && one.end > from);
        let held: Vec<_> = held.map(|one| one.color).collect();
        let label = cx.text_with(
            "calendar.desk.day",
            &[
                ("date", words::day(date, cx).into()),
                ("count", held.len().into()),
            ],
        );
        let (past, today) = (date < scene.today, date == scene.today);
        let chosen = !leads && date == self.chosen.unwrap_or(scene.today);
        let id = SharedString::from(format!("cell {date}"));
        let cell = if leads {
            self.leads(id.clone(), label, day_route(date), cx)
        } else {
            div()
                .id(id.clone())
                .role(Role::Button)
                .aria_label(label)
                .aria_selected(chosen)
                .relative()
                .when(!tints.sample, |cell| cell.tab_index(0))
                .cursor_pointer()
                .on_click(cx.listener(move |tile, _, _, cx| {
                    tile.chosen = Some(date);
                    tile.adding = None;
                    cx.notify();
                }))
        };
        let group = id.clone();
        // The ring of the chosen day lies inside of its circle.
        let ring = BoxShadow {
            color: tints.mark,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(2.),
            inset: true,
        };
        cell.group(group.clone())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(u(2.))
            .child(
                row()
                    .relative()
                    .flex_none()
                    .justify_center()
                    .size(u(32.))
                    .rounded_full()
                    .tabular()
                    .when(past, |day| day.text_color(tints.soft))
                    .map(|day| {
                        if today {
                            day.bg(panel(self.frame.color))
                                .text_color(gpui::white())
                                .font_weight(MEDIUM)
                        } else {
                            day.group_hover(group, move |day| day.bg(tints.press))
                        }
                    })
                    .when(chosen, |day| day.shadow(vec![ring]))
                    .child(words::number_of(date, cx)),
            )
            .child(
                row()
                    .flex_none()
                    .h(u(6.))
                    .gap(u(3.))
                    .children((held.iter().take(3)).map(|color| {
                        div()
                            .size(u(5.))
                            .rounded_full()
                            .bg(mark(*color))
                            .when(past, |dot| dot.opacity(0.6))
                    })),
            )
            .named(id)
    }

    fn turn(&mut self, by: i64, cx: &mut Context<Self>) {
        let shown = self.month.unwrap_or_else(|| cx.clock().now().date());
        self.month = Some(shown.first_of_month().saturating_add(by.months()));
        self.reach(cx);
        cx.notify();
    }
}
