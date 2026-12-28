//! What is drawn on the ground of the timeline: bars, lines between tasks, and names.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, CursorStyle, Div, Hsla, IntoElement, MouseButton,
    MouseDownEvent, PathBuilder, SharedString, Window, anchored, canvas, deferred, div, point,
    prelude::*, px, size,
};
use jiff::civil::{Date, Weekday};
use ows_api::projects::project_get::{Dependency, Project};
use ows_ui::{
    Language, MEDIUM, Named, Paints, When, Words,
    cut::cut,
    parts::{Pressed, column, row, symbol},
    tip::Tip,
};

use super::{Gantt, Hold, Line, ROW, head::diamond};
use crate::{
    axis::{Axis, Part, State, Warning, aside, clashes, day_of, days_of, state, warning},
    bits::short_day,
    goal::{Record, zone},
    sources::{EVENT, Item, Kind, start_of},
};

/// Where a bar is on its line, and where it is with the planned days below it.
const BAR: f32 = 12.;
const RAISED: f32 = 7.;
const HIGH: f32 = 22.;
/// How wide a point is from corner to corner: twelve pixels, turned on a corner.
const POINT: f32 = 17.;

/// The color of how something stands, and that of words on it.
pub(super) fn colors(how: State, cx: &App) -> (Hsla, Hsla) {
    let paint = cx.paint();
    match how {
        State::Planned => (paint.primary, paint.on_primary),
        State::Done => (paint.success, paint.on_success),
        State::Late => (paint.error, paint.on_error),
        State::Event => (paint.tertiary, paint.surface),
    }
}
pub fn color_of(how: State, cx: &App) -> Hsla {
    colors(how, cx).0
}
/// The day and the time something begins, whichever year it is in: what is near on the timeline needs none.
pub(super) fn moment(at: i64, cx: &App) -> String {
    let between = match cx.language() {
        Language::English => ", ",
        Language::Chinese => " ",
    };
    format!("{}{between}{}", short_day(at, cx), cx.clock().time(at))
}
/// The same of a day alone.
pub(super) fn short(day: Date, cx: &App) -> String {
    short_day(start_of(day, &zone(cx)), cx)
}
/// `Dec 30 – Jan 2`, or the day a task is due by, with the hours where it has some.
fn when(item: &Item, cx: &App) -> SharedString {
    let say = |at: i64| match item.all_day {
        true => short_day(at, cx),
        false => moment(at, cx),
    };
    match (item.start, item.end) {
        (None, _) => cx.text("projects.plan.unscheduled"),
        (Some(start), Some(end)) => {
            let last = end - i64::from(item.all_day);
            let range = [("start", say(start).into()), ("end", say(last).into())];
            cx.text_with("projects.plan.inRange", &range)
        }
        (Some(start), None) => cx.text_with("projects.plan.due", &[("date", say(start).into())]),
    }
}

impl Gantt {
    /// Everything there is to say about a line, for whoever rests the pointer on its name.
    fn hint(&self, line: &Line, warned: Option<&(Warning, String)>, cx: &App) -> SharedString {
        let item = &line.item;
        let when = when(item, cx);
        let late = match state(item) {
            State::Late if item.overdue => Some("projects.summary.overdue"),
            State::Late => Some("projects.plan.afterDue"),
            _ => None,
        };
        let join = |parts: Vec<SharedString>| -> SharedString {
            let parts = parts.iter().filter(|part| !part.is_empty());
            let parts = parts.map(SharedString::to_string).collect::<Vec<_>>();
            parts.join(" \u{b7} ").into()
        };
        let hint = join(
            late.map(|id| cx.text(id))
                .into_iter()
                .chain([when])
                .collect(),
        );
        let detail = match (&line.plan, &self.axis) {
            (Some(plan), Some(axis)) => {
                let plan = format!("{} \u{2013} {}", axis.at(plan.first), axis.at(plan.last));
                let words = [("current", hint.into()), ("plan", plan.into())];
                cx.text_with("projects.plan.compareTip", &words)
            }
            _ => {
                let who = item.assignee.as_ref().map(|who| who.name.clone().into());
                join(who.into_iter().chain([hint]).collect())
            }
        };
        let warned = warned.map(|(warning, title)| {
            let id = match warning {
                Warning::Overlap => "projects.plan.overlap",
                Warning::Blocked => "projects.plan.blocked",
            };
            SharedString::from(format!("{} \u{b7} {title}", cx.text(id)))
        });
        let title = SharedString::from(item.title.clone());
        join([title, detail].into_iter().chain(warned).collect())
    }

    fn draw_bar(
        &self,
        at: usize,
        line: &Line,
        plan: bool,
        moves: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let paint = cx.paint();
        let span = if plan { line.plan? } else { line.span? };
        let (mut first, mut last) = (span.first, span.last);
        let width = self.width();
        let item = &line.item;
        let held = match &self.hold {
            Some(Hold::Bar {
                id,
                part,
                plan: which,
                days,
                ..
            }) if *id == item.id && *which == plan => {
                first += if *part == Part::End { 0 } else { *days };
                last += if *part == Part::Start { 0 } else { *days };
                Some(*days)
            }
            _ => None,
        };
        let (color, ink) = colors(state(item), cx);
        let is_point = !plan && line.is_point();
        let line_top = if line.plan.is_some() { RAISED } else { BAR };
        let left = first as f32 * width;
        let long = ((last + 1 - first) as f32 * width).max(width / 2.);
        let name = if plan { "plan" } else { "bar" };
        let id = item.id.clone();
        let this = cx.entity().downgrade();
        let hold = move |part: Part| {
            let (this, id) = (this.clone(), id.clone());
            move |event: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                let _ = this.update(cx, |this, cx| {
                    this.take((id.clone(), part, plan), event.position, cx);
                });
            }
        };
        let words = match (plan, moves) {
            (true, _) => {
                let axis = self.axis.as_ref()?;
                let (first, last) = (axis.at(span.first), axis.at(span.last));
                let words = cx.text("projects.plan.baseline");
                format!("{words} \u{b7} {first} \u{2013} {last}").into()
            }
            (false, true) => cx.text("projects.plan.move"),
            (false, false) => item.title.clone().into(),
        };
        let shown = item.clone();
        let key = item.key();
        let group = SharedString::from(format!("{name} {key}"));
        let lit = key.clone();
        let bar = div()
            .id(group.clone())
            .group(group.clone())
            .absolute()
            // What is on the way below the pointer says nothing while something is dragged.
            .when(self.hold.is_none(), |bar| bar.tip(words))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.light(&lit, *on, cx)));
        // The line around it keeps its distance, as the keyboard's does.
        let around = {
            let ring =
                |wide: f32, color| BoxShadow::new(px(0.), px(0.), color).spread_radius(px(wide));
            vec![ring(4., color), ring(2., paint.card)]
        };
        let bar = if is_point {
            bar.left(px(left + (width - POINT) / 2.))
                .top(px(line_top + (HIGH - POINT) / 2.))
                .size(px(POINT))
                .child(diamond(POINT, 3., color))
        } else {
            let radius = px(if plan { 4. } else { 7. });
            let (top, high) = if plan { (32., 8.) } else { (line_top, HIGH) };
            let says = !plan && long > 90. && !self.is_narrow();
            let title = says.then(|| {
                let title = div().px(px(8.)).truncate().text_size(px(12.));
                title.child(cut(item.title.clone()))
            });
            let ground = if plan {
                paint.on_surface_variant.opacity(0.68)
            } else {
                color
            };
            bar.left(px(left))
                .top(px(top))
                .w(px(long))
                .h(px(high))
                .when(!span.before, |bar| bar.rounded_l(radius))
                .when(!span.after, |bar| bar.rounded_r(radius))
                .bg(ground)
                .text_color(ink)
                .flex()
                .items_center()
                .when(moves && !plan, |bar| {
                    let shadow = around.clone();
                    let bar = bar.hover(move |bar| bar.shadow(shadow));
                    bar.when(held.is_some(), |bar| bar.shadow(around))
                })
                .when(plan, |bar| {
                    bar.hover(|bar| bar.bg(paint.on_surface_variant))
                })
                .children(title)
        };
        let bar = if moves {
            let cursor = match held {
                Some(_) => CursorStyle::ClosedHand,
                None => CursorStyle::OpenHand,
            };
            bar.cursor(cursor)
                .on_mouse_down(MouseButton::Left, hold(Part::All))
        } else {
            bar.cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| this.open(&shown, window, cx)))
        };
        let edge = |part: Part| {
            let (side, cut_off) = match part {
                Part::End => ("end", span.after),
                _ => ("start", span.before),
            };
            if cut_off {
                return None;
            }
            // What says that it can be pulled shows with the pointer on the bar.
            let sign = div()
                .w(px(2.))
                .h(px(12.))
                .bg(ink)
                .opacity(0.)
                .group_hover(group.clone(), |sign| sign.opacity(1.));
            let edge = div()
                .id(SharedString::from(format!("{name} {side} {key}")))
                .absolute()
                .top_0()
                .h_full()
                .w(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_down(MouseButton::Left, hold(part))
                .when(!plan, |edge| edge.child(sign));
            let edge = if part == Part::End {
                edge.right_0()
            } else {
                edge.left_0()
            };
            Some(edge.named(format!("{name} {side} of {}", item.title)))
        };
        let edges = (moves && !is_point).then(|| [edge(Part::Start), edge(Part::End)]);
        let edges = edges.into_iter().flatten().flatten().collect::<Vec<_>>();
        let bubble = held.filter(|days| *days != 0).and_then(|days| {
            let axis = self.axis.as_ref()?;
            let mut words = format!("{days:+} \u{b7} {}", short(axis.at(first), cx));
            if !is_point {
                words = format!("{words} \u{2013} {}", short(axis.at(last), cx));
            }
            // On the first line there is no room above.
            let top = if at == 0 {
                line_top + HIGH + 4.
            } else {
                line_top - 28.
            };
            let bubble = div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .bg(paint.on_surface)
                .text_color(paint.surface)
                .text_size(px(12.))
                .line_height(px(18.))
                .font_weight(MEDIUM)
                .whitespace_nowrap()
                .child(words);
            Some(deferred(bubble))
        });
        let bar = bar.children(edges).named(format!("{name} {}", item.title));
        Some(div().child(bar).children(bubble).into_any_element())
    }
    pub(super) fn draw_line(
        &self,
        goal: &Project,
        at: usize,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let moves = self.may_move(goal, &line.item, cx);
        let bar = self.draw_bar(at, line, false, moves, cx);
        let plan = self.draw_bar(at, line, true, moves, cx);
        let top = if line.plan.is_some() { RAISED } else { BAR };
        let ends = line.span.filter(|span| moves && !span.after);
        let connector = ends.map(|span| {
            let id = line.item.id.clone();
            let holds = matches!(&self.hold, Some(Hold::Line { id }) if *id == line.item.id);
            let (color, _) = colors(state(&line.item), cx);
            div()
                .id(SharedString::from(format!("line {}", line.item.key())))
                .absolute()
                .left(px((span.last + 1) as f32 * self.width() + 3.))
                .top(px(top + 4.))
                .size(px(14.))
                .rounded_full()
                .border(px(3.))
                .border_color(color)
                .bg(paint.card)
                .opacity(if holds || self.over == Some(at) {
                    1.
                } else {
                    0.
                })
                .cursor(CursorStyle::Crosshair)
                .when(self.hold.is_none(), |knob| {
                    knob.tip(cx.text("projects.plan.linkDrag"))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.take_other(Hold::Line { id: id.clone() }, event.position, cx);
                    }),
                )
                .named(format!("line from {}", line.item.title))
        });
        let pins = self.draw_pins(goal, line, top, cx);
        div()
            .absolute()
            .left_0()
            .top(px(at as f32 * ROW))
            .w_full()
            .h(px(ROW))
            .children(plan)
            .children(bar)
            .children(connector)
            .children(pins)
            .into_any_element()
    }
    /// The meetings about a task stand on its line, one for each day there are some.
    fn draw_pins(
        &self,
        goal: &Project,
        line: &Line,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let paint = cx.paint();
        let plan = goal.plan();
        let about = plan.discussions.iter().flatten();
        let about = about.filter(|one| one.task_id == line.item.id && one.r#type == EVENT);
        let ids = about.map(|one| one.id.as_str()).collect::<Vec<_>>();
        let (Some(axis), true) = (&self.axis, self.events && !ids.is_empty()) else {
            return vec![];
        };
        let zone = cx.clock().zone.clone();
        let mut days = vec![];
        let events = self.items.iter();
        let events = events.filter(|item| item.kind == Kind::Event && ids.contains(&&*item.id));
        let mut pins = vec![];
        for item in events {
            let Some(span) = days_of(item, &zone).and_then(|(a, b)| axis.span(a, b)) else {
                continue;
            };
            if days.contains(&span.first) {
                continue;
            }
            days.push(span.first);
            let shown = item.clone();
            let pin = div()
                .id(SharedString::from(format!("pin {}", item.key())))
                .absolute()
                .left(px((span.first as f32 + 0.5) * self.width() - 10.))
                .top(px(top - 11.))
                .w(px(20.))
                .h(px(18.))
                .rounded(px(7.))
                .border_1()
                .border_color(paint.card)
                .bg(paint.success_container)
                .text_color(paint.on_success_container)
                .hover(|pin| pin.border_color(paint.success))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tip(item.title.clone())
                .on_click(cx.listener(move |this, _, window, cx| this.open(&shown, window, cx)))
                .child(symbol("videocam").size(px(14.)))
                .named(format!("pin {}", item.title));
            pins.push(pin.into_any_element());
        }
        pins
    }
    /// The ground of a line that the pointer is on, or that a line is drawn to.
    pub(super) fn draw_light(&self, at: usize, line: &Line, aimed: bool, cx: &App) -> Option<Div> {
        let color = self.light_of(line, aimed, cx)?;
        let ground = div().absolute().left_0().w_full().h(px(ROW));
        Some(ground.top(px(at as f32 * ROW)).bg(color))
    }
    fn light_of(&self, line: &Line, aimed: bool, cx: &App) -> Option<Hsla> {
        if aimed {
            return Some(cx.paint().primary_container);
        }
        let is_lit = self.lit.as_ref() == Some(&line.item.key());
        is_lit.then(|| colors(state(&line.item), cx).0.opacity(0.07))
    }
    pub(super) fn draw_name(
        &self,
        at: usize,
        line: &Line,
        aimed: bool,
        links: &[Dependency],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let item = &line.item;
        let warned = warning(item, &self.items, links);
        let clash = matches!(warned, Some((Warning::Overlap, _)));
        let words = match (&warned, item.start, item.end) {
            (Some((Warning::Overlap, _)), ..) => cx.text("projects.plan.overlap"),
            (Some((Warning::Blocked, _)), ..) => cx.text("projects.plan.blocked"),
            (None, None, _) => cx.text("projects.plan.unscheduled"),
            (None, Some(start), Some(end)) => {
                let (start, end) = (short_day(start, cx), short_day(end - 1, cx));
                let range = [("start", start.into()), ("end", end.into())];
                cx.text_with("projects.plan.inRange", &range)
            }
            (None, Some(start), None) => short_day(start, cx).into(),
        };
        let how = state(item);
        let narrow = self.is_narrow();
        // Whose it is stands beside when it is, and says more than a sign of what it is.
        let byline = item.assignee.as_ref().map(|who| {
            let picture = who.picture.clone();
            let chip = crate::bits::whose("who", (&who.id, &who.name), picture, 20., cx);
            let most = if narrow { 1. } else { 0.58 };
            row().flex_none().max_w(gpui::relative(most)).child(chip)
        });
        let sign = (item.assignee.is_none() && !narrow).then(|| {
            let icon = match item.kind {
                _ if item.done() => "check",
                Kind::Task => "checklist",
                _ => "calendar_month",
            };
            let sign = symbol(icon).size(px(18.)).flex_none();
            sign.text_color(colors(how, cx).0)
        });
        // Beside a person there is no room for a date where all is narrow, only for the color of a conflict.
        let when = (byline.is_none() || !narrow).then(|| {
            let color = if clash || how == State::Late {
                paint.error
            } else {
                paint.on_surface_variant
            };
            div()
                .min_w_0()
                .truncate()
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(color)
                .child(cut(words))
        });
        let (shown, key) = (item.clone(), item.key());
        let hint = self.hint(line, warned.as_ref(), cx);
        let title = div()
            .id(SharedString::from(format!("named {key}")))
            .relative()
            .max_w_full()
            .rounded(px(3.))
            .truncate()
            .text_size(px(13.))
            .line_height(px(20.))
            .font_weight(MEDIUM)
            .when(narrow && clash, |title| title.text_color(paint.error))
            .pressed(paint.focus_ring)
            .hover(|title| title.text_color(paint.primary).underline())
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.light(&key, *on, cx)))
            .on_click(cx.listener(move |this, _, window, cx| this.open(&shown, window, cx)))
            .tip(hint)
            .child(cut(item.title.clone()))
            .named(format!("timed {}", item.title));
        row()
            .absolute()
            .left_0()
            .top(self.scroll.offset().y + px(at as f32 * ROW))
            .w_full()
            .h(px(ROW))
            .gap(px(if narrow { 4. } else { 10. }))
            .px(px(if narrow { 6. } else { 10. }))
            .border_b_1()
            .border_color(paint.outline_variant.opacity(0.7))
            .children(self.light_of(line, aimed, cx).map(|color| {
                // It has a ground of its own, and not one below the words that a corner could cut.
                div().absolute().inset_0().bg(color)
            }))
            .children(sign)
            .child(
                column()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .child(title)
                    .child(
                        row()
                            .w_full()
                            .min_w_0()
                            .gap(px(4.))
                            // The face begins where the title does.
                            .when(byline.is_some(), |line| line.ml(px(-2.)))
                            .children(byline)
                            .children(when),
                    ),
            )
            .into_any_element()
    }
    /// A bar that is out of sight is a click away.
    pub(super) fn draw_seek(
        &self,
        at: usize,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let item = &line.item;
        if matches!(&self.hold, Some(Hold::Bar { id, .. }) if *id == item.id) {
            return None;
        }
        let area = f32::from(self.placed?);
        let left = -f32::from(self.scroll.offset().x);
        let (width, place) = (self.width(), line.place());
        let sight = (left / width, area / width);
        let is_before = aside(&place, line.is_point(), sight, width)?;
        let paint = cx.paint();
        let title = SharedString::from(item.title.clone());
        let label = cx.text_with("projects.plan.locate", &[("title", title.clone().into())]);
        let icon = if is_before {
            "arrow_back"
        } else {
            "arrow_back-mirrored"
        };
        let color = colors(state(item), cx).0;
        let high = if self.is_narrow() { 32. } else { 28. };
        let y = f32::from(self.scroll.offset().y) + at as f32 * ROW + (ROW - high) / 2.;
        let seek = div()
            .id(SharedString::from(format!("seek {}", item.key())))
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .absolute()
            .top(px(y))
            .size(px(high))
            .rounded_full()
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.card)
            .text_color(color)
            .shadow_sm()
            .flex()
            .items_center()
            .justify_center()
            .pressed(paint.focus_ring)
            .hover(|seek| seek.border_color(color))
            .tip(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.look_at((place.first + place.last) as f32 / 2., cx);
            }))
            .child(symbol(icon).size(px(18.)));
        let seek = if is_before {
            seek.left(px(8.))
        } else {
            seek.right(px(8.))
        };
        Some(seek.named(format!("seek {title}")).into_any_element())
    }
    /// What a line that is drawn is for.
    pub(super) fn draw_hint(&self, cx: &App) -> Option<AnyElement> {
        let Some(Hold::Line { .. }) = self.hold else {
            return None;
        };
        let paint = cx.paint();
        let words = div()
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(paint.inverse_surface)
            .text_color(paint.on_inverse_surface)
            .text_size(px(12.))
            .child(cx.text("projects.plan.linkDrag"));
        let at = self.pointer + point(px(12.), px(12.));
        Some(deferred(anchored().position(at).child(words)).into_any_element())
    }

    /// The lines of the days, of today, the milestones and the deadline, and those that join tasks.
    pub(super) fn draw_ground(
        &self,
        goal: &Project,
        axis: &Axis,
        seen: (usize, usize),
        tall: f32,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let width = self.width();
        let zone = cx.clock().zone.clone();
        let deadline = goal.deadline().map(|at| axis.index(day_of(at, &zone)));
        let at = self.lines.iter().enumerate();
        let at = at.filter(|(_, line)| line.item.kind == Kind::Task);
        let at = at.map(|(at, line)| (line.item.id.clone(), at));
        let at = at.collect::<HashMap<_, _>>();
        // Only what begins or ends on a drawn line is painted: a line that crosses them says nothing here.
        let near = |at: usize| at >= seen.0 && at < seen.1;
        let links = goal.plan().dependencies.into_iter().filter_map(|link| {
            let (i, j) = (*at.get(&link.before)?, *at.get(&link.after)?);
            if !near(i) && !near(j) {
                return None;
            }
            let (from, to) = (&self.lines[i], &self.lines[j]);
            let half = |line: &Line| if line.item.end.is_none() { 0.5 } else { 0. };
            let start = from.place().last as f32 + 1. - half(from);
            let end = to.place().first as f32 + half(to);
            let clash = clashes(&from.item, &to.item);
            Some(((i, j), (start * width, end * width), clash))
        });
        let links = links.collect::<Vec<_>>();
        let (from, to) = self.days_seen();
        let days = (from..to).map(|day| {
            let date = axis.at(day);
            let off = date.weekday().to_monday_zero_offset() > 4;
            (day, off, date.weekday() == Weekday::Monday)
        });
        let days = days.collect::<Vec<_>>();
        let marks = goal.plan().milestones;
        let marks = marks.iter();
        let marks = marks.filter_map(|mark| Some(axis.index(mark.date.parse().ok()?)));
        let marks = marks.filter(|day| *day >= from && *day < to);
        let marks = marks.collect::<Vec<_>>();
        let today = axis.today;
        // A dashed line is only drawn where it can be seen, as there may be a thousand tasks.
        let above = -f32::from(self.scroll.offset().y);
        let rows = self.lines.len().max(1) as f32 * ROW;
        let dashes = (above, (above + tall).min(rows));
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let origin = bounds.origin;
                let fill = |window: &mut Window, at: (f32, f32), of: (f32, f32), color: Hsla| {
                    let corner = origin + point(px(at.0), px(at.1));
                    let place = Bounds::new(corner, size(px(of.0), px(of.1)));
                    window.paint_quad(gpui::fill(place, color));
                };
                let dashed = |window: &mut Window, x: f32, wide: f32, color: Hsla| {
                    let dash = wide * 3.;
                    let mut y = (dashes.0 / (dash * 2.)).floor() * dash * 2.;
                    while y < dashes.1 {
                        fill(window, (x, y), (wide, dash.min(dashes.1 - y)), color);
                        y += dash * 2.;
                    }
                };
                for (day, off, monday) in days {
                    let x = day as f32 * width;
                    if off {
                        let color = paint.surface_tonal.opacity(0.65);
                        fill(window, (x, 0.), (width, rows), color);
                    }
                    if day == today {
                        let color = paint.primary.opacity(0.08);
                        fill(window, (x, 0.), (width, rows), color);
                    }
                    let line = if monday { 1. } else { 0.62 };
                    let color = paint.outline_variant.opacity(line);
                    fill(window, (x, 0.), (1., rows), color);
                    if day == today {
                        let middle = x + width / 2.;
                        fill(window, (middle, 0.), (1., rows), paint.primary);
                    }
                }
                let lines = seen.0..seen.1.max(1);
                for line in lines {
                    let place = (from as f32 * width, (line + 1) as f32 * ROW - 1.);
                    let wide = (to - from) as f32 * width;
                    let color = paint.outline_variant.opacity(0.7);
                    fill(window, place, (wide, 1.), color);
                }
                if let Some(day) = deadline {
                    let color = paint.error.opacity(0.65);
                    dashed(window, (day as f32 + 0.5) * width, 2., color);
                }
                for ((i, j), (x1, x2), clash) in links {
                    let color = if clash {
                        paint.error
                    } else {
                        paint.on_surface_variant
                    };
                    let y1 = (i as f32 + 0.5) * ROW;
                    let y2 = (j as f32 + 0.5) * ROW;
                    let at = |x: f32, y: f32| origin + point(px(x), px(y));
                    let mut path = PathBuilder::stroke(px(1.4));
                    path.move_to(at(x1, y1));
                    if x2 > x1 + 18. {
                        path.line_to(at(x2 - 10., y1));
                    } else {
                        let turn = y1 + if j > i { ROW / 2. } else { -ROW / 2. };
                        path.line_to(at(x1 + 9., y1));
                        path.line_to(at(x1 + 9., turn));
                        path.line_to(at(x2 - 10., turn));
                    }
                    path.line_to(at(x2 - 10., y2));
                    path.line_to(at(x2 - 2., y2));
                    path.move_to(at(x2 - 7., y2 - 4.));
                    path.line_to(at(x2 - 2., y2));
                    path.line_to(at(x2 - 7., y2 + 4.));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
                for day in marks {
                    dashed(window, (day as f32 + 0.5) * width, 1., paint.primary);
                }
            },
        )
        .absolute()
        .size_full()
    }
    /// The milestones, each at the top of its day.
    pub(super) fn draw_marks(
        &self,
        goal: &Project,
        axis: &Axis,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (from, to) = self.days_seen();
        let marks = goal.plan().milestones.into_iter().filter_map(|mark| {
            let at = axis.index(mark.date.parse().ok()?);
            (at >= from && at < to).then_some((mark, at))
        });
        let edits = goal.editable();
        let marks = marks.map(|(mark, at)| self.draw_mark(mark, at, edits, cx));
        marks.collect()
    }
}
