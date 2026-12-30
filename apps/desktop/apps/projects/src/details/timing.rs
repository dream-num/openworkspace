//! When a task is worked on and its place in the plan. Nothing of it is saved until that is asked for.

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Named, Paints, Sides, When, Words,
    parts::{column, quiet, row, symbol},
};
use serde_json::json;

use crate::{
    extras::{Extras, Place},
    fold::{part, wrong},
    goal::Record,
    handoff::Preview,
    sources::{self, Item},
    span::Span,
    work::Work,
};

/// What was chosen is saved.
pub struct Saved;

pub struct Timing {
    work: Entity<Work>,
    id: String,
    zone: TimeZone,
    /// What the task has now, as the clock of its own zone says it.
    original: Option<(DateTime, DateTime)>,
    span: Entity<Span>,
    extras: Entity<Extras>,
    preview: Entity<Preview>,
    pub busy: bool,
    /// Its place in the plan is saved already, and only its times are not.
    placed: bool,
    pub error: Option<SharedString>,
    _heard: [Subscription; 3],
}
impl EventEmitter<Saved> for Timing {}

/// How Tasks is told a time.
pub fn written_time(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H:%M").to_string()
}
/// When a task is worked on, in one zone. One without an end has only a day it is due.
pub(crate) fn times(task: &Item, zone: &TimeZone) -> Option<(DateTime, DateTime)> {
    let local = |at: i64| {
        let at = Timestamp::from_millisecond(at).ok()?;
        Some(at.to_zoned_datetime(zone.clone()).datetime())
    };
    Some((local(task.start?)?, local(task.end?)?))
}

/// Why nothing more was saved.
enum Failure {
    /// Somebody else changed its place in the plan.
    Changed,
    Call(CallError),
}
impl From<CallError> for Failure {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}
pub(crate) fn task_zone(task: &Item, cx: &App) -> TimeZone {
    task.zone
        .as_ref()
        .and_then(|zone| TimeZone::get(zone).ok())
        .unwrap_or_else(|| cx.clock().zone.clone())
}

pub(crate) fn schedule_input(
    task: &Item,
    zone: &TimeZone,
    value: Option<(DateTime, DateTime)>,
) -> (&'static str, serde_json::Value) {
    let mut input = json!({ "item": task.id, "expectedVersion": task.version });
    let Some((start, end)) = value else {
        return ("todos.item.unschedule", input);
    };
    input["start"] = written_time(start).into();
    input["end"] = written_time(end).into();
    input["timeZone"] = zone.iana_name().map(str::to_owned).into();
    ("todos.item.schedule", input)
}

impl Timing {
    pub fn new(
        work: Entity<Work>,
        task: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zone = task_zone(task, cx);
        let original = times(task, &zone);
        let span = cx.new(|cx| Span::new("task", original, 1, window, cx));
        let (record, tasks) = {
            let work = work.read(cx);
            (work.current.clone(), work.tasks.to_vec())
        };
        let extras = cx.new(|cx| Extras::new(&record, tasks, &task.id, window, cx));
        let held = zone.clone();
        let preview = cx.new(|cx| Preview::new(work.clone(), &task.id, held, cx));
        let heard = [
            cx.observe(&span, |this, _, cx| this.moved(cx)),
            cx.observe(&extras, |_, _, cx| cx.notify()),
            cx.observe_in(&work, window, |this, _, window, cx| this.look(window, cx)),
        ];
        let mut timing = Self {
            work,
            id: task.id.clone(),
            zone,
            original,
            span,
            extras,
            preview,
            busy: false,
            placed: false,
            error: None,
            _heard: heard,
        };
        timing.moved(cx);
        timing
    }
    /// The days and the end that were chosen are what the plan and the preview go by.
    fn moved(&mut self, cx: &mut Context<Self>) {
        let value = self.span.read(cx).value(cx);
        self.extras.update(cx, |extras, cx| {
            extras.days = value.map(|(start, end)| (start.date(), end.date()));
            cx.notify();
        });
        self.preview.update(cx, |preview, cx| {
            preview.finish(value.map(|(_, end)| end), cx);
        });
        cx.notify();
    }
    /// The task was planned elsewhere. What was not touched here follows it.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let work = self.work.read(cx);
        let Some(now) = work.task(&self.id).map(|task| times(task, &self.zone)) else {
            return;
        };
        let before = std::mem::replace(&mut self.original, now);
        if before != now && self.span.read(cx).value(cx) == before {
            self.span.update(cx, |span, cx| span.set(now, window, cx));
        }
    }
    /// It can be done only while the task can be changed here, and not beside another change of it.
    pub fn hold(&self, closed: bool, cx: &mut App) {
        let placed = closed || self.placed;
        self.span.update(cx, |span, _| span.closed = closed);
        self.extras.update(cx, |extras, _| extras.closed = placed);
    }
    pub fn is_changed(&self, cx: &App) -> bool {
        let span = self.span.read(cx);
        let times = span.value(cx) != self.original || span.is_wrong(cx);
        times || self.extras.read(cx).is_changed()
    }
    pub fn is_wrong(&self, cx: &App) -> bool {
        self.span.read(cx).is_wrong(cx) || self.extras.read(cx).value().is_wrong()
    }
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let waits = self.busy || work.is_busy(cx);
        let Some(task) = work.task(&self.id).filter(|_| !waits) else {
            return;
        };
        if !self.is_changed(cx) || self.is_wrong(cx) {
            return;
        }
        let value = self.span.read(cx).value(cx);
        let moved = value != self.original;
        let (act, input) = schedule_input(task, &self.zone, value);
        let extras = self.extras.read(cx);
        let place = (extras.is_changed() && !self.placed)
            .then(|| (extras.original().clone(), extras.value().clone()));
        let (project, task) = (work.current.id.clone(), self.id.clone());
        self.busy = true;
        self.error = None;
        cx.notify();
        let save = move |api: Api| {
            let mut placed = false;
            let mut run = || -> Result<(), Failure> {
                if let Some((was, is)) = &place {
                    if Place::of(&sources::record(&api, &project)?.plan(), &task) != *was {
                        return Err(Failure::Changed);
                    }
                    is.save(&api, &project, &task)?;
                    placed = true;
                }
                if moved {
                    api.call_value(act, &input)?;
                }
                Ok(())
            };
            let done = run();
            (placed, done)
        };
        cx.work_in(window, save, |this, (placed, done), _, cx| {
            this.busy = false;
            this.placed |= placed;
            let goal = this.work.read(cx).goal.clone();
            goal.update(cx, |goal, cx| goal.saved(cx));
            match done {
                Ok(()) => cx.emit(Saved),
                Err(Failure::Changed) => this.error = Some(cx.text("projects.head.changed")),
                Err(Failure::Call(error)) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}
impl Render for Timing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wrong = self.span.read(cx).is_wrong(cx).then(|| {
            let words = cx.text("projects.plan.rangeError");
            wrong(words, cx).into_any_element()
        });
        let after: AnyElement = wrong.unwrap_or_else(|| self.preview.clone().into_any_element());
        let zone = self.zone.iana_name().unwrap_or_default().to_owned();
        part(cx)
            .gap(px(12.))
            .child(
                row()
                    .gap(px(8.))
                    .child(symbol("calendar_month").size(px(16.)))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .says(cx.text("projects.plan.timing")),
                    )
                    .child(quiet(zone, cx)),
            )
            .child(self.span.clone())
            .child(after)
            .child(
                column()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(cx.paint().outline_variant)
                    .child(self.extras.clone()),
            )
            .relative()
            .named("task-timing")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    #[test]
    fn a_task_says_its_times_in_its_own_zone() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let at = |hour| {
            let at = datetime(2026, 12, 30, hour, 0, 0, 0);
            at.to_zoned_datetime(TimeZone::UTC)
                .unwrap()
                .timestamp()
                .as_millisecond()
        };
        let mut task = Item {
            start: Some(at(15)),
            end: Some(at(18)),
            ..Item::default()
        };
        let first = datetime(2026, 12, 30, 10, 0, 0, 0);
        let last = datetime(2026, 12, 30, 13, 0, 0, 0);
        assert_eq!(times(&task, &zone), Some((first, last)));
        assert_eq!(written_time(first), "2026-12-30T10:00");
        task.end = None;
        assert_eq!(times(&task, &zone), None);
    }
}
