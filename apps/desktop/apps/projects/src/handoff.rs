//! What has to be there before a task may go to its next stage, and what waits for it when it takes longer.

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, Subscription, Task,
    Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use ows_api::projects::{
    WorkCheck, WorkCheckInput, WorkCheckOutput, WorkQuery, WorkQueryInput, WorkQueryOutput,
    project_get::{Gate, Project, Stage},
    work_query,
};
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, Words,
    fields::{Offer, select},
    loading,
    parts::{column, quiet, row, symbol},
};

use crate::{
    bits::{whose, zoned_time},
    fold::{act, fold, way, wrong},
    sources::ms,
    work::{Work, label, model::Put, tone::dot},
};

/// The rules a task meets on its way, those of all tasks among them.
fn gates_of(gates: &[Gate], task: &str) -> Vec<Gate> {
    let fits = |gate: &&Gate| {
        gate.task_id
            .as_deref()
            .is_none_or(|id| id.is_empty() || id == task)
    };
    gates.iter().filter(fits).cloned().collect()
}
/// The stages a task can go to that ask for something.
fn stages_of(stages: &[Stage], gates: &[Gate], now: Option<&str>) -> Vec<Stage> {
    let asks = |stage: &&Stage| {
        Some(stage.id.as_str()) != now && gates.iter().any(|gate| gate.stage == stage.id)
    };
    stages.iter().filter(asks).cloned().collect()
}
/// What the check calls a reason, and the text for it.
fn words_of(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "path" => "path",
        "fields" => "fieldsNeeded",
        "file" => "fileNeeded",
        "approval" => "approvalNeeded",
        "dependencies" => "dependenciesNeeded",
        "version" => "versionNeeded",
        "restricted" => "restricted",
        _ => return None,
    })
}
/// The ground both stand on, between the parts of the details.
fn ground(cx: &App) -> Div {
    column()
        .gap(px(8.))
        .px(px(16.))
        .py(px(14.))
        .rounded(px(14.))
        .bg(cx.paint().surface_tonal)
        .text_size(px(13.))
}

pub struct Handoff {
    work: Entity<Work>,
    id: String,
    choice: Option<String>,
    /// What was asked: the stage, and which version of the project.
    asked: Option<(String, i64)>,
    answer: Loaded<WorkCheckOutput>,
    _heard: Subscription,
}
impl Handoff {
    pub fn new(work: Entity<Work>, id: &str, cx: &mut Context<Self>) -> Self {
        let mut handoff = Self {
            _heard: cx.observe(&work, |this, _, cx| this.look(cx)),
            work,
            id: id.into(),
            choice: None,
            asked: None,
            answer: Loaded::Waiting,
        };
        handoff.look(cx);
        handoff
    }
    fn found(&self, cx: &App) -> Option<(Vec<Gate>, Vec<Stage>, String)> {
        let work = self.work.read(cx);
        let item = work.task(&self.id)?;
        let gates = gates_of(work.table.gates.as_deref().unwrap_or_default(), &self.id);
        let now = work.model.values(item, "stage").into_iter().next();
        let stages = stages_of(&work.table.stages, &gates, now.as_deref());
        let chosen = stages
            .iter()
            .find(|stage| Some(&stage.id) == self.choice.as_ref())
            .or(stages.first())?
            .id
            .clone();
        Some((gates, stages, chosen))
    }
    /// Asks again once the stage or the project is another.
    fn look(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let found = self.found(cx);
        let version = self.work.read(cx).current.version;
        let asks = found.map(|(_, _, stage)| (stage, version));
        if self.asked != asks {
            self.asked = asks;
            self.ask(cx);
        }
    }
    fn ask(&mut self, cx: &mut Context<Self>) {
        let Some(asked) = self.asked.clone() else {
            return;
        };
        self.answer = Loaded::Waiting;
        let input = WorkCheckInput {
            project_id: self.work.read(cx).current.id.clone(),
            task_id: self.id.clone(),
            stage: asked.0.clone(),
        };
        cx.call::<WorkCheck>(input, move |this, answer, _| {
            if this.asked.as_ref() == Some(&asked) {
                this.answer.take(answer);
            }
        });
        cx.notify();
    }

    fn draw_reasons(
        &self,
        found: &WorkCheckOutput,
        gates: &[Gate],
        stage: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let work = self.work.read(cx);
        let (goal, model) = (&work.current, &work.model);
        let has = |reason: &str| found.reasons.iter().any(|one| one == reason);
        let gates = gates.iter().filter(|gate| gate.stage == stage);
        let mut fields = found.fields.clone();
        let mut approvals: Vec<&String> = vec![];
        for gate in gates {
            let file = gate.field.iter().filter(|_| has("file"));
            for field in file {
                if !fields.contains(field) {
                    fields.push(field.clone());
                }
            }
            let approval = gate.approval.iter().filter(|id| *id != "unavailable");
            approvals.extend(
                approval
                    .filter(|id| !approvals.contains(id))
                    .collect::<Vec<_>>(),
            );
        }
        let title = |id: &str| {
            let mut bindings = goal.bindings.iter();
            let one = bindings.find(|one| one.resource.id == id);
            one.and_then(|one| one.title.clone())
                .filter(|title| !title.is_empty())
        };
        let owner = found.owner.as_ref().map(|id| {
            let mut people = model.people.iter();
            let name = people.find(|(one, _)| one == id);
            let name = name.map_or(id.as_str(), |(_, name)| name.as_str());
            row()
                .child(whose("handoff owner", (id, name), None, 20., cx))
                .into_any_element()
        });
        let named = fields
            .iter()
            .map(|id| model.name(id).to_string())
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        let reasons = found.reasons.iter().filter_map(|reason| {
            let bold = ["fields", "file"].contains(&reason.as_str()) && !fields.is_empty();
            let line = row()
                .flex_wrap()
                .gap(px(4.))
                .child(label(words_of(reason)?, cx))
                .children(bold.then(|| div().font_weight(FontWeight::BOLD).child(named.clone())));
            Some(line.into_any_element())
        });
        let blocking = found.blocking.iter().filter_map(|id| {
            let to = Route::of(["tasks", "item", id.as_str()]);
            let title = title(id)?;
            Some(way(format!("blocks {title}"), title, to, cx))
        });
        let approvals = approvals.into_iter().map(|id| {
            let words = title(id).unwrap_or_else(|| cx.text("projects.nav.approvals").into());
            let to = Route::of(["approvals", id.as_str()]);
            way(format!("needs {words}"), words, to, cx)
        });
        let all = owner.into_iter().chain(reasons).chain(blocking);
        all.chain(approvals).collect()
    }
    fn draw_ready(&self, stage: &str, cx: &mut Context<Self>) -> Div {
        let work = self.work.read(cx);
        let moves = work.can_edit().then(|| {
            let (stage, id, work) = (stage.to_owned(), self.id.clone(), self.work.clone());
            act("task-move", label("move", cx), cx)
                .disabled(self.work.read(cx).is_busy(cx))
                .on_click(move |_, window, cx| {
                    work.update(cx, |work, cx| {
                        let (ids, to) = (vec![id.clone()], vec![stage.clone()]);
                        work.change(ids, "stage", to, Put::Stay, None, window, cx, |_, _, _| {});
                    });
                })
                .named("task-move")
        });
        row()
            .gap(px(8.))
            .child(symbol("check").size(px(16.)))
            .child(label("moveReady", cx))
            .children(moves)
    }
}
impl Render for Handoff {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((gates, stages, chosen)) = self.found(cx) else {
            return div().into_any_element();
        };
        let end = if let [only] = stages.as_slice() {
            row()
                .min_w_0()
                .gap(px(8.))
                .child(dot(&only.color, cx))
                .child(div().min_w_0().truncate().says(only.name.clone()))
                .into_any_element()
        } else {
            let offered = stages.iter();
            let offered = offered.map(|stage| Offer::new(&stage.id, stage.name.clone()));
            let this = cx.entity().downgrade();
            let set = move |stage: String, _: &mut Window, cx: &mut App| {
                let _ = this.update(cx, |this, cx| {
                    this.choice = Some(stage);
                    this.look(cx);
                });
            };
            select("handoff-stage", &chosen, offered.collect(), false, set).into_any_element()
        };
        let again = match &self.answer {
            Loaded::Failed(_) => true,
            Loaded::Ready(found) => !found.reasons.is_empty(),
            Loaded::Waiting => false,
        };
        let body: Vec<AnyElement> = match &self.answer {
            Loaded::Waiting => vec![waits().into_any_element()],
            Loaded::Failed(error) => vec![wrong(cx.problem(error), cx).into_any_element()],
            Loaded::Ready(found) => {
                let found = found.clone();
                let mut all = self.draw_reasons(&found, &gates, &chosen, cx);
                if found.reasons.is_empty() {
                    all.push(self.draw_ready(&chosen, cx).into_any_element());
                }
                all
            }
        };
        let again = again.then(|| {
            row().ms(px(-10.)).child(
                act("handoff-again", cx.text("ui.retry"), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
                    .named("handoff-again"),
            )
        });
        ground(cx)
            .relative()
            .child(
                row()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(label("check", cx)),
                    )
                    .child(end),
            )
            .children(body)
            .children(again)
            .named("handoff")
            .into_any_element()
    }
}
/// The bar of what is read, in the place of what it will be.
pub fn waits() -> Div {
    div()
        .relative()
        .h(px(24.))
        .overflow_hidden()
        .child(loading::Bar::default())
        .named("waiting")
}

/// How many are shown at once of what waits for a task.
const PAGE: i64 = 6;

/// What moves with a task: the ones that wait for it, when each would then be done, and the milestones it touches.
pub struct Preview {
    work: Entity<Work>,
    id: String,
    zone: TimeZone,
    end: Option<DateTime>,
    is_open: bool,
    offset: i64,
    version: i64,
    answer: Loaded<WorkQueryOutput>,
    /// It waits a moment, as the end is chosen in several steps.
    _soon: Option<Task<()>>,
    _heard: Subscription,
}
fn waits_for(goal: &Project, task: &str) -> bool {
    let links = goal.plan.iter().flat_map(|plan| &plan.dependencies);
    links.into_iter().any(|link| link.before == task)
}
/// An end as the clock of the task says it, as a moment.
fn moment(end: DateTime, zone: &TimeZone) -> Option<String> {
    let at: Timestamp = end.to_zoned_datetime(zone.clone()).ok()?.timestamp();
    Some(at.to_string())
}
impl Preview {
    pub fn new(work: Entity<Work>, id: &str, zone: TimeZone, cx: &mut Context<Self>) -> Self {
        Self {
            _heard: cx.observe(&work, |this, work, cx| {
                let version = work.read(cx).current.version;
                if std::mem::replace(&mut this.version, version) != version {
                    this.ask(cx);
                }
                cx.notify();
            }),
            version: work.read(cx).current.version,
            work,
            id: id.into(),
            zone,
            end: None,
            is_open: false,
            offset: 0,
            answer: Loaded::Waiting,
            _soon: None,
        }
    }
    /// Another end is chosen for the task.
    pub fn finish(&mut self, end: Option<DateTime>, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.end, end) != end {
            self.ask(cx);
        }
    }
    fn ask(&mut self, cx: &mut Context<Self>) {
        self._soon = None;
        if !self.is_open {
            return;
        }
        self.answer = Loaded::Waiting;
        cx.notify();
        self._soon = Some(cx.spawn(async move |this, cx| {
            let pause = cx.background_executor().timer(Duration::from_millis(140));
            pause.await;
            let _ = this.update(cx, Self::read);
        }));
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let asks = (self.end, self.offset, self.version);
        let input = WorkQueryInput {
            project_ids: vec![self.work.read(cx).current.id.clone()],
            downstream_of: Some(self.id.clone()),
            finish_at: self.end.and_then(|end| moment(end, &self.zone)),
            offset: Some(self.offset),
            limit: Some(PAGE),
            ..Default::default()
        };
        cx.call::<WorkQuery>(input, move |this, answer: Result<_, CallError>, _| {
            if asks == (this.end, this.offset, this.version) {
                this.answer.take(answer);
            }
        });
    }
    fn turn(&mut self, by: i64, cx: &mut Context<Self>) {
        self.offset += by;
        self.ask(cx);
    }

    fn draw_one(goal: &Project, one: &work_query::Item, cx: &App) -> Div {
        let end = one.projected_end.as_deref().and_then(ms);
        let when = match end {
            Some(at) => cx.text_with(
                "projects.plan.estimate",
                &[("date", zoned_time(at, cx).into())],
            ),
            None => cx.text("projects.plan.noBlock"),
        };
        let marks = goal.plan.iter().flat_map(|plan| &plan.milestones);
        let marks = marks.filter(|mark| one.milestones.iter().flatten().any(|id| *id == mark.id));
        let marks = marks.map(|mark| mark.title.as_str()).collect::<Vec<_>>();
        let marks = (!marks.is_empty()).then(|| {
            let words = cx.text("projects.plan.milestones");
            quiet(format!("{words} \u{b7} {}", marks.join(" \u{b7} ")), cx)
        });
        column()
            .relative()
            .gap(px(2.))
            .child(div().font_weight(FontWeight::BOLD).says(one.title.clone()))
            .child(quiet(when, cx))
            .children(marks)
            .named(format!("moves {}", one.title))
    }
    fn draw_body(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let found = match &self.answer {
            Loaded::Waiting => return waits(),
            Loaded::Failed(error) => return wrong(cx.problem(error), cx),
            Loaded::Ready(found) => found,
        };
        let none = (found.total == 0).then(|| quiet(cx.text("projects.pulse.empty"), cx));
        let lines = found.items.iter().map(|one| Self::draw_one(goal, one, cx));
        let lines = lines.collect::<Vec<_>>();
        let pages = (self.offset > 0 || found.total > PAGE).then(|| {
            let back = act("moves-back", cx.text("projects.graph.previous"), cx)
                .disabled(self.offset == 0)
                .on_click(cx.listener(|this, _, _, cx| this.turn(-PAGE, cx)));
            let on = act("moves-on", cx.text("projects.graph.next"), cx)
                .disabled(self.offset + PAGE >= found.total)
                .on_click(cx.listener(|this, _, _, cx| this.turn(PAGE, cx)));
            row()
                .ms(px(-10.))
                .child(back.named("moves-back"))
                .child(on.named("moves-on"))
        });
        column()
            .gap(px(10.))
            .children(none)
            .children(lines)
            .children(pages)
    }
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let goal = self.work.read(cx).current.clone();
        if !waits_for(&goal, &self.id) {
            return div().into_any_element();
        }
        let many = self.answer.ready().filter(|_| self.is_open);
        let many = many.map_or(String::new(), |found| format!(" ({})", found.total));
        let words = cx.text("projects.pulse.downstream");
        let words = format!("{words} \u{b7} {}{many}", label("preview", cx));
        let this = cx.entity().downgrade();
        let turn = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                this.is_open = !this.is_open;
                this.ask(cx);
                cx.notify();
            });
        };
        let head = fold("task-impact", words, self.is_open, turn, cx)
            .text_color(cx.paint().primary)
            .named("task-impact");
        let body = self.is_open.then(|| self.draw_body(&goal, cx));
        ground(cx)
            .py(px(8.))
            .rounded(px(12.))
            .child(head)
            .children(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    fn gate(stage: &str, task: Option<&str>) -> Gate {
        Gate {
            stage: stage.into(),
            task_id: task.map(str::to_owned),
            ..Gate::default()
        }
    }
    fn stage(id: &str) -> Stage {
        Stage {
            id: id.into(),
            ..Stage::default()
        }
    }

    #[test]
    fn a_task_is_checked_for_the_stages_that_ask_for_something() {
        let gates = [
            gate("ready", None),
            gate("review", Some("other")),
            gate("review", Some("own")),
        ];
        let own = gates_of(&gates, "own");
        assert_eq!(own.len(), 2);
        let stages = ["planned", "review", "ready"].map(stage);
        let ids = |now: Option<&str>, task: &str| {
            let found = stages_of(&stages, &gates_of(&gates, task), now);
            found.into_iter().map(|stage| stage.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(Some("planned"), "own"), ["review", "ready"]);
        // Where it stands already nothing is asked.
        assert_eq!(ids(Some("ready"), "own"), ["review"]);
        assert_eq!(ids(None, "third"), ["ready"]);
        assert!(ids(Some("ready"), "third").is_empty());
    }
    #[test]
    fn an_end_is_a_moment_in_the_zone_of_the_task() {
        let zone = TimeZone::get("Asia/Shanghai").unwrap();
        let end = datetime(2026, 12, 30, 13, 0, 0, 0);
        assert_eq!(moment(end, &zone).as_deref(), Some("2026-12-30T05:00:00Z"));
    }
}
