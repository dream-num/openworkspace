//! What the agent told the person of its own accord: each notice with what it is about and what can be done at once. The
//! page's is `NoticeCard.tsx` in `modules/copilot/client`.

pub mod followups;

use crate::{
    drawn::WIDTH,
    followup::Reply,
    highlight::Highlight,
    output::Output,
    panel::{dated, detail, fold, point},
    proposed::ordered,
    rating::Rating,
    reviewed::delivered,
    steps::{Made, Source, Step, steps},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable,
    button::{Button, ButtonVariants},
};
use ows_api::{
    copilot::{
        AgentConversationGetOutput, MeetingprepExpand, MeetingprepExpandInput,
        agent_conversation_get::{
            Create, Item, MeetingRecap, Minutes, Notice, Preparation, Project,
        },
    },
    office::{MinutesCreate, MinutesCreateInput},
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Route, Sides, Words,
    board::press,
    open,
    parts::{button, column, glyph, row, symbol, tonal},
    workspace::open_link,
};
use std::collections::{HashMap, HashSet};

pub struct Notices {
    pub all: Vec<Notice>,
    /// The delivery a notification led to, while the person looks at that alone.
    pub asked: Option<String>,
    /// What is being done, named as its button is.
    pub doing: Option<String>,
    /// Why something was not done, by what it was about.
    pub wrong: HashMap<String, SharedString>,
    /// What the person unfolded.
    pub unfolded: HashSet<String>,
    /// What the steps made that the person took, by what they took them for.
    pub taken: HashMap<String, Vec<(Step, Made)>>,
    /// Files that were made here, by what they were made of.
    pub made: HashMap<String, String>,
    /// Drafts the person did away with.
    pub discarded: HashSet<String>,
    /// What is being made, each with an id of its own.
    tries: HashMap<String, String>,
    files: HashMap<String, Entity<Output>>,
    highlights: HashMap<String, Entity<Highlight>>,
    replies: HashMap<String, Entity<Reply>>,
    /// What the person thinks of each notice, by its id.
    rated: HashMap<String, Entity<Rating>>,
    /// When the last question of the conversation was asked that has an answer.
    pub answered: f64,
}

pub enum Noticed {
    /// A notice was answered: the conversation is read again.
    Answered,
    /// The person wants to ask about projects: a question for them to look over, with the projects it is about.
    Ask(Vec<Project>, SharedString),
}
impl gpui::EventEmitter<Noticed> for Notices {}

pub fn task(id: &str) -> Route {
    Route::of(["calendar", "tasks", "item", id])
}

/// A word that opens a place.
pub fn link(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    to: Route,
    cx: &App,
) -> AnyElement {
    let words = words.into();
    div()
        .id(id.into())
        .relative()
        .self_to_start()
        .max_w_full()
        .role(gpui::Role::Link)
        .aria_label(words.clone())
        .tab_index(0)
        .cursor_pointer()
        .text_color(cx.paint().primary)
        .hover(|link| link.underline())
        .says(words.clone())
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .named(format!("open {words}"))
        .into_any_element()
}

/// The lines of a list, each behind its point.
fn pointed(points: Vec<AnyElement>, cx: &App) -> gpui::Div {
    let points = points.into_iter().map(|line| {
        row()
            .items_start()
            .child(point(cx))
            .child(div().flex_1().min_w_0().child(line))
    });
    column().gap(px(6.)).children(points)
}
fn over(title: &str, cx: &App) -> AnyElement {
    div()
        .pt(px(6.))
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .says(cx.text(title))
        .into_any_element()
}
/// `apart`: how far the list stands from its title.
fn said(title: &str, points: &[String], apart: f32, cx: &App) -> Option<AnyElement> {
    if points.is_empty() {
        return None;
    }
    let points = points.iter();
    let points = points.map(|point| div().child(SharedString::from(point)).into_any_element());
    let part = column()
        .gap(px(apart))
        .child(over(title, cx))
        .child(pointed(points.collect(), cx));
    Some(part.into_any_element())
}

/// The head of a notice: what it is about, behind its sign.
pub fn head(icon: &str, title: impl IntoElement, cx: &App) -> gpui::Div {
    let paint = cx.paint();
    let sign = row()
        .flex_none()
        .size(px(34.))
        .justify_center()
        .rounded(px(12.))
        .bg(paint.surface_container_low)
        .child(symbol(icon).size(px(20.)).text_color(paint.primary));
    row()
        .gap(px(10.))
        .text_size(px(16.))
        .line_height(px(24.))
        .font_weight(MEDIUM)
        .child(sign)
        .child(div().flex_1().min_w_0().child(title))
}

impl Notices {
    pub fn new() -> Self {
        Self {
            all: vec![],
            asked: None,
            doing: None,
            wrong: HashMap::new(),
            unfolded: HashSet::new(),
            taken: HashMap::new(),
            made: HashMap::new(),
            discarded: HashSet::new(),
            tries: HashMap::new(),
            files: HashMap::new(),
            highlights: HashMap::new(),
            replies: HashMap::new(),
            rated: HashMap::new(),
            answered: 0.,
        }
    }

    /// What the person thinks of a notice, and under the last thing they were told whether somebody asks it.
    fn rating(&mut self, notice: &Notice, cx: &mut Context<Self>) -> AnyElement {
        let of_meeting = notice.minutes.is_some() || notice.meeting_recap.is_some();
        let (kind, feature) = match of_meeting {
            true => ("meeting_minutes", "minutes"),
            false => ("proactive_message", "copilot"),
        };
        let id = notice.id.clone();
        let rating = self.rated.entry(id.clone());
        let rating = rating.or_insert_with(|| {
            let rating = cx.new(|_| Rating::new(id, kind));
            cx.observe(&rating, |_, _, cx| cx.notify()).detach();
            rating
        });
        let rating = rating.clone();
        let last = self.all.last().is_some_and(|last| last.id == notice.id);
        let wanted = (last && self.last_at() >= self.answered)
            .then(|| rating.update(cx, |rating, cx| rating.wanted(feature, None, cx)));
        column()
            .gap(px(8.))
            .child(rating)
            .children(wanted.flatten())
            .into_any_element()
    }
    /// When the last notice came.
    pub fn last_at(&self) -> f64 {
        self.all.last().map_or(0., |notice| notice.at as f64)
    }

    /// Does something for a notice. What does not work is said where it was asked for: `about` names the place.
    pub fn act<T: Send + 'static>(
        &mut self,
        about: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let about = about.to_owned();
        self.doing = Some(about.clone());
        self.wrong.remove(&about);
        cx.notify();
        cx.work_in(
            window,
            move |api| work(&api),
            move |this, answer: Answer<T>, window, cx| {
                this.doing = None;
                match answer {
                    Ok(answer) => then(this, answer, window, cx),
                    Err(error) => {
                        this.wrong.insert(about, cx.problem(&error));
                    }
                }
                cx.emit(Noticed::Answered);
                cx.notify();
            },
        );
    }
    /// What a second try to make the same thing is known by, so that the workspace makes it once.
    pub fn once(&mut self, about: &str) -> String {
        let tries = self.tries.entry(about.to_owned());
        tries.or_insert_with(ows_client::new_id).clone()
    }
    /// A button while something is being done.
    pub fn held(&self, button: Button, about: &str) -> Button {
        use gpui_component::Disableable;
        button
            .loading(self.doing.as_deref() == Some(about))
            .disabled(self.doing.is_some())
    }
    /// Why what was asked for here was not done.
    pub fn wrong(&self, about: &str, cx: &App) -> Option<AnyElement> {
        let why = self.wrong.get(about)?.clone();
        Some(crate::panel::wrong(why, cx))
    }
    pub fn unfold(
        &self,
        id: String,
        words: SharedString,
        cx: &mut Context<Self>,
    ) -> (bool, AnyElement) {
        let open = self.unfolded.contains(&id);
        let name = format!("unfold {id}");
        let line = fold(id.clone(), words, open, cx)
            .py(px(6.))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.unfolded.remove(&id) {
                    this.unfolded.insert(id.clone());
                }
                cx.notify();
            }));
        (open, line.named(name).into_any_element())
    }
    /// A file that is in Drive.
    pub fn file(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let file = self.files.entry(id.to_owned());
        let file = file.or_insert_with(|| cx.new(|cx| Output::new(id.to_owned(), None, false, cx)));
        file.clone().into_any_element()
    }

    /// `named`: all the projects told of, for the last notice that names some. What it proposes holds; earlier
    /// proposals are out of date.
    fn draw(
        &mut self,
        notice: &Notice,
        at: usize,
        named: Option<&[Project]>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let icon = match notice {
            one if one.highlight.is_some() || one.request.is_some() => "notifications",
            one if one.todo.is_some() || one.projects.is_some() => "checklist",
            one if one.report.is_some() => "description",
            one if one.minutes.is_some()
                || one.meeting_recap.is_some()
                || one.preparation.is_some() =>
            {
                "calendar_month"
            }
            _ => "check_circle",
        };
        // A mail that waits has its subject for a head.
        let title = notice.followup.is_none();
        let title = title.then(|| head(icon, SharedString::from(&notice.title), cx));
        let mut parts: Vec<AnyElement> = vec![];
        if let Some(todo) = &notice.todo {
            parts.push(link("todo", &todo.title, task(&todo.id), cx));
        }
        let agenda = notice.agenda.as_deref().unwrap_or_default();
        let projects = ordered(notice.projects.iter().flatten(), agenda);
        for (at, project) in projects.iter().enumerate() {
            parts.push(self.project(&notice.id, project, at > 0, cx));
        }
        if let Some(named) = named {
            let projects = ordered(named.iter(), agenda);
            parts.extend(self.proposed(&notice.id, projects, agenda, cx));
        }
        if let Some(report) = &notice.report {
            let file = Route::of(["file", &report.id]);
            parts.push(link("report", &report.name, file, cx));
        }
        if notice.highlight.is_some() {
            let id = notice.id.clone();
            let view = cx.entity().downgrade();
            let highlight = self.highlights.entry(id);
            let highlight = highlight.or_insert_with(|| {
                let highlight = cx.new(|_| Highlight::new(view));
                cx.observe(&highlight, |_, _, cx| cx.notify()).detach();
                highlight
            });
            highlight.update(cx, |highlight, _| highlight.about(notice));
            parts.push(highlight.clone().into_any_element());
        }
        if let Some(mail) = &notice.followup {
            let key = format!("{}-{}", notice.id, mail.recipients.join(","));
            let reply = self.replies.entry(key).or_insert_with(|| {
                let reply = cx.new(|cx| Reply::new(notice.id.clone(), mail.clone(), window, cx));
                cx.observe(&reply, |_, _, cx| cx.notify()).detach();
                reply
            });
            parts.push(reply.clone().into_any_element());
        }
        if let Some(preparation) = &notice.preparation {
            parts.push(self.preparation(&notice.id, preparation, cx));
        }
        if let Some(minutes) = &notice.minutes {
            parts.push(self.minutes(&notice.id, minutes, cx));
        }
        if let Some(recap) = &notice.meeting_recap {
            parts.push(recapped(recap, cx));
        }
        let source = match notice {
            Notice {
                minutes: Some(minutes),
                ..
            } => Some(Source::minutes(notice, minutes)),
            Notice {
                meeting_recap: Some(recap),
                ..
            } => Some(Source::recap(notice, recap)),
            Notice {
                todo: Some(todo), ..
            } => Some(Source::todo(notice, todo)),
            _ => None,
        };
        parts.extend(source.map(|source| steps(self, source, false, None, cx)));
        if let Some(request) = &notice.request {
            let to = Route::of(["requests", request]);
            let button = button("open-request")
                .primary()
                .label(cx.text("copilot.work.openRequest"))
                .on_click(move |_, window, cx| open(to.clone(), window, cx));
            parts.push(row().child(button.named("open-request")).into_any_element());
        }
        let name = SharedString::from(format!("notice {}", notice.kind));
        let card = column()
            .id(("notice", at))
            .relative()
            .w_full()
            .p(px(16.))
            .gap(px(12.))
            .text_size(px(14.))
            .line_height(px(22.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(16.))
            .children(title)
            .children(parts);
        column()
            .w_full()
            .gap(px(6.))
            .child(card.named(name))
            .child(self.rating(notice, cx))
            .into_any_element()
    }

    fn project(
        &mut self,
        notice: &str,
        project: &Project,
        later: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let to = Route::of(["projects", "p", &project.id]).with("section", "progress");
        let title = link(format!("project-{}", project.id), &project.title, to, cx);
        let routine = project.routine.as_ref().map(|task| {
            let given = [("task", task.into())];
            detail(cx.text_with("copilot.next.routine", &given), cx)
        });
        let still = (project.follow_up == Some(true)).then(|| {
            div()
                .text_color(cx.paint().on_surface_variant)
                .says(cx.text("copilot.projectAlert.stillOpen"))
        });
        let mut risks = project.items.iter().map(|item| risk(item, cx));
        let first = risks.next();
        let rest: Vec<_> = risks.collect();
        let more = (!rest.is_empty()).then(|| {
            let count = [("count", rest.len().into())];
            let words = cx.text_with("copilot.projectAlert.more", &count);
            self.unfold(format!("risks {notice} {}", project.id), words, cx)
        });
        let rest = rest
            .into_iter()
            .filter(|_| more.as_ref().is_some_and(|(open, _)| *open));
        let rest: Vec<_> = rest.collect();
        let source = Source::project(notice, project, cx);
        let steps = steps(self, source, later, Some(project.clone()), cx);
        column()
            .gap(px(6.))
            .child(div().font_weight(FontWeight::BOLD).child(title))
            .children(routine)
            .children(still)
            .children(first)
            .children(more.map(|(_, line)| line))
            .children(rest)
            .child(steps)
            .into_any_element()
    }

    /// What to know before a meeting, and the document that is made of it.
    fn preparation(
        &self,
        notice: &str,
        prepared: &Preparation,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let points = prepared.points.iter().enumerate().map(|(at, point)| {
            let to = format!("#{}", point.route);
            div()
                .id(("point", at))
                .role(gpui::Role::Link)
                .aria_label(SharedString::from(&point.text))
                .tab_index(0)
                .cursor_pointer()
                .text_color(paint.primary)
                .hover(|point| point.underline())
                .child(SharedString::from(&point.text))
                .on_click(move |_, window, cx| open_link(&to, window, cx))
                .into_any_element()
        });
        let points = pointed(points.collect(), cx);
        let button = match &prepared.file {
            Some(file) => {
                let to = Route::of(["file", file]);
                let words = cx.text("copilot.private.openPreparation");
                tonal(button("open-preparation"), cx)
                    .icon(glyph("description"))
                    .label(words)
                    .on_click(move |_, window, cx| open(to.clone(), window, cx))
            }
            None => {
                let input = MeetingprepExpandInput {
                    event: prepared.event.clone(),
                    recurrence_id: prepared.recurrence_id.clone(),
                    start: prepared.start.clone(),
                };
                let about = notice.to_owned();
                let words = cx.text("copilot.private.expandPreparation");
                let make = button("open-preparation")
                    .primary()
                    .icon(glyph("description"))
                    .label(words);
                self.held(make, notice)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let input = MeetingprepExpandInput {
                            event: input.event.clone(),
                            recurrence_id: input.recurrence_id.clone(),
                            start: input.start.clone(),
                        };
                        this.act(
                            &about,
                            window,
                            cx,
                            move |api| api.call::<MeetingprepExpand>(&input),
                            |_, made, window, cx| {
                                open(Route::of(["file", &made.file]), window, cx);
                            },
                        );
                    }))
            }
        };
        // A filled button stands at the end of its line, another at its beginning.
        let line = row().when(prepared.file.is_none(), Styled::justify_end);
        column()
            .gap(px(12.))
            .child(points)
            .child(line.child(button.named("open-preparation")))
            .children(self.wrong(notice, cx))
            .into_any_element()
    }

    /// What a meeting said, by what the person can do with it, and the document that is kept of it.
    fn minutes(&mut self, notice: &str, minutes: &Minutes, cx: &mut Context<Self>) -> AnyElement {
        let lists = [
            ("material.topics", minutes.topics.as_ref()),
            ("private.recapDecisions", Some(&minutes.points)),
            ("material.disagreements", minutes.disagreements.as_ref()),
            ("private.recapQuestions", minutes.questions.as_ref()),
            ("material.proposed", minutes.proposed.as_ref()),
            ("material.unassigned", minutes.unassigned.as_ref()),
        ];
        let lists = lists.into_iter().filter_map(|(title, points)| {
            said(&format!("copilot.{title}"), points?.as_slice(), 0., cx)
        });
        let lists: Vec<_> = lists.collect();
        let todos = minutes.todos.as_deref().unwrap_or_default();
        let mine = todos.iter().enumerate().map(|(at, todo)| {
            let pending = todo.pending == Some(true);
            let pending = pending.then(|| cx.text("copilot.material.pending").to_string());
            let due = todo.due.as_ref().map(|due| dated(due, cx));
            let after = pending.into_iter().chain(due);
            let after: String = after.map(|text| format!(" \u{b7} {text}")).collect();
            row()
                .flex_wrap()
                .child(link(format!("mine-{at}"), &todo.title, task(&todo.id), cx))
                .child(div().text_size(px(12.)).child(after))
                .into_any_element()
        });
        let mine: Vec<_> = mine.collect();
        let mine = (!mine.is_empty()).then(|| {
            let title = cx.text("copilot.private.recapActions");
            column()
                .child(div().font_weight(FontWeight::BOLD).says(title))
                .child(pointed(mine, cx))
        });
        let file = minutes
            .file
            .clone()
            .or_else(|| self.made.get(notice).cloned());
        let document = match (file, &minutes.create) {
            (Some(file), _) => Some(self.file(&file, cx)),
            (None, Some(create)) => Some(self.save_minutes(notice, create, cx)),
            _ => None,
        };
        let record = Route::of(["file", &minutes.recording]);
        let words = cx.text("copilot.private.meetingRecord");
        column()
            .relative()
            .gap(px(6.))
            .children(lists)
            .children(mine)
            .children(document)
            .child(div().pt(px(6.)).child(link("record", words, record, cx)))
            .named("minutes")
            .into_any_element()
    }
    fn save_minutes(&self, notice: &str, create: &Create, cx: &mut Context<Self>) -> AnyElement {
        let saving = self.doing.as_deref() == Some(notice);
        let words = match saving {
            true => "copilot.material.saving",
            false => "copilot.material.save",
        };
        let (about, summary) = (notice.to_owned(), create.summary.clone());
        let revision = create.expected_revision;
        let save = tonal(button("save-minutes").label(cx.text(words)), cx);
        let save = self
            .held(save, notice)
            .on_click(cx.listener(move |this, _, window, cx| {
                let input = MinutesCreateInput {
                    summary: summary.clone(),
                    expected_revision: revision,
                };
                let (kept, once) = (about.clone(), this.once(&about));
                this.act(
                    &about,
                    window,
                    cx,
                    move |api| api.call_once::<MinutesCreate>(&input, &once),
                    move |this, made, _, _| {
                        this.made.insert(kept, made.file);
                    },
                );
            }));
        let wrong = self.wrong.contains_key(notice);
        let wrong = wrong.then(|| crate::panel::wrong(cx.text("copilot.material.failed"), cx));
        column()
            .gap(px(6.))
            .child(row().child(save.named("save-minutes")))
            .children(wrong)
            .into_any_element()
    }
}

fn risk(item: &Item, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let given = [
        ("title", (&item.title).into()),
        ("date", dated(&item.date, cx).into()),
    ];
    let words = cx.text_with(&format!("copilot.projectAlert.{}", item.kind), &given);
    let line = div().says(words.clone());
    let line = match &item.task_id {
        Some(id) => {
            let to = task(id);
            line.id(SharedString::from(format!("risk-{id}")))
                .relative()
                .role(gpui::Role::Link)
                .aria_label(words.clone())
                .tab_index(0)
                .cursor_pointer()
                .hover(|line| line.underline().text_color(paint.primary))
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("open {words}"))
                .into_any_element()
        }
        None => line.into_any_element(),
    };
    let more = (item.count > 1).then(|| {
        let count = [("count", (item.count - 1).into())];
        let words = cx.text_with("copilot.projectAlert.more", &count);
        div().text_size(px(12.)).says(words)
    });
    let (next, why) = match item {
        Item {
            overlap_with: Some(next),
            ..
        } => (Some(next), "otherBlock"),
        Item {
            prerequisite: Some(next),
            ..
        } => (Some(next), "prerequisite"),
        item => (item.open_task.as_ref(), "openTask"),
    };
    let next = next.map(|next| {
        let words = cx.text(&format!("copilot.projectAlert.{why}"));
        let to = link(format!("next-{}", next.id), &next.title, task(&next.id), cx);
        row()
            .flex_wrap()
            .gap_x(px(4.))
            .text_color(paint.on_surface_variant)
            .says(words)
            .child(to)
    });
    column()
        .child(row().flex_wrap().gap_x(px(4.)).child(line).children(more))
        .children(next)
        .into_any_element()
}

fn recapped(recap: &MeetingRecap, cx: &App) -> AnyElement {
    let title = recap.title.clone().filter(|title| !title.is_empty());
    let title = title.map(|title| div().font_weight(FontWeight::BOLD).says(title));
    let actions = recap.actions.iter().enumerate().map(|(at, action)| {
        let words = match &action.todo {
            Some(id) => link(format!("action-{at}"), &action.title, task(id), cx),
            None => div()
                .child(SharedString::from(&action.title))
                .into_any_element(),
        };
        let due = action.due_date.as_ref();
        let due = due.map(|due| div().text_size(px(12.)).child(format!(" \u{b7} {due}")));
        row()
            .flex_wrap()
            .child(words)
            .children(due)
            .into_any_element()
    });
    let actions: Vec<_> = actions.collect();
    let actions = (!actions.is_empty()).then(|| {
        column()
            .gap(px(6.))
            .child(over("copilot.private.recapActions", cx))
            .child(pointed(actions, cx))
    });
    let questions = recap.open_questions.as_deref().unwrap_or_default();
    let to = recap.link.clone();
    let words = "copilot.private.recapOpenMinutes";
    let open = tonal(button("open-minutes").label(cx.text(words)), cx)
        .on_click(move |_, window, cx| open_link(&to, window, cx));
    column()
        .relative()
        .gap(px(6.))
        .children(title)
        .children(said(
            "copilot.private.recapDecisions",
            &recap.decisions,
            6.,
            cx,
        ))
        .children(actions)
        .children(said("copilot.private.recapQuestions", questions, 6., cx))
        .child(row().child(open.named("open-minutes")))
        .named("meeting-recap")
        .into_any_element()
}

/// All the projects that were told of, for the last of the notices that names some.
pub fn named(all: &[Notice], at: usize) -> Option<Vec<Project>> {
    let projects = |notice: &Notice| notice.projects.as_ref().is_some_and(|all| !all.is_empty());
    let latest = all.iter().rposition(projects);
    let told = all.iter().filter_map(|notice| notice.projects.as_ref());
    (latest == Some(at)).then(|| told.flatten().cloned().collect())
}

impl Notices {
    pub fn take(&mut self, conversation: &AgentConversationGetOutput) {
        let all = conversation.notices.iter();
        // What belongs in the notifications alone is decided there, and is no part of what was said here.
        let told = all.filter(|notice| notice.inbox_only != Some(true));
        self.all = told.cloned().collect();
        self.all.sort_by_key(|notice| notice.at);
    }

    /// The conversation shows everything again, and no more what one notification was about.
    pub fn show_all(&mut self, cx: &mut Context<Self>) {
        if self.asked.take().is_some() {
            cx.notify();
        }
    }

    /// One of the notices, as it stands between the turns of the conversation.
    pub fn one(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(notice) = self.all.get(at).cloned() else {
            return div().into_any_element();
        };
        let named = named(&self.all, at);
        self.draw(&notice, at, named.as_deref(), window, cx)
    }
}

/// What one notification was about, alone.
impl gpui::Render for Notices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reference = self.asked.as_deref().unwrap_or_default();
        let told = delivered(&self.all, reference);
        let nothing = told.is_empty().then(|| {
            let words = ows_ui::parts::quiet(cx.text("copilot.reminder.caughtUp"), cx);
            row().justify_center().child(words).named("caught-up")
        });
        let shown = told.iter().enumerate();
        let shown = shown.map(|(at, one)| {
            let named = named(&told, at);
            self.draw(one, at, named.as_deref(), window, cx)
        });
        let shown: Vec<_> = shown.collect();
        let history = press("history", "copilot.reminder.history", cx)
            .small()
            .ghost()
            .on_click(cx.listener(|this, _, _, cx| this.show_all(cx)));
        let all = column()
            .w_full()
            .max_w(px(WIDTH))
            .gap(px(12.))
            .children(nothing)
            .children(shown)
            .child(row().justify_center().child(history));
        row()
            .w_full()
            .justify_center()
            .px(px(20.))
            .py(px(26.))
            .child(all)
    }
}
