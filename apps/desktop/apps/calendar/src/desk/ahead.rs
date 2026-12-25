//! The days ahead side by side. Today stands on the app's color, and the days after it follow.

use super::{
    agenda::{AgendaDay, AgendaEvent},
    ink::{Tabular, mark, on_panel},
    tile::{Agenda, Scene, day_route},
    words,
};
use gpui::{Context, Div, Role, SharedString, Stateful, div, prelude::*};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    MEDIUM, Named, Words,
    cut::cut,
    desk::{Tints, Write, says, title, u},
    parts::{column, row, symbol},
};

impl Agenda {
    pub(super) fn draw_ahead(
        &self,
        scene: &Scene,
        days: Vec<AgendaDay>,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = self.frame.compact;
        // It reaches a little over the card's own room.
        let (side, high, gap, first) = if compact {
            (7., 6., 9., 1.5)
        } else {
            (10., 9., 18., 1.75)
        };
        let after = days.len().saturating_sub(1) as f32;
        let wide = (self.frame.room().0 + 2. * side - after * gap) / (first + after);
        let days = days.iter().enumerate().map(|(at, day)| {
            let wide = if at == 0 { wide * first } else { wide };
            self.draw_day(scene, day, at == 0, cx).w(u(wide))
        });
        let days: Vec<_> = days.collect();
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .mx(u(-side))
            .my(u(-high))
            .gap(u(gap))
            .children(days)
    }

    fn draw_day(&self, scene: &Scene, day: &AgendaDay, today: bool, cx: &mut Context<Self>) -> Div {
        let (frame, compact) = (self.frame, self.frame.compact);
        let tints = if today {
            on_panel(frame.color, frame.solid(cx))
        } else {
            scene.tints
        };
        let adding = self.adding.as_ref().filter(|one| one.date == day.date);
        let full: SharedString = words::day(day.date, cx).into();
        let left = day.events.iter();
        let left = left.filter(|one| !today || one.all_day || one.end > scene.now);
        let left: Vec<_> = left.collect();
        let fits = if adding.is_some() { 2 } else { 3 };
        let more = left.len().saturating_sub(fits);
        let group = SharedString::from(format!("day {}", day.date));
        let head = row()
            .flex_none()
            .justify_between()
            .min_h(u(36.))
            .child(
                self.day_head(
                    day,
                    full.clone(),
                    if compact { 5. } else { 8. },
                    false,
                    &tints,
                    cx,
                )
                .flex_1()
                .min_w_0(),
            )
            .when(!compact, |head| {
                let label = cx.text_with("calendar.desk.addOn", &[("day", full.into())]);
                let said = cx.text("calendar.desk.add");
                let (open, day) = (adding.is_some(), day.clone());
                let button = self
                    .round(format!("add {}", day.date), "add", label, said, &tints)
                    .aria_expanded(open)
                    .on_click(cx.listener(move |tile, _, window, cx| {
                        // On today's color the line keeps to it while one writes, and does not turn white.
                        let mut own = tints;
                        if today {
                            own.tile = tints.press;
                        }
                        let draw = move |line: Write| line.low().tints(own);
                        tile.add_to(&day, draw, window, cx);
                    }));
                head.child(self.on_hover(button, open, group.clone(), &tints))
            });
        column()
            .group(group)
            .relative()
            .flex_none()
            .min_h_0()
            .gap(u(5.))
            .map(|place| match (today, compact) {
                (false, _) => place.py(u(6.)),
                (true, false) => place.px(u(14.)).py(u(9.)),
                (true, true) => place.px(u(10.)).py(u(7.)),
            })
            .when(today, |place| place.rounded(u(12.)).bg(tints.tile))
            .text_color(tints.on)
            .child(head)
            .children(adding.map(|one| div().flex_none().child(one.line.clone())))
            .children(
                (left.iter().take(fits))
                    .map(|event| self.draw_chip(scene, event, today, &tints, cx)),
            )
            .when(more > 0, |place| {
                let more = cx.text_with("calendar.desk.more", &[("count", more.into())]);
                let more = self.more(day, more, &tints, cx);
                place.child(more.when(!today, |more| more.px(u(10.))))
            })
            .when(left.is_empty() && adding.is_none(), |place| {
                let said = if today && !day.events.is_empty() {
                    "calendar.desk.over"
                } else {
                    "calendar.desk.free"
                };
                place.child(says(cx.text(said), 2, 13., 18.).text_color(tints.soft))
            })
            .named(format!("day {}", day.date))
    }

    /// The date and the day of the week, which lead to the day.
    pub(super) fn day_head(
        &self,
        day: &AgendaDay,
        full: SharedString,
        gap: f32,
        strong: bool,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = SharedString::from(format!("date {}", day.date));
        self.leads(id.clone(), full, day_route(day.date), cx)
            .flex()
            .items_end()
            .gap(u(gap))
            .rounded(u(8.))
            .child(title(day.date.day().to_string(), 1, &self.frame).flex_none())
            .child(
                says(words::short(day.date, cx), 1, 13., 18.)
                    .text_color(tints.soft)
                    // Both stand on one line, which two sizes of letters have at two heights.
                    .mb(u(if self.frame.compact { 1.1 } else { 2.6 }))
                    .when(strong, |name| name.font_weight(MEDIUM)),
            )
            .named(id)
    }
    /// A button of a head is seen while the pointer is in its place, or it is open.
    pub(super) fn on_hover(
        &self,
        button: Stateful<Div>,
        open: bool,
        group: SharedString,
        tints: &Tints,
    ) -> Stateful<Div> {
        if open {
            button.bg(tints.press).text_color(tints.on)
        } else {
            button
                .opacity(0.)
                .group_hover(group, |button| button.opacity(1.))
        }
    }
    /// How many more there are, which leads to the day.
    pub(super) fn more(
        &self,
        day: &AgendaDay,
        more: SharedString,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = SharedString::from(format!("more {}", day.date));
        self.leads(id.clone(), more.clone(), day_route(day.date), cx)
            .flex_none()
            .text_color(tints.on)
            .hover(|more| more.underline())
            .child(says(more, 1, 13., 18.))
            .named(id)
    }

    fn draw_chip(
        &self,
        scene: &Scene,
        event: &AgendaEvent,
        today: bool,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Div {
        let time = words::clock(event.start, cx);
        let whole: SharedString = if event.all_day {
            event.title.clone()
        } else {
            format!("{time} {}", event.title).into()
        };
        let room = scene.room_of(event).filter(|_| today).cloned();
        row()
            .flex_none()
            .min_w_0()
            .min_h(u(if today { 28. } else { 30. }))
            .gap(u(9.))
            .when(today && !self.frame.compact, |chip| {
                let time = if event.all_day {
                    cx.text("calendar.allDay")
                } else {
                    time.into()
                };
                chip.child(
                    div()
                        .flex_none()
                        .text_color(tints.soft)
                        .tabular()
                        .child(time),
                )
            })
            .when(!today, |chip| {
                chip.child(
                    div()
                        .flex_none()
                        .size(u(8.))
                        .rounded_full()
                        .bg(mark(event.color)),
                )
            })
            .child(
                self.title("event", event, cx)
                    .flex_1()
                    .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                    .child(cut(event.title.clone()))
                    .named(format!("event {}", event.title)),
            )
            .children(room.map(|room| {
                let label = cx.text("calendar.feed.join");
                let said = label.clone();
                row()
                    .id("join")
                    .role(Role::Button)
                    .aria_label(label)
                    .relative()
                    .flex_none()
                    .justify_center()
                    .size(u(28.))
                    .rounded_full()
                    .when(!tints.sample, |button| button.tab_index(0))
                    .cursor_pointer()
                    .bg(gpui::white())
                    .text_color(tints.tile)
                    .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
                    .on_click(cx.listener(move |tile, _, window, cx| tile.enter(&room, window, cx)))
                    .child(symbol("videocam").size(u(16.)))
                    .named("join")
            }))
    }
}
