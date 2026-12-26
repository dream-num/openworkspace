//! What is left of one day, with the room between things to put more in.

use super::{
    agenda::{AgendaEvent, Gap, HOUR, day_on, gaps},
    ink::{ground, mark},
    tile::{Agenda, Scene, day_route},
    words,
};
use gpui::{
    AnyElement, Bounds, Context, Div, IntoElement, Role, SharedString, Styled, canvas, div, fill,
    point, prelude::*, px, size,
};
use jiff::civil::Date;
use ows_ui::{
    Language, MEDIUM, Named, Words,
    cut::cut,
    desk::{Tints, head, note, says, text, u},
    parts::{column, row, symbol},
};

/// How high an event and a gap are at least, with the room between them.
const EVENT: f32 = 46.;
const FREE: f32 = 36.;

/// What a day has room for: how many of its events, and which gaps.
fn fitting(events: usize, mut free: Vec<Gap>, room: f32, adding: bool) -> (usize, Vec<Gap>) {
    let high = |free: &[Gap]| events as f32 * EVENT + free.len() as f32 * FREE;
    // The shortest gaps go first when the day is too full for its place, then the last events.
    while high(&free) > room && !(adding && free.len() == 1) {
        let least = (0..free.len()).min_by_key(|at| free[*at].length());
        let Some(least) = least else { break };
        free.remove(least);
    }
    let fit = ((room - free.len() as f32 * FREE) / EVENT).floor().max(1.) as usize;
    let shown = if events > fit { fit - 1 } else { events };
    (shown, free)
}

impl Agenda {
    pub(super) fn draw_plan(&self, scene: &Scene, date: Date, cx: &mut Context<Self>) -> Div {
        let (tints, now) = (scene.tints, scene.now);
        let today = date == scene.today;
        let day = day_on(&scene.events, date, &scene.zone);
        let left = day.events.iter();
        let left = left.filter(|one| one.all_day || one.end > now || !today);
        let left: Vec<_> = left.collect();
        let free = if day.end > now {
            gaps(day.start, &day.events, now)
        } else {
            vec![]
        };
        let adding = self.adding.as_ref().filter(|one| one.date == date);
        let room = if self.frame.compact { 190. } else { 336. };
        let (fits, free) = fitting(left.len(), free, room, adding.is_some());
        let over = !day.events.is_empty();
        let count = if today && over && left.is_empty() {
            cx.text("calendar.desk.over")
        } else {
            cx.text_with("calendar.desk.count", &[("count", left.len().into())])
        };
        let mut rows: Vec<(i64, AnyElement)> = vec![];
        for event in left.iter().take(fits) {
            let at = if event.all_day { 0 } else { event.start };
            let block = self.draw_block(scene, event, today, cx);
            rows.push((at, block.into_any_element()));
        }
        for gap in free {
            let row = match adding.filter(|one| one.start == gap.start) {
                Some(one) => div().flex_none().child(one.line.clone()),
                None => self.draw_gap(date, gap, &tints, cx),
            };
            rows.push((gap.start, row.into_any_element()));
        }
        rows.sort_by_key(|(at, _)| *at);
        let empty = rows.is_empty();
        let full: SharedString = words::day(date, cx).into();
        let more = left.len() - fits.min(left.len());
        column()
            .min_w_0()
            .min_h_0()
            .gap(u(6.))
            .child(
                row()
                    .flex_none()
                    .justify_between()
                    .gap(u(12.))
                    .min_h(u(32.))
                    .child(
                        self.leads("plan-day", full.clone(), day_route(date), cx)
                            .min_w_0()
                            .hover(|name| name.underline())
                            .child(head(full))
                            .named("plan-day"),
                    )
                    .child(note(count, 1, &tints).flex_none().named("plan-count")),
            )
            .child(
                column()
                    .flex_1()
                    .min_h_0()
                    .gap(u(4.))
                    .children(rows.into_iter().map(|(_, row)| row))
                    .when(more > 0, |list| {
                        let more = cx.text_with("calendar.desk.more", &[("count", more.into())]);
                        list.child(self.more(&day, more, &tints, cx).px(u(10.)))
                    })
                    .when(empty, |list| {
                        let said = if over {
                            "calendar.desk.over"
                        } else {
                            "calendar.desk.free"
                        };
                        list.child(text(cx.text(said), 2, &tints))
                    }),
            )
            .named("plan")
    }

    fn draw_block(
        &self,
        scene: &Scene,
        event: &AgendaEvent,
        today: bool,
        cx: &Context<Self>,
    ) -> Div {
        let tints = scene.tints;
        let hours = (event.end - event.start) as f32 / HOUR as f32;
        let grow = if event.all_day {
            0.
        } else {
            hours.clamp(0.5, 2.)
        };
        let end = if event.invited && event.response.is_none() && !self.frame.compact {
            self.answer(event, true, false, cx).into_any_element()
        } else if let Some(room) = scene.room_of(event).filter(|_| today) {
            self.join(room, true, cx).into_any_element()
        } else if event.all_day {
            says(cx.text("calendar.allDay"), 1, 13., 18.)
                .flex_none()
                .into_any_element()
        } else {
            self.time(event, &tints, tints.on, cx).into_any_element()
        };
        row()
            .relative()
            .flex_shrink_1()
            .flex_grow(grow)
            .min_h(u(40.))
            .max_h(u(84.))
            .gap(u(10.))
            .pl(u(17.))
            .pr(u(14.))
            .children(edged(
                5.,
                12.,
                mark(event.color),
                ground(event.color, &tints, cx),
            ))
            .child(
                self.title("event", event, cx)
                    .flex_1()
                    .font_weight(MEDIUM)
                    .child(cut(event.title.clone()))
                    .named(format!("event {}", event.title)),
            )
            .child(end)
            .named(format!("block {}", event.title))
    }

    fn draw_gap(&self, date: Date, gap: Gap, tints: &Tints, cx: &Context<Self>) -> Div {
        let time = words::clock(gap.start, cx);
        let label = cx.text_with("calendar.desk.addAt", &[("time", time.as_str().into())]);
        let span = words::span(gap.length(), cx);
        let free = cx.text_with("calendar.desk.gap", &[("span", span.trim().into())]);
        let hours = gap.length() as f32 / HOUR as f32;
        let group = SharedString::from(format!("gap {time}"));
        let (fill, on) = (tints.fill, tints.on);
        let line = || dashes(tints.press, group.clone());
        // Both words lie in one place, as wide as the longer, and the pointer changes one for the other.
        let place = || row().row_start(1).col_start(1).justify_center();
        let words = div()
            .flex_none()
            .grid()
            .grid_cols_max_content(1)
            .child(
                place()
                    // Chinese has no slanted letters.
                    .when(cx.language() != Language::Chinese, Styled::italic)
                    .group_hover(group.clone(), |words| words.opacity(0.))
                    .child(free),
            )
            .child(
                place()
                    .gap(u(4.))
                    .text_color(on)
                    .opacity(0.)
                    .group_hover(group.clone(), |words| words.opacity(1.))
                    .child(symbol("add").size(u(16.)))
                    .child(cx.text("calendar.desk.add")),
            );
        div()
            .flex()
            .flex_shrink_1()
            .flex_grow(hours.min(2.) * 0.6)
            .min_h(u(28.))
            .max_h(u(64.))
            .child(
                row()
                    .id(group.clone())
                    .group(group.clone())
                    .role(Role::Button)
                    .aria_label(label)
                    .relative()
                    .flex_1()
                    .gap(u(12.))
                    .rounded(u(12.))
                    .when(!tints.sample, |gap| gap.tab_index(0))
                    .cursor_pointer()
                    .text_size(u(13.))
                    .line_height(u(18.))
                    .text_color(tints.soft)
                    .hover(move |gap| gap.bg(fill))
                    .focus_visible(move |gap| gap.bg(fill))
                    .on_click(cx.listener(move |tile, _, window, cx| {
                        tile.begin(date, gap, |line| line, window, cx);
                    }))
                    .child(line())
                    .child(words)
                    .child(line())
                    .named(group),
            )
    }
}

/// The ground of an event, and over it its strong edge, `wide` across. Only a straight cut is known here, so the edge is
/// a round piece of its own in a place as wide as what is seen of it.
pub(super) fn edged(wide: f32, round: f32, edge: gpui::Hsla, ground: gpui::Hsla) -> [Div; 2] {
    let layer = || div().absolute().top_0().bottom_0().left_0();
    [
        layer().right_0().rounded(u(round)).bg(ground),
        layer()
            .w(u(wide))
            .overflow_hidden()
            .child(layer().w(u(2. * round)).rounded_l(u(round)).bg(edge)),
    ]
}

/// A line of dashes, three long and two apart: the ones of a border are half as strong here as in a browser.
fn dashes(color: gpui::Hsla, group: SharedString) -> Div {
    let drawn = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (mut at, end) = (bounds.left(), bounds.right());
            while at < end {
                let size = size(px(3.).min(end - at), bounds.size.height);
                window.paint_quad(fill(Bounds::new(point(at, bounds.top()), size), color));
                at += px(5.);
            }
        },
    );
    div()
        .flex_1()
        .h(px(1.))
        .group_hover(group, |line| line.opacity(0.))
        .child(drawn.size_full())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(from: i64, to: i64) -> Gap {
        Gap {
            start: from * HOUR,
            end: to * HOUR,
        }
    }
    #[test]
    fn the_shortest_gaps_go_first_and_then_the_last_events() {
        let free = vec![gap(9, 11), gap(12, 13), gap(15, 18)];
        // Three events and three gaps have room.
        assert_eq!(fitting(3, free.clone(), 336., false), (3, free.clone()));
        // With six events one gap is left.
        assert_eq!(
            fitting(6, free.clone(), 336., false),
            (6, vec![gap(15, 18)])
        );
        // With nine there is none, and the last line says how many more there are.
        assert_eq!(fitting(9, free.clone(), 336., false), (6, vec![]));
        // The one that is written in stays.
        assert_eq!(fitting(9, free, 336., true), (5, vec![gap(15, 18)]));
        assert_eq!(fitting(0, vec![], 190., false), (0, vec![]));
    }
}
