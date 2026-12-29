//! The plan of a project: what it is for, its milestones, and which task waits for which. The page's parts are
//! `PlanControls` in `ProjectPlan.tsx` and `PlanningTools` in `ProjectProgress.tsx`.

mod links;
mod milestone;

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Hsla, IntoElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    progress::Progress,
};
use jiff::civil::Date;
use ows_api::projects::project_get::{Dependency, Milestone, Plan, Project};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    parts::{
        Pressed, Waits, Worded, bare, button, column, glyph, quiet, quiet_cut, row, small_button,
        symbol,
    },
    tip::Tip,
};
use serde_json::json;

use crate::{
    bits::short_day,
    dashboard::change,
    fold::{fold, wrong},
    goal::{Goal, Record, Update, zone},
    intake::Intake,
    rules::{self, Editor},
    sources::{Item, start_of},
    work::{Work, label},
};
use links::links;
pub use milestone::{milestone, milestone_on};

/// How many tasks or connections a form shows at once.
const MANY: usize = 50;

pub fn ordered(plan: &Plan) -> Vec<Milestone> {
    let mut all = plan.milestones.clone();
    all.sort_by(|a, b| a.date.cmp(&b.date));
    all
}
pub fn day_of(mark: &Milestone, cx: &App) -> String {
    let day = mark.date.parse::<Date>().unwrap_or_default();
    short_day(start_of(day, &zone(cx)), cx)
}
/// How much of the plan is done: of its milestones, or of its tasks where it has none.
pub fn share(plan: &Plan, tasks: &[Item]) -> Option<f32> {
    let (done, all) = if plan.milestones.is_empty() {
        let done = tasks.iter().filter(|task| task.done()).count();
        (done, tasks.len())
    } else {
        let done = plan.milestones.iter().filter(|mark| mark.done).count();
        (done, plan.milestones.len())
    };
    (all > 0).then(|| done as f32 / all as f32 * 100.)
}
/// When the last task that is still open is planned to end.
pub fn finish(tasks: &[Item]) -> Option<i64> {
    let open = tasks.iter().filter(|task| !task.done());
    open.filter_map(|task| task.end).max()
}

/// The objective, what comes next, and how far it is.
pub fn summary(goal: &Project, tasks: &[Item], edit: Option<Button>, cx: &App) -> Option<Div> {
    let plan = goal.plan();
    let marks = ordered(&plan);
    let said = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let (objective, criteria) = (said(&plan.objective), said(&plan.criteria));
    if objective.is_none() && criteria.is_none() && marks.is_empty() && edit.is_none() {
        return None;
    }
    let paint = cx.paint();
    let strong = |text: String| {
        div()
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(MEDIUM)
            .child(SharedString::from(text))
    };
    let title = if objective.is_some() || edit.is_some() {
        "projects.plan.objective"
    } else {
        "projects.plan.milestones"
    };
    let edit = edit.map(|edit| {
        let words = if objective.is_some() {
            "projects.edit"
        } else {
            "projects.plan.change"
        };
        row().child(bare(edit, cx).worded(cx.text(words)).px_0())
    });
    let words = column()
        .flex_1()
        .min_w(px(220.))
        .gap(px(3.))
        .child(quiet(cx.text(title), cx))
        .children(objective.map(strong))
        .children(criteria.map(|text| {
            let of = cx.text("projects.plan.criteria");
            quiet(format!("{of} \u{b7} {text}"), cx)
        }))
        .children(edit);
    let next = marks.iter().find(|mark| !mark.done).map(|mark| {
        let recent = cx.text("projects.plan.recent");
        let last = finish(tasks).map(|last| {
            let date = short_day(last, cx);
            let is_late = goal.deadline().is_some_and(|deadline| last > deadline);
            let words = cx.text_with("projects.plan.estimate", &[("date", date.into())]);
            quiet(words, cx).when(is_late, |line| line.text_color(paint.error))
        });
        column()
            .min_w_0()
            .max_w(px(320.))
            .gap(px(3.))
            .child(quiet(format!("{recent} \u{b7} {}", day_of(mark, cx)), cx))
            .child(strong(mark.title.clone()))
            .children(last)
    });
    let bar = share(&plan, tasks).map(|share| {
        let what = if marks.is_empty() {
            "projects.plan.tasks"
        } else {
            "projects.plan.milestones"
        };
        let written = ows_ui::money::percent(share.into(), 0);
        let said = format!("{} \u{b7} {written}", cx.text(what));
        let told = cx.text("projects.plan.readable");
        column()
            .id("plan-share")
            .w(px(140.))
            .gap(px(8.))
            .child(quiet(said, cx))
            .child(
                Progress::new("plan-meter")
                    .value(share)
                    .color(paint.primary)
                    .h(px(8.)),
            )
            .tip(told)
    });
    Some(
        row()
            .flex_wrap()
            .gap_x(px(32.))
            .gap_y(px(18.))
            .px(px(20.))
            .py(px(16.))
            .rounded(px(16.))
            .bg(paint.surface.blend(paint.primary_container.opacity(0.38)))
            .child(words)
            .children(next)
            .children(bar),
    )
}

/// Whether a milestone is behind: it is past its day, or a task of it is planned to end after it.
fn behind(
    mark: &Milestone,
    tasks: &[Item],
    today: Date,
    zone: &jiff::tz::TimeZone,
) -> Option<&'static str> {
    let day = mark.date.parse::<Date>().ok()?;
    if mark.done {
        return None;
    }
    if day < today {
        return Some("projects.plan.late");
    }
    let end = start_of(day.tomorrow().ok()?, zone);
    tasks
        .iter()
        .filter(|task| mark.task_ids.contains(&task.id) && !task.done())
        .any(|task| task.overdue || task.end.is_some_and(|at| at > end))
        .then_some("projects.plan.risk")
}
/// The mark of a milestone.
pub fn diamond(size: f32, color: Hsla) -> impl IntoElement {
    let side = size * std::f32::consts::SQRT_2;
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (middle, half) = (bounds.center(), px(size / std::f32::consts::SQRT_2));
            let mut path = gpui::PathBuilder::fill();
            path.move_to(gpui::point(middle.x, middle.y - half));
            path.line_to(gpui::point(middle.x + half, middle.y));
            path.line_to(gpui::point(middle.x, middle.y + half));
            path.line_to(gpui::point(middle.x - half, middle.y));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(side))
}

/// The milestones in a row, each a button that opens it, and what waits for what.
pub fn track(goal: &Entity<Goal>, record: &Project, tasks: &[Item], cx: &mut App) -> Option<Div> {
    let plan = record.plan();
    let edits = record.editable();
    if !edits && plan.milestones.is_empty() && plan.dependencies.is_empty() {
        return None;
    }
    let paint = cx.paint();
    let (today, zone) = (cx.clock().now().date(), zone(cx));
    let marks = ordered(&plan).into_iter().map(|mark| {
        let there = tasks.iter().filter(|task| mark.task_ids.contains(&task.id));
        let there = there.collect::<Vec<_>>();
        let done = there.iter().filter(|task| task.done()).count();
        let warns = behind(&mark, tasks, today, &zone);
        let mut words = day_of(&mark, cx);
        if !there.is_empty() {
            words.push_str(&format!(" \u{b7} {done}/{}", there.len()));
        }
        if let Some(warns) = warns {
            words.push_str(&format!(" \u{b7} {}", cx.text(warns)));
        }
        let sign = if mark.done {
            let check = symbol("check").size(px(16.)).flex_none();
            check.text_color(paint.success).into_any_element()
        } else {
            let color = if warns.is_some() {
                paint.error
            } else {
                paint.primary
            };
            diamond(10., color).into_any_element()
        };
        let (goal, title) = (goal.clone(), mark.title.clone());
        let words = quiet_cut(words, cx).when(warns.is_some(), |line| line.text_color(paint.error));
        row()
            .id(SharedString::from(format!("mark {}", mark.id)))
            .relative()
            .gap(px(8.))
            .px(px(14.))
            .py(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(12.))
            .text_size(px(13.))
            .when(edits, |line| {
                line.aria_label(mark.title.clone())
                    .pressed(paint.focus_ring)
                    .hover(|line| line.bg(paint.surface_hover))
                    .on_click(move |_, window, cx| milestone(&goal, Some(mark.clone()), window, cx))
            })
            .child(sign)
            .child(
                column()
                    .min_w_0()
                    .max_w(px(210.))
                    .child(div().min_w_0().child(ows_ui::cut::cut(title.clone())))
                    .child(words),
            )
            .named(format!("milestone {title}"))
            .into_any_element()
    });
    let marks = marks.collect::<Vec<_>>();
    let add = edits.then(|| {
        let goal = goal.clone();
        bare(small_button("new-milestone"), cx)
            .icon(glyph("add").size(px(16.)))
            .worded(cx.text("projects.plan.new"))
            .on_click(move |_, window, cx| milestone(&goal, None, window, cx))
            .named("new-milestone")
    });
    let shown = goal.clone();
    let count = plan.dependencies.len();
    let ways = bare(small_button("dependencies"), cx)
        .icon(glyph("link").size(px(16.)))
        .worded(format!("{} \u{b7} {count}", cx.text("projects.plan.links")))
        .on_click(move |_, window, cx| links(&shown, window, cx))
        .named("dependencies");
    Some(
        row()
            .flex_wrap()
            .gap(px(6.))
            .children(marks)
            .children(add)
            .child(ways),
    )
}

/// Saves a plan from the version a form began with: what others changed meanwhile is not written over.
fn keep<V: 'static>(
    goal: &Entity<Goal>,
    version: i64,
    plan: &Plan,
    window: &Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Option<SharedString>, &mut Window, &mut Context<V>) + 'static,
) {
    let id = goal.read(cx).id.clone();
    let input = json!({ "projectId": id, "expectedVersion": version, "plan": plan });
    let goal = goal.clone();
    cx.call_in::<Update>(window, input, move |this, answer, window, cx| {
        let wrong = answer.err().map(|error| cx.problem(&error));
        goal.update(cx, |goal, cx| goal.saved(cx));
        then(this, wrong, window, cx);
    });
}
/// What did not work, and the buttons of a form that stays until it was saved.
fn foot(
    error: Option<SharedString>,
    action: Option<Button>,
    is_busy: bool,
    leave: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    column()
        .w_full()
        .gap(px(8.))
        .children(error.map(|words| wrong(words, cx)))
        .child(
            row()
                .justify_to_end()
                .gap(px(8.))
                .child(
                    bare(button("cancel"), cx)
                        .label(label("cancel", cx))
                        .disabled(is_busy)
                        .on_click(move |_, window, cx| leave(window, cx))
                        .named("cancel"),
                )
                .children(action.map(|button| button.named("confirm"))),
        )
}
/// The button of such a form.
fn action(words: SharedString, is_ready: bool, is_busy: bool, cx: &App) -> Button {
    button("confirm")
        .primary()
        .label(words)
        .waits(is_busy || !is_ready, cx)
}
/// What more there is than is shown.
fn more(all: usize, shown: usize, show: impl Fn(&mut App) + 'static, cx: &App) -> Option<Div> {
    (all > shown).then(|| {
        let words = cx.text("projects.plan.moreItems");
        let words = format!("{words} \u{b7} {}", all - shown);
        row().child(
            bare(small_button("more-items"), cx)
                .worded(words)
                .on_click(move |_, _, cx| show(cx))
                .named("more-items"),
        )
    })
}

/// Whether one task after the other would lead back to the first.
pub fn turns_back(links: &[Dependency], before: &str, after: &str) -> bool {
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for link in links {
        next.entry(&link.before).or_default().push(&link.after);
    }
    let mut reached = HashSet::from([after]);
    let mut open = vec![after];
    while let Some(task) = open.pop() {
        for after in next.get(task).into_iter().flatten() {
            if reached.insert(after) {
                open.push(after);
            }
        }
    }
    reached.contains(before)
}

/// What stands under "Plan" in the open view: how far the plan is, its milestones, the rules between its stages, and
/// the forms work comes in by.
pub struct Planning {
    work: Entity<Work>,
    rules: Option<Entity<Editor>>,
    intake: Option<Entity<Intake>>,
    /// Whether the rules and the forms are unfolded.
    shown: [bool; 2],
    _heard: Subscription,
}
impl Planning {
    pub fn new(work: Entity<Work>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&work, |_, _, cx| cx.notify());
        Self {
            work,
            rules: None,
            intake: None,
            shown: [false; 2],
            _heard: heard,
        }
    }
    fn turn(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown[at] = !self.shown[at];
        // What stands there is read once somebody looks at it, and keeps what is written in it.
        let goal = self.work.read(cx).goal.clone();
        if at == 0 && self.rules.is_none() {
            self.rules = Some(cx.new(|cx| Editor::new(goal, None, cx)));
        } else if at == 1 && self.intake.is_none() {
            self.intake = Some(cx.new(|cx| Intake::new(goal, window, cx)));
        }
        cx.notify();
    }
    fn draw_part(
        &self,
        at: usize,
        name: &'static str,
        words: String,
        body: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let this = cx.entity();
        let turn = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.turn(at, window, cx));
        };
        let line = fold(name, words, self.shown[at], turn, cx).text_size(px(16.));
        let line = line.named(name);
        column()
            .p(px(16.))
            .gap(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(line)
            .children(body.filter(|_| self.shown[at]))
    }
}
impl Render for Planning {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let goal = self.work.read(cx).goal.clone();
        let Some(record) = goal.read(cx).ready() else {
            return column();
        };
        let tasks = goal.read(cx).tasks(cx);
        let edit = (record.manages() && record.active()).then(|| {
            let goal = goal.clone();
            small_button("edit-plan").on_click(move |_, window, cx| change(&goal, window, cx))
        });
        let track = track(&goal, &record, &tasks, cx);
        let edits = record.editable();
        let rules = (edits && record.manages() && rules::has_stages(&record)).then(|| {
            let count = rules::gates(&record).len();
            let mut words = cx.text("projects.updates.rules").to_string();
            if count > 0 {
                words.push_str(&format!(" \u{b7} {count}"));
            }
            let body = self.rules.clone().map(IntoElement::into_any_element);
            self.draw_part(0, "plan-rules", words, body, cx)
        });
        let forms = (edits && Workspace::of(cx).has("forms")).then(|| {
            let words = cx.text("projects.updates.forms").to_string();
            let body = self.intake.clone().map(IntoElement::into_any_element);
            self.draw_part(1, "plan-forms", words, body, cx)
        });
        column()
            .relative()
            .gap(px(12.))
            .children(summary(&record, &tasks, edit, cx))
            .children(track)
            .children(rules)
            .children(forms)
            .named("planning")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, status: &str, end: Option<i64>) -> Item {
        Item {
            id: id.into(),
            status: status.into(),
            end,
            ..crate::sources::task("", "", &serde_json::Value::Null, &jiff::tz::TimeZone::UTC)
        }
    }
    fn mark(date: &str, done: bool, tasks: &[&str]) -> Milestone {
        Milestone {
            date: date.into(),
            done,
            task_ids: tasks.iter().map(|id| (*id).to_owned()).collect(),
            ..Milestone::default()
        }
    }

    #[test]
    fn a_task_never_waits_for_itself() {
        let link = |before: &str, after: &str| Dependency {
            before: before.into(),
            after: after.into(),
        };
        let links = [link("a", "b"), link("b", "c")];
        assert!(turns_back(&links, "c", "a"));
        assert!(turns_back(&links, "a", "a"));
        assert!(!turns_back(&links, "a", "c"));
    }

    #[test]
    fn a_plan_is_as_far_as_its_milestones_and_without_them_as_its_tasks() {
        let tasks = [task("a", "done", Some(9)), task("b", "open", Some(5))];
        let mut plan = Plan::default();
        assert_eq!(share(&plan, &[]), None);
        assert_eq!(share(&plan, &tasks), Some(50.));
        plan.milestones = vec![mark("2027-01-01", true, &[])];
        assert_eq!(share(&plan, &tasks), Some(100.));
        // What is done says nothing of when the rest ends.
        assert_eq!(finish(&tasks), Some(5));
    }

    #[test]
    fn a_milestone_is_late_after_its_day_and_at_risk_by_a_task_that_ends_after_it() {
        let utc = jiff::tz::TimeZone::UTC;
        let today = jiff::civil::date(2027, 1, 4);
        let after = start_of(jiff::civil::date(2027, 1, 6), &utc) + 1;
        let tasks = [task("a", "open", Some(after)), task("b", "open", None)];
        let told = |mark: &Milestone| behind(mark, &tasks, today, &utc);
        assert_eq!(
            told(&mark("2027-01-03", false, &[])),
            Some("projects.plan.late")
        );
        assert_eq!(told(&mark("2027-01-03", true, &[])), None);
        assert_eq!(
            told(&mark("2027-01-05", false, &["a"])),
            Some("projects.plan.risk")
        );
        assert_eq!(told(&mark("2027-01-05", false, &["b"])), None);
        assert_eq!(told(&mark("2027-01-06", false, &["a"])), None);
    }
}
