//! The dialog that begins a project or changes what it says: its name, what it is for, when it is due, who takes part,
//! whose layout it begins with and an earlier one to learn from. The page's side is `ProjectForm.tsx`.

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState, TextareaState},
    scroll::ScrollableElement,
};
use jiff::civil::Time;
use ows_api::{
    Value,
    projects::{self as api, project_get::Project},
};
use ows_client::CallError;
use ows_ui::{
    Calls, MEDIUM, Named, Off, Paints, Route, Sides, When, Words, Workspace,
    checkbox::Checkbox,
    open,
    parts::{Ask, Pressed, column, field, input, pointed, quiet, row, toast, toast_problem},
    pick::{Chosen, Day, People, date_field, time_button},
    written::seeks,
};
use serde_json::json;

use crate::{
    focus::fold,
    goal::{self, Create, Record, Update},
    groups,
    reference::checklist,
    sources::{Kind, stamp},
    template::{self, Template},
};

/// The way from the main thread's idea of a new project to what is made of it.
type Made = Result<(Project, Option<groups::Failure>), CallError>;

/// What the fields say: the words, the day it is due and who takes part.
type Said = ([SharedString; 4], Option<i64>, Vec<String>);
/// What follows once a project was saved.
type Changed = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Form {
    /// The project that is changed. There is none where one begins.
    of: Option<Arc<Project>>,
    title: Entity<InputState>,
    summary: Entity<TextareaState>,
    objective: Entity<InputState>,
    criteria: Entity<TextareaState>,
    day: Entity<DatePickerState>,
    time: Time,
    /// Whose layout a new one begins with.
    template: Option<Entity<Template>>,
    /// The projects that are over, and the one to learn from by its id.
    past: Vec<Project>,
    learning: bool,
    find: Entity<InputState>,
    learns: Option<String>,
    people: Entity<People>,
    /// Whether the person may make a group, and whether they want one. Until they say so, one is made for others.
    groups: bool,
    group: Option<bool>,
    chat: bool,
    mail: bool,
    notify: bool,
    busy: bool,
    /// Someone else changed it since. What was written stays, to be taken over by hand.
    stale: bool,
    error: Option<SharedString>,
    /// What the fields said when the dialog opened.
    before: Said,
    _heard: Vec<Subscription>,
}

/// Opens the dialog. `changed` is told once a project was saved.
pub fn edit(
    of: Option<Arc<Project>>,
    changed: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let fresh = of.is_none();
    let (title, action) = if fresh {
        ("projects.create", "projects.submit")
    } else {
        ("projects.edit", "projects.save")
    };
    let form = cx.new(|cx| Form::new(of, window, cx));
    let (shown, kept, ready) = (form.clone(), form.clone(), form.clone());
    let changed = Rc::new(changed);
    let ask = Ask::new(cx.text(title), cx.text(action)).width(520.);
    let ask = ask
        .guard(move |cx| {
            let form = kept.read(cx);
            form.said(cx) != form.before
        })
        .ready(move |cx| ready.read(cx).is_ready(cx));
    ask.open(
        move |_, _| shown.clone().into_any_element(),
        move |window, cx| {
            let changed = changed.clone();
            form.update(cx, |form, cx| form.save(changed, window, cx));
            false
        },
        window,
        cx,
    );
}

impl Form {
    fn new(of: Option<Arc<Project>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let plan = of.as_ref().map(|goal| goal.plan()).unwrap_or_default();
        let line = |value: String, most: usize, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .validate(move |words, _| words.chars().count() <= most)
                    .default_value(value)
            })
        };
        let lines = |value: String, rows: usize, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(rows, 8)
                    .default_value(value)
            })
        };
        let said = of.as_ref();
        let title = line(
            said.map(|goal| goal.title.clone()).unwrap_or_default(),
            240,
            window,
            cx,
        );
        let about = said.and_then(|goal| goal.summary.clone());
        let summary = lines(about.unwrap_or_default(), 3, window, cx);
        let objective = line(plan.objective.unwrap_or_default(), 1000, window, cx);
        let criteria = lines(plan.criteria.unwrap_or_default(), 2, window, cx);
        let due = said
            .and_then(|goal| goal.deadline())
            .map(|due| cx.clock().at(due).datetime());
        let time = due.map_or(Time::constant(18, 0, 0, 0), |due| due.time());
        let day = date_field(due.map(|due| due.date()), window, cx);
        let me = goal::me(cx);
        let hint = cx.text("projects.team.add");
        let people = cx.new(|cx| People::new(hint, window, cx).patient().without([me]));
        let hint = cx.text("projects.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let template = of.is_none().then(|| cx.new(|cx| Template::new(window, cx)));
        title.update(cx, |title, cx| title.focus(window, cx));
        let mut heard = vec![
            cx.subscribe(&day, |_, _, _: &DatePickerEvent, cx| cx.notify()),
            cx.subscribe(&people, |this: &mut Self, _, _: &Chosen, cx| this.meet(cx)),
        ];
        // Whether it can be saved follows from what is written.
        for line in [&title, &objective, &find] {
            heard.push(cx.subscribe(line, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        for lines in [&summary, &criteria] {
            heard.push(cx.observe(lines, |_, _, cx| cx.notify()));
        }
        if let Some(template) = &template {
            heard.push(cx.subscribe(template, |_, _, _: &template::Chosen, cx| cx.notify()));
        }
        if of.is_none() {
            let input = api::ProjectListInput {
                state: Some("archived".into()),
                limit: Some(200),
                ..Default::default()
            };
            cx.call::<api::ProjectList>(input, |this, answer, cx| {
                match answer {
                    Ok(answer) => this.past = answer.goals,
                    Err(error) => this.error = Some(cx.problem(&error)),
                }
                cx.notify();
            });
            // Groups are a service of the organization, which it may have turned off for this person.
            let ask = |api: ows_client::Api| -> Result<bool, CallError> {
                let session = api.get::<Value>("/workspace-api/session")?;
                let off = session["servicesOff"].as_array();
                if off.is_some_and(|off| off.iter().any(|one| one == "groups")) {
                    return Ok(false);
                }
                let may = api.call_value("organization.group.creation", &json!({}))?;
                Ok(may["allowed"] == true)
            };
            cx.work(ask, |this, answer, cx| {
                this.groups = answer.unwrap_or_default();
                cx.notify();
            });
        }
        let chat = Workspace::of(cx).has("chat");
        let mut form = Self {
            of,
            title,
            summary,
            objective,
            criteria,
            day,
            time,
            template,
            past: vec![],
            learning: false,
            find,
            learns: None,
            people,
            groups: false,
            group: None,
            chat,
            mail: false,
            notify: false,
            busy: false,
            stale: false,
            error: None,
            before: Said::default(),
            _heard: heard,
        };
        form.before = form.said(cx);
        form
    }
    fn said(&self, cx: &App) -> Said {
        let words = [
            self.title.read(cx).value(),
            self.summary.read(cx).value(),
            self.objective.read(cx).value(),
            self.criteria.read(cx).value(),
        ];
        (words, self.due(cx), self.people.read(cx).ids())
    }

    /// Whether there is something to save, and nothing in the way of it.
    fn is_ready(&self, cx: &App) -> bool {
        let named = !self.title.read(cx).value().trim().is_empty();
        let template = self.template.as_ref();
        let waits = template.is_some_and(|template| template.read(cx).waits());
        let changed = self.of.is_none() || self.said(cx) != self.before;
        named && changed && !self.busy && !self.stale && !waits
    }
    /// Only members take part in a project.
    fn meet(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let chosen = self.people.read(cx).chosen().to_vec();
        if chosen.iter().any(|one| one.guest) {
            self.error = Some(cx.text("projects.team.guest"));
            let members = chosen.into_iter().filter(|one| !one.guest);
            let members = members.collect();
            self.people.update(cx, |people, cx| people.set(members, cx));
        }
        cx.notify();
    }
    fn makes_group(&self, cx: &App) -> bool {
        let others = !self.people.read(cx).chosen().is_empty();
        self.groups && self.group.unwrap_or(others)
    }

    fn due(&self, cx: &App) -> Option<i64> {
        let day = self.day.read(cx).date().start()?;
        let at = day.to_datetime(self.time);
        let at = at.to_zoned_datetime(cx.clock().zone.clone()).ok()?;
        Some(at.timestamp().as_millisecond())
    }

    fn save(&mut self, changed: Changed, window: &mut Window, cx: &mut Context<Self>) {
        let read =
            |words: SharedString, most: usize| words.trim().chars().take(most).collect::<String>();
        let title = read(self.title.read(cx).value(), 240);
        if !self.is_ready(cx) {
            return;
        }
        let (objective, criteria) = (
            read(self.objective.read(cx).value(), 1000),
            read(self.criteria.read(cx).value(), 4000),
        );
        let mut input =
            json!({ "title": title, "summary": read(self.summary.read(cx).value(), 4000) });
        let known = match (&self.of, &self.template) {
            (Some(goal), _) => goal.plan.clone(),
            (None, Some(template)) => template.read(cx).plan(cx),
            (None, None) => None,
        };
        if known.is_some() || !objective.is_empty() || !criteria.is_empty() {
            let mut plan = known.unwrap_or_default();
            (plan.objective, plan.criteria) = (Some(objective), Some(criteria));
            input["plan"] = json!(plan);
        }
        let due = self.due(cx);
        (self.busy, self.error) = (true, None);
        cx.notify();
        let Some(goal) = &self.of else {
            if let Some(due) = due {
                input["deadlineAt"] = stamp(due).into();
            }
            return self.create(input, window, cx);
        };
        if due != goal.deadline() {
            input["deadlineAt"] = due.map_or(Value::Null, |due| stamp(due).into());
        }
        input["projectId"] = goal.id.clone().into();
        input["expectedVersion"] = goal.version.into();
        cx.call_in::<Update>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    window.close_dialog(cx);
                    changed(window, cx);
                }
                Err(CallError::Refused(refused)) if refused.status == 409 => this.stale = true,
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }

    fn create(&mut self, mut input: Value, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.people.read(cx).ids();
        let makes_group = self.makes_group(cx);
        // Those of a group take part through it, and are not named besides.
        let named = people.iter().filter(|_| !makes_group);
        input["participants"] = named
            .map(|id| json!({ "userId": id, "role": "contributor" }))
            .collect();
        let workspace = Workspace::of(cx)
            .me
            .workspace
            .clone()
            .unwrap_or_default()
            .id;
        if let Some(earlier) = &self.learns {
            let (kind, role) = Kind::Reference.resource();
            input["bindings"] = json!([{
                "resource": { "workspace": workspace, "type": kind, "id": earlier },
                "bindingRole": role,
            }]);
        }
        let name = input["title"].as_str().unwrap_or_default().to_owned();
        let group = makes_group.then(|| groups::Options {
            name: name.chars().take(160).collect::<String>().trim().to_owned(),
            chat: self.chat,
            mail: self.mail,
            address: String::new(),
            every: "each",
            notify: self.notify,
            welcome: cx
                .text_with("projects.team.welcome", &[("name", name.into())])
                .to_string(),
        });
        let work = move |api: ows_client::Api| -> Made {
            let goal = api.call::<Create>(&input)?;
            let missed = group.map(|group| groups::create_of(&api, &goal, &group, people));
            Ok((goal, missed.and_then(Result::err)))
        };
        cx.work_in(window, work, |this, made: Made, window, cx| {
            this.busy = false;
            match made {
                Ok((goal, missed)) => {
                    window.close_dialog(cx);
                    open(Route::of(["projects", "p", &goal.id]), window, cx);
                    if let Some(missed) = missed {
                        after(&missed, &goal.title, window, cx);
                    }
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }

    fn tick(
        &self,
        id: &'static str,
        label: &str,
        on: bool,
        set: fn(&mut Self, bool),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tick = Checkbox::new(id)
            .label(cx.text(label))
            .checked(on)
            .disabled(self.busy)
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                set(this, *on);
                cx.notify();
            }));
        pointed(tick, id)
    }
    fn draw_group(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.groups {
            return None;
        }
        let makes_group = self.makes_group(cx);
        let group = self.tick(
            "make-group",
            "projects.form.group",
            makes_group,
            |this, on| this.group = Some(on),
            cx,
        );
        let chat = Workspace::of(cx).has("chat").then(|| {
            self.tick(
                "group-chat",
                "projects.team.chat",
                self.chat,
                |this, on| this.chat = on,
                cx,
            )
        });
        let mail = self.tick(
            "group-mail",
            "projects.team.mail",
            self.mail,
            |this, on| this.mail = on,
            cx,
        );
        let notify = self.mail.then(|| {
            self.tick(
                "group-notify",
                "projects.team.notify",
                self.notify,
                |this, on| this.notify = on,
                cx,
            )
        });
        let more = makes_group.then(|| {
            column()
                .ps(px(26.))
                .gap(px(16.))
                .child(muted(cx.text("projects.collab.teamHint"), cx))
                .children(chat)
                .child(mail)
                .children(notify)
        });
        Some(column().gap(px(16.)).child(group).children(more))
    }
    /// The projects that are over, behind a line that opens them, and what the chosen one had.
    fn draw_past(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.past.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let turn = fold(
            "reference-fold",
            cx.text("projects.form.reference"),
            self.learning,
            cx,
        )
        .text_color(paint.on_surface)
        .on_click(cx.listener(|this, _, _, cx| {
            this.learning = !this.learning;
            cx.notify();
        }))
        .named("reference-fold");
        let turn = row().child(turn);
        if !self.learning {
            return Some(turn);
        }
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let found = self.past.iter();
        let found = found.filter(|goal| goal.title.to_lowercase().contains(&wanted));
        let lines = found.map(|goal| {
            let (id, chosen) = (goal.id.clone(), self.learns.as_ref() == Some(&goal.id));
            row()
                .id(SharedString::from(format!("past {id}")))
                .role(gpui::Role::Button)
                .aria_label(goal.title.clone())
                .aria_toggled(chosen.into())
                .relative()
                .flex_none()
                .justify_center()
                .min_h(px(36.))
                .px(px(14.))
                .rounded_full()
                .font_weight(MEDIUM)
                .text_color(paint.primary)
                .pressed(paint.focus_ring)
                .when(chosen, |line| line.bg(paint.secondary_container))
                .hover(|line| line.bg(paint.surface_tonal))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.learns = (this.learns.as_ref() != Some(&id)).then(|| id.clone());
                    cx.notify();
                }))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(goal.title.clone())),
                )
                .named(format!("learn from {}", goal.title))
        });
        let list = column()
            .max_h(px(144.))
            .overflow_y_scrollbar()
            .children(lines.collect::<Vec<_>>());
        let learns = self.learns.as_ref();
        let learns = learns.and_then(|id| self.past.iter().find(|goal| goal.id == *id));
        let plan = learns.map(|goal| checklist(goal, cx));
        let find = div()
            .relative()
            .child(input(seeks(&self.find, cx), cx))
            .named("find-past");
        Some(
            column()
                .gap(px(8.))
                .child(turn)
                .child(find)
                .child(list)
                .children(plan),
        )
    }
}

fn muted(words: SharedString, cx: &App) -> Div {
    quiet(words, cx).text_size(px(13.)).line_height(px(21.))
}

/// The project is there, and a step after it is not done. It is opened behind this, where that can be mended.
fn after(missed: &groups::Failure, name: &str, window: &mut Window, cx: &mut App) {
    let missed = match missed {
        groups::Failure::Taken => cx.text("projects.team.duplicate"),
        groups::Failure::Refused(error) => cx.problem(error),
        groups::Failure::After(text) => cx.text_with(text, &[("name", name.to_owned().into())]),
    };
    let title = cx.text("projects.create");
    Ask::new(title, cx.text("projects.form.open"))
        .width(520.)
        .closes()
        .open(
            move |_, cx| {
                column()
                    .relative()
                    .gap(px(14.))
                    .says(cx.text("projects.form.setup"))
                    .child(div().text_color(cx.paint().error).child(missed.clone()))
                    .named("project-setup")
                    .into_any_element()
            },
            |_, _| true,
            window,
            cx,
        );
}

/// Says which step after a group is not done.
pub fn say(missed: &groups::Failure, name: &str, window: &mut Window, cx: &mut App) {
    match missed {
        groups::Failure::Taken => toast(cx.text("projects.team.duplicate"), window, cx),
        groups::Failure::Refused(error) => toast_problem(error, window, cx),
        groups::Failure::After(text) => {
            let words = cx.text_with(text, &[("name", name.to_owned().into())]);
            toast(words, window, cx);
        }
    }
}

/// A line to write in, with the name the tour finds it by.
pub fn written(
    line: &Entity<InputState>,
    name: &'static str,
    busy: bool,
    cx: &App,
) -> impl IntoElement {
    div()
        .relative()
        .child(input(line, cx).off(busy, cx))
        .named(name)
}

/// Fields of several lines, named for the tour.
pub fn long(
    lines: &Entity<TextareaState>,
    name: &'static str,
    busy: bool,
    cx: &App,
) -> impl IntoElement {
    div()
        .relative()
        .child(ows_ui::parts::area(lines, cx).off(busy, cx))
        .named(name)
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let day = self.day.read(cx).date().start().is_some();
        let time = day.then(|| {
            time_button(
                "deadline-time",
                Some(self.time),
                None,
                move |time, _, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.time = time.unwrap_or(this.time);
                        cx.notify();
                    });
                },
            )
        });
        let deadline = row()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(Day::new(&self.day).cleanable(true).disabled(self.busy))
                    .named("deadline"),
            )
            .children(time);
        let problem = if self.stale {
            Some(cx.text("projects.head.changed"))
        } else {
            self.error.clone()
        };
        let problem = problem.map(|problem| {
            div()
                .relative()
                .text_color(cx.paint().error)
                .says(problem)
                .named("project-problem")
        });
        let more = self.of.is_none().then(|| {
            let me = Workspace::of(cx).me.user.clone();
            let picture = me.picture.clone();
            let owner = crate::bits::whose("owner", (&me.id, &me.name), picture, 24., cx);
            let owner = row()
                .gap(px(12.))
                .says(cx.text("projects.team.owner"))
                .child(owner);
            let calendar = Workspace::of(cx).has("calendar");
            let calendar = calendar.then(|| muted(cx.text("projects.form.calendar"), cx));
            column()
                .gap(px(16.))
                .children(self.draw_past(cx))
                .child(owner)
                .child(
                    div()
                        .relative()
                        .child(self.people.clone())
                        .named("project-people"),
                )
                .children(calendar)
                .children(self.draw_group(cx))
        });
        let name = written(&self.title, "project-name", self.busy, cx);
        let summary = long(&self.summary, "project-summary", self.busy, cx);
        let objective = written(&self.objective, "project-objective", self.busy, cx);
        let criteria = long(&self.criteria, "project-criteria", self.busy, cx);
        let title = field(cx.text("projects.name"), name, cx);
        let lines = [
            field(cx.text("projects.summary"), summary, cx),
            field(cx.text("projects.plan.objective"), objective, cx),
            field(cx.text("projects.plan.criteria"), criteria, cx),
        ];
        let room = window.viewport_size().height - px(300.);
        let form = column()
            .max_h(room.max(px(280.)))
            .overflow_y_scrollbar()
            .pe(px(6.))
            .gap(px(16.))
            .child(title)
            .children(self.template.clone())
            .children(lines)
            .child(field(cx.text("projects.plan.deadline"), deadline, cx))
            .children(more)
            .children(problem);
        div().relative().child(form).named("project-form")
    }
}
