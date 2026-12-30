//! Dragging on the timeline: bars and their ends, a line to the task that waits, and a stretch of days.

use std::time::Duration;

use gpui::{
    AnyElement, Context, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, canvas,
    point, prelude::*, px,
};
use jiff::{ToSpan, civil::Date};
use ows_api::projects::project_get::{Dependency, Plan};
use ows_ui::{When, Words, parts::toast};
use serde_json::json;

use super::{Gantt, Line, ROW};
use crate::{
    axis::{Moved, Part, shift},
    extras::Place,
    goal::{Goal, Record, Schedule, TaskUpdate},
    plan::turns_back,
    sources::{Item, Kind},
    task,
};

/// How near to the edge the days begin to move along, and how fast they do at most.
const EDGE: f32 = 24.;
const FASTEST: f32 = 16.;
const STEP: Duration = Duration::from_millis(16);

/// Something is dragged.
#[derive(Clone, Debug)]
pub(super) enum Hold {
    Bar {
        id: String,
        part: Part,
        /// The planned days below the bar, not the bar.
        plan: bool,
        /// Where it was taken hold of: on the days, not in the window, so that they may move below the pointer.
        from: Point<Pixels>,
        moved: bool,
        days: i32,
    },
    /// A line from a bar to the task that waits for it.
    Line {
        id: String,
    },
    Days {
        first: i32,
        last: i32,
    },
}

impl Gantt {
    /// How far a place in the window is from the beginning of the days.
    fn inside(&self, x: Pixels) -> Pixels {
        x - self.scroll.bounds().left() - self.scroll.offset().x
    }
    pub(super) fn take(
        &mut self,
        (id, part, plan): (String, Part, bool),
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.pointer = at;
        self.hold = Some(Hold::Bar {
            id,
            part,
            plan,
            from: point(self.inside(at.x), at.y),
            moved: false,
            days: 0,
        });
        cx.notify();
    }
    pub(super) fn take_other(&mut self, hold: Hold, at: Point<Pixels>, cx: &mut Context<Self>) {
        (self.pointer, self.hold) = (at, Some(hold));
        cx.notify();
    }
    /// The task on the line below the pointer.
    pub(super) fn aimed(&self) -> Option<&Line> {
        let Some(Hold::Line { id }) = &self.hold else {
            return None;
        };
        let bounds = self.scroll.bounds();
        let y = self.pointer.y - bounds.top();
        if y < px(0.) || y > bounds.size.height {
            return None;
        }
        let line = f32::from(y - self.scroll.offset().y) / ROW;
        let line = self.lines.get(line as usize)?;
        (line.item.kind == Kind::Task && line.item.id != *id).then_some(line)
    }
    /// Hears the pointer wherever it goes while something is dragged.
    pub(super) fn draw_drag(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.hold.as_ref()?;
        let this = cx.entity();
        let heard = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moving = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moving.update(cx, |this, cx| this.pull(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        this.update(cx, |this, cx| this.let_go(event, window, cx));
                    }
                });
            },
        );
        Some(heard.absolute().size_0().into_any_element())
    }
    fn pull(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.pointer = event.position;
        if event.pressed_button != Some(MouseButton::Left) {
            // It was let go of where nobody heard it.
            self.hold = None;
        }
        self.reckon();
        if self.beyond() != 0. && self.pan.is_none() {
            self.pan = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(STEP).await;
                    if !matches!(this.update(cx, |this, cx| this.go_along(cx)), Ok(true)) {
                        return;
                    }
                }
            }));
        }
        cx.notify();
    }
    /// What the drag has come to with the pointer where it is.
    fn reckon(&mut self) {
        let (x, y) = (self.inside(self.pointer.x), self.pointer.y);
        let (width, length) = (
            self.width(),
            self.axis.as_ref().map_or(1, |axis| axis.length),
        );
        match &mut self.hold {
            Some(Hold::Bar {
                from, days, moved, ..
            }) => {
                let by = f32::from(x - from.x);
                *moved |= by.hypot(f32::from(y - from.y)) >= 5.;
                *days = (by / width).round() as i32;
            }
            Some(Hold::Days { last, .. }) => {
                *last = ((f32::from(x) / width).floor() as i32).clamp(0, length - 1);
            }
            _ => {}
        }
    }
    /// How far the pointer is beyond the days in sight, or as good as there. A line goes to a task, not to a day.
    fn beyond(&self) -> f32 {
        if !matches!(self.hold, Some(Hold::Bar { .. } | Hold::Days { .. })) {
            return 0.;
        }
        let bounds = self.scroll.bounds();
        let (left, right) = (bounds.left() + px(EDGE), bounds.right() - px(EDGE));
        let x = self.pointer.x;
        f32::from(x - x.min(right).max(left))
    }
    /// Moves the days on below a pointer that is held at their edge. Says whether it goes on.
    fn go_along(&mut self, cx: &mut Context<Self>) -> bool {
        let by = (self.beyond() / 3.).clamp(-FASTEST, FASTEST);
        if by == 0. {
            self.pan = None;
            return false;
        }
        let at = self.scroll.offset();
        let most = self.scroll.max_offset().x;
        let x = (at.x - px(by)).max(-most).min(px(0.));
        self.scroll.set_offset(point(x, at.y));
        self.reckon();
        cx.notify();
        true
    }
    fn let_go(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pointer = event.position;
        self.reckon();
        let aim = self.aimed().map(|line| line.item.id.clone());
        let Some(hold) = self.hold.take() else { return };
        self.pan = None;
        cx.notify();
        match hold {
            Hold::Bar {
                id,
                part,
                plan,
                days,
                moved,
                ..
            } => {
                let Some(item) = self.items.iter().find(|item| item.id == id).cloned() else {
                    return;
                };
                if days == 0 {
                    // It was only clicked.
                    if part == Part::All && !moved {
                        self.open(&item, window, cx);
                    }
                } else if plan {
                    self.move_plan(&item, days, part, window, cx);
                } else {
                    self.move_task(&item, days, part, window, cx);
                }
            }
            Hold::Line { id } => {
                if let Some(aim) = aim {
                    self.connect(id, aim, window, cx);
                }
            }
            Hold::Days { first, last } => {
                let Some(axis) = &self.axis else { return };
                let days = Some((axis.at(first.min(last)), axis.at(first.max(last))));
                let draft = task::Draft {
                    days,
                    ..task::Draft::default()
                };
                match &self.work {
                    Some(work) => task::create_in(work, draft, window, cx),
                    None => task::create(&self.goal, draft, window, cx),
                }
            }
        }
    }
    fn move_task(
        &mut self,
        item: &Item,
        days: i32,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(moved) = shift(item, days, part, &cx.clock().zone) else {
            return toast(cx.text("projects.plan.rangeError"), window, cx);
        };
        let mut input = json!({ "item": item.id, "expectedVersion": item.version });
        let block = matches!(moved, Moved::Block { .. });
        match moved {
            Moved::Block { start, end, zone } => {
                input["start"] = start.strftime("%Y-%m-%dT%H:%M").to_string().into();
                input["end"] = end.strftime("%Y-%m-%dT%H:%M").to_string().into();
                input["timeZone"] = zone.into();
            }
            Moved::Due { due, zone } => {
                input["due"] = due.into();
                if let Some(zone) = zone {
                    input["dueTimeZone"] = zone.into();
                }
            }
        }
        self.goal.update(cx, |goal, cx| {
            let done = |_: &mut Goal, _, window: &mut Window, cx: &mut Context<Goal>| {
                toast(cx.text("projects.plan.saved"), window, cx);
            };
            if block {
                goal.change::<Schedule>(input, window, cx, done);
            } else {
                goal.change::<TaskUpdate>(input, window, cx, done);
            }
        });
    }
    fn move_plan(
        &mut self,
        item: &Item,
        days: i32,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let mut place = Place::of(&goal.plan(), &item.id);
        let moved = |day: &str| {
            let day = day
                .parse::<Date>()
                .ok()?
                .checked_add(i64::from(days).days());
            day.ok().map(|day| day.to_string())
        };
        if part != Part::End {
            place.start = moved(&place.start).unwrap_or_default();
        }
        if part != Part::Start {
            place.end = moved(&place.end).unwrap_or_default();
        }
        if place.is_wrong() {
            return toast(cx.text("projects.plan.rangeError"), window, cx);
        }
        let id = item.id.clone();
        self.save_plan(move |plan| place.put(plan, &id), window, cx);
    }
    fn connect(
        &mut self,
        before: String,
        after: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let links = goal.plan().dependencies;
        if links
            .iter()
            .any(|link| link.before == before && link.after == after)
        {
            return;
        }
        if turns_back(&links, &before, &after) {
            return toast(cx.text("projects.plan.cycle"), window, cx);
        }
        let link = Dependency { before, after };
        self.save_plan(move |plan| plan.dependencies.push(link), window, cx);
    }
    fn save_plan(
        &mut self,
        change: impl FnOnce(&mut Plan),
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.goal.update(cx, |goal, cx| {
            goal.save_plan(change, window, cx, |_, window, cx| {
                toast(cx.text("projects.plan.saved"), window, cx);
            });
        });
    }
}
