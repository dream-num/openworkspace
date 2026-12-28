//! How the project stands in numbers: its tasks by their state, and what the plan says of the whole.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, SharedString, Stateful, div,
    prelude::*, px,
};
use gpui_component::progress::Progress;
use jiff::civil::Date;
use ows_api::projects::project_get::Project;
use ows_ui::{
    Named, Paints, When, Words,
    look::over,
    parts::{Pressed, column, quiet, row, symbol},
    tip::Tip,
};

use super::{Overview, day_of, heading};
use crate::{
    bits::{leads, small, way, whose},
    goal::{Record, zone},
    sources::{Item, Kind, start_of},
};

/// The tasks by how they stand, in the order of the band under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Done,
    Pending,
    Late,
}
const STATES: [(State, &str); 3] = [
    (State::Done, "done"),
    (State::Pending, "pending"),
    (State::Late, "late"),
];
fn state_of(task: &Item, now: i64) -> State {
    if task.done() {
        State::Done
    } else if task.status == "open" && task.due.is_some_and(|due| due < now) {
        State::Late
    } else {
        State::Pending
    }
}

impl Overview {
    pub(super) fn draw_tasks(
        &self,
        goal: &Project,
        tasks: &[Item],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let now = cx.clock().now().timestamp().as_millisecond();
        let of = |state: State| {
            tasks
                .iter()
                .filter(move |task| state_of(task, now) == state)
        };
        let hint = cx.text("projects.summary.liveTasks");
        let rows = self.goal.read(cx).all();
        let hidden = rows
            .iter()
            .any(|row| row.kind == Kind::Task && row.item.is_none());
        let unread = hidden.then(|| quiet(cx.text("projects.panel.unavailable"), cx));
        let counts = STATES.map(|(state, name)| {
            let count = of(state).count();
            self.draw_count(state, name, count, cx)
        });
        let has_counts = !tasks.is_empty() || !hidden;
        let counts = has_counts.then(|| row().gap(px(4.)).children(counts));
        let band = (!tasks.is_empty()).then(|| {
            let parts = STATES.map(|(state, _)| {
                let share = of(state).count() as f32 / tasks.len() as f32;
                (share > 0.).then(|| {
                    div()
                        .h_full()
                        .flex_grow(share)
                        .flex_basis(px(0.))
                        .bg(color(state, cx))
                })
            });
            row()
                .mt(px(10.))
                .mb(px(12.))
                .h(px(7.))
                .gap(px(3.))
                .rounded(px(5.))
                .overflow_hidden()
                .children(parts.into_iter().flatten())
        });
        let left = tasks.iter().filter(|task| !task.done()).count();
        let words = (!tasks.is_empty()).then(|| {
            quiet(
                cx.text_with("projects.summary.taskCount", &[("count", left.into())]),
                cx,
            )
        });
        let listed = self.state.map(|state| {
            let lines = of(state).map(|task| draw_line(task, state == State::Late, cx));
            column()
                .id("listed-tasks")
                .mt(px(4.))
                .max_h(px(160.))
                .overflow_y_scroll()
                .children(lines.collect::<Vec<_>>())
        });
        column()
            .id("task-status")
            .relative()
            .min_w_0()
            .pt(px(8.))
            .px(px(4.))
            .text_color(paint.on_surface)
            .child(
                heading(
                    cx.text("projects.summary.tasks"),
                    leads(&goal.id, "progress", "projects.summary.manage", cx),
                )
                .text_size(px(15.)),
            )
            .children(unread)
            .children(counts)
            .children(band)
            .children(words)
            .children(listed)
            .tip(hint)
            .named("task-status")
    }
    fn draw_count(
        &self,
        state: State,
        name: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let is_on = self.state == Some(state);
        let color = color(state, cx);
        let ground = over(color, 0.14, paint.surface);
        let number = row()
            .gap(px(7.))
            .text_size(px(25.))
            .line_height(px(36.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().size(px(8.)).rounded_full().bg(color))
            .child(count.to_string());
        column()
            .id(name)
            .role(gpui::Role::Button)
            .relative()
            .flex_1()
            .items_center()
            .p(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(if is_on {
                color
            } else {
                gpui::transparent_black()
            })
            .text_size(px(13.))
            .when(is_on, |one| one.bg(ground))
            .when(count == 0, |none| none.text_color(paint.on_surface_variant))
            .when(count > 0 || is_on, |one| {
                one.hover(|one| one.bg(ground))
                    .pressed(paint.focus_ring)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state = Some(state).filter(|state| this.state != Some(*state));
                        cx.notify();
                    }))
            })
            .child(number)
            .child(cx.text(&format!("projects.summary.{name}")))
            .named(format!("tasks {name}"))
            .into_any_element()
    }
}
fn color(state: State, cx: &App) -> Hsla {
    let paint = cx.paint();
    match state {
        State::Done => paint.file_icon_sheet,
        State::Pending => over(paint.rich_text_yellow, 0.75, paint.file_icon_slide),
        State::Late => over(paint.error, 0.5, paint.rich_text_red),
    }
}
fn draw_line(task: &Item, is_late: bool, cx: &App) -> Div {
    let key = |part: &str| SharedString::from(format!("{part} {}", task.id));
    let who = task.assignee.as_ref();
    let who = who.map(|one| {
        let who = whose(key("who"), (&one.id, &one.name), None, 20., cx);
        row().ml(px(-2.)).child(who)
    });
    let due = task.due.map(|due| {
        let day = day_of(due, task.due_at.is_none(), cx);
        small(day, is_late, cx).flex_none()
    });
    let title = match task.route.clone() {
        Some(to) => way(key("task"), task.title.clone(), to, cx)
            .text_color(cx.paint().on_surface)
            .truncate()
            .named(format!("task {}", task.title))
            .into_any_element(),
        None => div()
            .truncate()
            .child(task.title.clone())
            .into_any_element(),
    };
    row()
        .py(px(8.))
        .gap(px(10.))
        .child(symbol("checklist").size(px(16.)))
        .child(column().flex_1().min_w_0().child(title).children(who))
        .children(due)
}

/// What the project is to reach, its next milestone and how far it is, where somebody has said any of it.
pub fn draw_plan(goal: &Project, tasks: &[Item], cx: &App) -> Option<Div> {
    let paint = cx.paint();
    let plan = goal.plan();
    let mut marks = plan.milestones.clone();
    marks.sort_by(|one, other| one.date.cmp(&other.date));
    let said = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let (objective, criteria) = (said(&plan.objective), said(&plan.criteria));
    if objective.is_none() && criteria.is_none() && marks.is_empty() {
        return None;
    }
    let share = |done: usize, all: usize| (all > 0).then(|| done as f32 / all as f32 * 100.);
    let reached = marks.iter().filter(|mark| mark.done).count();
    let finished = tasks.iter().filter(|task| task.done()).count();
    let share = share(reached, marks.len()).or(share(finished, tasks.len()));
    let strong = |words: String| {
        div()
            .mt(px(3.))
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(words)
    };
    let quiet = |words: String| quiet(words, cx).text_size(px(13.)).line_height(px(20.));
    let copy = (objective.is_some() || criteria.is_some()).then(|| {
        let label = if objective.is_some() {
            "projects.plan.objective"
        } else {
            "projects.plan.milestones"
        };
        let criteria = criteria.map(|words| {
            let label = cx.text("projects.plan.criteria");
            quiet(format!("{label} \u{b7} {words}")).mt(px(4.))
        });
        column()
            .child(quiet(cx.text(label).to_string()))
            .children(objective.map(strong))
            .children(criteria)
    });
    let next = marks.iter().find(|mark| !mark.done).map(|mark| {
        let day = mark.date.parse::<Date>().unwrap_or_default();
        let day = cx.clock().date(start_of(day, &zone(cx)));
        let ends = tasks.iter().filter(|task| !task.done());
        let last = ends.filter_map(|task| task.end).max();
        let is_late = goal.deadline().is_some_and(|due| last > Some(due));
        let last = last.map(|last| {
            let date = cx.clock().date(last);
            let words = cx.text_with("projects.plan.estimate", &[("date", date.into())]);
            quiet(words.to_string())
                .mt(px(4.))
                .when(is_late, |line| line.text_color(paint.error))
        });
        column()
            .child(quiet(format!(
                "{} \u{b7} {day}",
                cx.text("projects.plan.recent")
            )))
            .child(strong(mark.title.clone()))
            .children(last)
    });
    let bar = share.map(|share| {
        let what = if marks.is_empty() {
            "projects.plan.tasks"
        } else {
            "projects.plan.milestones"
        };
        column()
            .gap(px(4.))
            .child(quiet(format!(
                "{} \u{b7} {}%",
                cx.text(what),
                share.round()
            )))
            .child(
                Progress::new("plan-share")
                    .value(share)
                    .color(paint.primary)
                    .h(px(8.)),
            )
    });
    Some(
        column()
            .relative()
            .min_w_0()
            .p(px(16.))
            .gap(px(12.))
            .rounded(px(16.))
            .bg(paint.surface_container_low)
            .children(copy)
            .children(next)
            .children(bar)
            .named("plan-summary"),
    )
}
