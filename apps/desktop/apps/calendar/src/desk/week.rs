//! The days as a timetable. An event is dragged to another time or day, and an empty place takes a new one.

use super::{
    agenda::{AgendaDay, AgendaEvent, Gap, HOUR, Lane, MINUTE, lanes, ribbon},
    ink::{ground, mark},
    plan::edged,
    tile::{Agenda, Scene, link},
    words,
};
use crate::layout::days_between;
use gpui::{
    AnyElement, BoxShadow, Canvas, ClickEvent, Context, Div, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window,
    canvas, div, point, prelude::*, px,
};
use gpui_component::tooltip::Tooltip;
use jiff::civil::Date;
use ows_ui::{
    MEDIUM, Named, Paints, Words,
    cut::cut,
    desk::{Tints, Write, mixed, says, u},
    parts::{column, row},
};

/// How wide the hours beside the days are.
const HOURS: f32 = 40.;
/// How far the pointer goes before a press becomes a drag.
const FAR: f32 = 5.;

/// An event that is held by the pointer.
#[derive(Clone)]
pub struct Held {
    event: AgendaEvent,
    /// The column it is in, the days of all of them, and the hours from the first line to the last.
    column: usize,
    dates: Vec<Date>,
    hours: i64,
    from: Point<Pixels>,
    /// Where it would be put now: the minutes later, and the column. Nothing while the pointer has not gone far.
    to: Option<(i64, usize)>,
}

/// The measures of the timetable, in `u`.
#[derive(Clone, Copy)]
struct Table {
    /// The first hour, and how many there are.
    first: i64,
    hours: i64,
    step: i64,
    wide: f32,
    high: f32,
}
impl Table {
    fn y(self, at: i64, day: &AgendaDay) -> f32 {
        let hours = (at - day.start) as f32 / HOUR as f32 - self.first as f32;
        hours / self.hours as f32 * self.high
    }
}

impl Agenda {
    pub(super) fn draw_week(
        &self,
        scene: &Scene,
        days: Vec<AgendaDay>,
        cx: &mut Context<Self>,
    ) -> Div {
        let tints = scene.tints;
        let spans = days.iter().map(|day| {
            let shown = ribbon(day, scene.now);
            let hour = |at: i64| (at - day.start + HOUR / 2).div_euclid(HOUR);
            (hour(shown.from), hour(shown.to))
        });
        let (first, last) = spans.fold((i64::MAX, i64::MIN), |(first, last), (from, to)| {
            (first.min(from), last.max(to))
        });
        let hours = (last - first).max(1);
        let (wide, high) = self.frame.room();
        // It reaches a little over the card's own room; above it are the days, 28 high, and room below them.
        let table = Table {
            first,
            hours,
            step: if hours > 6 { 3 } else { 2 },
            wide: (wide + 8. - HOURS) / days.len().max(1) as f32,
            high: high + 6. - 28. - 8. - 14.,
        };
        let heads: Vec<_> = (days.iter().enumerate())
            .map(|(at, day)| {
                self.draw_head(day, at == 0, &tints, cx)
                    .w(u(table.wide))
                    .into_any_element()
            })
            .collect();
        let marks = (0..=hours).step_by(table.step as usize).map(|hour| {
            let at = hour as f32 / hours as f32 * table.high;
            let name = words::hour(first + hour, cx);
            says(name, 1, 13., 18.)
                .absolute()
                .left_0()
                .top(u(at - 9.))
                .text_color(tints.soft)
        });
        let marks = div()
            .relative()
            .flex_none()
            .w(u(HOURS))
            .h_full()
            .children(marks);
        column()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|tile, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && tile.held.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .flex_1()
            .min_h_0()
            .mx(u(-4.))
            .mt(u(-4.))
            .mb(u(-2.))
            .child(row().flex_none().h(u(28.)).pl(u(HOURS)).children(heads))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(u(table.high))
                    .mt(u(14.))
                    .child(marks)
                    .child(self.draw_board(scene, &days, table, cx)),
            )
    }

    fn draw_head(
        &self,
        day: &AgendaDay,
        today: bool,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Div {
        let full: SharedString = words::day(day.date, cx).into();
        let whole: Vec<_> = day.events.iter().filter(|one| one.all_day).collect();
        let group = SharedString::from(format!("head {}", day.date));
        // Today's name is in the app's color, its day of the week too.
        let mut own = *tints;
        if today {
            (own.on, own.soft) = (tints.ink, tints.ink);
        }
        let label = cx.text_with("calendar.desk.addOn", &[("day", full.clone().into())]);
        let said = cx.text("calendar.desk.add");
        let button = {
            let day = day.clone();
            self.round(format!("add {}", day.date), "add", label, said, tints)
                .on_click(cx.listener(move |tile, _, window, cx| {
                    let gap = super::agenda::first_gap(&day, super::tile::now(cx));
                    tile.begin(day.date, gap, Write::raised, window, cx);
                }))
        };
        row()
            .group(group.clone())
            .flex_none()
            .gap(u(10.))
            .min_w_0()
            .pr(u(8.))
            .child(
                self.day_head(day, full, 7., today, &own, cx)
                    .flex_none()
                    .text_color(own.on),
            )
            .children(whole.first().map(|event| {
                let all: Vec<_> = whole.iter().map(|one| one.title.as_ref()).collect();
                let all = SharedString::from(all.join(", "));
                self.leads(
                    SharedString::from(format!("whole {}", day.date)),
                    all.clone(),
                    event.route.clone(),
                    cx,
                )
                .min_w_0()
                .px(u(10.))
                .py(u(2.))
                .rounded(u(6.))
                .bg(ground(event.color, tints, cx))
                .tooltip(move |window, cx| Tooltip::new(all.clone()).build(window, cx))
                .child(says(event.title.clone(), 1, 13., 20.))
                .named(format!("event {}", event.title))
            }))
            .child(
                div()
                    .flex_none()
                    .ml_auto()
                    .child(self.on_hover(button, false, group, tints)),
            )
    }

    fn draw_board(
        &self,
        scene: &Scene,
        days: &[AgendaDay],
        table: Table,
        cx: &mut Context<Self>,
    ) -> Div {
        let (tints, now) = (scene.tints, scene.now);
        let lines = (0..=table.hours).map(|hour| {
            let at = hour as f32 / table.hours as f32 * table.high;
            let line = tints.line;
            let line = if hour % table.step == 0 {
                line
            } else {
                line.opacity(0.45)
            };
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(u(at))
                .border_t_1()
                .border_color(line)
        });
        let lines: Vec<_> = lines.collect();
        let columns = days.iter().enumerate().map(|(column, day)| {
            let day = day.clone();
            div()
                .id(SharedString::from(format!("column {}", day.date)))
                .absolute()
                .top_0()
                .bottom_0()
                .left(u(column as f32 * table.wide))
                .w(u(table.wide - 8.))
                .cursor_copy()
                .on_click(cx.listener({
                    let day = day.clone();
                    move |tile, event: &ClickEvent, window, cx| {
                        let board = tile.board.get();
                        let share = (event.position().y - board.top()) / board.size.height;
                        let halves = (share * table.hours as f32 * 2.).floor() as i64;
                        let start = day.start + table.first * HOUR + halves * HOUR / 2;
                        let gap = Gap {
                            start,
                            end: start + HOUR,
                        };
                        tile.begin(day.date, gap, Write::raised, window, cx);
                    }
                }))
                .named(format!("column {}", day.date))
        });
        let columns: Vec<_> = columns.collect();
        let mut events: Vec<AnyElement> = vec![];
        let mut held = None;
        for (column, day) in days.iter().enumerate() {
            let timed: Vec<_> = day.events.iter().filter(|one| !one.all_day).collect();
            let times: Vec<_> = timed.iter().map(|one| (one.start, one.end)).collect();
            for lane in lanes(&times) {
                let event = timed[lane.event];
                let shown = self.draw_event(scene, event, (days, column), lane, table, cx);
                let own = self.held.as_ref().filter(|held| {
                    held.to.is_some() && held.event.id == event.id && held.column == column
                });
                if own.is_some() {
                    held = Some(shown);
                } else {
                    events.push(shown);
                }
            }
        }
        let today = &days[0];
        let on_table = now > today.start + table.first * HOUR
            && now < today.start + (table.first + table.hours) * HOUR;
        let red = cx.paint().error;
        let line = on_table.then(|| {
            div()
                .absolute()
                .left_0()
                .w(u(table.wide - 8.))
                .top(u(table.y(now, today)))
                .h(u(2.))
                .bg(red)
                .child(
                    div()
                        .absolute()
                        .left(u(-5.))
                        .top(u(-4.))
                        .size(u(10.))
                        .rounded_full()
                        .bg(red),
                )
        });
        let writes = self.adding.as_ref().and_then(|adding| {
            let column = days.iter().position(|day| day.date == adding.date)?;
            let top = table.y(adding.start, &days[column]).min(table.high - 40.);
            Some(
                div()
                    .id("put")
                    .absolute()
                    // A press in it is no press on the day under it.
                    .occlude()
                    .left(u(column as f32 * table.wide))
                    .top(u(top))
                    .w(u(table.wide - 8.))
                    .flex()
                    .child(adding.line.clone()),
            )
        });
        let board = self.board.clone();
        let placed = canvas(move |bounds, _, _| board.set(bounds), |_, (), _, _| {});
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(placed.absolute().top_0().left_0().size_full())
            .children(lines)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(u(-2.))
                    .w(u(table.wide - 4.))
                    .rounded(u(12.))
                    .bg(tints.mark.opacity(0.07)),
            )
            .children(columns)
            .children(events)
            .children(line)
            .children(writes)
            .children(held)
            .children(self.held.is_some().then(|| Self::hears(cx)))
            .named("board")
    }

    fn draw_event(
        &self,
        scene: &Scene,
        event: &AgendaEvent,
        (days, column): (&[AgendaDay], usize),
        lane: Lane,
        table: Table,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (tints, day) = (scene.tints, &days[column]);
        let dates: Vec<_> = days.iter().map(|day| day.date).collect();
        let held = self.held.as_ref();
        let held = held.filter(|held| held.event.id == event.id && held.column == column);
        let to = held.and_then(|held| held.to);
        let (minutes, across) = to.map_or((0, 0.), |(minutes, there)| {
            (minutes, (there as f32 - column as f32) * table.wide)
        });
        let inner = table.wide - 8.;
        let left = column as f32 * table.wide + lane.lane as f32 / lane.of as f32 * inner + across;
        let top =
            table.y(event.start, day) + minutes as f32 / 60. / table.hours as f32 * table.high;
        let high = (event.end.min(day.end) - event.start) as f32 / HOUR as f32 / table.hours as f32
            * table.high;
        let short =
            (event.end - event.start) as f32 / HOUR as f32 / table.hours as f32 * 330. < 34.;
        let past = event.end <= scene.now;
        let edge = mark(event.color);
        let own = ground(event.color, &tints, cx);
        let (own, edge) = if past {
            let own = mixed(own, 0.5, tints.tile);
            (own, mixed(edge, 0.5, own))
        } else {
            (own, edge)
        };
        let lit = mixed(event.color, 0.28, tints.tile);
        let group = SharedString::from(format!("{} {column}", event.id));
        let [start, end] = [event.start, event.end].map(|at| words::clock(at, cx));
        let whole: SharedString = format!("{start} \u{2013} {end} {}", event.title).into();
        let time = words::clock(event.start + minutes * MINUTE, cx);
        // While it is dragged it says the time it would have, also where there is only room for one line.
        let (named, timed) = match (short, to.is_some()) {
            (false, _) => (true, true),
            (true, dragged) => (!dragged, dragged),
        };
        let around = BoxShadow {
            color: tints.tile,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };
        let lifted = BoxShadow {
            color: cx.paint().on_surface.opacity(0.26),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        };
        let [card, strip] = edged(4., 8., edge, own);
        link(group.clone(), whole.clone(), tints.sample)
            .group(group.clone())
            .absolute()
            .left(u(left))
            .top(u(top))
            .w(u(inner / lane.of as f32 - 3.))
            .h(u((high - 2.).max(18.)))
            .rounded(u(8.))
            .shadow(vec![if to.is_some() { lifted } else { around }])
            .overflow_hidden()
            .when(to.is_some(), |event| event.cursor_grabbing())
            .when(self.held.is_none(), |place| {
                place.tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let held = Held {
                        event: event.clone(),
                        column,
                        dates: dates.to_vec(),
                        hours: table.hours,
                        from: Point::default(),
                        to: None,
                    };
                    move |tile, down: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let from = down.position;
                        tile.grab(
                            Held {
                                from,
                                ..held.clone()
                            },
                            window,
                            cx,
                        );
                    }
                }),
            )
            .on_click(cx.listener({
                let route = event.route.clone();
                move |tile, click: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    // Letting go of it is no press on it. Enter, which comes without a pointer, always opens it.
                    if !std::mem::take(&mut tile.dragged) || click.mouse_position().is_none() {
                        tile.go(route.clone(), window, cx);
                    }
                }
            }))
            .child(card.when(to.is_none(), |card| {
                card.group_hover(group, move |card| card.bg(lit))
            }))
            .child(strip)
            .child(
                column_of(short)
                    .when(past, |words| words.text_color(tints.soft))
                    .when(named, |words| {
                        words.child(div().font_weight(MEDIUM).child(cut(event.title.clone())))
                    })
                    .when(timed, |words| {
                        words.child(div().text_color(tints.soft).child(cut(time)))
                    }),
            )
            .named(format!("event {}", event.title))
            .into_any_element()
    }

    fn grab(&mut self, held: Held, window: &mut Window, cx: &mut Context<Self>) {
        self.dragged = false;
        if !held.event.editable || self.book.read(cx).busy || self.frame.sample {
            return;
        }
        // Escape is heard from here on.
        window.focus(&self.focus, cx);
        self.held = Some(held);
        cx.notify();
    }

    /// Hears the pointer wherever it goes while an event is held.
    fn hears(cx: &Context<Self>) -> Canvas<()> {
        let tile = cx.entity();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moving = tile.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moving.update(cx, |tile, cx| tile.pull(event.position, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        tile.update(cx, |tile, cx| tile.let_go(window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
    fn pull(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let board = self.board.get().size;
        let Some(held) = &mut self.held else { return };
        let way = at - held.from;
        let (x, y) = (f32::from(way.x), f32::from(way.y));
        if held.to.is_none() && x.hypot(y) < FAR {
            return;
        }
        self.dragged = true;
        let quarters = y / f32::from(board.height).max(1.) * held.hours as f32 * 4.;
        let wide = f32::from(board.width).max(1.) / held.dates.len() as f32;
        let column = held.column as i64 + (x / wide).round() as i64;
        let column = column.clamp(0, held.dates.len() as i64 - 1) as usize;
        held.to = Some((quarters.round() as i64 * 15, column));
        cx.notify();
    }
    fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else { return };
        cx.notify();
        let Some((minutes, column)) = held.to else {
            return;
        };
        let days = days_between(held.dates[held.column], held.dates[column]);
        if minutes != 0 || days != 0 {
            self.book.update(cx, |book, cx| {
                book.shift(&held.event, days, minutes, window, cx);
            });
        }
    }
}

/// The words of an event, beside its edge: two lines fit into one hour.
fn column_of(short: bool) -> Div {
    column()
        .absolute()
        .top(u(if short { 1. } else { 2. }))
        .left(u(13.))
        .right(u(6.))
        .text_size(u(13.))
        .line_height(u(16.))
}
