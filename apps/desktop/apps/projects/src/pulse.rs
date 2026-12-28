//! How a project stands, as its people share it: what was finished since, what is shared with everybody who follows it,
//! and the words a manager puts to that. Whoever may see only the progress has what was shared and nothing else. The
//! page's side is `ProjectProgress.tsx`.

use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState, TextareaState},
};
use ows_api::projects::{
    self as api, ProgressGetOutput,
    preferences_get::Follow,
    progress_get,
    project_get::{Binding, Project},
};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Words,
    checkbox::Checkbox,
    parts::{Worded, bare, button, column, pointed, quiet, row, small_button},
    pick::choice_button,
};

use crate::{
    bits::{exactly, fold, place, way, whose},
    brief::Brief,
    form::{long, written},
    goal::{Goal, Record, people_of, zone_name},
    prefs::{HOME, Prefs},
    report::{Helps, ask_helps},
    sources::{TASK, ms},
};

/// How a project can stand, with what the texts call it.
const HEALTH: [&str; 3] = ["onTrack", "atRisk", "offTrack"];
/// How much may be written.
const MOST: usize = 4000;

/// How many tasks stand how, of those the person may see. What is counted here is all a draft is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub open: usize,
    pub completed: usize,
    pub overdue: usize,
    /// What was finished since something was shared last.
    pub finished: usize,
    submitted: usize,
    /// Those that wait for another one.
    pub waiting: usize,
    urgent: usize,
    /// Those with parts of their own that are not done.
    parents: usize,
}
pub fn tally(goal: &Project) -> Tally {
    let progress = goal.progress.as_ref();
    let since = progress.and_then(|one| one.updates.last());
    let since = since.and_then(|one| ms(&one.at));
    let mut tally = Tally::default();
    let (mut seen, mut left) = (HashSet::new(), HashSet::new());
    for binding in &goal.bindings {
        let Some(task) = &binding.task_schedule else {
            continue;
        };
        let id = binding.resource.id.as_str();
        if task.state == "dismissed" || !seen.insert(id) {
            continue;
        }
        if task.state == "done" {
            tally.completed += 1;
            let done = task.completed_at.as_deref().and_then(ms);
            if since.is_none_or(|since| done.is_some_and(|done| done > since)) {
                tally.finished += 1;
            }
        } else {
            tally.open += 1;
            left.insert(id);
            tally.overdue += usize::from(task.overdue);
        }
    }
    let submitted = progress.into_iter().flat_map(|one| &one.pending);
    let submitted = submitted.map(|one| one.task_id.as_str());
    tally.submitted = submitted.collect::<HashSet<_>>().len();
    let plan = goal.plan.iter();
    let edges = plan.clone().flat_map(|plan| &plan.dependencies);
    let waits = edges
        .filter(|edge| left.contains(edge.before.as_str()) && left.contains(edge.after.as_str()));
    tally.waiting = waits
        .map(|edge| edge.after.as_str())
        .collect::<HashSet<_>>()
        .len();
    let rows = plan
        .filter_map(|plan| plan.work.as_ref())
        .flat_map(|work| &work.rows);
    let mut parents = HashSet::new();
    for row in rows.filter(|row| left.contains(row.task_id.as_str())) {
        tally.urgent += usize::from(row.priority.as_deref() == Some("high"));
        let parent = row.parent_task.as_deref();
        parents.extend(parent.filter(|parent| left.contains(parent)));
    }
    tally.parents = parents.len();
    tally
}

/// The word for how a project stands, in its color.
pub fn health(state: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let ink = match state {
        "atRisk" => paint.warning,
        "offTrack" => paint.error,
        _ => paint.success,
    };
    div()
        .flex_none()
        .px(px(10.))
        .py(px(3.))
        .rounded_full()
        .bg(ink.opacity(0.1))
        .text_color(ink)
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .child(cx.text(&format!("projects.updates.{state}")))
}
/// What comes next or what helps, after its name.
fn more_said(label: &str, words: Option<&String>, cx: &App) -> Option<Div> {
    let words = words.filter(|words| !words.is_empty())?;
    let label = cx.text(label);
    let text = format!("{label} \u{b7} {words}");
    let name = gpui::HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let text = gpui::StyledText::new(text).with_highlights([(0..label.len(), name)]);
    Some(div().line_height(px(22.)).child(text))
}

/// The button that has the person told of what happens to a project, a task or a request.
pub fn follow(
    prefs: &Entity<Prefs>,
    (project, kind, id): (&str, &'static str, &str),
    cx: &App,
) -> AnyElement {
    let read = prefs.read(cx);
    let one = Follow {
        project_id: project.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    };
    let known = read.value().and_then(|own| own.follows.as_ref());
    let follows = known.is_some_and(|all| all.contains(&one));
    let words = if follows {
        "projects.updates.following"
    } else {
        "projects.updates.follow"
    };
    let (is_off, error) = (read.value().is_none() || read.busy, read.error.clone());
    let prefs = prefs.clone();
    let button = bare(small_button("follow"), cx)
        .worded(cx.text(words))
        .selected(follows)
        .disabled(is_off)
        .on_click(move |_, window, cx| {
            let one = one.clone();
            prefs.update(cx, |prefs, cx| {
                let change = |own: &mut crate::prefs::Own| {
                    let all = own.follows.get_or_insert_default();
                    match all.iter().position(|known| *known == one) {
                        Some(at) => drop(all.remove(at)),
                        None => all.push(one),
                    }
                };
                prefs.change(change, window, cx, |_, _, _| {});
            });
        })
        .named(if follows { "following" } else { "follow" });
    row()
        .gap(px(8.))
        .child(button)
        .children(error.map(|error| quiet(error, cx).text_color(cx.paint().error)))
        .into_any_element()
}

/// What is being written, and from which state of the project it began.
struct Writing {
    version: i64,
    tally: Tally,
    /// The person changed the words: they stay as they are from then on.
    is_edited: bool,
}

pub struct Pulse {
    goal: Entity<Goal>,
    /// Whether something goes wrong is told in the briefing, and asked about here before it is shared.
    brief: Entity<Brief>,
    prefs: Entity<Prefs>,
    helps: Helps,
    writing: Option<Writing>,
    text: Entity<TextareaState>,
    /// What was put into the field from here, which is no change of the person's.
    given: String,
    next: Entity<InputState>,
    help: Entity<InputState>,
    /// What comes next and what helps have their fields.
    has_more: bool,
    chosen: &'static str,
    /// The tasks people asked to share, of which a manager takes some.
    included: Vec<String>,
    is_busy: bool,
    error: Option<SharedString>,
    is_whole: bool,
    _heard: [Subscription; 4],
}

impl Pulse {
    pub fn new(
        goal: Entity<Goal>,
        brief: Entity<Brief>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prefs = cx.new(|cx| Prefs::new(HOME, cx));
        let hint = cx.text("projects.collab.progress");
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 12)
                .placeholder(hint)
        });
        let mut line = |hint: &str, cx: &mut Context<Self>| {
            let hint = cx.text(hint);
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let next = line("projects.summary.next", cx);
        let help = line("projects.updates.help", cx);
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.observe(&brief, |_, _, cx| cx.notify()),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
            cx.subscribe(&text, |this, text, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let is_own = text.read(cx).value() != this.given.as_str();
                    if let Some(writing) = &mut this.writing {
                        writing.is_edited |= is_own;
                    }
                    cx.notify();
                }
            }),
        ];
        ask_helps(cx, |this: &mut Self, helps| this.helps = helps);
        Self {
            goal,
            brief,
            prefs,
            helps: Helps::default(),
            writing: None,
            text,
            given: String::new(),
            next,
            help,
            has_more: false,
            chosen: "",
            included: vec![],
            is_busy: false,
            error: None,
            is_whole: false,
            _heard: heard,
        }
    }
    /// What the counts say in words, which a person may take as they are.
    fn automatic(goal: &Project, tally: &Tally, cx: &App) -> String {
        let mut words = cx
            .text_with(
                "projects.collab.facts",
                &[
                    ("done", tally.completed.into()),
                    ("total", (tally.completed + tally.open).into()),
                    ("open", tally.open.into()),
                    ("late", tally.overdue.into()),
                ],
            )
            .to_string();
        if tally.waiting > 0 {
            let waits = &[("count", tally.waiting.into())];
            words.push('\n');
            words.push_str(&cx.text_with("projects.collab.waiting", waits));
        }
        if !shared(goal).is_empty() {
            words.push('\n');
            words.push_str(&since(tally, cx));
        }
        words
    }
    fn put(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.given.clone_from(&words);
        self.text
            .update(cx, |text, cx| text.set_value(words, window, cx));
    }
    /// Begins to write, or takes in what changed meanwhile.
    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let tally = tally(&goal);
        let is_edited = self.writing.as_ref().is_some_and(|one| one.is_edited);
        if !is_edited {
            let words = Self::automatic(&goal, &tally, cx);
            self.put(words, window, cx);
        }
        let waits = pending(&goal);
        if self.writing.is_none() {
            (self.chosen, self.included) = ("", waits);
            self.text.update(cx, |text, cx| text.focus(window, cx));
        } else {
            // What was asked for since needs an answer of its own. The words and the answers given stay.
            self.included.retain(|id| waits.contains(id));
        }
        self.writing = Some(Writing {
            version: version(&goal),
            tally,
            is_edited,
        });
        self.error = None;
        cx.notify();
    }
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = None;
        self.put(String::new(), window, cx);
        for line in [&self.next, &self.help] {
            line.update(cx, |line, cx| line.set_value("", window, cx));
        }
        self.has_more = false;
        self.error = None;
        cx.notify();
    }
    /// How it stands: what was chosen, what it was, or nothing where that has to be thought of again.
    fn state(&self, goal: &Project, tally: &Tally, cx: &App) -> &'static str {
        if !self.chosen.is_empty() {
            return self.chosen;
        }
        let shared = shared(goal);
        let before = shared.last().map_or("onTrack", |one| one.health.as_str());
        let warns = self.warning(tally, cx).is_some();
        let closes = tally.open == 0 && tally.finished > 0;
        let is_open = if before == "onTrack" {
            warns
        } else {
            closes && !warns
        };
        let known = HEALTH.into_iter().find(|one| *one == before);
        known.filter(|_| !is_open).unwrap_or("")
    }
    fn warning(&self, tally: &Tally, cx: &App) -> Option<SharedString> {
        let late = (tally.overdue > 0).then(|| {
            let late = &[("count", tally.overdue.into())];
            cx.text_with("projects.collab.late", late)
        });
        self.brief.read(cx).risk(cx).or(late)
    }
    fn is_ready(&self, cx: &App) -> bool {
        let goal = self.goal.read(cx);
        goal.rows.ready().is_some() && goal.asked.ready().is_some()
    }

    /// Has a model put the counts into words.
    fn assist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.writing.as_ref().map(|one| one.version) else {
            return;
        };
        self.is_busy = true;
        self.error = None;
        cx.notify();
        let input = api::ProgressDraftInput {
            project_id: self.goal.read(cx).id.clone(),
            version,
        };
        cx.call_in::<api::ProgressDraft>(window, input, |this, answer, window, cx| {
            this.is_busy = false;
            match answer {
                Ok(answer) => this.put(answer.text, window, cx),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    fn publish(&mut self, health: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(writing) = self.writing.as_ref().filter(|_| !self.is_busy) else {
            return;
        };
        let line = |line: &Entity<InputState>| Some(most(&line.read(cx).value()));
        let id = self.goal.read(cx).id.clone();
        let input = api::ProgressChangeInput {
            action: "publish".into(),
            project_id: id.clone(),
            version: writing.version,
            text: Some(most(&self.text.read(cx).value())),
            next: line(&self.next),
            help: line(&self.help),
            health: Some(health.to_owned()),
            tasks: Some(self.included.clone()),
            confirm: Some(true),
            ..Default::default()
        };
        let read = api::ProjectGetInput {
            project_id: id,
            schedule_zone: zone_name(cx),
            ..Default::default()
        };
        let known = writing.tally.clone();
        // Tasks change without a new version of the progress, also while this computer had no connection.
        let work = move |api: Api| -> Result<bool, CallError> {
            let now = api.call::<api::ProjectGet>(&read)?;
            if version(&now) != input.version || tally(&now) != known {
                return Ok(false);
            }
            api.call::<api::ProgressChange>(&input).map(|_| true)
        };
        self.is_busy = true;
        self.error = None;
        cx.notify();
        cx.work_in(window, work, |this, answer, window, cx| {
            this.is_busy = false;
            match answer {
                Ok(true) => {
                    this.close(window, cx);
                    this.goal.update(cx, |goal, cx| goal.saved(cx));
                }
                Ok(false) => {
                    this.error = Some(cx.text("projects.work.unsaved"));
                    this.goal.update(cx, |goal, cx| goal.read(cx));
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }

    /// The tasks people asked to share, which only a manager is asked about.
    fn draw_asked(&self, goal: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let waits = pending(goal);
        let tasks = goal.bindings.iter().filter(|binding| {
            binding.resource.r#type == TASK && waits.contains(&binding.resource.id)
        });
        let tasks = tasks.collect::<Vec<_>>();
        if tasks.is_empty() {
            return vec![];
        }
        let words = cx.text("projects.pulse.pending");
        let title = quiet(format!("{words} \u{b7} {}", tasks.len()), cx)
            .mt(px(10.))
            .text_size(px(13.))
            .font_weight(MEDIUM);
        let mut all = vec![title.into_any_element()];
        all.extend(tasks.iter().map(|task| self.draw_task(goal, task, cx)));
        all
    }
    fn draw_task(&self, goal: &Project, task: &Binding, cx: &mut Context<Self>) -> AnyElement {
        let id = task.resource.id.clone();
        let title = task.title.clone().unwrap_or_default();
        let tick = self.writing.is_some().then(|| {
            let of = id.clone();
            let tick = Checkbox::new(SharedString::from(format!("include {id}")))
                .accessibility_label(title.clone())
                .checked(self.included.contains(&id))
                .disabled(self.is_busy)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.included.retain(|one| *one != of);
                    if *on {
                        this.included.push(of.clone());
                    }
                    cx.notify();
                }));
            pointed(tick, format!("include {title}"))
        });
        let progress = goal.progress.iter().flat_map(|one| &one.pending);
        let thread = goal.threads.iter().flatten().find(|one| one.task_id == id);
        let origins = progress.filter(|one| one.task_id == id).filter_map(|one| {
            let (thread, message) = (thread?, one.message.as_deref()?);
            let room = ["chat", "c", thread.conversation.as_str()];
            Some(Route::of([
                room[0],
                room[1],
                room[2],
                "t",
                &thread.root,
                "m",
                message,
            ]))
        });
        let origins = origins.enumerate().map(|(at, to)| {
            let mut words = cx.text("projects.communication.open").to_string();
            if at > 0 {
                words.push_str(&format!(" {}", at + 1));
            }
            way(format!("origin {id} {at}"), words, to, cx).text_size(px(13.))
        });
        let origins = origins.collect::<Vec<_>>();
        let to = place(&goal.id, "progress").with("task", id.as_str());
        let link =
            way(format!("asked {id}"), title.clone(), to, cx).named(format!("asked {title}"));
        row()
            .flex_wrap()
            .gap(px(8.))
            .py(px(4.))
            .children(tick)
            .child(link)
            .child(div().flex_1())
            .children(origins)
            .into_any_element()
    }

    fn draw_writing(
        &self,
        goal: &Project,
        writing: &Writing,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let tally = tally(goal);
        let is_stale = writing.version != version(goal) || writing.tally != tally;
        let is_ready = self.is_ready(cx);
        let stale = is_stale.then(|| {
            let counts = [
                ("high", tally.urgent.into()),
                ("parents", tally.parents.into()),
            ];
            let words = column()
                .flex_1()
                .min_w(px(220.))
                .gap(px(4.))
                .text_size(px(13.))
                .child(cx.text("projects.collab.changed"))
                .child(quiet(Self::automatic(goal, &tally, cx), cx))
                .child(quiet(
                    cx.text_with("projects.collab.openBreakdown", &counts),
                    cx,
                ));
            let again = bare(small_button("take-in"), cx)
                .worded(cx.text("projects.panel.refresh"))
                .disabled(self.is_busy)
                .on_click(cx.listener(|this, _, window, cx| this.edit(window, cx)))
                .named("take-in");
            let words = row().flex_wrap().gap(px(12.)).child(words).child(again);
            warned(cx).child(words)
        });
        let text = self.text.read(cx).value();
        let is_empty = text.trim().is_empty();
        let assist = (self.helps.assistant && (!writing.is_edited || text.is_empty())).then(|| {
            let words = if self.is_busy {
                "projects.loading"
            } else {
                "projects.collab.assist"
            };
            row().child(
                bare(small_button("draft-progress"), cx)
                    .ml(px(-10.))
                    .worded(cx.text(words))
                    .disabled(self.is_busy || is_stale || !is_ready)
                    .on_click(cx.listener(|this, _, window, cx| this.assist(window, cx)))
                    .named("draft-progress"),
            )
        });
        let more = format!(
            "{} \u{b7} {}",
            cx.text("projects.summary.next"),
            cx.text("projects.updates.help")
        );
        let toggle = fold("progress-more", more, self.has_more, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.has_more = !this.has_more;
                cx.notify();
            }))
            .named("progress-more");
        let lines = self.has_more.then(|| {
            column()
                .gap(px(8.))
                .child(written(&self.next, "progress-next", self.is_busy, cx))
                .child(written(&self.help, "progress-help", self.is_busy, cx))
        });
        let warning = self.warning(&tally, cx).map(|words| {
            warned(cx)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(cx.text("projects.collab.reviewRisk")),
                )
                .child(words)
        });
        let state = self.state(goal, &tally, cx);
        let mut choices = HEALTH
            .map(|one| (one, cx.text(&format!("projects.updates.{one}"))))
            .to_vec();
        if state.is_empty() {
            choices.insert(0, ("", cx.text("projects.collab.chooseHealth")));
        }
        let this = cx.entity().downgrade();
        let choose = choice_button("progress-health", &state, choices, move |state, _, cx| {
            let _ = this.update(cx, |this, cx| {
                this.chosen = state;
                cx.notify();
            });
        });
        let cancel = bare(button("leave-progress"), cx)
            .label(cx.text("projects.work.cancel"))
            .disabled(self.is_busy)
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .named("leave-progress");
        let share = button("publish-progress")
            .primary()
            .label(cx.text("projects.collab.publish"))
            .loading(self.is_busy)
            .disabled(self.is_busy || is_empty || is_stale || state.is_empty() || !is_ready)
            .on_click(cx.listener(move |this, _, window, cx| this.publish(state, window, cx)))
            .named("publish-progress");
        let acts = row()
            .flex_wrap()
            .gap(px(8.))
            .child(choose)
            .child(cancel)
            .child(share);
        let error = self.error.clone();
        let _ = window;
        column()
            .relative()
            .mt(px(12.))
            .gap(px(12.))
            .child(quiet(cx.text("projects.collab.audience"), cx).text_size(px(13.)))
            .children(stale)
            .child(long(&self.text, "progress-text", self.is_busy, cx))
            .children(assist)
            .child(
                column()
                    .gap(px(8.))
                    .child(row().child(toggle))
                    .children(lines),
            )
            .children(warning)
            .child(acts)
            .children(error.map(|error| div().text_color(paint.error).child(error)))
            .named("writing-progress")
    }
    fn draw_shared(&self, goal: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paint = cx.paint();
        let all = shared(goal);
        if all.is_empty() {
            return vec![];
        }
        let title = div()
            .mt(px(16.))
            .pt(px(14.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .font_weight(MEDIUM)
            .child(cx.text("projects.collab.shared"));
        let mut parts = vec![title.into_any_element()];
        let people = people_of(goal);
        let shown = if self.is_whole { all.len() } else { 1 };
        for (at, one) in all.iter().rev().take(shown).enumerate() {
            let name = people.iter().find(|person| person.id == one.author);
            let name = name
                .map(|person| person.name.clone())
                .filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| cx.text("projects.summary.member").to_string());
            let when = ms(&one.at).map(|at| exactly(at, cx)).unwrap_or_default();
            let about = row()
                .flex_wrap()
                .gap(px(8.))
                .child(health(&one.health, cx))
                .child(whose(
                    ("shared-by", at),
                    (&one.author, &name),
                    None,
                    20.,
                    cx,
                ))
                .child(quiet(when, cx).text_size(px(13.)));
            let part = column()
                .id(SharedString::from(format!("shared {}", one.id)))
                .relative()
                .gap(px(4.))
                .map(|part| {
                    if at == 0 {
                        return part.mt(px(6.));
                    }
                    part.mt(px(14.))
                        .pt(px(14.))
                        .border_t_1()
                        .border_color(paint.outline_variant)
                })
                .child(about)
                .child(div().line_height(px(22.)).child(one.text.clone()))
                .children(more_said("projects.summary.next", one.next.as_ref(), cx))
                .children(more_said("projects.updates.help", one.help.as_ref(), cx))
                .named(format!("shared {at}"));
            parts.push(part.into_any_element());
        }
        if all.len() > 1 {
            let words = if self.is_whole {
                "projects.collab.latest"
            } else {
                "projects.collab.all"
            };
            let all = bare(small_button("all-shared"), cx)
                .ml(px(-10.))
                .worded(cx.text(words))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.is_whole = !this.is_whole;
                    cx.notify();
                }))
                .named("all-shared");
            parts.push(row().mt(px(8.)).child(all).into_any_element());
        }
        parts
    }
}
fn shared(goal: &Project) -> &[api::project_get::Update] {
    goal.progress.as_ref().map_or(&[], |one| &one.updates)
}
fn version(goal: &Project) -> i64 {
    goal.progress.as_ref().map_or(0, |one| one.version)
}
/// The tasks that people asked to share, each once.
fn pending(goal: &Project) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for one in goal.progress.iter().flat_map(|one| &one.pending) {
        if !all.contains(&one.task_id) {
            all.push(one.task_id.clone());
        }
    }
    all
}
fn since(tally: &Tally, cx: &App) -> SharedString {
    cx.text_with("projects.collab.since", &[("done", tally.finished.into())])
}
fn most(text: &str) -> String {
    text.chars().take(MOST).collect()
}
/// The frame of what needs a look before one goes on.
fn warned(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .gap(px(4.))
        .px(px(14.))
        .py(px(12.))
        .text_size(px(13.))
        .rounded(px(10.))
        .bg(paint.surface_container_low)
        .border_l_3()
        .border_color(paint.warning)
}
/// The frame of what is told about the project beside its work.
pub fn framed(cx: &App) -> Div {
    column()
        .relative()
        .min_w_0()
        .p(px(20.))
        .rounded(px(18.))
        .border_1()
        .border_color(cx.paint().outline_variant)
}
impl Render for Pulse {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column().into_any_element();
        };
        let is_manager = goal.manages() && goal.active();
        let compose: Option<Button> = (is_manager && self.writing.is_none()).then(|| {
            button("share-progress")
                .primary()
                .label(cx.text("projects.updates.compose"))
                .on_click(cx.listener(|this, _, window, cx| this.edit(window, cx)))
        });
        let title = div()
            .text_size(px(16.))
            .line_height(px(24.))
            .font_weight(MEDIUM)
            .child(cx.text("projects.collab.progress"));
        let head = row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .min_h(px(36.))
            .child(title)
            .child(
                row()
                    .gap(px(8.))
                    .child(follow(&self.prefs, (&goal.id, "project", &goal.id), cx))
                    .children(compose.map(|one| one.named("share-progress"))),
            );
        let live = self.writing.is_none().then(|| {
            let words = if shared(&goal).is_empty() {
                cx.text("projects.collab.auto")
            } else {
                since(&tally(&goal), cx)
            };
            quiet(words, cx).mt(px(6.)).text_size(px(13.))
        });
        let asked = if is_manager {
            self.draw_asked(&goal, cx)
        } else {
            vec![]
        };
        let writing = self.writing.as_ref().filter(|_| is_manager);
        let writing = writing.map(|writing| self.draw_writing(&goal, writing, window, cx));
        framed(cx)
            .child(head)
            .children(live)
            .children(asked)
            .children(writing)
            .children(self.draw_shared(&goal, cx))
            .named("project-pulse")
            .into_any_element()
    }
}

/// A project for somebody who may see its progress alone: what was shared, and no way to anything else.
pub struct Published {
    id: String,
    shown: Loaded<ProgressGetOutput>,
    _heard: Subscription,
}
impl Published {
    pub fn new(id: String, cx: &mut Context<Self>) -> Self {
        let kinds = &[
            "authorization.access.changed",
            "organization.group.",
            "projects.project.",
        ];
        let mut published = Self {
            id,
            shown: Loaded::Waiting,
            _heard: cx.follow(kinds, Self::read),
        };
        published.read(cx);
        published
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProgressGetInput {
            project_id: self.id.clone(),
        };
        cx.call::<api::ProgressGet>(input, |this, answer, cx| {
            this.shown = match answer {
                Ok(answer) => Loaded::Ready(answer),
                Err(error) => Loaded::Failed(error),
            };
            cx.notify();
        });
    }
    pub fn title(&self) -> Option<SharedString> {
        self.shown.ready().map(|shown| shown.title.clone().into())
    }
}
fn draw_published(one: &progress_get::Update, cx: &App) -> Div {
    let paint = cx.paint();
    let when = ms(&one.at).map(|at| exactly(at, cx)).unwrap_or_default();
    column()
        .mt(px(14.))
        .pt(px(14.))
        .gap(px(4.))
        .border_t_1()
        .border_color(paint.outline_variant)
        .child(
            row()
                .gap(px(8.))
                .child(health(&one.health, cx))
                .child(quiet(when, cx).text_size(px(13.))),
        )
        .child(div().line_height(px(22.)).child(one.text.clone()))
        .children(more_said("projects.summary.next", one.next.as_ref(), cx))
        .children(more_said("projects.updates.help", one.help.as_ref(), cx))
}
impl Render for Published {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = match &self.shown {
            Loaded::Waiting => return div().into_any_element(),
            Loaded::Failed(_) => {
                return div()
                    .relative()
                    .text_color(cx.paint().error)
                    .child(cx.text("projects.panel.unavailable"))
                    .named("project-closed")
                    .into_any_element();
            }
            Loaded::Ready(shown) => shown,
        };
        let updates = shown.updates.iter().rev();
        let updates = updates
            .map(|one| draw_published(one, cx))
            .collect::<Vec<_>>();
        let none = updates.is_empty().then(|| {
            div()
                .mt(px(8.))
                .child(cx.text("projects.updates.noUpdates"))
        });
        framed(cx)
            .w_full()
            .max_w(px(720.))
            .mx_auto()
            .my(px(16.))
            .child(quiet(cx.text("projects.collab.only"), cx).text_size(px(13.)))
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(26.))
                    .line_height(px(34.))
                    .font_weight(FontWeight::BOLD)
                    .child(shown.title.clone()),
            )
            .children(none)
            .children(updates)
            .named("project-published")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn task(id: &str, state: &str, done: Option<&str>) -> Value {
        json!({
            "id": format!("link {id}"), "projectId": "one", "bindingRole": "supporting",
            "resource": { "workspace": "here", "type": TASK, "id": id },
            "taskSchedule": { "state": state, "overdue": id == "late", "completedAt": done },
            "addedBy": "ada", "addedAt": "2026-03-01T09:00:00Z",
        })
    }
    fn project(value: Value) -> Project {
        serde_json::from_value(value).expect("a project")
    }

    #[test]
    fn counts_what_was_finished_since_the_last_update() {
        let mut value = json!({ "id": "one", "bindings": [
            task("before", "done", Some("2026-03-02T09:00:00Z")),
            task("after", "done", Some("2026-03-04T09:00:00Z")),
            task("late", "open", None),
            task("late", "open", None),
            task("next", "open", None),
            task("no", "dismissed", None),
        ] });
        let all = tally(&project(value.clone()));
        assert_eq!(
            (all.completed, all.finished, all.open, all.overdue),
            (2, 2, 2, 1)
        );

        value["progress"] = json!({
            "version": 4,
            "pending": [
                { "author": "ada", "at": "2026-03-04T10:00:00Z", "taskId": "after" },
                { "author": "grace", "at": "2026-03-04T10:00:00Z", "taskId": "after" },
            ],
            "updates": [{
                "id": "u", "author": "ada", "at": "2026-03-03T09:00:00Z", "text": "On it",
                "health": "onTrack",
            }],
        });
        let project = project(value);
        let all = tally(&project);
        assert_eq!((all.completed, all.finished, all.submitted), (2, 1, 1));
        assert_eq!(pending(&project), ["after"]);
    }

    #[test]
    fn a_task_waits_only_for_what_is_not_done() {
        let work = |id: &str, parent: Option<&str>, priority: Option<&str>| json!({ "taskId": id, "parentTask": parent, "priority": priority });
        let value = json!({
            "id": "one",
            "bindings": [
                task("done", "done", None), task("late", "open", None), task("next", "open", None),
            ],
            "plan": {
                "milestones": [],
                "dependencies": [
                    { "before": "done", "after": "late" }, { "before": "late", "after": "next" },
                ],
                "work": {
                    "stages": [],
                    "rows": [
                        work("next", Some("late"), Some("high")), work("done", Some("late"), Some("high")),
                    ],
                },
            },
        });
        let all = tally(&project(value));
        assert_eq!((all.waiting, all.urgent, all.parents), (1, 1, 1));
    }
}
