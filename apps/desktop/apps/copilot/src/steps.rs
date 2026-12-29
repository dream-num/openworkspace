//! What the person can prepare from something their agent told them. Each step is a form filled in from what the notice
//! says; it makes one private thing once the person confirms it, and shares, sends or publishes nothing. The page's are
//! `NextSteps.tsx` and `next-steps.ts` in `modules/copilot/client`.

use crate::{
    highlight::draft_in_chat,
    material,
    notices::{
        Noticed, Notices,
        followups::{self, Begun},
    },
    output::Output,
    panel::{dated, detail},
    proposed::question,
    scheduled::{HALF, cron, times, zone_here},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    WeakEntity, Window, div, px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_api::copilot::{
    AgentConversationGet, AgentConversationGetInput, ScheduleCreate, ScheduleCreateInput,
    agent_conversation_get::{MeetingRecap, Minutes, Notice, Project, Todo},
};
use ows_client::{
    Api, CallError,
    api::{Answer, Refused},
};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, When, Words, Workspace,
    cards::tell,
    form::{Choice, Form, Given, ask, ask_either, choices},
    open,
    parts::{
        Ask, Worded, button, column, icon_button, menu_item, row, small_button, toast_note, tonal,
    },
    pick::Someone,
};
use serde_json::{Value, json};

pub type Step = &'static str;

/// Each step with its icon, as the menu has them in groups.
const STEPS: [&[(Step, &str)]; 3] = [
    &[
        ("task", "checklist"),
        ("meeting", "calendar_month"),
        ("chat", "chat"),
        ("mail", "mail"),
        ("approval", "admin_panel_settings"),
    ],
    &[
        ("report", "description"),
        ("sheet", "table_chart"),
        ("slide", "co_present"),
        ("contract", "description"),
        ("update", "edit"),
        ("form", "assignment"),
    ],
    &[
        ("project", "create_new_folder"),
        ("flow", "flowchart"),
        ("site", "language"),
    ],
];
/// Those that are about the state of a project.
const OF_PROJECTS: [Step; 3] = ["sheet", "slide", "update"];
/// Risks that a report tells of first.
const PRESSING: [&str; 5] = ["deadline", "today", "milestone", "missed", "approaching"];

/// What a notice is about, as it was when the person began.
#[derive(Clone, PartialEq)]
enum Of {
    Project(Project),
    Minutes(Minutes),
    Recap(MeetingRecap),
    Todo(Todo),
}

/// The same as far as a step needs it.
#[derive(Clone)]
pub struct Source {
    notice: String,
    of: Of,
    topic: String,
    pub focus: String,
    facts: Vec<String>,
    /// What the report proposes to do next.
    follow: Vec<String>,
    routine: Option<String>,
    /// The steps the agent would take, in their order.
    pub plan: Vec<Step>,
    /// The notification it was begun from, where it is done in place: a mail can go at once then, once the person says so.
    pub begun: Option<Begun>,
}

/// The sign of a step.
pub fn icon(step: Step) -> &'static str {
    let mut steps = STEPS.iter().flat_map(|group| group.iter());
    let sign = steps.find(|(one, _)| *one == step);
    sign.map_or("checklist", |(_, icon)| icon)
}
fn step(name: &str) -> Option<Step> {
    let mut steps = STEPS.iter().flat_map(|group| group.iter());
    let step = steps.find(|(step, _)| *step == name);
    step.map(|(step, _)| *step)
}

impl Source {
    pub fn project(notice: &str, project: &Project, cx: &App) -> Self {
        let focus = project.items.first().map(|item| {
            let before = item.prerequisite.as_ref().or(item.open_task.as_ref());
            before.map_or(item.title.clone(), |task| task.title.clone())
        });
        let focus = focus.unwrap_or(project.title.clone());
        let facts = project.items.iter().map(|item| {
            let given = [
                ("title", (&item.title).into()),
                ("date", dated(&item.date, cx).into()),
            ];
            let id = format!("copilot.projectAlert.{}", item.kind);
            cx.text_with(&id, &given).to_string()
        });
        let mut follow = vec![];
        for item in &project.items {
            let mut say = |id: &str, other: &Option<Todo>, names: [&'static str; 2]| {
                if let Some(other) = other {
                    let given = [
                        (names[0], (&other.title).into()),
                        (names[1], (&item.title).into()),
                    ];
                    let words = cx.text_with(id, &given).to_string();
                    if !follow.contains(&words) {
                        follow.push(words);
                    }
                }
            };
            let before = &item.prerequisite;
            say("copilot.next.reportDependency", before, ["before", "after"]);
            let open = &item.open_task;
            say("copilot.next.reportGate", open, ["task", "milestone"]);
            let clash = &item.overlap_with;
            say("copilot.next.reportClash", clash, ["other", "task"]);
        }
        Self {
            notice: notice.to_owned(),
            topic: project.title.clone(),
            focus,
            facts: facts.collect(),
            follow,
            routine: project.routine.clone(),
            plan: plan(project),
            begun: None,
            of: Of::Project(project.clone()),
        }
    }
    pub fn minutes(notice: &Notice, minutes: &Minutes) -> Self {
        let some = |list: &Option<Vec<String>>| list.clone().unwrap_or_default();
        let (proposed, unassigned) = (some(&minutes.proposed), some(&minutes.unassigned));
        let (questions, apart) = (some(&minutes.questions), some(&minutes.disagreements));
        let todos = minutes.todos.iter().flatten();
        let todos: Vec<_> = todos.map(|todo| todo.title.clone()).collect();
        let asks = (!questions.is_empty()).then_some("form");
        let plan = if !proposed.is_empty() || !unassigned.is_empty() {
            std::iter::once("task").chain(asks).collect()
        } else if !apart.is_empty() {
            vec!["meeting"]
        } else {
            asks.into_iter().collect()
        };
        let of = [
            &proposed,
            &unassigned,
            &todos,
            &apart,
            &questions,
            &minutes.points,
        ];
        let focus = of.into_iter().find_map(|list| list.first().cloned());
        let facts = [
            some(&minutes.topics),
            minutes.points.clone(),
            apart,
            questions,
            proposed,
            unassigned,
            todos,
        ];
        Self {
            notice: notice.id.clone(),
            topic: notice.title.clone(),
            focus: focus.unwrap_or(notice.title.clone()),
            facts: facts.concat(),
            follow: vec![],
            routine: None,
            plan,
            of: Of::Minutes(minutes.clone()),
            begun: None,
        }
    }
    pub fn recap(notice: &Notice, recap: &MeetingRecap) -> Self {
        let questions = recap.open_questions.clone().unwrap_or_default();
        let actions = recap.actions.iter().map(|action| action.title.clone());
        let focus = actions.clone().chain(questions.clone()).next();
        let asks = (!questions.is_empty()).then_some("form");
        let plan = match recap.actions.iter().any(|action| action.todo.is_none()) {
            true => vec!["task"],
            false => asks.into_iter().collect(),
        };
        let topic = recap.title.clone().unwrap_or(notice.title.clone());
        Self {
            notice: notice.id.clone(),
            focus: focus.unwrap_or(notice.title.clone()),
            topic,
            facts: [recap.decisions.clone(), questions]
                .into_iter()
                .flatten()
                .chain(actions)
                .collect(),
            follow: vec![],
            routine: None,
            plan,
            of: Of::Recap(recap.clone()),
            begun: None,
        }
    }
    pub fn todo(notice: &Notice, todo: &Todo) -> Self {
        Self {
            notice: notice.id.clone(),
            topic: notice.title.clone(),
            focus: todo.title.clone(),
            facts: vec![todo.title.clone()],
            follow: vec![],
            routine: None,
            plan: vec![],
            of: Of::Todo(todo.clone()),
            begun: None,
        }
    }

    /// What the person did for it is kept under this name.
    fn about(&self) -> String {
        match &self.of {
            Of::Project(project) => format!("{} {}", self.notice, project.id),
            _ => self.notice.clone(),
        }
    }
    fn of_project(&self) -> Option<&Project> {
        match &self.of {
            Of::Project(project) => Some(project),
            _ => None,
        }
    }
    /// Whether the agent still says just that.
    fn holds(&self, notices: &[Notice]) -> bool {
        let Some(notice) = notices.iter().find(|notice| notice.id == self.notice) else {
            return false;
        };
        match &self.of {
            Of::Project(was) => {
                let mut all = notice.projects.iter().flatten();
                let now = all.find(|project| project.id == was.id);
                now.is_some_and(|now| {
                    (&now.title, &now.items, &now.routine, &now.steps)
                        == (&was.title, &was.items, &was.routine, &was.steps)
                        && now.delegated == was.delegated
                })
            }
            Of::Minutes(was) => notice.minutes.as_ref() == Some(was),
            Of::Recap(was) => notice.meeting_recap.as_ref() == Some(was),
            Of::Todo(was) => notice.todo.as_ref() == Some(was),
        }
    }

    fn title(&self, step: &str, cx: &App) -> SharedString {
        let focus = ("focus", (&self.focus).into());
        let topic = ("topic", (&self.topic).into());
        match step {
            "task" if matches!(self.of, Of::Project(_) | Of::Todo(_)) => {
                cx.text_with("copilot.next.follow", &[focus])
            }
            "task" => (&self.focus).into(),
            "meeting" => cx.text_with("copilot.next.meetingTitle", &[topic, focus]),
            "flow" => {
                let focus = self.routine.as_ref().unwrap_or(&self.focus);
                cx.text_with("copilot.next.flowTitle", &[("focus", focus.into())])
            }
            "report" => cx.text_with("copilot.next.progress", &[topic]),
            "mail" => cx.text_with("copilot.next.mailTitle", &[topic, focus]),
            step => {
                let action = cx.text(&format!("copilot.next.{step}")).to_string();
                cx.text_with("copilot.next.title", &[topic, ("action", action.into())])
            }
        }
    }
    fn draft(&self, step: &str, cx: &App) -> String {
        let focus = match (step, &self.routine) {
            ("flow", Some(routine)) => routine,
            _ => &self.focus,
        };
        let given = [("focus", focus.into()), ("topic", (&self.topic).into())];
        let written = |id| cx.text_with(id, &given).to_string();
        match step {
            "mail" | "chat" => written("copilot.next.message"),
            "flow" => written("copilot.next.instruction"),
            "contract" => written("copilot.next.outline"),
            "form" => written("copilot.next.questions"),
            "report" => {
                let mut lines = vec![cx.text("copilot.next.reportStatus").to_string()];
                lines.extend(self.facts.iter().cloned());
                lines.extend([
                    String::new(),
                    cx.text("copilot.next.reportFollow").to_string(),
                ]);
                match self.follow.is_empty() {
                    true => lines.push(written("copilot.next.reportFirst")),
                    false => lines.extend(self.follow.iter().cloned()),
                }
                lines.join("\n")
            }
            _ => self.facts.join("\n"),
        }
    }
}

/// What the agent proposes for a project, unless it said so itself. That it proposes nothing is said too.
pub fn plan(project: &Project) -> Vec<Step> {
    if let Some(steps) = &project.steps {
        return steps.iter().filter_map(|name| step(name)).collect();
    }
    let mut items = project.items.iter();
    let first = if project.routine.is_some() {
        Some("flow")
    } else if project.delegated == Some(true) {
        Some("chat")
    } else if project.follow_up == Some(true)
        || items.any(|item| item.prerequisite.is_some() || PRESSING.contains(&item.kind.as_str()))
    {
        Some("report")
    } else {
        None
    };
    first.into_iter().collect()
}

/// The step that comes first as a button with what comes after it, and all of them in a menu. `review`: the project a
/// question can be asked about.
pub fn steps(
    notices: &Notices,
    source: Source,
    later: bool,
    review: Option<Project>,
    cx: &mut Context<Notices>,
) -> AnyElement {
    let paint = cx.paint();
    let topic = source.topic.clone();
    let taken = notices.taken.get(&source.about());
    let taken = |step: Step| taken.and_then(|taken| taken.iter().find(|(one, _)| *one == step));
    let draft = |step: Step, words: &str| {
        let action = cx.text(&format!("copilot.next.draft.{step}")).to_string();
        cx.text_with(words, &[("action", action.into())])
    };
    let mut left = source.plan.iter().filter(|step| taken(step).is_none());
    let first = left.next().copied();
    let after = first.and_then(|first| {
        let at = source.plan.iter().position(|step| *step == first)?;
        source.plan.get(at + 1).copied()
    });
    let after = after.map(|step| detail(draft(step, "copilot.next.after"), cx).flex_1());
    let done = source.plan.last().filter(|_| first.is_none());
    let done = done.and_then(|step| taken(step)).map(|(step, made)| {
        let (made, title) = (made.clone(), topic.clone());
        small_button("done-step")
            .ghost()
            .worded(draft(step, "copilot.next.done"))
            .text_color(paint.primary)
            .on_click(move |_, window, cx| result(&title, &made, window, cx))
            .named(format!("done {step} {topic}"))
    });
    let button = first.map(|step| {
        let source = source.clone();
        let words = draft(step, "copilot.next.review");
        let button = small_button("next-step").worded(words);
        let button = match later {
            true => button.ghost().text_color(paint.primary),
            false => tonal(button, cx),
        };
        button
            .on_click(cx.listener(move |_, _, window, cx| {
                begin(step, true, None, &source, window, cx);
            }))
            .named(format!("next {step} {topic}"))
    });
    let words = cx.text("copilot.next.more");
    let more = icon_button(format!("more-steps {topic}"), "more_horiz", words).size(px(36.));
    let view = cx.entity();
    let of_project = source.of_project().is_some();
    let more = more.dropdown_menu(move |mut menu, _, cx| {
        for (at, group) in STEPS.iter().enumerate() {
            if at > 0 {
                menu = menu.item(PopupMenuItem::separator());
            }
            let offered = |(step, _): &&(Step, &str)| of_project || !OF_PROJECTS.contains(step);
            for (step, icon) in group.iter().filter(offered) {
                let (step, source, view) = (*step, source.clone(), view.clone());
                let words = cx.text(&format!("copilot.next.{step}"));
                let entry = menu_item(format!("step {step}"), icon, words);
                menu = menu.item(entry.on_click(move |_, window, cx| {
                    view.update(cx, |_, cx| begin(step, false, None, &source, window, cx));
                }));
            }
        }
        match review.clone() {
            Some(project) => {
                let view = view.clone();
                let words = cx.text("copilot.projectAlert.review");
                let entry = menu_item("step review", "checklist", words);
                menu.item(entry.on_click(move |_, _, cx| {
                    view.update(cx, |_, cx| question(vec![project.clone()], cx));
                }))
            }
            None => menu,
        }
    });
    let more = div().relative().child(more);
    row()
        .flex_wrap()
        .gap_x(px(12.))
        .gap_y(px(6.))
        .children(button)
        .children(after)
        .children(done)
        .child(div().ms_auto().child(more.named(format!("steps {topic}"))))
        .into_any_element()
}

/// A file with its name and what was written into it.
pub type Written = (String, String, String);

/// What a step made: where it stands, and the file it is.
#[derive(Clone)]
pub struct Made {
    to: Route,
    /// The next step tells of it.
    pub file: Option<Written>,
    /// Words for a conversation, which wait there for the person to send them.
    draft: Option<(String, String)>,
    /// A change to a file that waits for the person's decision, by its id.
    pub pending: Option<String>,
    /// A mail that goes in a moment, unless it is taken back.
    pub sent: Option<Sent>,
}
#[derive(Clone)]
pub struct Sent {
    pub mailbox: String,
    pub send: String,
    /// For how long it can be taken back, in milliseconds.
    pub remaining: u64,
}
impl Made {
    fn at(to: Route) -> Self {
        Self {
            to,
            file: None,
            draft: None,
            pending: None,
            sent: None,
        }
    }
}

/// Shows what came of a step.
fn result(title: &str, made: &Made, window: &mut Window, cx: &mut App) {
    let title = title.to_owned();
    if let Some((file, ..)) = &made.file {
        let file: Entity<Output> = cx.new(|cx| Output::new(file.clone(), None, false, cx));
        let body = move |_: &mut Window, _: &mut App| file.clone().into_any_element();
        return tell(title, 528., body, window, cx);
    }
    let to = made.to.clone();
    let body = move |_: &mut Window, cx: &mut App| {
        let to = to.clone();
        let words = cx.text("copilot.next.open");
        let button = tonal(button("open-result").label(words), cx);
        let button = button.on_click(move |_, window, cx| {
            window.close_dialog(cx);
            open(to.clone(), window, cx);
        });
        row().child(button.named("open-result")).into_any_element()
    };
    tell(title, 528., body, window, cx);
}

/// What a step needs to know before it can be filled in.
#[derive(Clone, Default)]
struct Known {
    /// The addresses the person sends from whose mailbox keeps drafts.
    boxes: Vec<String>,
    /// The project as it is now.
    project: Value,
    /// What a mail is known by, so that a second try sends no second one.
    send: String,
}

pub fn begin(
    step: Step,
    guided: bool,
    prior: Option<Written>,
    source: &Source,
    window: &mut Window,
    cx: &mut Context<Notices>,
) {
    if step == "approval" {
        // The approval's own form asks for what its template needs.
        return open(Route::of(["approvals", "new"]), window, cx);
    }
    let project = source.of_project().map(|project| project.id.clone());
    let zone = zone_here(cx);
    let source = source.clone();
    cx.work_in(
        window,
        move |api| -> Answer<Known> {
            let mut known = Known {
                send: ows_client::new_id(),
                ..Default::default()
            };
            if let Some(project) = project {
                let input = json!({ "projectId": project, "scheduleZone": zone });
                known.project = api.call_value("projects.project.get", &input)?;
            }
            if step == "mail" {
                known.boxes = drafting(&api.call_value("mail.mailbox.list", &json!({}))?);
            }
            Ok(known)
        },
        move |_, answer, window, cx| match answer {
            Ok(known) if step == "mail" && known.boxes.is_empty() => {
                toast_note(cx.text("copilot.next.needsMailbox"), window, cx);
            }
            Ok(known) if step == "update" && files(&known.project).is_empty() => {
                let action = cx.text("copilot.next.update").to_string();
                let given = [("action", action.into())];
                let words = cx.text_with("copilot.next.unavailable", &given);
                toast_note(words, window, cx);
            }
            Ok(known) => prepare(step, guided, prior, source, known, window, cx),
            Err(_) => toast_note(cx.text("copilot.next.loadFailed"), window, cx),
        },
    );
}

fn drafting(answer: &Value) -> Vec<String> {
    let boxes = answer["mailboxes"].as_array().into_iter().flatten();
    let boxes = boxes.filter(|one| {
        let mut able = one["abilities"].as_array().into_iter().flatten();
        let drafts = |able: &Value| able["ability"] == "drafts" && able["available"] == true;
        one["rights"]["sendAs"] == true && able.any(drafts)
    });
    let boxes = boxes.filter_map(|one| one["address"].as_str());
    boxes.map(str::to_owned).collect()
}
/// The documents that belong to a project, each once: its id and its name.
fn files(project: &Value) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = vec![];
    for one in project["bindings"].as_array().into_iter().flatten() {
        let (resource, pinned) = (&one["resource"], &one["pinnedNativeRevision"]);
        let Some(id) = resource["id"].as_str() else {
            continue;
        };
        let of_here = resource["workspace"] == project["workspaceId"];
        if resource["type"] != "drive.file" || !of_here || pinned.is_null() {
            continue;
        }
        let name = one["title"].as_str().unwrap_or(id).to_owned();
        files.retain(|(known, _)| known != id);
        files.push((id.to_owned(), name));
    }
    files
}
/// Who is known to do the task a project waits for. To be a member of it is no reason to be written to.
fn owner(source: &Source, project: &Value, me: &str) -> Option<Someone> {
    let first = source.of_project()?.items.first()?;
    let before = first.prerequisite.as_ref().or(first.open_task.as_ref());
    let task = before.map(|task| &task.id).or(first.task_id.as_ref())?;
    let mut bindings = project["bindings"].as_array()?.iter();
    let binding = bindings.find(|one| {
        let resource = &one["resource"];
        resource["type"] == "todos.item"
            && resource["workspace"] == project["workspaceId"]
            && resource["id"] == task.as_str()
    })?;
    let task = &binding["taskSchedule"];
    let owner = &task["assignee"];
    let id = owner["id"].as_str().filter(|id| *id != me)?;
    if task["state"] != "open" {
        return None;
    }
    let mut members = project["participants"].as_array().into_iter().flatten();
    let member = members.find(|member| member["userId"] == id);
    if member.is_none() && project["ownerId"] != id {
        return None;
    }
    let member = member.unwrap_or(&Value::Null);
    let text = |value: &Value| {
        let text = value.as_str().filter(|text| !text.is_empty());
        text.map(str::to_owned)
    };
    let name = text(&member["name"]).or_else(|| text(&owner["name"]));
    Some(Someone {
        kind: "person".into(),
        id: id.to_owned(),
        name: name.unwrap_or_else(|| id.to_owned()),
        email: text(&member["email"]),
        ..Default::default()
    })
}

fn refused(message: &str) -> CallError {
    CallError::Refused(Box::new(Refused {
        code: "invalid_state".into(),
        message: message.to_owned(),
        ..Default::default()
    }))
}

fn prepare(
    step: Step,
    guided: bool,
    prior: Option<Written>,
    mut source: Source,
    known: Known,
    window: &mut Window,
    cx: &mut Context<Notices>,
) {
    let me = Workspace::of(cx).me.user.id.clone();
    let someone = owner(&source, &known.project, &me);
    if let Some(someone) = &someone {
        let given = [
            ("name", (&someone.name).into()),
            ("focus", (&source.focus).into()),
        ];
        let first = cx.text_with("copilot.next.reportOwner", &given).to_string();
        source.follow.insert(0, first);
    }
    let (mut title, mut text) = (source.title(step, cx), source.draft(step, cx));
    if let Some((_, name, written)) = prior.as_ref().filter(|_| matches!(step, "chat" | "mail")) {
        if step == "mail" {
            title = name.into();
        }
        let given = [
            ("topic", (&source.topic).into()),
            ("content", written.into()),
        ];
        text = cx.text_with("copilot.next.handoff", &given).to_string();
    }
    let view = cx.entity().downgrade();
    let made = {
        let source = source.clone();
        move |made: Made, window: &mut Window, cx: &mut App| {
            taken(step, guided, &source, made, &view, window, cx);
        }
    };
    let project = source.of_project().cloned();
    if let Some(project) = project
        .as_ref()
        .filter(|_| matches!(step, "sheet" | "slide"))
    {
        let Some((draft, file)) = material::of_project(project, step, cx) else {
            return;
        };
        let (about, facts) = (source.about(), source.facts.join("\n"));
        return keep(step, draft, file, about, facts, made, window, cx);
    }

    let zone = zone_here(cx);
    let sends = step == "mail" && source.begun.is_some();
    let count = source.plan.len();
    let place = source.plan.iter().position(|one| *one == step);
    let form = Form::new(window, cx, |form| {
        if let Some(at) = place.filter(|_| guided && count > 1) {
            let given = [("index", (at + 1).into()), ("count", count.into())];
            let words = form.app().text_with("copilot.next.progressStep", &given);
            form.note_of(words);
        }
        form.note_of(&source.focus);
        if let Some((_, name, _)) = &prior {
            let given = [("name", name.into())];
            let words = form.app().text_with("copilot.next.basedOn", &given);
            form.note_of(words);
        }
        if step == "update" {
            let files = files(&known.project);
            let first = files.first().filter(|_| files.len() == 1);
            let first = first.map(|(id, _)| id.clone()).unwrap_or_default();
            let files = files.into_iter().map(Choice::from);
            form.pick("file", "copilot.next.file", &first, files.collect())
                .needed();
        }
        if !matches!(step, "chat" | "update") {
            form.line("title", "copilot.next.subject", &title).needed();
        }
        if let Some(someone) = someone.as_ref().filter(|_| matches!(step, "chat" | "mail")) {
            let given = [("name", (&someone.name).into())];
            let words = form.app().text_with("copilot.next.owner", &given);
            form.note_of(words);
        }
        let known_one: Vec<_> = someone.iter().cloned().collect();
        if matches!(step, "chat" | "meeting") {
            let (me, those) = (me.clone(), known_one.clone());
            form.people("people", "copilot.next.people", |people| {
                let people = people.finds(&["person"], &["directory"]);
                people.without([me]).having(those)
            });
            if step == "chat" {
                form.needed();
            }
        }
        if step == "mail" {
            let first = known.boxes[0].clone();
            let boxes = known.boxes.iter();
            let boxes = boxes.map(|one| Choice::from((one.clone(), one.clone())));
            form.open("mailbox", "copilot.next.from", &first, boxes.collect());
            let those = known_one.into_iter().filter(|one| one.email.is_some());
            form.people("to", "copilot.next.to", |people| {
                people.addresses().one().having(those.collect())
            })
            .needed();
        }
        if step == "meeting" {
            let tomorrow = form.app().clock().now().date().tomorrow();
            let day = tomorrow.map_or(String::new(), |day| day.to_string());
            let times = times("09:00", HALF, form.app());
            form.day("day", "copilot.next.day", Some(&day)).needed();
            form.open("time", "copilot.scheduled.time", "09:00", times);
            let lengths = [15_usize, 30, 45, 60, 90].map(|length| {
                let count = [("count", length.into())];
                let words = form.app().text_with("copilot.highlight.minutes", &count);
                Choice::from((length.to_string(), words))
            });
            form.open("length", "copilot.next.length", "30", lengths.into());
        }
        if step == "flow" {
            let app = form.app();
            let times = times("09:00", HALF, app);
            let presets = ["weekdays", "daily", "custom"];
            let presets = choices("copilot.scheduled.preset.", presets, app);
            let zone = [("zone", (&zone).into())];
            let (time, custom) = (
                app.text_with("copilot.next.time", &zone),
                app.text_with("copilot.next.cron", &zone),
            );
            let recurrence = "copilot.scheduled.recurrence";
            form.open("recurrence", recurrence, "weekdays", presets);
            form.open("time", "copilot.scheduled.time", "09:00", times)
                .called(time)
                .when("recurrence", &["weekdays", "daily"]);
            form.line("cron", "copilot.scheduled.time", "")
                .called(custom)
                .when("recurrence", &["custom"])
                .needed();
        }
        if step != "meeting" {
            form.lines("text", "copilot.next.preview", &text).needed();
        }
        match sends {
            true => form.note("copilot.reminder.mailHint"),
            false => form.note(&format!("copilot.next.hint.{step}")),
        };
    });
    let action = match step {
        "meeting" => cx.text("copilot.next.arrange"),
        step => cx.text(&format!("copilot.next.confirm.{step}")),
    };
    let mut words = Ask::new(cx.text(&format!("copilot.next.{step}")), action).width(528.);
    let scope = project.as_ref().map(|project| {
        let given = [("id", (&project.id).into())];
        cx.text_with("copilot.next.scope", &given).to_string()
    });
    let changed = cx.text("copilot.material.changed").to_string();
    let no_branch = cx.text("copilot.next.noBranch").to_string();
    let work = move |api: &Api, given: &Given| {
        still(api, &source, &known.project, &changed)?;
        let made = make(api, step, given, &source, &known, scope.as_deref(), &zone);
        match made {
            Err(CallError::Refused(_)) if step == "update" => Err(refused(&no_branch)),
            made => made,
        }
    };
    if sends {
        let draft = std::mem::replace(&mut words.action, cx.text("copilot.reminder.send"));
        return ask_either(words.careful(), draft, form, work, made, window, cx);
    }
    ask(words, form, work, made, window, cx);
}

/// Refuses what was prepared from something that is no longer so.
fn still(api: &Api, source: &Source, project: &Value, changed: &str) -> Answer<()> {
    let now = api.call::<AgentConversationGet>(&AgentConversationGetInput::default())?;
    let mut holds = source.holds(&now.notices);
    if let Some(id) = project["id"].as_str().filter(|_| holds) {
        let now = api.call_value("projects.project.get", &json!({ "projectId": id }))?;
        holds = now["state"] == "active" && now["version"] == project["version"];
    }
    match holds {
        true => Ok(()),
        false => Err(refused(changed)),
    }
}

/// What was made is remembered, and the next step the agent proposed begins with it.
fn taken(
    step: Step,
    guided: bool,
    source: &Source,
    made: Made,
    view: &WeakEntity<Notices>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some((room, words)) = &made.draft
        && !draft_in_chat(room, None, words, None, cx)
    {
        return toast_note(cx.text("copilot.next.chatFailed"), window, cx);
    }
    if let Some(begun) = &source.begun {
        return followups::made(step, source, begun, made, window, cx);
    }
    let next = view.update(cx, |this, cx| {
        let all = this.taken.entry(source.about()).or_default();
        all.retain(|(one, _)| *one != step);
        all.push((step, made.clone()));
        cx.emit(Noticed::Answered);
        cx.notify();
        let at = source.plan.iter().position(|one| *one == step);
        let next = at.and_then(|at| source.plan.get(at + 1).copied());
        next.filter(|next| guided && !all.iter().any(|(one, _)| one == next))
    });
    match next {
        Ok(Some(next)) => {
            let _ = view.update(cx, |_, cx| {
                begin(next, true, made.file, source, window, cx);
            });
        }
        Ok(None) => result(&source.topic, &made, window, cx),
        Err(_) => {}
    }
}

/// A table or slides of one project, seen whole before they are kept.
#[allow(clippy::too_many_arguments)]
fn keep(
    step: Step,
    draft: material::Draft,
    file: Value,
    about: String,
    facts: String,
    then: impl Fn(Made, &mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<Notices>,
) {
    let shown = material::shown(draft, cx);
    let hint = cx.text(&format!("copilot.next.hint.{step}"));
    let words = Ask::new(
        cx.text(&format!("copilot.next.{step}")),
        cx.text(&format!("copilot.next.confirm.{step}")),
    );
    let most = ows_ui::frame::inner(window).size.height - px(220.);
    let view = cx.entity();
    words.width(1000.).open(
        move |_, cx| {
            use gpui_component::scroll::ScrollableElement;
            let shown = column()
                .gap(px(12.))
                .child(shown.clone())
                .child(detail(hint.clone(), cx));
            div()
                .max_h(most)
                .overflow_y_scrollbar()
                .child(shown)
                .into_any_element()
        },
        move |window, cx| {
            let (file, then, facts) = (file.clone(), then.clone(), facts.clone());
            view.update(cx, |this, cx| {
                this.act(
                    &about,
                    window,
                    cx,
                    move |api| {
                        let made = api.call_value("office.document.create", &file)?;
                        let id = made["id"].as_str().unwrap_or_default().to_owned();
                        let name = file["name"].as_str().unwrap_or_default().to_owned();
                        Ok((id, name))
                    },
                    move |_, (id, name), window, cx| {
                        let made = Made {
                            file: Some((id.clone(), name, facts)),
                            ..Made::at(Route::of(["file", &id]))
                        };
                        // The notices are being changed here: what follows changes them again.
                        window.defer(cx, move |window, cx| then(made, window, cx));
                    },
                );
            });
            true
        },
        window,
        cx,
    );
}

/// Makes what a step prepares.
fn make(
    api: &Api,
    step: &str,
    given: &Given,
    source: &Source,
    known: &Known,
    scope: Option<&str>,
    zone: &str,
) -> Answer<Made> {
    let (title, text) = (given.text("title"), given.text("text"));
    let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty());
    let made = |id: &str, input: Value| -> Answer<String> {
        let made = api.call_value(id, &input)?;
        Ok(made["id"].as_str().unwrap_or_default().to_owned())
    };
    let people = || -> Vec<String> {
        let people = given.people("people").into_iter();
        people.map(|one| one.id).collect()
    };
    Ok(match step {
        "task" => {
            let input = json!({ "title": title, "notes": text });
            let id = made("todos.item.create", input)?;
            Made::at(Route::of(["calendar", "tasks", "item", &id]))
        }
        "meeting" => {
            let start = format!("{}T{}", given.text("day"), given.text("time"));
            let from = start.parse::<jiff::civil::DateTime>().unwrap_or_default();
            let length = given.text("length").parse::<i64>().unwrap_or(30);
            let end = from.saturating_add(jiff::Span::new().minutes(length));
            let written = |at: jiff::civil::DateTime| at.strftime("%Y-%m-%dT%H:%M").to_string();
            let time = json!({
                "kind": "zoned", "start": written(from), "end": written(end), "timeZone": zone,
            });
            let input = json!({ "title": title, "attendees": people(), "time": time });
            made("calendar.event.create", input)?;
            Made::at(Route::of(["calendar"]))
        }
        "chat" => {
            let people = people();
            let kind = if people.len() == 1 { "direct" } else { "group" };
            let input = json!({ "kind": kind, "people": people });
            let room = made("chat.conversation.create", input)?;
            Made {
                draft: Some((room.clone(), text)),
                ..Made::at(Route::of(["chat", "c", &room]))
            }
        }
        "update" => {
            let file = given.some("file").unwrap_or_default();
            let found: Value = api.get(&format!("/workspace-api/files/{file}"))?;
            let format = match found["kind"].as_str() {
                Some("smartdoc" | "doc") => "doc",
                Some("sheet") => "sheet",
                Some("slide") => "slide",
                _ => return Err(refused("")),
            };
            let input = json!({
                "notice": source.notice, "projectId": known.project["id"],
                "expectedVersion": known.project["version"], "file": file, "format": format,
                "text": text,
            });
            let staged = api.call_value("copilot.agent.project.stage", &input)?;
            Made {
                pending: staged["pendingChangeId"].as_str().map(str::to_owned),
                ..Made::at(Route::of(["copilot", "approvals"]))
            }
        }
        "report" | "contract" => {
            let kind = if step == "report" { "smartdoc" } else { "doc" };
            let input = json!({ "kind": kind, "name": title, "text": text });
            let id = made("office.document.create", input)?;
            let to = Route::of(["file", &id]);
            Made {
                file: Some((id, title, text)),
                ..Made::at(to)
            }
        }
        "form" => {
            let questions = lines().enumerate().map(|(order, title)| {
                json!({
                    "id": format!("q{}", order + 1), "title": title, "order": order,
                    "type": "short_answer", "sectionId": "sec-1", "required": false,
                })
            });
            let questions: Vec<_> = questions.collect();
            let input = json!({ "title": title, "questions": questions });
            Made::at(Route::of(["forms", &made("forms.form.create", input)?]))
        }
        "project" => {
            let input = json!({ "title": title, "summary": text });
            let id = made("projects.project.create", input)?;
            Made::at(Route::of(["projects", "p", &id]))
        }
        "site" => {
            let page = cards(&title, lines());
            let files = json!([{ "path": "index.html", "content": page }]);
            let input = json!({ "name": title, "files": files });
            Made::at(Route::of(["sites", &made("sites.project.create", input)?]))
        }
        "mail" => {
            let mailbox = given.text("mailbox");
            let to = given.people("to").into_iter().next();
            let to = to.map(|one| one.email.unwrap_or(one.id));
            let mut input = json!({
                "mailbox": mailbox, "to": [to.unwrap_or_default()], "cc": [], "bcc": [],
                "subject": title, "text": text, "attachments": [],
            });
            // It goes on the person's own press of that button alone, and waits a moment for them to take it back.
            if source.begun.is_some() && !given.is_other() {
                (input["send"], input["undo"]) = (known.send.as_str().into(), true.into());
                let held = api.call_value("mail.message.send", &input)?;
                let sent = Sent {
                    mailbox: mailbox.clone(),
                    send: held["send"].as_str().unwrap_or(&known.send).to_owned(),
                    remaining: held["remainingMs"].as_u64().unwrap_or_default(),
                };
                return Ok(Made {
                    sent: Some(sent),
                    ..Made::at(Route::of(["mail", &mailbox]))
                });
            }
            input["keep"] = json!([]);
            api.call_value("mail.draft.save", &input)?;
            Made::at(Route::of(["mail", &mailbox, "drafts"]))
        }
        // A flow stays off until the person has looked at it and turns it on. One that is there already is not made
        // again.
        _ => {
            let prompt = scope.into_iter().chain([text.as_str()]);
            let prompt = prompt.collect::<Vec<_>>().join("\n");
            let cron = cron(given);
            let there = api.call_value("copilot.schedule.list", &json!({}))?;
            let mut there = there["actions"].as_array().into_iter().flatten();
            let same = there.find(|one| {
                one["name"] == title.as_str()
                    && one["cron"] == cron.as_str()
                    && one["timeZone"] == zone
                    && one["prompt"] == prompt.as_str()
            });
            let id = match same.and_then(|one| one["id"].as_str()) {
                Some(id) => id.to_owned(),
                None => {
                    let tools = scope.iter().map(|_| "projects.project.get".to_owned());
                    let action = api.call::<ScheduleCreate>(&ScheduleCreateInput {
                        name: title,
                        tools: Some(tools.collect()),
                        prompt,
                        cron,
                        time_zone: Some(zone.to_owned()),
                        enabled: Some(false),
                        ..Default::default()
                    })?;
                    action.id
                }
            };
            Made::at(Route::of(["flows", "f", &id]))
        }
    })
}

/// A page with one card a line. The words stand in it as they are, never as markup.
fn cards<'a>(title: &str, lines: impl Iterator<Item = &'a str>) -> String {
    let plain = |text: &str| {
        let text = text.replace('&', "&amp;");
        text.replace('<', "&lt;").replace('>', "&gt;")
    };
    let title = plain(title);
    let cards = lines.map(|line| format!("<article><p>{}</p></article>", plain(line)));
    let cards: String = cards.collect();
    format!(
        "<!doctype html><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>\
         body{{font:1rem/1.6 system-ui;max-width:64rem;margin:3rem auto;padding:0 1rem;\
         overflow-wrap:anywhere}}main{{display:grid;gap:1rem;\
         grid-template-columns:repeat(auto-fit,minmax(min(16rem,100%),1fr))}}\
         article{{border:1px solid currentColor;border-radius:1rem;padding:1rem}}</style>\
         <h1>{title}</h1><main>{cards}</main>"
    )
}

#[cfg(test)]
mod tests {
    use super::cards;

    #[test]
    fn words_never_become_markup() {
        let page = cards("A & B", ["<script>alert(1)</script>"].into_iter());
        assert!(page.contains("<h1>A &amp; B</h1>"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!page.contains("<script>"));
    }
}
