//! How a project is going: what the tasks say by themselves, what was shared of it, and the form the next update is
//! written in. The page's part is `ProgressSummary` in `ProjectProgress.tsx`; it stands in the lead of the overview.

mod facts;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState, TextareaState},
};
use ows_api::{
    Capability,
    projects::{
        self as api, ProgressChange, ProgressDraft, ProgressDraftInput, ProjectGet,
        ProjectGetInput,
        project_get::{Project, Update},
    },
};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, When, Words,
    checkbox::Checkbox,
    look::over,
    parts::{bare, button, card, column, pointed, quiet, row},
    pick::choice_line,
};

use crate::{
    bits::{place, whose},
    details::conversation,
    fold::{act, fold, way, wrong},
    follow::follow,
    form::{long, written},
    goal::{Goal, Record, zone_name},
    prefs::{HOME, Prefs},
    sources::{Kind, ms},
    suggestions::Suggestions,
    work::{label, model::people},
};
use facts::Facts;

/// How much an update, and each line beside it, may say.
const LONGEST: usize = 4000;

/// Whether the server takes a text this long, which it counts as the page does.
fn is_short(text: &str) -> bool {
    text.encode_utf16().count() <= LONGEST
}
const HEALTHS: [&str; 3] = ["onTrack", "atRisk", "offTrack"];

/// The words of a health, in the color they have.
fn sign(health: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let tone = match health {
        "atRisk" => paint.warning,
        "offTrack" => paint.error,
        _ => paint.success,
    };
    div()
        .flex_none()
        .px(px(10.))
        .py(px(2.))
        .rounded_full()
        .bg(over(tone, 0.1, paint.surface))
        .text_color(tone)
        .font_weight(MEDIUM)
        .child(cx.text(&format!("projects.updates.{health}")))
}
/// The health an update is offered with. It has to be chosen where what was said last no longer fits.
fn offered(facts: &Facts, last: &str, is_warned: bool) -> Option<String> {
    let closing = facts.open == 0 && facts.finished > 0;
    let is_open = if last == HEALTHS[0] {
        is_warned
    } else {
        closing && !is_warned
    };
    (!is_open).then(|| last.to_owned())
}

/// An update that is being written, and what it was begun with.
struct Draft {
    version: i64,
    facts: Facts,
    edited: bool,
    health: Option<String>,
    /// The tasks that leave the queue with it.
    with: Vec<String>,
}
/// Why an update was not shared.
enum Failure {
    Changed,
    Call(CallError),
}

pub struct Updates {
    goal: Entity<Goal>,
    prefs: Entity<Prefs>,
    suggestions: Entity<Suggestions>,
    /// What stands out as a risk on the page around this, and whether that is known already.
    risk: Option<SharedString>,
    ready: bool,
    draft: Option<Draft>,
    text: Entity<TextareaState>,
    next: Entity<InputState>,
    help: Entity<InputState>,
    /// Whether the two lines beside the text are unfolded, and whether every update is listed.
    says_more: bool,
    lists_all: bool,
    assists: bool,
    busy: bool,
    error: Option<SharedString>,
    _heard: Vec<Subscription>,
}
impl Updates {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let words = cx.text("projects.collab.progress");
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 12)
                .placeholder(words)
        });
        let mut line = |id: &str, cx: &mut Context<Self>| {
            let words = cx.text(id);
            cx.new(|cx| {
                let field = InputState::new(window, cx).validate(|text, _| is_short(text));
                field.placeholder(words)
            })
        };
        let next = line("projects.summary.next", cx);
        let help = line("projects.updates.help", cx);
        let prefs = cx.new(|cx| Prefs::new(HOME, cx));
        let heard = vec![
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
            cx.subscribe(&text, |this: &mut Self, _, event, cx| {
                if let (InputEvent::Change, Some(draft)) = (event, &mut this.draft) {
                    draft.edited = true;
                    cx.notify();
                }
            }),
        ];
        cx.usable(ProgressDraft::ID, |this: &mut Self, is_there, cx| {
            this.assists = is_there;
            cx.notify();
        });
        Self {
            suggestions: cx.new(|cx| Suggestions::new(goal.clone(), window, cx)),
            goal,
            prefs,
            risk: None,
            ready: false,
            draft: None,
            text,
            next,
            help,
            says_more: false,
            lists_all: false,
            assists: false,
            busy: false,
            error: None,
            _heard: heard,
        }
    }
    /// Takes the risk that stands on the page, and whether everything it is made of was read.
    pub fn warn(&mut self, risk: Option<SharedString>, ready: bool, cx: &mut Context<Self>) {
        if self.risk != risk || self.ready != ready {
            (self.risk, self.ready) = (risk, ready);
            cx.notify();
        }
    }
    fn version(record: &Project) -> i64 {
        record.progress.as_ref().map_or(0, |known| known.version)
    }
    fn pending(record: &Project) -> Vec<String> {
        let all = record.progress.iter().flat_map(|known| &known.pending);
        let mut ids: Vec<String> = vec![];
        for one in all {
            if !ids.contains(&one.task_id) {
                ids.push(one.task_id.clone());
            }
        }
        ids
    }
    /// What the numbers say in words.
    fn automatic(record: &Project, facts: &Facts, cx: &App) -> String {
        let said = [
            ("done", facts.completed.into()),
            ("total", (facts.completed + facts.open).into()),
            ("open", facts.open.into()),
            ("late", facts.overdue.into()),
        ];
        let mut lines = vec![cx.text_with("projects.collab.facts", &said)];
        if facts.waiting > 0 {
            let count = [("count", facts.waiting.into())];
            lines.push(cx.text_with("projects.collab.waiting", &count));
        }
        if !facts.is_first(record) {
            lines.push(Self::since(facts, cx));
        }
        lines.join("\n")
    }
    fn since(facts: &Facts, cx: &App) -> SharedString {
        let done = [("done", facts.finished.into())];
        cx.text_with("projects.collab.since", &done)
    }
    /// Puts text that nobody typed into the form.
    fn put(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.draft.as_ref().is_some_and(|draft| draft.edited);
        self.text
            .update(cx, |field, cx| field.set_value(text, window, cx));
        // The field tells of the change once this is over.
        let this = cx.entity();
        cx.defer(move |cx| {
            this.update(cx, |this, cx| {
                if let Some(draft) = &mut this.draft {
                    draft.edited = was;
                    cx.notify();
                }
            });
        });
    }
    /// Begins an update, or takes the newest numbers into the one that is being written.
    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.goal.read(cx).ready() else {
            return;
        };
        let (facts, pending) = (Facts::of(&record), Self::pending(&record));
        let version = Self::version(&record);
        let words = Self::automatic(&record, &facts, cx);
        let is_new = self.draft.is_none();
        let draft = match self.draft.take() {
            // What came in since needs a decision of its own; the wording and the earlier ones stay.
            Some(mut draft) => {
                draft.with.retain(|id| pending.contains(id));
                Draft {
                    version,
                    facts,
                    ..draft
                }
            }
            None => Draft {
                version,
                facts,
                edited: false,
                health: None,
                with: pending,
            },
        };
        let rewrites = !draft.edited;
        self.draft = Some(draft);
        self.error = None;
        if rewrites {
            self.put(words, window, cx);
        }
        if is_new {
            self.text.update(cx, |text, cx| text.focus(window, cx));
        }
        cx.notify();
    }
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.draft, self.error) = (None, None);
        self.text
            .update(cx, |text, cx| text.set_value("", window, cx));
        for line in [&self.next, &self.help] {
            line.update(cx, |line, cx| line.set_value("", window, cx));
        }
        cx.notify();
    }
    /// Asks the model for the words, from the numbers alone.
    fn assist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.draft.as_ref().map(|draft| draft.version) else {
            return;
        };
        if self.busy {
            return;
        }
        let input = ProgressDraftInput {
            project_id: self.goal.read(cx).id.clone(),
            version,
        };
        (self.busy, self.error) = (true, None);
        cx.notify();
        cx.call_in::<ProgressDraft>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => this.put(answer.text, window, cx),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    fn publish(&mut self, health: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.as_ref().filter(|_| !self.busy) else {
            return;
        };
        let id = self.goal.read(cx).id.clone();
        let read = ProjectGetInput {
            project_id: id.clone(),
            schedule_zone: zone_name(cx),
            ..Default::default()
        };
        let line = |line: &Entity<InputState>| Some(line.read(cx).value().to_string());
        let input = api::ProgressChangeInput {
            action: "publish".into(),
            project_id: id,
            version: draft.version,
            text: Some(self.text.read(cx).value().to_string()),
            next: line(&self.next),
            help: line(&self.help),
            health: Some(health),
            tasks: Some(draft.with.clone()),
            confirm: Some(true),
            ..Default::default()
        };
        let (version, facts) = (draft.version, draft.facts.clone());
        (self.busy, self.error) = (true, None);
        cx.notify();
        // Tasks can change without a new version of the progress, also while nothing was heard of them.
        let work = move |api: Api| {
            let latest = api.call::<ProjectGet>(&read).map_err(Failure::Call)?;
            if Self::version(&latest) != version || Facts::of(&latest) != facts {
                return Err(Failure::Changed);
            }
            let shared = api.call::<ProgressChange>(&input);
            shared.map(|_| ()).map_err(Failure::Call)
        };
        cx.work_in(window, work, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(()) => this.close(window, cx),
                Err(Failure::Changed) => this.error = Some(label("unsaved", cx)),
                Err(Failure::Call(error)) => this.error = Some(cx.problem(&error)),
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
    }

    fn draw_head(&self, record: &Project, manages: bool, cx: &mut Context<Self>) -> Div {
        let write = (manages && self.draft.is_none()).then(|| {
            button("write-update")
                .primary()
                .label(cx.text("projects.updates.compose"))
                .on_click(cx.listener(|this, _, window, cx| this.write(window, cx)))
                .named("write-update")
        });
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(MEDIUM)
                    .child(cx.text("projects.collab.progress")),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(follow(&self.prefs, &record.id, "project", &record.id, cx))
                    .children(write),
            )
    }
    /// The tasks whose people said how they go, each with the messages it was said in.
    fn draw_pending(&self, record: &Project, cx: &mut Context<Self>) -> Option<Div> {
        let pending = Self::pending(record);
        let tasks = record.bindings.iter();
        let tasks = tasks.filter(|one| one.resource.r#type == Kind::Task.resource().0);
        let tasks = tasks.filter(|one| pending.contains(&one.resource.id));
        let tasks = tasks.collect::<Vec<_>>();
        if tasks.is_empty() {
            return None;
        }
        let progress = record.progress.as_ref();
        let lines = tasks.iter().map(|one| {
            let id = one.resource.id.clone();
            let title = one.title.clone().unwrap_or_default();
            let tick = self.draft.as_ref().map(|draft| {
                let held = id.clone();
                let tick = Checkbox::new(SharedString::from(format!("with {id}")))
                    .checked(draft.with.contains(&id))
                    .aria_label(title.clone())
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        let Some(draft) = &mut this.draft else {
                            return;
                        };
                        draft.with.retain(|one| *one != held);
                        if *on {
                            draft.with.push(held.clone());
                        }
                        cx.notify();
                    }));
                pointed(tick, format!("with {title}"))
            });
            let thread = record.threads.iter().flatten();
            let thread = thread.clone().find(|thread| thread.task_id == id);
            let said = progress.iter().flat_map(|known| &known.pending);
            let said = said.filter(|one| one.task_id == id);
            let said = said.filter_map(|one| one.message.as_deref());
            let said = said.filter_map(|message| {
                let thread = thread?;
                Some(conversation(
                    &thread.conversation,
                    Some(&thread.root),
                    Some(message),
                ))
            });
            let words = cx.text("projects.communication.open");
            let said = said.enumerate().map(|(at, to)| {
                let words = match at {
                    0 => words.to_string(),
                    _ => format!("{words} {}", at + 1),
                };
                let name = format!("said {} {title}", at + 1);
                way(name, words, to, cx)
            });
            let said = said.collect::<Vec<_>>();
            let to = place(&record.id, "progress").with("task", id);
            row()
                .flex_wrap()
                .gap(px(8.))
                .min_h(px(32.))
                .children(tick)
                .child(way(format!("pending {title}"), title.clone(), to, cx))
                .child(div().flex_1())
                .children(said)
        });
        let words = cx.text("projects.pulse.pending");
        let head = quiet(format!("{words} \u{b7} {}", tasks.len()), cx);
        Some(
            column()
                .mt(px(12.))
                .child(head.font_weight(MEDIUM))
                .children(lines),
        )
    }
    fn draw_warning(&self, title: SharedString, words: SharedString, cx: &App) -> Div {
        let paint = cx.paint();
        div()
            .px(px(14.))
            .py(px(12.))
            .rounded(px(10.))
            .border_l(px(3.))
            .border_color(paint.warning)
            .bg(paint.surface_container_low)
            .text_size(px(13.))
            .child(div().font_weight(MEDIUM).child(title))
            .child(div().child(words))
    }
    fn draw_stale(&self, record: &Project, facts: &Facts, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let said = [
            ("high", facts.high_priority_open.into()),
            ("parents", facts.parents_with_open_children.into()),
        ];
        let again = act("update-refresh", cx.text("projects.panel.refresh"), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.write(window, cx)));
        row()
            .relative()
            .flex_wrap()
            .gap(px(12.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(10.))
            .border_l(px(3.))
            .border_color(paint.warning)
            .bg(paint.surface_container_low)
            .child(
                column()
                    .flex_1()
                    .min_w(px(240.))
                    .child(cx.text("projects.collab.changed"))
                    .child(quiet(Self::automatic(record, facts, cx), cx))
                    .child(quiet(
                        cx.text_with("projects.collab.openBreakdown", &said),
                        cx,
                    )),
            )
            .child(again.named("update-refresh"))
            .named("update-stale")
            .into_any_element()
    }
    fn draw_form(
        &self,
        record: &Project,
        facts: &Facts,
        draft: &Draft,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stale = draft.version != Self::version(record) || draft.facts != *facts;
        let text = self.text.read(cx).value();
        let is_wrong = text.trim().is_empty() || !is_short(&text);
        let assist = (self.assists && (!draft.edited || self.text.read(cx).value().is_empty()))
            .then(|| {
                let words = if self.busy {
                    "projects.loading"
                } else {
                    "projects.collab.assist"
                };
                let assist = act("update-assist", cx.text(words), cx)
                    .disabled(self.busy || stale || !self.ready)
                    .on_click(cx.listener(|this, _, window, cx| this.assist(window, cx)));
                row().child(assist.named("update-assist"))
            });
        let late = [("count", facts.overdue.into())];
        let late = (facts.overdue > 0).then(|| cx.text_with("projects.collab.late", &late));
        let warning = self.risk.clone().or(late);
        let last = record.progress.iter().flat_map(|known| &known.updates);
        let last = last.last().map_or(HEALTHS[0], |last| last.health.as_str());
        let health = draft.health.clone();
        let health = health.or_else(|| offered(facts, last, warning.is_some()));
        let warning = warning
            .map(|words| self.draw_warning(cx.text("projects.collab.reviewRisk"), words, cx));
        let this = cx.entity();
        let turn = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.says_more = !this.says_more;
                cx.notify();
            });
        };
        let words = format!(
            "{} \u{b7} {}",
            cx.text("projects.summary.next"),
            cx.text("projects.updates.help")
        );
        let more = fold("update-more", words, self.says_more, turn, cx)
            .text_color(cx.paint().primary)
            .named("update-more");
        let lines = self.says_more.then(|| {
            [
                written(&self.next, "update-next", self.busy, cx).into_any_element(),
                written(&self.help, "update-help", self.busy, cx).into_any_element(),
            ]
        });
        let unsaid = (String::new(), cx.text("projects.collab.chooseHealth"), true);
        let choices = HEALTHS.map(|one| {
            let words = cx.text(&format!("projects.updates.{one}"));
            (one.to_owned(), words, false)
        });
        let choices = health
            .is_none()
            .then_some(unsaid)
            .into_iter()
            .chain(choices);
        let this = cx.entity();
        let choose = move |health: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                if let Some(draft) = &mut this.draft {
                    draft.health = Some(health);
                    cx.notify();
                }
            });
        };
        let value = health.clone().unwrap_or_default();
        let title = cx.text("projects.updates.health");
        let choice = choice_line(
            "update-health",
            title,
            &value,
            choices.collect(),
            self.busy,
            choose,
        );
        let holds = self.busy || is_wrong || stale || health.is_none() || !self.ready;
        let share = button("update-publish")
            .primary()
            .label(cx.text("projects.collab.publish"))
            .disabled(holds)
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(health) = health.clone() {
                    this.publish(health, window, cx);
                }
            }));
        let cancel = bare(button("update-cancel"), cx)
            .label(label("cancel", cx))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
        column()
            .relative()
            .gap(px(14.))
            .mt(px(14.))
            .child(quiet(cx.text("projects.collab.audience"), cx))
            .children(stale.then(|| self.draw_stale(record, facts, cx)))
            .child(long(&self.text, "update-text", self.busy, cx))
            .children(assist)
            .child(
                column()
                    .gap(px(8.))
                    .child(more)
                    .children(lines.into_iter().flatten()),
            )
            .children(warning)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(div().w(px(180.)).child(choice))
                    .child(cancel.named("update-cancel"))
                    .child(share.named("update-publish")),
            )
            .children(self.error.clone().map(|words| wrong(words, cx)))
            .named("update-form")
            .into_any_element()
    }
    fn draw_update(&self, record: &Project, update: &Update, at: usize, cx: &App) -> Div {
        let paint = cx.paint();
        let all = people(record);
        let name = all.iter().find(|(id, _)| *id == update.author);
        let name = name.map(|(_, name)| name.clone());
        let name = name.unwrap_or_else(|| cx.text("projects.summary.member").to_string());
        let more = |title: &str, words: &Option<String>| {
            let words = words.as_deref().filter(|words| !words.is_empty())?;
            Some(div().child(format!("{} \u{b7} {words}", cx.text(title))))
        };
        column()
            .gap(px(4.))
            .mt(px(if at == 0 { 6. } else { 14. }))
            .when(at > 0, |line| {
                line.pt(px(14.))
                    .border_t_1()
                    .border_color(paint.outline_variant)
            })
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .child(sign(&update.health, cx))
                    .child(whose("author", (&update.author, &name), None, 20., cx))
                    .child(quiet(cx.long(ms(&update.at).unwrap_or_default()), cx)),
            )
            .child(div().child(SharedString::from(update.text.clone())))
            .children(more("projects.summary.next", &update.next))
            .children(more("projects.updates.help", &update.help))
    }
    fn draw_shared(&self, record: &Project, cx: &mut Context<Self>) -> Option<Div> {
        let updates = record.progress.as_ref().map(|known| &known.updates)?;
        if updates.is_empty() {
            return None;
        }
        let most = if self.lists_all { usize::MAX } else { 1 };
        let lines = updates.iter().rev().take(most).enumerate();
        let lines = lines.map(|(at, update)| self.draw_update(record, update, at, cx));
        let lines = lines.collect::<Vec<_>>();
        let turn = (updates.len() > 1).then(|| {
            let words = if self.lists_all {
                "projects.collab.latest"
            } else {
                "projects.collab.all"
            };
            let turn =
                act("updates-all", cx.text(words), cx).on_click(cx.listener(|this, _, _, cx| {
                    this.lists_all = !this.lists_all;
                    cx.notify();
                }));
            row().mt(px(8.)).child(turn.named("updates-all"))
        });
        Some(
            column()
                .mt(px(16.))
                .pt(px(14.))
                .border_t_1()
                .border_color(cx.paint().outline_variant)
                .child(
                    div()
                        .font_weight(MEDIUM)
                        .child(cx.text("projects.collab.shared")),
                )
                .children(lines)
                .children(turn),
        )
    }
}
impl Render for Updates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(record) = self.goal.read(cx).ready() else {
            return column();
        };
        let facts = Facts::of(&record);
        let manages = record.manages() && record.active();
        let live = self.draft.is_none().then(|| {
            quiet(
                if facts.is_first(&record) {
                    cx.text("projects.collab.auto")
                } else {
                    Self::since(&facts, cx)
                },
                cx,
            )
        });
        let form = self.draft.as_ref().filter(|_| manages);
        let form = form.map(|draft| self.draw_form(&record, &facts, draft, cx));
        let pending = manages.then(|| self.draw_pending(&record, cx)).flatten();
        let block = card(cx)
            .relative()
            .p(px(20.))
            .child(self.draw_head(&record, manages, cx))
            .children(live)
            .children(pending)
            .children(form)
            .children(self.draw_shared(&record, cx))
            .named("updates");
        let below = record.editable().then(|| self.suggestions.clone());
        column().gap(px(16.)).child(block).children(below)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_health_is_offered_until_the_numbers_speak_against_it() {
        let mut facts = Facts {
            open: 2,
            ..Facts::default()
        };
        assert_eq!(
            offered(&facts, "onTrack", false).as_deref(),
            Some("onTrack")
        );
        assert_eq!(offered(&facts, "onTrack", true), None);
        assert_eq!(offered(&facts, "atRisk", true).as_deref(), Some("atRisk"));
        // Once all is done nothing is at risk any more, and somebody has to say so.
        (facts.open, facts.finished) = (0, 1);
        assert_eq!(offered(&facts, "atRisk", false), None);
        assert_eq!(offered(&facts, "atRisk", true).as_deref(), Some("atRisk"));
    }
}
