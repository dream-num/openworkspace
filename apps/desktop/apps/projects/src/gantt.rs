//! The timeline: every task as a bar over the days, with what waits for what, milestones, the deadline, and the events
//! above. Bars are moved by whole days with the mouse; exact times are in the task itself.

mod drag;
mod draw;
mod head;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, IntoElement, KeyDownEvent, Pixels, Point, Render,
    ScrollEvent, ScrollHandle, SharedString, Subscription, Task, Window, div, point, prelude::*,
    px,
};
use jiff::{ToSpan, civil::Date};
use ows_api::projects::project_get::Project;
use ows_ui::{
    Named, Paints, When, Words,
    parts::{column, measured},
};

use crate::{
    around::Around,
    axis::{Axis, Span, WIDTHS, between, days_of},
    details,
    fold::wrong,
    goal::{Goal, Record, zone},
    sources::{Item, Kind, start_of},
    work::Work,
};
use drag::Hold;

pub use draw::color_of;
pub use head::show;

const ROW: f32 = 46.;
const DAYS: f32 = 56.;
const EVENTS: f32 = 38.;
/// What is left free below the last line.
const FOOT: f32 = 12.;
/// How far one press of an arrow moves it.
const STEP: Pixels = px(40.);
/// How narrow the timeline is when the names beside it lose their dates, and then their room.
const NARROW: f32 = 760.;
const NARROWEST: f32 = 720.;
/// How many days share one reading of what comes again.
const CHUNK: i32 = 28;

/// One line of the timeline.
#[derive(Clone, Debug)]
struct Line {
    item: Item,
    span: Option<Span>,
    /// The days it was once planned for.
    plan: Option<Span>,
}
impl Line {
    fn place(&self) -> Span {
        self.span.or(self.plan).unwrap_or_default()
    }
    /// A task with only a day to be done by is a point on that day.
    fn is_point(&self) -> bool {
        self.span.is_some() && self.item.end.is_none() && self.item.kind == Kind::Task
    }
}

pub struct Gantt {
    goal: Entity<Goal>,
    /// The open view, where there is one: its filter holds for what is read here too.
    work: Option<Entity<Work>>,
    around: Entity<Around>,
    /// What the filters left over, and that with the occurrences around the days in sight.
    given: Vec<Item>,
    items: Vec<Item>,
    lines: Vec<Line>,
    axis: Option<Axis>,
    zoom: usize,
    events: bool,
    compare: bool,
    hold: Option<Hold>,
    /// The timeline is a stop of the keyboard.
    keys: FocusHandle,
    /// Where the pointer was last seen while something is dragged.
    pointer: Point<Pixels>,
    pan: Option<Task<()>>,
    /// The line below the pointer, and the one whose title or bar it is on.
    over: Option<usize>,
    lit: Option<String>,
    scroll: ScrollHandle,
    /// How wide all of it is, and how wide the days were when they were last put in place.
    wide: Pixels,
    placed: Option<Pixels>,
    /// The day that was found by typing.
    sought: Option<i32>,
    _heard: Vec<Subscription>,
}
/// The days that are not planned yet were asked for.
pub struct Unscheduled;
impl EventEmitter<Unscheduled> for Gantt {}

impl Gantt {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let around = cx.new(|cx| Around::new(goal.clone(), cx));
        let heard = vec![cx.observe(&around, |this, _, cx| this.arrange(cx))];
        Self {
            goal,
            work: None,
            around,
            given: vec![],
            items: vec![],
            lines: vec![],
            axis: None,
            zoom: 0,
            events: true,
            compare: true,
            hold: None,
            keys: cx.focus_handle().tab_stop(true),
            pointer: Point::default(),
            pan: None,
            over: None,
            lit: None,
            scroll: ScrollHandle::new(),
            wide: px(0.),
            placed: None,
            sought: None,
            _heard: heard,
        }
    }
    /// The same in an open view.
    pub fn within(mut self, work: Entity<Work>) -> Self {
        self.work = Some(work);
        self
    }
    fn width(&self) -> f32 {
        WIDTHS[self.zoom]
    }
    fn names(&self) -> f32 {
        let wide = f32::from(self.wide);
        if wide <= NARROWEST {
            148.
        } else {
            (wide * 0.22).clamp(215., 304.)
        }
    }
    fn is_narrow(&self) -> bool {
        f32::from(self.wide) <= NARROW
    }
    /// The day in the middle of what is in sight.
    pub fn center(&self) -> Option<Date> {
        let axis = self.axis.as_ref()?;
        self.placed?;
        let middle = self.middle(self.scroll.bounds().size.width) + 0.5;
        Some(axis.at((middle.floor() as i32).clamp(0, axis.length - 1)))
    }
    fn middle(&self, area: Pixels) -> f32 {
        f32::from(area / 2. - self.scroll.offset().x) / self.width() - 0.5
    }
    /// Takes what is to be drawn: what the filter above left over, and all there is.
    pub fn show(&mut self, items: Vec<Item>, all: &[Item], cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let clock = cx.clock();
        // An event that comes again counts with its first time alone, or no project with one would ever end.
        let tasks = all.iter().filter(|item| item.kind == Kind::Task).cloned();
        let rows = self.goal.read(cx).all();
        let own = rows.iter().filter_map(|row| row.item.clone());
        let own = own.filter(|item| item.kind == Kind::Event);
        let known = tasks.chain(own).collect::<Vec<_>>();
        let axis = Axis::of(&goal, &known, clock.now().date(), &clock.zone);
        // An earlier task makes the axis begin earlier. What was looked at stays where it was.
        if let Some(old) = &self.axis {
            let more = between(axis.origin, old.origin);
            let at = self.scroll.offset();
            self.scroll
                .set_offset(point(at.x - px(more as f32 * self.width()), at.y));
        }
        self.axis = Some(axis);
        self.given = items;
        self.arrange(cx);
    }
    /// Puts what there is on its lines.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(goal), Some(axis)) = (self.goal.read(cx).ready(), self.axis.clone()) else {
            return;
        };
        let work = self.work.as_ref().map(|work| work.read(cx));
        let fits = |item: &Item| work.is_none_or(|work| work.model.matches(item, &work.view));
        self.items = self.around.read(cx).among(&self.given, fits);
        let sought = work.is_some_and(|work| !work.view.query.trim().is_empty());
        let zone = &cx.clock().zone;
        let plan = goal.plan();
        let featured = plan.featured_events.clone().unwrap_or_default();
        let planned = |id: &str| {
            let mut all = plan.baselines.iter().flatten();
            let one = all.find(|one| one.task_id == id)?;
            axis.span(one.start.parse().ok()?, one.end.parse().ok()?)
        };
        let line = |item: &Item| {
            let event = item.kind == Kind::Event;
            if event && !featured.contains(&item.id) {
                return None;
            }
            let span = days_of(item, zone).and_then(|(first, last)| axis.span(first, last));
            let plan = planned(&item.id).filter(|_| self.compare && !event);
            (span.is_some() || plan.is_some()).then(|| Line {
                item: item.clone(),
                span,
                plan,
            })
        };
        self.lines = self.items.iter().filter_map(line).collect();
        // What was found by typing is brought into sight.
        let first = self.lines.first().map(|line| line.place().first);
        let first = first.filter(|_| sought);
        if first != self.sought {
            self.sought = first;
            if let Some(first) = first.filter(|_| self.placed.is_some()) {
                self.look_at(first as f32, cx);
                self.scroll
                    .set_offset(point(self.scroll.offset().x, px(0.)));
            }
        }
    }
    fn look_at(&mut self, day: f32, cx: &mut Context<Self>) {
        let area = self.scroll.bounds().size.width;
        let length = self.axis.as_ref().map_or(0, |axis| axis.length);
        let most = (px(length as f32 * self.width()) - area).max(px(0.));
        let x = px((day + 0.5) * self.width()) - area / 2.;
        let y = self.scroll.offset().y;
        self.scroll.set_offset(point(-x.clamp(px(0.), most), y));
        cx.notify();
    }
    /// Puts the days in place once their room is known, and keeps what was in the middle when that changes.
    fn settle(&mut self, axis: &Axis, cx: &mut Context<Self>) {
        let area = self.scroll.bounds().size.width;
        if area <= px(0.) || self.placed == Some(area) {
            return;
        }
        let day = match (self.placed, self.sought) {
            (Some(old), _) => self.middle(old),
            (None, Some(day)) => day as f32,
            (None, None) => {
                let days = f32::from(area) / self.width();
                if ((axis.last - axis.first) as f32) < days {
                    (axis.first + axis.last) as f32 / 2.
                } else {
                    axis.first as f32 + days / 3.
                }
            }
        };
        self.placed = Some(area);
        self.look_at(day, cx);
    }
    fn set_zoom(&mut self, zoom: usize, cx: &mut Context<Self>) {
        let middle = self.middle(self.scroll.bounds().size.width);
        self.zoom = zoom.min(WIDTHS.len() - 1);
        self.look_at(middle, cx);
    }
    /// Shows all of the project at once, as far as the days can be made that narrow.
    fn fit(&mut self, cx: &mut Context<Self>) {
        let Some(axis) = self.axis.clone() else {
            return;
        };
        let wide = f32::from(self.scroll.bounds().size.width);
        let days = (axis.last - axis.first + 3) as f32;
        let fits = WIDTHS.iter().filter(|width| **width * days <= wide).count();
        self.zoom = fits.saturating_sub(1);
        self.look_at((axis.first + axis.last) as f32 / 2., cx);
    }
    /// Asks for what comes again around the days in sight.
    fn look_around(&mut self, cx: &mut Context<Self>) {
        let Some(center) = self.center() else { return };
        let (place, today) = (zone(cx), cx.clock().now().date());
        let days = f32::from(self.scroll.bounds().size.width) / self.width();
        let radius = 45.min((days / 2.).ceil() as i32 + 8);
        let chunk = between(today, center).div_euclid(CHUNK) * CHUNK;
        let day = |by: i32| today.saturating_add(i64::from(by).days());
        let during = (
            start_of(day(chunk - radius), &place),
            start_of(day(chunk + CHUNK + radius), &place),
        );
        self.around.update(cx, |around, cx| around.look(during, cx));
    }
    fn open(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        match &self.work {
            Some(work) if item.kind == Kind::Task => details::open(work, &item.id, window, cx),
            _ => show(&self.goal, item, window, cx),
        }
    }
    /// Says that the pointer is on the title or the bar of something, or has left it.
    fn light(&mut self, key: &str, on: bool, cx: &mut Context<Self>) {
        let known = self.lit.as_deref() == Some(key);
        if on != known {
            self.lit = on.then(|| key.to_owned());
            cx.notify();
        }
    }
    fn may_move(&self, goal: &Project, item: &Item, cx: &Context<Self>) -> bool {
        let task = item.kind == Kind::Task && item.status == "open" && item.editable;
        task && goal.editable() && !self.goal.read(cx).busy
    }
    /// How high the timeline is: as high as its lines, up to a part of the window.
    fn high(&self, lines: usize, window: &Window) -> f32 {
        let room = f32::from(ows_ui::frame::inner(window).size.height);
        let most = if self.is_narrow() {
            room * 0.52
        } else {
            (room - 440.).clamp(300., 720.)
        };
        (self.top() + lines as f32 * ROW + FOOT).min(most)
    }
    /// Where the lines begin.
    fn top(&self) -> f32 {
        DAYS + if self.events { EVENTS } else { 0. }
    }
}

impl Render for Gantt {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (Some(goal), Some(axis)) = (self.goal.read(cx).ready(), self.axis.clone()) else {
            return column();
        };
        self.settle(&axis, cx);
        self.look_around(cx);
        let paint = cx.paint();
        let (rows, top, names) = (self.lines.len().max(1), self.top(), self.names());
        let tall = self.high(rows, window);
        let offset = self.scroll.offset();
        let first = (-f32::from(offset.y) / ROW).floor().max(0.) as usize;
        let last = (first + (tall / ROW) as usize + 3).min(self.lines.len());
        let seen = (first.saturating_sub(1), last);
        let shown = self.lines.get(seen.0..seen.1).unwrap_or_default().to_vec();
        let shown = shown
            .iter()
            .enumerate()
            .map(|(at, line)| (seen.0 + at, line));
        let shown = shown.collect::<Vec<_>>();
        let aimed = self.aimed().map(|line| line.item.key());
        let grounds = shown.iter().filter_map(|(at, line)| {
            let aimed = aimed.as_ref() == Some(&line.item.key());
            self.draw_light(*at, line, aimed, cx)
        });
        let grounds = grounds.collect::<Vec<_>>();
        let bars = shown.iter();
        let bars = bars.map(|(at, line)| self.draw_line(&goal, *at, line, cx));
        let bars = bars.collect::<Vec<_>>();
        let links = goal.plan().dependencies;
        let lines = shown.iter();
        let lines = lines.map(|(at, line)| {
            let aimed = aimed.as_ref() == Some(&line.item.key());
            self.draw_name(*at, line, aimed, &links, cx)
        });
        let lines = lines.collect::<Vec<_>>();
        let seeks = shown.iter();
        let seeks = seeks.filter_map(|(at, line)| self.draw_seek(*at, line, cx));
        let seeks = seeks.collect::<Vec<_>>();
        let marks = self.draw_marks(&goal, &axis, cx);
        let ground = self.draw_ground(&goal, &axis, seen, tall, cx);
        let head = self.draw_head(&goal, &axis, cx);
        let measure = measured(
            |this: &mut Self, room, cx| {
                if std::mem::replace(&mut this.wide, room.width) != room.width {
                    cx.notify();
                }
            },
            cx,
        );
        let scroll = self.scroll.clone();
        // The names go along with the lines beside them.
        let along = cx.listener(move |_, event: &ScrollEvent, window, cx| {
            let by = event.delta.pixel_delta(window.line_height()).y;
            let at = scroll.offset();
            let most = scroll.max_offset().y;
            scroll.set_offset(point(at.x, (at.y + by).max(-most).min(px(0.))));
            cx.notify();
        });
        // It is a stop of the keyboard of its own, and the arrows move it, as they do on the page.
        let step = cx.listener(|this, event: &KeyDownEvent, _, cx| {
            let room = this.scroll.bounds().size;
            let (x, y) = match event.keystroke.key.as_str() {
                "left" => (STEP, px(0.)),
                "right" => (-STEP, px(0.)),
                "up" => (px(0.), STEP),
                "down" => (px(0.), -STEP),
                "pageup" => (px(0.), room.height * 0.9),
                "pagedown" => (px(0.), room.height * -0.9),
                _ => return,
            };
            let (at, most) = (this.scroll.offset(), this.scroll.max_offset());
            let to = |at: Pixels, most: Pixels| at.max(-most).min(px(0.));
            let to = point(to(at.x + x, most.x), to(at.y + y, most.y));
            this.scroll.set_offset(to);
            cx.stop_propagation();
            cx.notify();
        });
        let days = div()
            .id("timeline")
            .track_focus(&self.keys)
            .role(gpui::Role::Group)
            .aria_label(cx.text("projects.panel.gantt"))
            .on_key_down(step)
            .absolute()
            .left(px(names))
            .right_0()
            .top(px(top))
            .bottom_0()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .relative()
                    .w(px(axis.length as f32 * self.width()))
                    .h(px(rows as f32 * ROW + FOOT))
                    .child(ground)
                    .children(grounds)
                    .children(marks)
                    .children(bars),
            );
        let chart = div()
            .id("timeline-chart")
            .relative()
            .h(px(tall + 2.))
            .w_full()
            .overflow_hidden()
            .rounded(px(16.))
            .border_1()
            .border_color(
                match self.keys.is_focused(window) && window.last_input_was_keyboard() {
                    true => paint.focus_ring,
                    false => paint.outline_variant,
                },
            )
            .bg(paint.card)
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    let bounds = this.scroll.bounds();
                    let y = event.position.y - bounds.top();
                    let line = f32::from(y - this.scroll.offset().y) / ROW;
                    let over = (y >= px(0.)).then_some(line as usize);
                    let over = over.filter(|line| *line < this.lines.len());
                    if std::mem::replace(&mut this.over, over) != over {
                        cx.notify();
                    }
                }),
            )
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !on && this.over.take().is_some() {
                    cx.notify();
                }
            }))
            .child(measure)
            .child(days)
            .child(
                div()
                    .absolute()
                    .left(px(names))
                    .right_0()
                    .top_0()
                    .h(px(top))
                    .overflow_hidden()
                    .child(div().absolute().h_full().left(offset.x).child(head)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .bottom_0()
                    .w(px(names))
                    .border_r_1()
                    .border_color(paint.outline_variant)
                    .overflow_hidden()
                    .on_scroll(along)
                    .children(lines),
            )
            .child(self.draw_corner(cx).w(px(names)))
            .child(
                div()
                    .absolute()
                    .left(px(names))
                    .right_0()
                    .top(px(top))
                    .bottom_0()
                    .overflow_hidden()
                    .children(seeks),
            )
            .children(self.draw_drag(cx))
            .named("timeline");
        let is_empty =
            self.lines.is_empty() && !self.items.iter().any(|one| one.kind == Kind::Event);
        let words = |id: &str| -> SharedString { cx.text(id) };
        let nothing = is_empty.then(|| {
            div()
                .py(px(20.))
                .text_center()
                .text_color(paint.on_surface_variant)
                .child(words("projects.plan.inMonth"))
        });
        let failed = self.around.read(cx).failed;
        let failed = failed.then(|| wrong(words("projects.summary.unavailable"), cx));
        column()
            .gap(px(12.))
            .child(self.draw_tools(&goal, &axis, cx))
            .children(failed)
            .child(chart)
            .children(nothing)
            .child(self.draw_key(&goal, cx))
            .children(self.draw_hint(cx))
    }
}
