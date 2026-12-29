//! Talking about the project: a meeting that begins now.

use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*,
    px,
};
use gpui_component::{
    Disableable, WindowExt, button::ButtonVariants, input::InputState, scroll::ScrollableElement,
};
use ows_api::projects::project_get::Discussion;
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, Workspace,
    checkbox::Checkbox,
    open,
    parts::{Ask, Worded, column, field, pointed, quiet, row, small_button, toast_problem},
};
use serde_json::json;

use crate::{
    bits::whose,
    days,
    form::written,
    goal::{Goal, bound},
    sources::{self, Item, Kind, PROJECT, ROOM},
};

/// Whether this person may begin a meeting here.
pub fn may(cx: &App) -> bool {
    let workspace = Workspace::of(cx);
    workspace.has("meet")
        && workspace
            .me
            .workspace
            .as_ref()
            .is_some_and(|one| one.role != "guest")
}

/// Says in the plan that a task is talked about there. Making the room may itself have changed the project, so it is
/// read again first.
pub fn discuss(
    api: &Api,
    project: &str,
    task: &str,
    kind: &str,
    id: &str,
) -> Result<(), CallError> {
    let now = sources::record(api, project)?;
    let mut plan = now.plan.clone().unwrap_or_default();
    let mut all = plan.discussions.take().unwrap_or_default();
    if all
        .iter()
        .any(|one| one.task_id == task && one.r#type == kind && one.id == id)
    {
        return Ok(());
    }
    all.push(Discussion {
        task_id: task.into(),
        r#type: kind.into(),
        id: id.into(),
    });
    plan.discussions = Some(all);
    let input = json!({ "projectId": project, "expectedVersion": now.version, "plan": plan });
    api.call_value(&format!("{PROJECT}.update"), &input)
        .map(|_| ())
}

/// Who is asked to come, as ticks.
fn draw_people(
    people: &[(String, String)],
    chosen: &[String],
    busy: bool,
    cx: &mut Context<Now>,
) -> Option<impl IntoElement + use<>> {
    if people.is_empty() {
        return None;
    }
    let every = people.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
    let all = small_button("invite-all")
        .ghost()
        .worded(cx.text_with("projects.plan.inviteAll", &[("count", people.len().into())]))
        .disabled(busy || chosen.len() == people.len())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.chosen = every.clone();
            cx.notify();
        }))
        .named("invite-all");
    let lines = people.iter().enumerate().map(|(at, (id, name))| {
        let who = id.clone();
        let tick = Checkbox::new(SharedString::from(format!("invite {id}")))
            .accessibility_label(name.clone())
            .checked(chosen.contains(id))
            .disabled(busy)
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                let chosen = &mut this.chosen;
                chosen.retain(|one| *one != who);
                if *on {
                    chosen.push(who.clone());
                }
                cx.notify();
            }));
        row()
            .justify_between()
            .gap(px(8.))
            .py(px(4.))
            .pe(px(4.))
            .child(whose(("invited", at), (id, name), None, 24., cx))
            .child(pointed(tick, format!("invite {name}")))
    });
    let lines = lines.collect::<Vec<_>>();
    Some(
        column()
            .gap(px(6.))
            .child(
                row()
                    .justify_between()
                    .child(quiet(cx.text("projects.plan.invite"), cx))
                    .child(all),
            )
            .child(
                column()
                    .max_h(px(180.))
                    .overflow_y_scrollbar()
                    .children(lines),
            ),
    )
}

struct Now {
    goal: Entity<Goal>,
    task: Option<Item>,
    title: Entity<InputState>,
    people: Vec<(String, String)>,
    chosen: Vec<String>,
    /// The room that was made, when only linking it failed.
    made: Option<(String, String)>,
    trouble: Option<SharedString>,
    busy: bool,
}
/// Asks what a meeting that begins now is called and who is told of it.
pub fn begin(goal: &Entity<Goal>, task: Option<&Item>, window: &mut Window, cx: &mut App) {
    let Some(record) = goal.read(cx).ready() else {
        return;
    };
    let now = cx.new(|cx| {
        let title = task.map_or(&record.title, |task| &task.title);
        let title = title.chars().take(200).collect::<String>();
        let title = cx.new(|cx| InputState::new(window, cx).default_value(title));
        title.update(cx, |title, cx| title.focus(window, cx));
        Now {
            goal: goal.clone(),
            task: task.cloned(),
            title,
            people: days::others(&record, cx),
            chosen: vec![],
            made: None,
            trouble: None,
            busy: false,
        }
    });
    let (shown, asked, told) = (now.clone(), now.clone(), now.clone());
    Ask::new(
        cx.text("projects.plan.instant"),
        cx.text("projects.plan.startRoom"),
    )
    .width(480.)
    .icon("videocam")
    .says(move |cx| match told.read(cx).chosen.len() {
        0 => cx.text("projects.plan.startRoom"),
        count => cx.text_with("projects.plan.roomInvite", &[("count", count.into())]),
    })
    .ready(move |cx| {
        let asked = asked.read(cx);
        asked.made.is_some() || !asked.title.read(cx).value().trim().is_empty()
    })
    .open(
        move |_, _| shown.clone().into_any_element(),
        move |window, cx| {
            now.update(cx, |now, cx| now.start(window, cx));
            false
        },
        window,
        cx,
    );
}
impl Now {
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, code)) = &self.made {
            let to = Route::of(["meet", code.as_str()]);
            window.close_dialog(cx);
            return open(to, window, cx);
        }
        let title = self
            .title
            .read(cx)
            .value()
            .trim()
            .chars()
            .take(200)
            .collect::<String>();
        if self.busy || title.is_empty() {
            return;
        }
        self.busy = true;
        self.trouble = None;
        cx.notify();
        let input = json!({ "title": title, "invitees": self.chosen, "calendarEvent": false });
        let goal = self.goal.read(cx);
        let (project, workspace) = (goal.id.clone(), goal.workspace());
        let task = self.task.as_ref().map(|task| task.id.clone());
        let make = move |api: Api| {
            let made = api.call_value("meet.meeting.create", &input)?;
            let text = |name: &str| {
                made["meeting"][name]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            };
            let room = (text("id"), text("code"));
            let link = || -> Result<(), CallError> {
                let input = bound(&project, &workspace, Kind::Meeting.resource(), &room.0);
                api.call_value(&format!("{PROJECT}.bind"), &input)?;
                match &task {
                    Some(task) => discuss(&api, &project, task, ROOM, &room.0),
                    None => Ok(()),
                }
            };
            let linked = link();
            Ok::<_, CallError>((room, linked))
        };
        cx.work_in(window, make, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok((room, Ok(()))) => {
                    window.close_dialog(cx);
                    open(Route::of(["meet", room.1.as_str()]), window, cx);
                }
                Ok((room, Err(error))) => {
                    let words = cx.text("projects.plan.linkProblem");
                    this.trouble = Some(format!("{words} {}", cx.problem(&error)).into());
                    this.made = Some(room);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.goal.update(cx, |goal, cx| goal.read(cx));
            cx.notify();
        });
    }
}
impl Render for Now {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.busy || self.made.is_some();
        let people = draw_people(&self.people, &self.chosen, busy, cx);
        let error = cx.paint().error;
        let ready = self
            .made
            .is_some()
            .then(|| quiet(cx.text("projects.plan.roomReady"), cx));
        column()
            .gap(px(16.))
            .child(field(
                cx.text("projects.plan.subject"),
                written(&self.title, "room-title", busy, cx),
                cx,
            ))
            .children(people)
            .child(quiet(cx.text("projects.plan.roomHelp"), cx))
            .children(
                self.trouble
                    .clone()
                    .map(|words| div().text_color(error).says(words)),
            )
            .children(ready)
    }
}
