//! What follows from how a project stands: the tasks that are late or wait for others, a step out of a worrying
//! update, a weekly report, and tasks a model finds in what was said. Nothing of it is made before somebody asks for
//! it. The page's side is the first half of `ProjectIntake.tsx`.

use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use jiff::civil::{Time, Weekday};
use ows_api::projects::{
    self as api,
    project_actions::{Action, Anchor, Source},
    project_get::{Binding, Project, Source2 as Origin},
    project_report_generate::Report,
};
use ows_client::Api;
use ows_ui::{
    Calls, Named, Paints, Route, When, Words,
    checkbox::Checkbox,
    open_link,
    parts::{Pressed, Worded, bare, button, column, pointed, quiet, row, small_button},
    pick::{Day, choice_button, date_field},
};
use serde_json::{Value as Json, json};

use crate::{
    bits::{fold, place, way},
    form::written,
    goal::{Goal, Record, ReportGenerate, people_of, zone_name},
    groups::fresh,
    report::{Helps, ask_helps},
    sources::PROJECT,
};

/// How many stand here before somebody asks for all.
const FEW: usize = 5;
/// How long the name of a task may be.
const NAME: usize = 200;
/// The days a week has, from its first at work, as a schedule counts them.
const DAYS: [(i8, Weekday); 7] = [
    (1, Weekday::Monday),
    (2, Weekday::Tuesday),
    (3, Weekday::Wednesday),
    (4, Weekday::Thursday),
    (5, Weekday::Friday),
    (6, Weekday::Saturday),
    (0, Weekday::Sunday),
];

/// The tasks that are late, and those that wait for one that is not done.
fn delayed(goal: &Project) -> Vec<&Binding> {
    let state = |one: &Binding| one.task_schedule.as_ref().map(|task| task.state.clone());
    let open = goal
        .bindings
        .iter()
        .filter(|one| state(one).as_deref() == Some("open"));
    let left = open
        .clone()
        .map(|one| one.resource.id.as_str())
        .collect::<HashSet<_>>();
    let edges = goal.plan.iter().flat_map(|plan| &plan.dependencies);
    let waits = edges.filter(|edge| left.contains(edge.before.as_str()));
    let waits = waits
        .map(|edge| edge.after.as_str())
        .collect::<HashSet<_>>();
    open.filter(|one| is_late(one) || waits.contains(one.resource.id.as_str()))
        .collect()
}
fn is_late(one: &Binding) -> bool {
    one.task_schedule.as_ref().is_some_and(|task| task.overdue)
}
/// The last thing that was shared, where it worries and says what to do about it. That a project stood badly once is
/// no reason alone to make another task.
fn concern(goal: &Project) -> Option<(&api::project_get::Update, String)> {
    let last = goal.progress.as_ref()?.updates.last()?;
    let said = |words: &Option<String>| words.clone().filter(|words| !words.is_empty());
    let title = said(&last.next).or(said(&last.help))?;
    (last.health != "onTrack" && goal.active()).then_some((last, title))
}

/// A task somebody may take out of what was said. The words it came from lead to their place.
pub struct Proposed {
    goal: Entity<Goal>,
    from: Action,
    title: Entity<InputState>,
    owner: String,
    due: Entity<DatePickerState>,
    /// It is to be one more, although the same words have a task already.
    is_another: bool,
    is_busy: bool,
    saved: Option<String>,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
impl Proposed {
    pub fn new(
        goal: Entity<Goal>,
        from: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let words = from.title.chars().take(NAME).collect::<String>();
        let title = cx.new(|cx| InputState::new(window, cx).default_value(words));
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.subscribe(&title, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            goal,
            from,
            title,
            owner: String::new(),
            due: date_field(None, window, cx),
            is_another: false,
            is_busy: false,
            saved: None,
            error: None,
            _heard: heard,
        }
    }
    /// The task these words have already.
    fn known(&self, goal: &Project) -> Option<String> {
        let from = self.from.source.as_ref().filter(|_| !self.is_another)?;
        let same = |of: &Origin| {
            let anchor =
                |one: &Json| ["kind", "id", "at", "thread"].map(|part| one["anchor"][part].clone());
            of.r#type == from.r#type
                && of.id == from.id
                && anchor(&json!(of)) == anchor(&json!(from))
        };
        let found = goal.bindings.iter().find(|one| {
            let task = one.task_schedule.as_ref();
            task.is_some_and(|task| {
                task.state != "dismissed" && task.source.as_ref().is_some_and(same)
            })
        });
        found.map(|one| one.resource.id.clone())
    }
    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready().filter(|_| !self.is_busy) else {
            return;
        };
        let title = self.title.read(cx).value().trim().to_owned();
        let title = title.chars().take(NAME).collect::<String>();
        let once = self.from.source.is_some() && !self.is_another;
        let mut input = json!({ "title": title, "list": goal.schedule_id, "busy": false, "oncePerSource": once });
        if !self.owner.is_empty() {
            input["projectAssignee"] = self.owner.clone().into();
        }
        if let Some(source) = &self.from.source {
            input["source"] = json!(source);
        }
        if let Some(day) = self.due.read(cx).date().start() {
            input["due"] = day.to_string().into();
        }
        self.is_busy = true;
        self.error = None;
        cx.notify();
        let work = move |api: Api| api.call_value("todos.item.create", &input);
        cx.work_in(window, work, |this, answer, _, cx| {
            this.is_busy = false;
            match answer {
                Ok(task) => {
                    this.saved = task["id"].as_str().map(str::to_owned);
                    this.goal.update(cx, |goal, cx| goal.saved(cx));
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}
fn to_task(id: &str, cx: &App) -> AnyElement {
    let to = Route::of(["tasks", "item", id]);
    let words = cx.text("projects.plan.taskOpen");
    way(format!("open task {id}"), words, to, cx)
        .named("open-proposed")
        .into_any_element()
}
impl Render for Proposed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Some(goal) = self.goal.read(cx).ready() else {
            return column().into_any_element();
        };
        let link = self.from.href.clone();
        let quote = div()
            .id("quote")
            .text_color(paint.primary)
            .hover(|quote| quote.underline())
            .pressed(paint.focus_ring)
            .on_click(move |_, window, cx| open_link(&link, window, cx))
            .child(self.from.quote.clone());
        let frame = column()
            .relative()
            .mt(px(14.))
            .pt(px(14.))
            .gap(px(14.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(quote);
        if let Some(id) = &self.saved {
            return frame.child(to_task(id, cx)).into_any_element();
        }
        let mut people = vec![(String::new(), cx.text("projects.work.owner"))];
        people.extend(people_of(&goal).into_iter().map(|one| {
            let name = if one.name.is_empty() {
                one.id.clone()
            } else {
                one.name
            };
            (one.id, name.into())
        }));
        let this = cx.entity().downgrade();
        let owner = choice_button("proposed-owner", &self.owner, people, move |id, _, cx| {
            let _ = this.update(cx, |this, cx| {
                this.owner = id;
                cx.notify();
            });
        });
        let label = cx.text("projects.work.due");
        let due = Day::new(&self.due)
            .cleanable(true)
            .placeholder(label.clone())
            .accessibility_label(label);
        let act = if let Some(id) = self.known(&goal) {
            let another = bare(small_button("another"), cx)
                .worded(cx.text("projects.pulse.split"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.is_another = true;
                    cx.notify();
                }))
                .named("another");
            row().gap(px(8.)).child(to_task(&id, cx)).child(another)
        } else {
            let is_empty = self.title.read(cx).value().trim().is_empty();
            let make = button("add-proposed")
                .primary()
                .label(cx.text("projects.work.addTask"))
                .loading(self.is_busy)
                .disabled(self.is_busy || is_empty || goal.schedule_id.is_none())
                .on_click(cx.listener(|this, _, window, cx| this.make(window, cx)))
                .named("add-proposed");
            row().child(make)
        };
        let error = self.error.clone();
        frame
            .child(written(&self.title, "proposed-title", self.is_busy, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(owner)
                    .child(div().w(px(180.)).child(due)),
            )
            .child(act)
            .children(error.map(|error| div().text_color(paint.error).child(error)))
            .named("proposed")
            .into_any_element()
    }
}

/// What is folded away until somebody wants it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Step,
    Weekly,
    Schedule,
    Tasks,
}

pub struct Suggest {
    goal: Entity<Goal>,
    helps: Helps,
    is_whole: bool,
    open: HashSet<Part>,
    /// The step out of an update, by the update it comes from.
    step: Option<(String, Entity<Proposed>)>,
    minutes: Entity<InputState>,
    found: Option<Vec<Entity<Proposed>>>,
    report: Option<Report>,
    /// When the weekly report is to be written: the day, the hour, and whether a model may help.
    day: i8,
    hour: i8,
    with_model: bool,
    /// The flow that was made for it.
    flow: Option<String>,
    is_busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
impl Suggest {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.updates.minutes");
        let minutes = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.subscribe(&minutes, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.found = None;
                    cx.notify();
                }
            }),
        ];
        ask_helps(cx, |this: &mut Self, helps| this.helps = helps);
        Self {
            goal,
            helps: Helps::default(),
            is_whole: false,
            open: HashSet::new(),
            step: None,
            minutes,
            found: None,
            report: None,
            day: 5,
            hour: 15,
            with_model: false,
            flow: None,
            is_busy: false,
            error: None,
            _heard: heard,
        }
    }
    fn turn(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open.remove(&part) {
            self.open.insert(part);
            if part == Part::Step {
                self.take_step(window, cx);
            }
        }
        cx.notify();
    }
    /// Makes the fields of the step that follows from the last update, once for each.
    fn take_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let Some((update, title)) = concern(&goal) else {
            return;
        };
        if self.step.as_ref().is_some_and(|step| step.0 == update.id) {
            return;
        }
        let from = Action {
            title,
            quote: update.text.clone(),
            href: place(&goal.id, "overview").to_string(),
            source: Some(Source {
                r#type: PROJECT.into(),
                id: goal.id.clone(),
                anchor: Some(Anchor {
                    kind: "update".into(),
                    id: update.id.clone(),
                    thread: None,
                }),
            }),
        };
        let of = self.goal.clone();
        let proposed = cx.new(|cx| Proposed::new(of, from, window, cx));
        self.step = Some((update.id.clone(), proposed));
    }
    fn begin(&mut self, cx: &mut Context<Self>) -> bool {
        if std::mem::replace(&mut self.is_busy, true) {
            return false;
        }
        self.error = None;
        cx.notify();
        true
    }
    fn write_week(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.begin(cx) {
            return;
        }
        let input = json!({
            "projectId": self.goal.read(cx).id, "format": "doc", "purpose": "progress",
            "weekly": true, "useModel": self.helps.assistant,
        });
        cx.call_in::<ReportGenerate>(window, input, |this, answer, _, cx| {
            this.is_busy = false;
            match answer {
                Ok(report) => {
                    this.report = Some(report);
                    this.goal.update(cx, |goal, cx| goal.saved(cx));
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    /// Has a model look for tasks in what was said, and in the minutes a person names.
    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.begin(cx) {
            return;
        }
        self.found = None;
        let input = api::ProjectActionsInput {
            project_id: self.goal.read(cx).id.clone(),
            summary: minutes_of(&self.minutes.read(cx).value()),
        };
        cx.call_in::<api::ProjectActions>(window, input, |this, answer, window, cx| {
            this.is_busy = false;
            match answer {
                Ok(answer) => {
                    let goal = &this.goal;
                    let all = answer.actions.into_iter().map(|one| {
                        let goal = goal.clone();
                        cx.new(|cx| Proposed::new(goal, one, window, cx))
                    });
                    this.found = Some(all.collect());
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    /// Makes the flow that writes the report every week. It is a draft of the person's own and runs once they publish
    /// it, so that nobody is given their reports by it.
    fn plan_week(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        if self.flow.is_some() || !self.begin(cx) {
            return;
        }
        let title = goal.title.chars().take(80).collect::<String>();
        let title = format!("{title} \u{b7} {}", cx.text("projects.updates.weekly"));
        let calls = <api::ProjectReportGenerate as ows_api::Capability>::ID;
        let input = json!({ "definition": {
            "document": {
                "dsl": "1.0.0", "namespace": "default", "name": format!("weekly-{}", fresh()),
                "version": "1.0.0", "title": title,
                "metadata": { "schedule": { "timeZone": zone_name(cx) } },
            },
            "schedule": { "cron": format!("0 {} * * {}", self.hour, self.day) },
            "do": [{ "progress": {
                "call": format!("{calls}:1@default"),
                "with": {
                    "projectId": goal.id, "format": "doc", "purpose": "progress", "weekly": true,
                    "useModel": self.helps.assistant && self.with_model,
                },
            } }],
        } });
        let work = move |api: Api| api.call_value("automation.flow.create", &input);
        cx.work_in(window, work, |this, answer, _, cx| {
            this.is_busy = false;
            match answer {
                Ok(flow) => this.flow = flow["id"].as_str().map(str::to_owned),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }

    fn draw_part(
        &self,
        part: Part,
        name: &'static str,
        label: SharedString,
        body: impl FnOnce(&Self, &mut Context<Self>) -> Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_open = self.open.contains(&part);
        let toggle = fold(name, label, is_open, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.turn(part, window, cx)))
            .named(name);
        let body = is_open.then(|| body(self, cx));
        column()
            .gap(px(12.))
            .child(row().child(toggle))
            .children(body)
    }
    fn draw_week(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let hint = (!self.helps.assistant).then(|| cx.text("projects.head.template"));
        let keeps = goal.keeps().map(|held| {
            cx.text(if held {
                "projects.head.protected"
            } else {
                "projects.head.retention"
            })
        });
        let hints = hint.into_iter().chain(keeps);
        let hints = hints.map(|words| quiet(words, cx).text_size(px(13.)));
        let hints = hints.collect::<Vec<_>>();
        let write = button("write-week")
            .primary()
            .label(cx.text("projects.updates.weekly"))
            .disabled(self.is_busy)
            .on_click(cx.listener(|this, _, window, cx| this.write_week(window, cx)))
            .named("write-week");
        let made = self.report.as_ref().map(|report| {
            let words = if !self.helps.assistant {
                "projects.head.templateResult"
            } else if report.model_fallback.unwrap_or(false) {
                "projects.head.fallback"
            } else {
                "projects.head.aiResult"
            };
            let link = report.href.clone();
            let see = bare(small_button("see-week"), cx)
                .ml(px(-10.))
                .worded(cx.text("projects.head.open"))
                .on_click(move |_, window, cx| open_link(&link, window, cx))
                .named("see-week");
            let words = quiet(cx.text(words), cx).text_size(px(13.));
            row().flex_wrap().gap(px(8.)).child(see).child(words)
        });
        let schedule = self.helps.flows.then(|| {
            let label = format!(
                "{} \u{b7} {}",
                cx.text("projects.plan.dates"),
                cx.text("projects.updates.weekly")
            );
            let body = |this: &Self, cx: &mut Context<Self>| this.draw_schedule(cx);
            self.draw_part(Part::Schedule, "plan-week", label.into(), body, cx)
        });
        column()
            .gap(px(14.))
            .children(hints)
            .child(row().child(write))
            .children(made)
            .children(schedule)
    }
    fn draw_schedule(&self, cx: &mut Context<Self>) -> Div {
        let is_set = self.is_busy || self.flow.is_some();
        let this = cx.entity().downgrade();
        let days = DAYS.map(|(day, of)| (day, SharedString::from(cx.clock().weekday(of, false))));
        let on = this.clone();
        let day = choice_button("week-day", &self.day, days.to_vec(), move |day, _, cx| {
            let _ = on.update(cx, |this, cx| {
                this.day = day;
                cx.notify();
            });
        });
        let hours = (0..24).map(|hour| {
            let time = Time::constant(hour, 0, 0, 0);
            (hour, SharedString::from(cx.clock().time_as(time)))
        });
        let hour = choice_button(
            "week-hour",
            &self.hour,
            hours.collect(),
            move |hour, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.hour = hour;
                    cx.notify();
                });
            },
        );
        let zone = zone_name(cx).unwrap_or_default();
        let when = row().flex_wrap().gap(px(8.));
        let when = if is_set {
            let day = days.iter().find(|one| one.0 == self.day);
            let day = day.map(|one| one.1.clone()).unwrap_or_default();
            let hour = cx.clock().time_as(Time::constant(self.hour, 0, 0, 0));
            when.child(day).child(hour)
        } else {
            when.child(day).child(hour)
        };
        let model = self.helps.assistant.then(|| {
            let tick = Checkbox::new("week-model")
                .label(cx.text("projects.head.manual"))
                .checked(self.with_model)
                .disabled(is_set)
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.with_model = *on;
                    cx.notify();
                }));
            pointed(tick, "week-model")
        });
        let act = match &self.flow {
            Some(id) => {
                let to = Route::of(["flows", "f", id.as_str()]);
                way("week-flow", cx.text("projects.panel.studio"), to, cx)
                    .named("week-flow")
                    .into_any_element()
            }
            None => bare(small_button("make-week"), cx)
                .ml(px(-10.))
                .worded(cx.text("projects.updates.flow"))
                .disabled(self.is_busy)
                .on_click(cx.listener(|this, _, window, cx| this.plan_week(window, cx)))
                .named("make-week")
                .into_any_element(),
        };
        column()
            .gap(px(14.))
            .child(when.child(quiet(zone, cx)))
            .children(model)
            .child(row().child(act))
    }
    fn draw_find(&self, cx: &mut Context<Self>) -> Div {
        let find = bare(small_button("find-tasks"), cx)
            .ml(px(-10.))
            .worded(cx.text("projects.updates.suggest"))
            .disabled(self.is_busy)
            .on_click(cx.listener(|this, _, window, cx| this.find(window, cx)))
            .named("find-tasks");
        let none = self.found.as_ref().is_some_and(Vec::is_empty);
        let none = none.then(|| cx.text("projects.summary.noAction"));
        let found = self.found.iter().flatten().cloned().collect::<Vec<_>>();
        column()
            .gap(px(14.))
            .child(quiet(cx.text("projects.updates.sources"), cx).text_size(px(13.)))
            .child(written(&self.minutes, "minutes", self.is_busy, cx))
            .child(row().child(find))
            .children(found)
            .children(none.map(|words| div().child(words)))
    }
}
/// The id of the minutes in a link to them, or what was typed.
fn minutes_of(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let id = typed.split_once("#/meet/minutes/").map(|(_, id)| {
        let end = id.find(['/', '?', '#']).unwrap_or(id.len());
        &id[..end]
    });
    let id = id.filter(|id| !id.is_empty()).unwrap_or(typed);
    (!id.is_empty()).then(|| id.to_owned())
}
impl Render for Suggest {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Some(goal) = self.goal.read(cx).ready() else {
            return div().into_any_element();
        };
        let (delayed, concern) = (delayed(&goal), concern(&goal));
        if !goal.can_edit.unwrap_or(false)
            || (delayed.is_empty() && concern.is_none() && !goal.active())
        {
            return div().into_any_element();
        }
        if self.open.contains(&Part::Step) {
            self.take_step(window, cx);
        }
        let title = (!delayed.is_empty() || concern.is_some()).then(|| {
            div()
                .mb(px(6.))
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(FontWeight::BOLD)
                .child(cx.text("projects.updates.attention"))
        });
        let most = if self.is_whole { usize::MAX } else { FEW };
        let lines = delayed.iter().take(most).map(|one| {
            let id = one.resource.id.as_str();
            let title = one.title.clone().unwrap_or_default();
            let to = place(&goal.id, "progress").with("task", id);
            let words = if is_late(one) {
                "projects.work.late"
            } else {
                "projects.plan.blocked"
            };
            row()
                .justify_between()
                .gap(px(12.))
                .py(px(6.))
                .child(
                    way(format!("delayed {id}"), title.clone(), to, cx)
                        .line_height(px(22.))
                        .named(format!("delayed {title}")),
                )
                .child(quiet(cx.text(words), cx).flex_none().text_size(px(13.)))
        });
        let lines = lines.collect::<Vec<_>>();
        let more = (!self.is_whole && delayed.len() > FEW).then(|| {
            let more = bare(small_button("all-delayed"), cx)
                .ml(px(-10.))
                .worded(cx.text("projects.work.more"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.is_whole = true;
                    cx.notify();
                }))
                .named("all-delayed");
            row().child(more)
        });
        let help = concern.as_ref().and_then(|(update, _)| update.help.clone());
        let help = help.map(|words| div().line_height(px(22.)).child(words));
        let acts = goal.active().then(|| {
            let step = concern.is_some().then(|| {
                let label = cx.text("projects.summary.action");
                let body = |this: &Self, _: &mut Context<Self>| {
                    column().children(this.step.as_ref().map(|step| step.1.clone()))
                };
                self.draw_part(Part::Step, "next-step", label, body, cx)
            });
            let label = cx.text("projects.updates.weekly");
            let of = goal.clone();
            let body = move |this: &Self, cx: &mut Context<Self>| this.draw_week(&of, cx);
            let week = self.draw_part(Part::Weekly, "weekly", label, body, cx);
            let find = self.helps.assistant.then(|| {
                let label = cx.text("projects.updates.suggest");
                let body = |this: &Self, cx: &mut Context<Self>| this.draw_find(cx);
                self.draw_part(Part::Tasks, "suggest-tasks", label, body, cx)
            });
            let waits = self.is_busy.then(|| quiet(cx.text("projects.loading"), cx));
            let error = self.error.clone();
            let error = error.map(|error| div().text_color(paint.error).child(error));
            let parts = step.into_iter().chain([week]).chain(find);
            // A line parts each from what stands over it.
            let parts = parts.map(|part| {
                part.pt(px(10.))
                    .border_t_1()
                    .border_color(paint.outline_variant)
            });
            column()
                .mt(px(4.))
                .gap(px(10.))
                .children(parts.collect::<Vec<_>>())
                .children(waits)
                .children(error)
        });
        column()
            .relative()
            .min_w_0()
            .children(title)
            .children(lines)
            .children(more)
            .children(help)
            .children(acts)
            .named("project-suggest")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_minutes_is_read_as_their_id() {
        let of = |typed: &str| minutes_of(typed);
        assert_eq!(of("  "), None);
        assert_eq!(of("m-1").as_deref(), Some("m-1"));
        let link = "https://workspace.example/#/meet/minutes/m-2?at=3";
        assert_eq!(of(link).as_deref(), Some("m-2"));
    }
}
