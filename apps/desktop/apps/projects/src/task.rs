//! A new task of the project: when it is worked on, who does it, and its place in the plan. The page's form is
//! `ProjectComposer.tsx`.

use std::sync::Arc;

use gpui::{
    Anchor, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use jiff::civil::Date;
use ows_api::projects::project_get::Project;
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Named, Paints, Sides, When, Words, Workspace,
    checkbox::Checkbox,
    parts::{
        Waits, Worded, button, column, field, framed, pointed, quiet_cut, row, symbol,
        tiny_icon_button, toast,
    },
    pick::{Day, date_field},
    pieces::pill,
    written::Keeps,
};
use serde_json::json;

use crate::{
    bits::whose,
    details::written_time,
    extras::Extras,
    fold::wrong,
    form::written,
    goal::{Goal, bound, me, role_text, zone_name},
    sources::{Kind, PROJECT},
    span::{Moved, Span},
    work::{
        Work,
        assignees::{Assignees, Picked},
        model::people,
        popup::popup,
    },
};

const WIDE: f32 = 560.;
/// How long a title may be.
const LONGEST: usize = 1024;

/// What is known of a task before it is written.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub title: String,
    pub days: Option<(Date, Date)>,
}

struct Compose {
    goal: Entity<Goal>,
    /// The open view, which says where the new task goes in it.
    work: Option<Entity<Work>>,
    record: Arc<Project>,
    title: Entity<InputState>,
    span: Entity<Span>,
    extras: Entity<Extras>,
    due: Entity<DatePickerState>,
    owner: String,
    picker: Option<(Entity<Assignees>, Subscription)>,
    occupied: bool,
    /// The task that was made, when only its place in the plan is missing.
    made: Option<String>,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 3],
}
/// Writes a new task where only the project is known.
pub fn create(goal: &Entity<Goal>, draft: Draft, window: &mut Window, cx: &mut App) {
    compose(goal, None, draft, window, cx);
}
/// The same out of an open view: the task gets what that view leaves no choice about.
pub fn create_in(work: &Entity<Work>, draft: Draft, window: &mut Window, cx: &mut App) {
    let goal = work.read(cx).goal.clone();
    compose(&goal, Some(work.clone()), draft, window, cx);
}
fn compose(
    goal: &Entity<Goal>,
    work: Option<Entity<Work>>,
    draft: Draft,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let tasks = goal.read(cx).tasks(cx);
    let (first, last) = draft.days.unzip();
    let start = first.map(|day: Date| day.at(9, 0, 0, 0));
    let value = start.zip(last.map(|day: Date| day.at(18, 0, 0, 0)));
    let compose = cx.new(|cx| {
        let title = cx.new(|cx| InputState::new(window, cx).default_value(draft.title));
        title.update(cx, |title, cx| title.focus(window, cx));
        let span = cx.new(|cx| Span::new("task", value, 9, window, cx));
        let extras = cx.new(|cx| Extras::new(&record, tasks, "", window, cx));
        extras.update(cx, |extras, _| extras.days = draft.days);
        let heard = [
            cx.subscribe(&span, |this: &mut Compose, span, _: &Moved, cx| {
                let value = span.read(cx).value(cx);
                this.extras.update(cx, |extras, cx| {
                    extras.days = value.map(|(start, end)| (start.date(), end.date()));
                    cx.notify();
                });
                cx.notify();
            }),
            cx.observe(&extras, |_, _, cx| cx.notify()),
            cx.subscribe_in(&title, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        Compose {
            goal: goal.clone(),
            work,
            record,
            title,
            span,
            extras,
            due: date_field(None, window, cx),
            owner: me(cx),
            picker: None,
            occupied: false,
            made: None,
            busy: false,
            error: None,
            _heard: heard,
        }
    });
    window.open_dialog(cx, move |dialog, window, cx| {
        let most = ows_ui::frame::inner(window).size.height - px(240.);
        let foot = compose.update(cx, |compose, cx| compose.draw_foot(cx));
        let asked = compose.clone();
        framed(dialog, cx.text("projects.panel.createTask"), WIDE)
            .leaves(move |_, cx| !asked.read(cx).busy)
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("new task")
                            .max_h(most)
                            .overflow_y_scroll()
                            .child(compose.clone()),
                    )
                    .named("composer"),
            )
            .footer(foot)
    });
}
impl Compose {
    fn is_ready(&self, cx: &App) -> bool {
        let wrong = self.extras.read(cx).value().is_wrong() || self.span.read(cx).is_wrong(cx);
        !wrong && !self.title.read(cx).value().trim().is_empty()
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || !self.is_ready(cx) {
            return;
        }
        let title = self.title.read(cx).value();
        let title = title.trim().chars().take(LONGEST).collect::<String>();
        let place = self.extras.read(cx).value().clone();
        let mut input = json!({ "title": title, "busy": self.occupied });
        if let Some(list) = &self.record.schedule_id {
            input["list"] = list.clone().into();
        }
        if self.owner != me(cx) {
            input["projectAssignee"] = self.owner.clone().into();
        }
        if let Some(due) = self.due.read(cx).date().start() {
            input["due"] = due.to_string().into();
        }
        if let Some((start, end)) = self.span.read(cx).value(cx) {
            let (start, end) = (written_time(start), written_time(end));
            input["planned"] = json!({ "start": start, "end": end, "timeZone": zone_name(cx) });
        }
        (self.busy, self.error) = (true, None);
        cx.notify();
        let project = self.record.id.clone();
        let workspace = self.record.workspace_id.clone();
        let (listed, made) = (self.record.schedule_id.is_some(), self.made.clone());
        let make = move |api: Api| {
            let id = match made {
                Some(id) => id,
                None => {
                    let made = api
                        .call_value("todos.item.create", &input)
                        .map_err(|error| (None, error))?;
                    made["id"].as_str().unwrap_or_default().to_owned()
                }
            };
            let finish = || -> Result<(), CallError> {
                if !listed {
                    let input = bound(&project, &workspace, Kind::Task.resource(), &id);
                    api.call_value(&format!("{PROJECT}.bind"), &input)?;
                }
                if !place.is_empty() {
                    place.save(&api, &project, &id)?;
                }
                Ok(())
            };
            match finish() {
                Ok(()) => Ok(id),
                Err(error) => Err((Some(id), error)),
            }
        };
        cx.work_in(window, make, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(id) => {
                    window.close_dialog(cx);
                    match &this.work {
                        Some(work) => {
                            work.update(cx, |work, cx| work.created(id, title, window, cx));
                        }
                        None => toast(title, window, cx),
                    }
                }
                Err((made, error)) => {
                    this.made = made.or(this.made.take());
                    this.error = Some(cx.problem(&error));
                }
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
    }

    fn draw_presets(&self, cx: &mut Context<Self>) -> Div {
        let today = cx.clock().now().date();
        let tomorrow = today.tomorrow().unwrap_or(today);
        let span = self.span.read(cx);
        let chosen = span.value(cx).map(|(start, _)| start.date());
        let none = span.is_empty(cx);
        let days = [
            ("task-today", "projects.month.today", Some(today)),
            ("task-tomorrow", "projects.plan.tomorrow", Some(tomorrow)),
            ("task-untimed", "projects.plan.noBlock", None),
        ];
        let days = days.map(|(name, words, day)| {
            pill(name, day.map_or(none, |day| chosen == Some(day)), cx)
                .h(px(32.))
                .rounded(px(16.))
                .worded(cx.text(words))
                .disabled(self.busy || self.made.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let start = day.map(|day| day.at(9, 0, 0, 0));
                    this.span
                        .update(cx, |span, cx| span.begin(start, window, cx));
                }))
                .named(name)
        });
        row().flex_wrap().gap(px(8.)).children(days)
    }
    /// Who does it, with the others who take part behind it.
    fn draw_owner(&self, is_off: bool, cx: &mut Context<Self>) -> Div {
        let user = &Workspace::of(cx).me.user;
        let mut all = vec![(user.id.clone(), user.name.clone())];
        let others = people(&self.record).into_iter();
        all.extend(others.filter(|(id, _)| *id != user.id));
        let owner = all.iter().find(|(id, _)| *id == self.owner);
        let (id, name) = owner.unwrap_or(&all[0]).clone();
        let shown = whose("new owner", (&id, &name), None, 22., cx);
        let caret = tiny_icon_button("task-owner", "keyboard_arrow_down", role_text("owner", cx))
            .disabled(is_off)
            .on_click(cx.listener(move |this, _, window, cx| {
                let people = cx.new(|cx| {
                    Assignees::new(&this.record, all.clone(), this.owner.clone(), window, cx)
                });
                let heard = cx.subscribe(&people, |this, _, picked: &Picked, cx| {
                    this.owner.clone_from(&picked.0);
                    this.picker = None;
                    cx.notify();
                });
                this.picker = Some((people, heard));
                cx.notify();
            }));
        let this = cx.weak_entity();
        let caret = popup(
            "task-assignees",
            caret,
            self.picker.as_ref().map(|(people, _)| people),
            (Anchor::TopLeft, 320.),
            move |_, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.picker = None;
                    cx.notify();
                });
            },
            cx,
        );
        row()
            .h(px(36.))
            .gap(px(4.))
            .child(div().min_w_0().child(shown))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(caret)
                    .named("task-owner"),
            )
    }
    /// What it is added to, and the button that does it.
    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let zone = zone_name(cx).unwrap_or_default();
        let words = format!("{} \u{b7} {zone}", self.record.title);
        let label = if self.made.is_some() {
            "projects.save"
        } else {
            "projects.panel.createTask"
        };
        row()
            .w_full()
            .gap(px(12.))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .text_color(cx.paint().on_surface_variant)
                    .child(symbol("calendar_month").size(px(16.)).flex_none())
                    .child(quiet_cut(words, cx)),
            )
            .child(
                button("confirm")
                    .primary()
                    .label(cx.text(label))
                    .waits(self.busy || !self.is_ready(cx), cx)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .named("confirm"),
            )
    }
}
impl Render for Compose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_off = self.busy || self.made.is_some();
        self.span.update(cx, |span, _| span.closed = is_off);
        self.extras
            .update(cx, |extras, _| extras.closed = self.busy);
        let presets = self.draw_presets(cx);
        let owner = self.draw_owner(is_off, cx);
        let due = div()
            .relative()
            .child(Day::new(&self.due).cleanable(true).disabled(is_off))
            .named("task-due");
        let span = self.span.read(cx);
        let (timed, is_wrong) = (span.value(cx).is_some(), span.is_wrong(cx));
        let occupied = timed.then(|| {
            let tick = Checkbox::new("task-occupied")
                .label(cx.text("projects.plan.occupied"))
                .checked(self.occupied)
                .disabled(is_off)
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.occupied = *on;
                    cx.notify();
                }));
            pointed(tick, "task-occupied")
        });
        let made = (self.made.is_some() && !self.busy).then(|| {
            div()
                .font_weight(FontWeight::NORMAL)
                .says(cx.text("projects.plan.created"))
        });
        let half = |label: SharedString, control: Div, cx: &App| {
            field(label, control, cx).flex_1().min_w(px(200.))
        };
        column()
            .gap(px(16.))
            .pe(px(4.))
            .child(field(
                cx.text("projects.panel.taskTitle"),
                written(&self.title, "task-title", is_off, cx),
                cx,
            ))
            .child(presets)
            .child(self.span.clone())
            .children(is_wrong.then(|| wrong(cx.text("projects.plan.rangeError"), cx)))
            .child(
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(12.))
                    .child(half(role_text("owner", cx), owner, cx))
                    .child(half(cx.text("projects.panel.taskDue"), due, cx)),
            )
            .children(occupied)
            .child(self.extras.clone())
            .children(made)
            .children(self.error.clone().map(|words| wrong(words, cx)))
    }
}
