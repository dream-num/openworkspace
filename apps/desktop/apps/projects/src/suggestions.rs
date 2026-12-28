//! What a project calls for: tasks that are late or wait for another, a task out of the last progress, a weekly report,
//! and tasks out of what was talked about. The page's part is `Suggestions` in `ProjectIntake.tsx`; it stands under the
//! progress on the overview.

mod weekly;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::{
    Capability,
    projects::{
        ProgressDraft,
        project_get::{Project, Update},
        project_report_generate::Report,
    },
};
use ows_client::Api;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Words, Workspace, loading,
    parts::{button, column, input, quiet, row},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    bits::place,
    fold::{act, fold, way, wrong},
    goal::{Goal, Record, ReportGenerate},
    intake::{Idea, Proposal},
    sources::{Item, PROJECT},
    work::label,
};
use weekly::Weekly;

/// How many tasks that call for something are listed at first.
const FEW: usize = 5;

/// A task that is late, or that waits for one that is not done.
#[derive(Clone, Debug, PartialEq)]
struct Delayed {
    id: String,
    title: String,
    is_late: bool,
}
fn delayed(goal: &Project, tasks: &[Item]) -> Vec<Delayed> {
    let open = tasks.iter().filter(|task| task.status == "open");
    let open = open.collect::<Vec<_>>();
    let plan = goal.plan();
    let waits = |id: &str| {
        let mut before = plan.dependencies.iter().filter(|link| link.after == id);
        before.any(|link| open.iter().any(|task| task.id == link.before))
    };
    let all = open.iter().filter(|task| task.overdue || waits(&task.id));
    all.map(|task| Delayed {
        id: task.id.clone(),
        title: task.title.clone(),
        is_late: task.overdue,
    })
    .collect()
}
/// The last progress, where it calls for a task. That a project was not on its way once is no reason alone.
fn concern(goal: &Project) -> Option<(Update, String)> {
    let last = goal.progress.as_ref()?.updates.last()?;
    let said = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let wanted = said(&last.next).or(said(&last.help))?;
    (last.health != "onTrack" && goal.active()).then(|| (last.clone(), wanted))
}
/// The minutes a link leads to, or what was written where it is none.
fn minutes_of(text: &str) -> Option<String> {
    let text = text.trim();
    let link = text.find("#/meet/minutes/").map(|at| &text[at..]);
    let named = link.and_then(|link| Route::parse(link, ""));
    let named = named.and_then(|route| route.part(2).map(str::to_owned));
    named.or_else(|| Some(text.to_owned()).filter(|text| !text.is_empty()))
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Action {
    title: String,
    href: String,
    quote: String,
    source: Option<Value>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Actions {
    actions: Vec<Action>,
}
/// The parts that unfold.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Task,
    Weekly,
    Suggest,
}

pub struct Suggestions {
    goal: Entity<Goal>,
    minutes: Entity<InputState>,
    /// What is unfolded.
    shown: Vec<Part>,
    lists_all: bool,
    /// Whether a model can be asked, and whether a flow can be made.
    assists: bool,
    weekly: Option<Entity<Weekly>>,
    /// The task out of the last progress, by the progress.
    follow: Option<(String, Entity<Proposal>)>,
    found: Option<Vec<Entity<Proposal>>>,
    report: Option<Report>,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
impl Suggestions {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.updates.minutes");
        let minutes = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.subscribe(&minutes, |this: &mut Self, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.found = None;
                    cx.notify();
                }
            }),
        ];
        // It is known to be there only while there is a model to ask, and the assistant is on.
        cx.usable(ProgressDraft::ID, |this: &mut Self, is_there, cx| {
            this.assists = is_there;
            if let Some(weekly) = &this.weekly {
                weekly.update(cx, |weekly, cx| weekly.assist(is_there, cx));
            }
            cx.notify();
        });
        if Workspace::of(cx).has("automation") {
            cx.usable("automation.flow.create", |this: &mut Self, is_there, cx| {
                if is_there {
                    let (goal, assists) = (this.goal.clone(), this.assists);
                    this.weekly = Some(cx.new(|_| Weekly::new(goal, assists)));
                    cx.notify();
                }
            });
        }
        Self {
            goal,
            minutes,
            shown: vec![],
            lists_all: false,
            assists: false,
            weekly: None,
            follow: None,
            found: None,
            report: None,
            busy: false,
            error: None,
            _heard: heard,
        }
    }
    fn write_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let input = json!({
            "projectId": self.goal.read(cx).id, "format": "doc", "useModel": self.assists,
            "purpose": "progress", "weekly": true,
        });
        (self.busy, self.error) = (true, None);
        cx.notify();
        cx.call_in::<ReportGenerate>(window, input, |this, answer, _, cx| {
            this.busy = false;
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
    fn suggest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let mut input = json!({ "projectId": self.goal.read(cx).id });
        if let Some(minutes) = minutes_of(&self.minutes.read(cx).value()) {
            input["summary"] = minutes.into();
        }
        (self.busy, self.error, self.found) = (true, None, None);
        cx.notify();
        let ask = move |api: Api| api.call_value(&format!("{PROJECT}.actions"), &input);
        cx.work_in(window, ask, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    let found = serde_json::from_value::<Actions>(answer).unwrap_or_default();
                    let found = found.actions.into_iter().map(|one| {
                        let idea = Idea {
                            title: one.title,
                            quote: one.quote,
                            to: Route::parse(&one.href, ""),
                            source: one.source,
                        };
                        let goal = this.goal.clone();
                        cx.new(|cx| Proposal::new(goal, idea, window, cx))
                    });
                    this.found = Some(found.collect());
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    /// The task the last progress calls for. What is written in it stays until there is a newer one.
    fn follow(
        &mut self,
        (last, title): (Update, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.follow.as_ref().is_none_or(|(id, _)| *id != last.id) {
            let project = self.goal.read(cx).id.clone();
            let idea = Idea {
                title,
                quote: last.text,
                to: Some(place(&project, "overview")),
                source: Some(json!({
                    "type": PROJECT, "id": project, "anchor": { "kind": "update", "id": last.id },
                })),
            };
            let goal = self.goal.clone();
            let made = cx.new(|cx| Proposal::new(goal, idea, window, cx));
            self.follow = Some((last.id, made));
        }
        let made = self.follow.as_ref().map(|(_, made)| made.clone());
        div().children(made).into_any_element()
    }
    fn draw_part(
        &self,
        (part, name): (Part, &'static str),
        words: SharedString,
        body: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_shown = self.shown.contains(&part);
        let this = cx.entity();
        let turn = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                match this.shown.iter().position(|one| *one == part) {
                    Some(at) => {
                        this.shown.remove(at);
                    }
                    None => this.shown.push(part),
                }
                cx.notify();
            });
        };
        let paint = cx.paint();
        let line = fold(name, words, is_shown, turn, cx).text_color(paint.primary);
        column()
            .gap(px(12.))
            .pt(px(12.))
            .pb(px(4.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(line.named(name))
            .children(body.filter(|_| is_shown))
    }
    fn draw_weekly(&self, record: &Project, cx: &mut Context<Self>) -> AnyElement {
        let bare = (!self.assists).then(|| quiet(cx.text("projects.head.template"), cx));
        let keeps = record.keeps().map(|is_held| {
            let words = if is_held {
                "projects.head.protected"
            } else {
                "projects.head.retention"
            };
            quiet(cx.text(words), cx)
        });
        let write = button("weekly-report")
            .primary()
            .label(cx.text("projects.updates.weekly"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.write_report(window, cx)));
        let made = self.report.as_ref().map(|report| {
            let said = if !self.assists {
                "projects.head.templateResult"
            } else if report.model_fallback == Some(true) {
                "projects.head.fallback"
            } else {
                "projects.head.aiResult"
            };
            let to = Route::parse(&report.href, "");
            let words = cx.text("projects.head.open");
            row()
                .flex_wrap()
                .gap(px(6.))
                .children(to.map(|to| way("weekly-open", words, to, cx)))
                .child(quiet(cx.text(said), cx))
        });
        column()
            .gap(px(10.))
            .children(bare)
            .children(keeps)
            .child(row().child(write.named("weekly-report")))
            .children(made)
            .children(self.weekly.clone())
            .into_any_element()
    }
    fn draw_suggest(&self, cx: &mut Context<Self>) -> AnyElement {
        let find = act("suggest-find", cx.text("projects.updates.suggest"), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.suggest(window, cx)));
        let none = self.found.as_ref().is_some_and(Vec::is_empty);
        let none = none.then(|| quiet(cx.text("projects.summary.noAction"), cx));
        column()
            .gap(px(10.))
            .child(quiet(cx.text("projects.updates.sources"), cx))
            .child(
                div()
                    .relative()
                    .child(input(&self.minutes, cx).disabled(self.busy))
                    .named("suggest-minutes"),
            )
            .child(row().child(find.named("suggest-find")))
            .children(self.found.iter().flatten().cloned())
            .children(none)
            .into_any_element()
    }
}
impl Render for Suggestions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(record) = self.goal.read(cx).ready() else {
            return column();
        };
        let tasks = self.goal.read(cx).tasks(cx);
        let (delayed, concern) = (delayed(&record, &tasks), concern(&record));
        if delayed.is_empty() && concern.is_none() && !record.active() {
            return column();
        }
        let head = (!delayed.is_empty() || concern.is_some()).then(|| {
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(MEDIUM)
                .child(cx.text("projects.updates.attention"))
        });
        let most = if self.lists_all { usize::MAX } else { FEW };
        let lines = delayed.iter().take(most).map(|task| {
            let to = place(&record.id, "progress").with("task", task.id.clone());
            let why = if task.is_late {
                label("late", cx)
            } else {
                cx.text("projects.plan.blocked")
            };
            let name = format!("delayed {}", task.title);
            row()
                .flex_wrap()
                .justify_between()
                .gap_x(px(16.))
                .py(px(4.))
                .child(way(name, task.title.clone(), to, cx))
                .child(quiet(why, cx).flex_none())
        });
        let lines = lines.collect::<Vec<_>>();
        let more = (delayed.len() > FEW && !self.lists_all).then(|| {
            let more = act("delayed-more", label("more", cx), cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.lists_all = true;
                    cx.notify();
                },
            ));
            row().child(more.named("delayed-more"))
        });
        let help = concern.as_ref().and_then(|(last, _)| last.help.clone());
        let help = help.filter(|help| !help.is_empty());
        let help = help.map(|help| div().child(SharedString::from(help)));
        let tools = record.editable().then(|| {
            let follow = concern.map(|concern| {
                let words = cx.text("projects.summary.action");
                let body = self.follow(concern, window, cx);
                self.draw_part((Part::Task, "suggest-task"), words, Some(body), cx)
            });
            let weekly = Some(self.draw_weekly(&record, cx));
            let words = cx.text("projects.updates.weekly");
            let weekly = self.draw_part((Part::Weekly, "weekly"), words, weekly, cx);
            let suggest = self.assists.then(|| {
                let words = cx.text("projects.updates.suggest");
                let body = Some(self.draw_suggest(cx));
                self.draw_part((Part::Suggest, "suggest"), words, body, cx)
            });
            let bar = || div().relative().h(px(4.)).child(loading::Bar::default());
            column()
                .gap(px(10.))
                .children(follow)
                .child(weekly)
                .children(suggest)
                .children(self.busy.then(bar))
                .children(self.error.clone().map(|words| wrong(words, cx)))
        });
        column()
            .relative()
            .gap(px(8.))
            .children(head)
            .children(lines)
            .children(more)
            .children(help)
            .children(tools)
            .named("suggestions")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::projects::project_get::Dependency;

    fn task(id: &str, status: &str, overdue: bool) -> Item {
        let zone = jiff::tz::TimeZone::UTC;
        Item {
            status: status.into(),
            overdue,
            ..crate::sources::task(id, id, &Value::Null, &zone)
        }
    }

    #[test]
    fn what_is_late_or_waits_for_an_open_task_calls_for_something() {
        let mut goal = Project::default();
        let link = |before: &str, after: &str| Dependency {
            before: before.into(),
            after: after.into(),
        };
        let plan = goal.plan.get_or_insert_default();
        plan.dependencies = vec![link("a", "b"), link("c", "d")];
        let tasks = [
            task("a", "open", false),
            task("b", "open", false),
            task("c", "done", false),
            task("d", "open", false),
            task("e", "open", true),
            task("f", "done", true),
        ];
        let found = delayed(&goal, &tasks);
        let said = found.iter().map(|one| (one.id.as_str(), one.is_late));
        assert_eq!(said.collect::<Vec<_>>(), [("b", false), ("e", true)]);
    }

    #[test]
    fn only_a_last_progress_that_asks_for_something_calls_for_a_task() {
        let mut goal = Project {
            state: "active".into(),
            ..Project::default()
        };
        assert!(concern(&goal).is_none());
        let progress = goal.progress.get_or_insert_default();
        progress.updates = vec![Update {
            health: "atRisk".into(),
            ..Update::default()
        }];
        assert!(concern(&goal).is_none());
        let say = |goal: &mut Project, health: &str| {
            let last = &mut goal.progress.get_or_insert_default().updates[0];
            last.health = health.into();
            last.help = Some("A second pair of eyes".into());
        };
        say(&mut goal, "atRisk");
        assert_eq!(
            concern(&goal).map(|(_, title)| title).as_deref(),
            Some("A second pair of eyes")
        );
        say(&mut goal, "onTrack");
        assert!(concern(&goal).is_none());
    }

    #[test]
    fn minutes_are_taken_out_of_their_link() {
        let link = "https://work.example/#/meet/minutes/a%20b?tab=notes";
        assert_eq!(minutes_of(link).as_deref(), Some("a b"));
        assert_eq!(minutes_of(" abc ").as_deref(), Some("abc"));
        assert_eq!(minutes_of("  "), None);
    }
}
