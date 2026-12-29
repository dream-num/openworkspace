//! The form of a milestone: its name, its day, whether it is reached, and the tasks it counts.

use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use jiff::civil::Date;
use ows_api::projects::project_get::{Milestone, Plan};
use ows_ui::{
    Named, Paints, When, Words,
    checkbox::Checkbox,
    parts::{Worded, bare, column, field, framed, pointed, row, small_button, small_input},
    pick::{Day, date_field},
    written::Keeps,
    written::seeks,
};

use super::{MANY, action, foot, keep, more};
use crate::{
    form::written,
    goal::{Goal, Record},
    groups::fresh,
};

const WIDE: f32 = 480.;
/// How long a name may be.
const LONGEST: usize = 240;

struct Mark {
    goal: Entity<Goal>,
    /// The version of the project the form began with.
    version: i64,
    of: Milestone,
    is_new: bool,
    title: Entity<InputState>,
    day: Entity<DatePickerState>,
    find: Entity<InputState>,
    /// How many tasks are shown.
    most: usize,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 3],
}
/// Opens a milestone to change it, or a new one for today.
pub fn milestone(goal: &Entity<Goal>, of: Option<Milestone>, window: &mut Window, cx: &mut App) {
    match of {
        Some(of) => open(goal, of, false, window, cx),
        None => {
            let today = cx.clock().now().date();
            milestone_on(goal, today, window, cx);
        }
    }
}
/// Opens a new milestone for a day, as one that was pointed at.
pub fn milestone_on(goal: &Entity<Goal>, day: Date, window: &mut Window, cx: &mut App) {
    let of = Milestone {
        id: fresh(),
        date: day.to_string(),
        ..Milestone::default()
    };
    open(goal, of, true, window, cx);
}
fn open(goal: &Entity<Goal>, of: Milestone, is_new: bool, window: &mut Window, cx: &mut App) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let mark = cx.new(|cx| {
        let title = cx.new(|cx| InputState::new(window, cx).default_value(of.title.clone()));
        let day = date_field(of.date.parse().ok(), window, cx);
        let hint = cx.text("projects.plan.find");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        title.update(cx, |title, cx| title.focus(window, cx));
        let heard = [
            cx.subscribe_in(
                &title,
                window,
                |this: &mut Mark, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.save(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            ),
            cx.subscribe(&find, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.most = MANY;
                    cx.notify();
                }
            }),
            cx.observe(&day, |_, _, cx| cx.notify()),
        ];
        Mark {
            goal: goal.clone(),
            version: record.version,
            of,
            is_new,
            title,
            day,
            find,
            most: MANY,
            busy: false,
            error: None,
            _heard: heard,
        }
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let title = if is_new {
            "projects.plan.new"
        } else {
            "projects.plan.edit"
        };
        let asked = mark.clone();
        let foot = mark.update(cx, |mark, cx| mark.draw_foot(cx));
        framed(dialog, cx.text(title), WIDE)
            .leaves(move |_, cx| !asked.read(cx).busy)
            .child(mark.clone())
            .footer(foot)
    });
}
impl Mark {
    fn is_ready(&self, cx: &App) -> bool {
        let is_named = !self.title.read(cx).value().trim().is_empty();
        is_named && self.day.read(cx).date().start().is_some()
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(day) = self.day.read(cx).date().start() else {
            return;
        };
        if !self.is_ready(cx) {
            return;
        }
        let title = self.title.read(cx).value();
        self.of.title = title.trim().chars().take(LONGEST).collect();
        self.of.date = day.to_string();
        let mark = self.of.clone();
        self.put(Some(mark), window, cx);
    }
    /// Writes the milestone into the plan, or takes it out.
    fn put(&mut self, mark: Option<Milestone>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.goal.read(cx).ready().filter(|_| !self.busy) else {
            return;
        };
        let mut plan: Plan = record.plan();
        plan.milestones.retain(|one| one.id != self.of.id);
        plan.milestones.extend(mark);
        (self.busy, self.error) = (true, None);
        cx.notify();
        let goal = self.goal.clone();
        keep(
            &goal,
            self.version,
            &plan,
            window,
            cx,
            |this, wrong, window, cx| {
                (this.busy, this.error) = (false, wrong);
                if this.error.is_none() {
                    window.close_dialog(cx);
                }
                cx.notify();
            },
        );
    }
    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let words = cx.text("projects.save");
        let save = action(words, self.is_ready(cx), self.busy, cx)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        let leave = |window: &mut Window, cx: &mut App| window.close_dialog(cx);
        foot(self.error.clone(), Some(save), self.busy, leave, cx)
    }
    fn draw_tasks(&self, cx: &mut Context<Self>) -> Option<Div> {
        let tasks = self.goal.read(cx).tasks(cx);
        if tasks.is_empty() {
            return None;
        }
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let fits = |title: &str| title.to_lowercase().contains(&wanted);
        let found = tasks.iter().filter(|task| fits(&task.title));
        let found = found.collect::<Vec<_>>();
        let lines = found.iter().take(self.most).map(|task| {
            let id = task.id.clone();
            let tick = Checkbox::new(SharedString::from(id.clone()))
                .label(task.title.clone())
                .checked(self.of.task_ids.contains(&id))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.of.task_ids.retain(|one| *one != id);
                    if *on {
                        this.of.task_ids.push(id.clone());
                    }
                    cx.notify();
                }));
            pointed(tick, format!("of the milestone {}", task.title)).into_any_element()
        });
        let lines = lines.collect::<Vec<_>>();
        let this = cx.entity();
        let show = move |cx: &mut App| {
            this.update(cx, |this, cx| {
                this.most += MANY;
                cx.notify();
            });
        };
        let rest = more(found.len(), self.most, show, cx);
        let of = cx.text("projects.plan.tasks");
        let find = div()
            .relative()
            .child(small_input(seeks(&self.find, cx), cx).disabled(self.busy))
            .named("find-of-milestone");
        Some(
            field(format!("{of} \u{b7} {}", self.of.task_ids.len()), find, cx).child(
                column()
                    .mt(px(4.))
                    .max_h(px(220.))
                    .overflow_y_scrollbar()
                    .gap(px(8.))
                    .children(lines)
                    .children(rest),
            ),
        )
    }
}
impl Render for Mark {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reached = Checkbox::new("reached")
            .label(cx.text("projects.plan.reached"))
            .checked(self.of.done)
            .disabled(self.busy)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.of.done = *on;
                cx.notify();
            }));
        let remove = (!self.is_new).then(|| {
            row().child(
                bare(small_button("remove-milestone"), cx)
                    .worded(cx.text("projects.plan.remove"))
                    .text_color(cx.paint().error)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.put(None, window, cx)))
                    .named("remove-milestone"),
            )
        });
        column()
            .gap(px(16.))
            .child(field(
                cx.text("projects.plan.name"),
                written(&self.title, "milestone-name", self.busy, cx),
                cx,
            ))
            .child(field(
                cx.text("projects.plan.date"),
                div()
                    .relative()
                    .w(px(220.))
                    .child(Day::new(&self.day).disabled(self.busy))
                    .named("milestone-day"),
                cx,
            ))
            .child(pointed(reached, "milestone-reached"))
            .children(self.draw_tasks(cx))
            .children(remove)
    }
}
