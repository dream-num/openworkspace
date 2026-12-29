//! Finding a time: everyone who is invited has a lane with when they are busy, and the time of the event stands over
//! all of them. A drag draws another, moves it, or pulls an edge.

use crate::{
    calm::inner_first,
    form::Stand,
    hours::noted,
    layout::{DAY, SHORTEST, add_days, snap},
    model::{day_text, from_to},
    slot::{Lane, Slot, attendance, meet, minutes_of, openings},
};
use gpui::{
    App, Bounds, Context, Div, EventEmitter, FocusHandle, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Role, ScrollHandle, SharedString,
    Window, canvas, div, pattern_slash, point, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use jiff::{Timestamp, tz::TimeZone};
use ows_api::calendar::{FreebusyQuery, FreebusyQueryInput, freebusy_query::Calendar as Busy};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    parts::{Worded, column, icon_button, row, small_button, symbol, waiting},
    when::offset,
    who::{self, Card},
};
use std::{cell::Cell, rc::Rc};

const HOUR: f32 = 52.;
const GUTTER: f32 = 60.;
/// The room for the scroll bar beside the last lane.
const BAR: f32 = 12.;
/// The least a lane is wide, with a time or a name in it.
const NARROW: f32 = 112.;

/// What stands over the hours: the day, and who is free.
pub const OVER: f32 = 72.;

/// How high the hours are with the names over them: the dialog keeps its button in sight.
pub fn high_of(stand: Stand, window: &Window) -> f32 {
    let room = f32::from(ows_ui::frame::inner(window).size.height);
    if stand == Stand::Page {
        (room - 436.).max(320.)
    } else {
        (room - 476.).clamp(256., 522.)
    }
}

/// The thin lines between the hours and the people.
fn line_ink(cx: &App) -> Hsla {
    let paint = cx.paint();
    ows_ui::look::over(paint.outline, 0.28, paint.surface)
}

/// Said when another time was chosen.
pub struct SlotChosen(pub Slot);

#[derive(Clone, Copy, PartialEq)]
enum Pull {
    Draw,
    Move,
    Start,
    End,
}

pub struct Lanes {
    slot: Slot,
    zone: TimeZone,
    people: Vec<(String, String)>,
    /// The event that is changed does not stand in its own way.
    without: Option<String>,
    lanes: Vec<Lane>,
    waiting: bool,
    failed: bool,
    asked: String,
    pull: Option<(Pull, (i32, i32), i32, i32)>,
    /// The first lane that is seen, where not all have room, and the one whose conflict was asked for.
    from: usize,
    located: Option<usize>,
    /// How high the box with the hours is, where its place does not say it.
    pub high: Option<f32>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
    focus: FocusHandle,
}
impl EventEmitter<SlotChosen> for Lanes {}

impl Lanes {
    pub fn new(
        slot: Slot,
        zone: TimeZone,
        without: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = Self {
            slot,
            zone,
            people: vec![],
            without,
            lanes: vec![],
            waiting: false,
            failed: false,
            asked: String::new(),
            pull: None,
            from: 0,
            located: None,
            high: None,
            bounds: Rc::default(),
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        };
        this.show_time();
        this
    }
    fn show_time(&self) {
        let start = self.range().map_or(9 * 60, |range| range.0);
        let top = (start as f32 / 60. - 2.).max(0.) * HOUR;
        self.scroll.set_offset(point(px(0.), px(-top)));
    }
    fn range(&self) -> Option<(i32, i32)> {
        self.slot.range().filter(|_| !self.slot.all_day)
    }

    /// How many lanes have room, as they were last drawn.
    fn fits(&self) -> usize {
        let wide = f32::from(self.bounds.get().size.width);
        if wide <= 0. {
            return usize::MAX;
        }
        ((wide / NARROW) as usize).max(1)
    }
    /// The first of those that are seen: no room is left where there are more before it.
    fn first(&self) -> usize {
        self.from.min(self.lanes.len().saturating_sub(self.fits()))
    }
    fn pass(&mut self, on: bool, cx: &mut Context<Self>) {
        let (from, by) = (self.first(), self.fits());
        self.from = if on {
            from + by
        } else {
            from.saturating_sub(by)
        };
        cx.notify();
    }
    /// Shows whoever is busy at the time, one after the other.
    fn locate(&mut self, cx: &mut Context<Self>) {
        let Some(range) = self.slot.range() else {
            return;
        };
        let conflicts = attendance(&self.lanes, range).0;
        let next = conflicts.iter().find(|at| Some(**at) > self.located);
        self.located = next.or(conflicts.first()).copied();
        self.from = self.located.unwrap_or(0);
        self.show_time();
        cx.notify();
    }

    /// Takes the time and the guests of the form, and asks who is busy where that is another question.
    pub fn follow(
        &mut self,
        slot: Slot,
        zone: TimeZone,
        guests: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        let moved = slot.range() != self.slot.range();
        if moved {
            self.located = None;
        }
        (self.slot, self.zone) = (slot, zone);
        self.people = guests;
        if moved && self.pull.is_none() {
            self.show_time();
        }
        self.read(false, cx);
        cx.notify();
    }

    fn read(&mut self, again: bool, cx: &mut Context<Self>) {
        let me = Workspace::of(cx).me.user.clone();
        let mut people = vec![(me.id, me.name)];
        for one in &self.people {
            if !people.iter().any(|known| known.0 == one.0) {
                people.push(one.clone());
            }
        }
        // Only people of the organization have a calendar that can be asked.
        let asked: Vec<_> = people
            .iter()
            .map(|(id, _)| id.clone())
            .filter(|id| !id.contains(':') && !id.contains('@'))
            .collect();
        let day = self.slot.first;
        let at = |day| crate::model::iso(crate::model::instant(day, &self.zone));
        let (from, to) = (at(day.at(0, 0, 0, 0)), at(add_days(day, 2).at(0, 0, 0, 0)));
        let question = format!("{from} {to} {}", asked.join(" "));
        if question == self.asked && !again {
            self.lanes
                .retain(|lane| people.iter().any(|(id, _)| *id == lane.id));
            return;
        }
        self.asked = question.clone();
        (self.waiting, self.failed) = (true, false);
        let input = FreebusyQueryInput {
            people: Some(asked),
            calendars: None,
            from,
            to,
            time_zone: self.zone.iana_name().map(str::to_owned),
            exclude_event_id: self.without.clone(),
        };
        cx.call::<FreebusyQuery>(input, move |this, answer, _| {
            if this.asked != question {
                return;
            }
            this.waiting = false;
            this.failed = answer.is_err();
            let known = answer.map(|answer| answer.calendars).unwrap_or_default();
            this.lanes = people
                .into_iter()
                .map(|(id, name)| {
                    let one = known.iter().find(|one| one.person.as_ref() == Some(&id));
                    let busy = one.and_then(|one| this.busy_of(one));
                    Lane { id, name, busy }
                })
                .collect();
        });
    }
    fn busy_of(&self, one: &Busy) -> Option<Vec<(i32, i32)>> {
        let at = |text: &str| text.parse::<Timestamp>().ok();
        let spans = one.busy.as_ref()?.iter();
        let spans = spans.filter_map(|span| Some((at(&span.start)?, at(&span.end)?)));
        Some(minutes_of(spans, self.slot.first, &self.zone))
    }

    fn choose(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.slot = slot;
        cx.emit(SlotChosen(slot));
        cx.notify();
    }
    fn turn(&mut self, days: i32, cx: &mut Context<Self>) {
        let slot = Slot {
            first: add_days(self.slot.first, days),
            last: add_days(self.slot.last, days),
            ..self.slot
        };
        self.choose(slot, cx);
        self.read(false, cx);
    }

    /// Who is busy at the chosen time, in one line.
    pub fn summary(&self, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let range = self.slot.range()?;
        if self.lanes.is_empty() {
            return None;
        }
        let (conflicts, free, unknown) = attendance(&self.lanes, range);
        let clash = !conflicts.is_empty();
        let say = |id: &str, count: usize, ink: Hsla| {
            row()
                .id(SharedString::from(id.to_owned()))
                .relative()
                .gap(px(5.))
                .text_color(ink)
                .child(div().size(px(7.)).rounded_full().bg(ink))
                .says(cx.text_with(id, &[("count", count.into())]))
        };
        let ink = if clash { paint.error } else { paint.success };
        let clashes = say("calendar.lanes.conflicts", conflicts.len(), ink);
        let clashes = clashes.when(clash, |clashes| {
            let given = [("count", conflicts.len().into())];
            let conflicting = cx.text_with("calendar.lanes.conflicts", &given);
            clashes
                .role(Role::Button)
                .aria_label(conflicting)
                .tab_index(0)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.locate(cx)))
        });
        let unknown =
            (unknown > 0).then(|| say("calendar.lanes.unknown", unknown, paint.on_surface_variant));
        Some(
            row()
                .flex_wrap()
                .gap(px(12.))
                .min_h(px(22.))
                .text_size(px(12.))
                .child(clashes.named("conflicts"))
                .child(say("calendar.lanes.free", free, paint.success))
                .children(unknown)
                .children(self.failed.then(|| {
                    Button::new("retry-lanes")
                        .link()
                        .xsmall()
                        .label(cx.text("calendar.lanes.retry"))
                        .on_click(cx.listener(|this, _, _, cx| this.read(true, cx)))
                }))
                .relative()
                .named("availability"),
        )
    }

    fn minute(&self, y: Pixels) -> i32 {
        snap(f32::from(y - self.bounds.get().top()) / HOUR * 60.)
    }
    fn press(&mut self, pull: Pull, at: Pixels, cx: &mut Context<Self>) {
        let at = self.minute(at).min(DAY - SHORTEST);
        let now = self.range().unwrap_or((at, at + 60));
        self.pull = Some((pull, now, at, at));
        cx.notify();
    }
    /// The time a drag comes to.
    fn pulled(&self) -> Option<(i32, i32)> {
        let (pull, (start, end), from, at) = self.pull?;
        Some(match pull {
            Pull::Start => (at.min(end - SHORTEST).clamp(0, DAY - SHORTEST), end),
            Pull::End => (start, at.max(start + SHORTEST)),
            Pull::Move => {
                let begins = (start + at - from).clamp(0, DAY - SHORTEST);
                (begins, begins + end - start)
            }
            Pull::Draw if at == from => (from, from + end - start),
            Pull::Draw => (from.min(at), from.max(at)),
        })
    }

    fn draw_lane(
        &self,
        at: usize,
        lane: &Lane,
        range: Option<(i32, i32)>,
        cx: &Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let clock = cx.clock();
        let say = |minutes: i32| crate::layout::at_minutes(self.slot.first, minutes).time();
        let blocks: Vec<_> = lane
            .busy
            .iter()
            .flatten()
            .filter_map(|(start, end)| {
                let (top, bottom) = ((*start).max(0), (*end).min(DAY));
                let clash = range.is_some_and(|range| meet((*start, *end), range));
                let bar = if clash { paint.error } else { paint.outline };
                (top < bottom).then(|| {
                    div()
                        .absolute()
                        .starts_at(px(4.))
                        .ends_at(px(4.))
                        .top(px(top as f32 / 60. * HOUR + 1.))
                        .h(px((bottom - top) as f32 / 60. * HOUR - 2.))
                        .ps(px(8.))
                        .pe(px(6.))
                        .when(bottom - top >= 30, |block| block.py(px(4.)))
                        .rounded(px(6.))
                        .overflow_hidden()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .bg(paint.surface_container)
                        .text_color(paint.on_surface_variant)
                        .when(clash, |block| {
                            let hatch = pattern_slash(paint.error.opacity(0.15), 3., 5.);
                            block.child(div().absolute().inset_0().bg(hatch))
                        })
                        .child(
                            div()
                                .absolute()
                                .at_start()
                                .top_0()
                                .bottom_0()
                                .w(px(3.))
                                .bg(bar),
                        )
                        .child(
                            row()
                                .relative()
                                .gap(px(6.))
                                .says(cx.text("calendar.busy"))
                                .child(div().truncate().child(clock.times(say(*start), say(*end)))),
                        )
                })
            })
            .collect();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(at > 0, |lane| lane.border_s_1().border_color(line_ink(cx)))
            .when(lane.busy.is_none() && !self.waiting, |lane| {
                lane.bg(paint.surface_container.opacity(0.6))
            })
            .children(blocks)
    }

    fn draw_person(
        &self,
        at: usize,
        lane: &Lane,
        range: Option<(i32, i32)>,
        cx: &Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let state = range
            .filter(|_| !self.waiting)
            .map(|range| match &lane.busy {
                None => ("calendar.lanes.state.unknown", paint.on_surface_variant),
                Some(busy) if busy.iter().any(|busy| meet(*busy, range)) => {
                    ("calendar.lanes.state.conflict", paint.error)
                }
                Some(_) => ("calendar.lanes.state.free", paint.success),
            });
        let id = SharedString::from(format!("whose {}", lane.id));
        let card = Card::person(&lane.id, &lane.name);
        let located = self.located == Some(at);
        column()
            .flex_1()
            .min_w_0()
            .min_h(px(58.))
            .justify_center()
            .px(px(8.))
            .py(px(6.))
            .border_s_1()
            .border_color(line_ink(cx))
            .when(located, |head| head.bg(paint.error.opacity(0.09)))
            .child(row().min_w_0().child(who::chip(id, card, 26., cx)))
            .children(state.map(|(id, ink)| {
                let me = (at == 0).then(|| cx.text("calendar.lanes.me"));
                let said = format!("{}{}", me.unwrap_or_default(), cx.text(id));
                // Under the name.
                div()
                    .ps(px(32.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(ink)
                    .says(said)
            }))
            .relative()
            .named(format!("lane {}", lane.name))
    }

    fn draw_band(&self, (start, end): (i32, i32), cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let bottom = end.min(DAY);
        // Each end has a handle in the middle, and is taken along all its line.
        let edge = |pull: Pull| {
            row()
                .absolute()
                .at_start()
                .at_end()
                .h(px(10.))
                .justify_center()
                .cursor_ns_resize()
                .child(
                    div()
                        .w(px(36.))
                        .h(px(6.))
                        .rounded_full()
                        .border_1()
                        .border_color(paint.surface)
                        .bg(paint.primary),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.press(pull, event.position.y, cx);
                    }),
                )
        };
        div()
            .absolute()
            .at_start()
            .at_end()
            .top(px(start as f32 / 60. * HOUR))
            .h(px((bottom - start).max(SHORTEST) as f32 / 60. * HOUR))
            .border_t_2()
            .border_b_2()
            .border_color(paint.primary)
            .bg(paint.primary.opacity(0.12))
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.press(Pull::Move, event.position.y, cx);
                }),
            )
            .child(edge(Pull::Start).top(px(-6.)))
            .children((end <= DAY).then(|| edge(Pull::End).bottom(px(-6.))))
            .named("band")
    }

    /// Takes what a drag came to, once the button is let go.
    fn release(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.pulled() {
            self.pull = None;
            self.choose(Slot::of(self.slot.first, range), cx);
        }
    }
    /// Follows a drag wherever the pointer goes.
    fn draw_heard(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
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
                                pull.3 = at;
                            }
                            cx.notify();
                        });
                    }
                });
            },
        );
        Some(heard.absolute().size_0())
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let by = match event.keystroke.key.as_str() {
            "up" => -SHORTEST,
            "down" => SHORTEST,
            _ => return,
        };
        cx.stop_propagation();
        let (start, end) = self.range().unwrap_or((9 * 60, 10 * 60));
        let range = if event.keystroke.modifiers.shift {
            (start, (end + by).max(start + SHORTEST))
        } else {
            let begins = (start + by).clamp(0, DAY - SHORTEST);
            (begins, begins + end - start)
        };
        self.choose(Slot::of(self.slot.first, range), cx);
    }

    fn draw_openings(&self, cx: &mut Context<Self>) -> Option<Div> {
        let clock = cx.clock();
        let now = clock.now().timestamp().to_zoned_datetime(self.zone.clone());
        let earliest = match self.slot.first.cmp(&now.date()) {
            std::cmp::Ordering::Less => DAY,
            std::cmp::Ordering::Equal => i32::from(now.hour()) * 60 + i32::from(now.minute()),
            std::cmp::Ordering::Greater => 0,
        };
        let free = openings(&self.lanes, self.range()?, earliest);
        if free.is_empty() {
            return None;
        }
        let buttons: Vec<_> = free
            .into_iter()
            .enumerate()
            .map(|(at, range)| {
                let slot = Slot::of(self.slot.first, range);
                small_button(("opening", at))
                    .worded(from_to(slot.start, slot.end, clock))
                    .rounded_full()
                    .text_color(cx.paint().primary)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(slot, cx)))
                    .named(format!("opening {at}"))
            })
            .collect();
        Some(
            row()
                .flex_wrap()
                .gap(px(6.))
                .min_h(px(34.))
                .text_size(px(12.))
                .text_color(cx.paint().on_surface_variant)
                .child(symbol("schedule").size(px(16.)))
                .says(cx.text("calendar.lanes.suggestions"))
                .children(buttons),
        )
    }
}

impl Render for Lanes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let range = self.pulled().or(self.range());
        let clock = cx.clock();
        let midnight = crate::model::instant(self.slot.first.at(0, 0, 0, 0), &self.zone);
        let zone = SharedString::from(offset(&self.zone, midnight));
        let period = range.map(|range| {
            let slot = Slot::of(self.slot.first, range);
            from_to(slot.start, slot.end, clock)
        });
        let day = day_text(self.slot.first, false, clock);
        let hours: Vec<_> = (1..24)
            .map(|hour| {
                row()
                    .absolute()
                    .ends_at(px(6.))
                    .top(px(hour as f32 * HOUR - 8.))
                    .h(px(16.))
                    .text_size(px(11.))
                    .text_color(paint.on_surface_variant)
                    .child(clock.hour(hour as i8))
            })
            .collect();
        let head = row()
            .gap(px(4.))
            .child(
                icon_button(
                    "lanes-before",
                    "chevron_left",
                    cx.text("calendar.previous.day"),
                )
                .on_click(cx.listener(|this, _, _, cx| this.turn(-1, cx)))
                .named("lanes-before"),
            )
            .child(div().font_weight(MEDIUM).says(day))
            .child(
                icon_button("lanes-after", "chevron_right", cx.text("calendar.next.day"))
                    .on_click(cx.listener(|this, _, _, cx| this.turn(1, cx)))
                    .named("lanes-after"),
            )
            .children(period.map(|period| {
                div()
                    .ms(px(4.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(paint.primary.opacity(0.09))
                    .text_color(paint.primary)
                    .child(period)
            }));
        let (first, fits) = (self.first(), self.fits());
        let more = first.saturating_add(fits) < self.lanes.len();
        let head = head.when(first > 0 || more, |head| {
            let pass = |name: &'static str, icon: &str, id: &str, on: bool, may: bool| {
                icon_button(name, icon, cx.text(id))
                    .disabled(!may)
                    .on_click(cx.listener(move |this, _, _, cx| this.pass(on, cx)))
                    .named(name)
            };
            let before = pass(
                "lanes-prior",
                "chevron_left",
                "calendar.lanes.prior",
                false,
                first > 0,
            );
            let after = pass(
                "lanes-more",
                "chevron_right",
                "calendar.lanes.more",
                true,
                more,
            );
            head.child(div().flex_1()).child(before).child(after)
        });
        let seen = || self.lanes.iter().enumerate().skip(first).take(fits);
        let people: Vec<_> = seen()
            .map(|(at, lane)| self.draw_person(at, lane, range, cx))
            .collect();
        let lanes: Vec<_> = seen()
            .map(|(at, lane)| self.draw_lane(at - first, lane, range, cx))
            .collect();
        let bounds = self.bounds.clone();
        let ring = paint.primary;
        let lines = (1..24).map(|hour| {
            div()
                .absolute()
                .at_start()
                .at_end()
                .top(px(hour as f32 * HOUR))
                .h(px(1.))
                .bg(line_ink(cx))
        });
        let grid = div()
            .id("lanes-grid")
            .role(Role::Grid)
            .aria_label(cx.text("calendar.lanes.move"))
            .track_focus(&self.focus)
            .tab_index(0)
            .focus_visible(|grid| grid.border_1().border_color(ring))
            .on_key_down(cx.listener(Self::key))
            .relative()
            .flex_1()
            .h_full()
            .child(noted(move |at| bounds.set(at)))
            .children(lines)
            .child(row().items_stretch().size_full().children(lanes))
            .children(range.map(|range| self.draw_band(range, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.press(Pull::Draw, event.position.y, cx);
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
            .named("lanes-grid");
        column()
            .w_full()
            .when(self.high.is_none(), |lanes| lanes.h_full())
            .gap(px(8.))
            .child(head)
            .children(self.summary(cx))
            .child(if self.waiting && self.lanes.is_empty() {
                waiting(cx).into_any_element()
            } else {
                column()
                    .map(|hours| match self.high {
                        Some(high) => hours.h(px(high)),
                        None => hours.flex_1().min_h_0(),
                    })
                    .border_1()
                    .border_color(line_ink(cx))
                    .rounded(px(12.))
                    .bg(paint.surface)
                    .overflow_hidden()
                    .child(
                        row()
                            .flex_none()
                            .items_stretch()
                            .pe(px(BAR))
                            .rounded_t(px(11.))
                            .bg(paint.surface_container)
                            .border_b_1()
                            .border_color(line_ink(cx))
                            .child(
                                row()
                                    .w(px(GUTTER))
                                    .flex_none()
                                    .justify_center()
                                    .text_size(px(11.))
                                    .text_color(paint.on_surface_variant)
                                    .child(zone),
                            )
                            .children(people),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .id("lanes")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .on_scroll(inner_first(&self.scroll))
                                    .child(
                                        row()
                                            .items_stretch()
                                            .h(px(24. * HOUR))
                                            .pe(px(BAR))
                                            .child(
                                                div()
                                                    .relative()
                                                    .w(px(GUTTER))
                                                    .flex_none()
                                                    .children(hours),
                                            )
                                            .child(grid),
                                    ),
                            )
                            .vertical_scrollbar(&self.scroll),
                    )
                    .into_any_element()
            })
            .children(self.draw_openings(cx))
            .children(self.draw_heard(cx))
    }
}
