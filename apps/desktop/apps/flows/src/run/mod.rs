//! A run on its flowchart: each card with how its step went, and beside it what went in and out, what failed and why,
//! and what the person can do about it. What went in and out is shown only to the one the run ran as.

pub mod page;
mod seen;

use crate::{
    chart::{Face, State},
    draw::{code, state},
    editor::form::{hint, lead, link, name_of, title_of},
    flow::{Flow, ended},
    model::tree::{Kind, Node, STARTER, walk},
    words,
};
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, IntoElement, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
};
use ows_api::automation::{
    DecisionAnswer, DecisionAnswerInput, RunCancel, RunCancelInput, RunGet, RunGetInput, RunResume,
    RunResumeInput,
    run_get::{Awaiting, Error, Run, Step},
};
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Words, Workspace,
    parts::{Waits, button, chip, column, glyph, quiet, row, toast_problem},
};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

/// Says on the cards of a flow how each step went.
pub fn went(run: &Run, nodes: &[Node], faces: &mut HashMap<String, Face>, cx: &App) {
    let over = ended(&run.state);
    let state = |kind: &str, times: usize| {
        let label = cx.text(&format!("flows.state.{kind}"));
        State {
            label: match times {
                0 | 1 => label,
                times => format!("{label} \u{d7}{times}").into(),
            },
            kind: kind.to_owned(),
        }
    };
    for node in walk(nodes) {
        let recorded = node.recorded();
        let steps = run.steps.iter().filter(|step| step.pointer == recorded);
        // A loop runs a step for each item: the one that failed says more than the last.
        let steps: Vec<_> = steps.collect();
        let failed = steps.iter().find(|step| step.state == "failed");
        let last = failed.or(steps.last());
        let face = faces.entry(node.pointer.clone()).or_default();
        face.state = match last {
            Some(step) => Some(state(kind_of(step), steps.len())),
            None => over.then(|| state("skipped", 0)),
        };
        face.taken = steps.iter().filter_map(|step| step.path.clone()).collect();
        face.problem = None;
    }
}
fn kind_of(step: &Step) -> &str {
    match step.state.as_str() {
        "done" if step.preview == Some(true) => "preview",
        "waiting" if step.confirm == Some(true) => "confirm",
        state => state,
    }
}
fn started(run: &Run, cx: &App) -> SharedString {
    if run.event.is_some() {
        return cx.text("flows.run.startedByEvent");
    }
    let name = run.actor.as_ref().map(|actor| actor.name.clone());
    cx.text_with(
        "flows.run.startedByPerson",
        &[("name", name.unwrap_or_default().into())],
    )
}
fn took(step: &Step, node: Option<&Node>, cx: &App) -> String {
    let tries = cx.text_with("flows.run.attempt", &[("count", step.attempt.into())]);
    let mut said = vec![tries.to_string()];
    if let Some(ms) = step.duration_ms {
        let ms = ows_ui::texts::grouped(ms.round() as i64);
        said.push(cx.text_with("flows.run.took", &[("ms", ms.into())]).into());
    }
    if let Some(path) = &step.path {
        let known = match node.map(|node| &node.kind) {
            Some(Kind::Branch(_, paths)) => paths.iter().find(|known| known.case == *path),
            _ => None,
        };
        let name = known.map_or(path.clone(), |known| known.label.clone());
        said.push(
            cx.text_with("flows.run.path", &[("name", name.into())])
                .into(),
        );
    }
    said.join(" \u{b7} ")
}
pub fn failure(error: &Error, cx: &App) -> SharedString {
    if error.code == "forbidden" && cx.language() != ows_ui::Language::English {
        return cx.text("flows.run.forbidden");
    }
    error.message.clone().into()
}

/// A run that is read again until it has ended, and the step of it that is looked at.
pub struct Watched {
    id: String,
    pub run: Loaded<Run>,
    pub nodes: Vec<Node>,
    /// Its flow is no longer there: what the run itself kept is all there is of its steps.
    pub bare: bool,
    pub selected: Option<String>,
    /// The person answered the step that is looked at: the next one that waits takes its place.
    answered: bool,
    busy: bool,
    /// The person looks after the organization's flows, and answers here what an administrator has to allow.
    manages: bool,
    again: Option<Task<()>>,
    _changed: Subscription,
}
/// The run is another one than it was.
pub struct Moved;
impl EventEmitter<Moved> for Watched {}

impl Watched {
    pub fn new(id: &str, cx: &mut Context<Self>) -> Self {
        let changed = cx.follow(&["automation."], Self::read);
        let mut this = Self {
            id: id.to_owned(),
            run: Loaded::Waiting,
            nodes: vec![],
            bare: false,
            selected: None,
            answered: false,
            busy: false,
            manages: false,
            again: None,
            _changed: changed,
        };
        this.read(cx);
        cx.read::<ows_api::admin::Me>("", Default::default(), |this, answer, cx| {
            this.manages = answer.is_ok_and(|me| crate::flow::manages(&me));
            cx.notify();
        });
        this
    }
    pub fn read(&mut self, cx: &mut Context<Self>) {
        let input = RunGetInput {
            id: self.id.clone(),
        };
        let name = self.id.clone();
        cx.read::<RunGet>(&name, input, |this, answer, cx| {
            // A run that was stopped leaves the step it waited at as it was: nothing waits there any more.
            let answer = answer.map(|mut run| {
                if run.state == "cancelled" {
                    let waiting = run.steps.iter_mut().filter(|step| step.state == "waiting");
                    waiting.for_each(|step| step.state.clone_from(&run.state));
                }
                run
            });
            this.run.take(answer);
            let pause = this
                .run
                .ready()
                .filter(|run| !ended(&run.state))
                .map(|run| if run.state == "waiting" { 3000 } else { 900 });
            this.again = pause.map(|pause| {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(pause))
                        .await;
                    this.update(cx, Self::read).ok();
                })
            });
            cx.emit(Moved);
            cx.notify();
        });
    }
    /// The step to look at first: the one that failed or waits for the person.
    fn wanted(&self) -> Option<String> {
        let run = self.run.ready()?;
        let waits = |step: &&Step| {
            step.state == "failed"
                || step.state == "waiting"
                    && (step.confirm == Some(true)
                        || step.waiting.is_some()
                        || step.awaiting.is_some())
        };
        let step = run.steps.iter().find(waits)?;
        if self.bare {
            return Some(step.pointer.clone());
        }
        let nodes = walk(&self.nodes);
        let node = nodes.iter().find(|node| node.recorded() == step.pointer);
        node.map(|node| node.pointer.clone())
    }
    /// The step to look at instead of the one shown, once the person has seen to that one or has chosen none.
    pub fn next(&mut self) -> Option<String> {
        let wanted = self
            .wanted()
            .filter(|_| self.selected.is_none() || self.answered)?;
        let moved = self.selected.as_ref() != Some(&wanted);
        self.answered &= !moved;
        moved.then_some(wanted)
    }
    pub fn is_mine(&self, cx: &App) -> bool {
        let actor = self.run.ready().and_then(|run| run.actor.as_ref());
        actor.is_some_and(|actor| actor.id == Workspace::of(cx).me.user.id)
    }

    fn did<T>(&mut self, answer: Answer<T>, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        match answer {
            Ok(_) => self.answered = true,
            Err(error) => toast_problem(&error, window, cx),
        }
        self.read(cx);
        cx.notify();
    }
    fn resume(
        &mut self,
        confirmed: Option<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.notify();
        let input = RunResumeInput {
            id: self.id.clone(),
            confirmed_tasks: confirmed,
        };
        cx.call_in::<RunResume>(window, input, Self::did);
    }
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let input = RunCancelInput {
            id: self.id.clone(),
        };
        cx.call_in::<RunCancel>(window, input, Self::did);
    }
    fn answer(&mut self, id: String, approved: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let input = DecisionAnswerInput {
            id,
            approved,
            note: None,
        };
        cx.call_in::<DecisionAnswer>(window, input, Self::did);
    }

    /// Lets a step do what an administrator has to allow, or not.
    fn decide(&mut self, id: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let ask = serde_json::json!({ "id": id, "decision": key });
        cx.work_in(
            window,
            move |api| api.call_value("automation.admin.approval.decide", &ask),
            Self::did,
        );
    }
    /// One of the two answers to what a run waits for.
    fn answers(&self, key: &'static str, words: SharedString, yes: bool, cx: &App) -> Button {
        let button = button(key).icon(glyph(if yes { "check" } else { "close" }).size(px(16.)));
        let button = match yes {
            true => button.primary().waits(self.busy, cx),
            // It stands on a box of a color of its own.
            false => button.bg(gpui::transparent_black()).disabled(self.busy),
        };
        button.label(words)
    }

    /// How the whole run stands, in a line.
    pub fn summary(&self, flow: Option<&Flow>, cx: &mut Context<Self>) -> Option<Div> {
        let run = self.run.ready()?;
        let may = self.is_mine(cx) || flow.is_some_and(|flow| flow.can_edit == Some(true));
        let mode = if run.mode == "test" {
            "flows.run.test"
        } else {
            "flows.run.live"
        };
        let mut said: Vec<SharedString> =
            vec![cx.text(mode), words::when(run.at as i64, cx).into()];
        if let Some(actor) = &run.actor {
            said.push(cx.text_with("flows.run.as", &[("name", (&actor.name).into())]));
        }
        if let Some(flow) = flow {
            said.push(if Some(run.revision) == flow.active_revision {
                cx.text("flows.run.activeRevision")
            } else {
                let when = words::when(run.revision, cx);
                cx.text_with("flows.run.revision", &[("when", when.into())])
            });
        }
        let paint = cx.paint();
        let error = run.error.as_ref().map(|error| {
            let words = div().min_w_0().text_color(paint.error);
            words.child(failure(error, cx))
        });
        let why = run.reason.clone().filter(|_| run.state == "waiting");
        let why = why.map(|why| div().min_w_0().text_size(px(12.)).child(why));
        let name = format!("state {}", run.state);
        let became = state(&run.state, cx).relative().named(name);
        let stop = (may && !ended(&run.state)).then(|| {
            link("cancel-run", "close", cx.text("flows.run.cancel"), cx)
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx)))
                .named("cancel-run")
        });
        Some(
            row()
                .flex_wrap()
                .gap(px(8.))
                .text_color(paint.on_surface_variant)
                .child(became)
                .children(said.into_iter().map(|said| div().child(said)))
                .children(error)
                .children(why)
                .children(stop),
        )
    }

    /// The step that is looked at: once, or for each item of its loop.
    pub fn detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(run) = self.run.ready() else {
            return div().into_any_element();
        };
        let Some(selected) = &self.selected else {
            return lead(cx.text("flows.run.pick"), cx).into_any_element();
        };
        if selected == STARTER {
            return column()
                .gap(px(8.))
                .child(title_of(cx.text("flows.chart.starter")))
                .child(lead(started(run, cx), cx))
                .into_any_element();
        }
        let nodes = walk(&self.nodes);
        let node = nodes.into_iter().find(|node| node.pointer == *selected);
        if node.is_none() && !self.bare {
            return div().into_any_element();
        }
        let recorded = node.map_or_else(|| selected.clone(), Node::recorded);
        let steps: Vec<_> = run
            .steps
            .iter()
            .filter(|step| step.pointer == recorded)
            .collect();
        if steps.is_empty() {
            let why = if ended(&run.state) {
                "flows.run.notReached"
            } else {
                "flows.run.notYet"
            };
            return lead(cx.text(why), cx).into_any_element();
        }
        let (more, steps) = (
            steps.len().saturating_sub(20),
            &steps[..steps.len().min(20)],
        );
        column()
            .gap(px(8.))
            .children(
                steps
                    .iter()
                    .enumerate()
                    .map(|(at, step)| self.step(run, (at, step), node, cx)),
            )
            .when(more > 0, |list| {
                list.child(quiet(
                    cx.text_with("flows.chart.moreSteps", &[("count", more.into())]),
                    cx,
                ))
            })
            .into_any_element()
    }

    fn step(
        &self,
        run: &Run,
        (at, step): (usize, &Step),
        node: Option<&Node>,
        cx: &Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let mine = self.is_mine(cx);
        let actor = run
            .actor
            .as_ref()
            .map(|actor| actor.name.clone())
            .unwrap_or_default();
        let mut title = match node.map(|node| &node.kind) {
            Some(Kind::Branch(..)) => cx.text("flows.step.checkIf").to_string(),
            _ => {
                let own = || node.map(|node| node.name.clone());
                step.name.clone().or_else(own).unwrap_or_default()
            }
        };
        let mut pass = String::new();
        if let Some(items) = &step.iteration {
            pass = items
                .iter()
                .map(|item| (item + 1).to_string())
                .collect::<Vec<_>>()
                .join(".");
            let words = [("number", pass.clone().into())];
            let said = cx.text_with("flows.run.iteration", &words);
            title += &format!(" \u{b7} {said}");
        }
        let box_ = |ground, ink| {
            column()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(ground)
                .text_color(ink)
        };
        let failure =
            step.error.as_ref().map(|error| {
                box_(paint.error_container, paint.on_error_container)
                    .child(div().font_weight(ows_ui::MEDIUM).child(failure(error, cx)))
                    .child(words::failure(
                        &error.code,
                        error.detail.as_deref(),
                        &actor,
                        cx,
                    ))
                    .when(run.state == "failed" && mine, |box_| {
                        box_.child(
                            row().child(
                                button("resume")
                                    .primary()
                                    .icon(glyph("refresh"))
                                    .waits(self.busy, cx)
                                    .label(cx.text("flows.run.resume"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.resume(None, window, cx)
                                    }))
                                    .named("resume"),
                            ),
                        )
                    })
            });
        let waits = step.state == "waiting";
        let asks = (step.confirm == Some(true) && waits && mine).then(|| {
            let pointer = step.pointer.clone();
            box_(paint.secondary_container, paint.on_secondary_container)
                .child(cx.text("flows.run.confirmLead"))
                .child(
                    row().child(
                        button("confirm-step")
                            .primary()
                            .icon(glyph("play_arrow"))
                            .waits(self.busy, cx)
                            .label(cx.text("flows.run.confirm"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.resume(Some(vec![pointer.clone()]), window, cx);
                            }))
                            .named("confirm-step"),
                    ),
                )
        });
        let waiting = step.waiting.as_ref().filter(|_| waits).map(|waiting| {
            let until = waiting
                .until
                .map(|until| words::when(until as i64, cx))
                .unwrap_or_default();
            box_(paint.secondary_container, paint.on_secondary_container)
                .child(
                    div()
                        .font_weight(ows_ui::MEDIUM)
                        .child(waiting.reason.clone()),
                )
                .child(if waiting.r#for == "approval" {
                    cx.text("flows.run.waitsApproval")
                } else {
                    cx.text_with("flows.run.waitsCallback", &[("when", until.into())])
                })
                .children(waiting.approval.clone().filter(|_| self.manages).map(|id| {
                    let button =
                        |key: &'static str, yes: bool| {
                            let id = id.clone();
                            let words = cx.text(&format!("flows.connections.{key}"));
                            self.answers(key, words, yes, cx).on_click(cx.listener(
                                move |this, _, window, cx| this.decide(&id, key, window, cx),
                            ))
                        };
                    row()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(button("approve", true).named("approve"))
                        .child(button("decline", false).named("decline"))
                }))
        });
        let awaiting = step.awaiting.as_ref().filter(|_| waits);
        let awaiting = awaiting.map(|awaiting| {
            self.awaits(
                run,
                awaiting,
                box_(paint.secondary_container, paint.on_secondary_container),
                cx,
            )
        });
        let decided = step
            .output_value
            .as_ref()
            .filter(|_| mine)
            .and_then(|output| {
                let reason = output["reason"].as_str()?;
                let id = if output["decision"].as_bool()? {
                    "flows.run.decidedYes"
                } else {
                    "flows.run.decidedNo"
                };
                Some(
                    box_(paint.secondary_container, paint.on_secondary_container)
                        .child(div().font_weight(ows_ui::MEDIUM).child(cx.text(id)))
                        .child(reason.to_owned()),
                )
            });
        let value = |label: &str, name: &str, value: &Option<Value>, eye: Option<seen::Eye>| {
            let value = value.as_ref().filter(|_| mine)?;
            let text = serde_json::to_string_pretty(value).unwrap_or_default();
            Some(
                column()
                    .relative()
                    .gap(px(4.))
                    .child(name_of(cx.text(label)))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .child(
                                div()
                                    .id(SharedString::from(format!("{name} {pass}")))
                                    .w_full()
                                    .max_h(px(240.))
                                    .rounded(px(8.))
                                    .overflow_y_scroll()
                                    .child(code(text, cx)),
                            )
                            .children(eye),
                    )
                    .named(name.to_owned()),
            )
        };
        let table = step
            .output_value
            .as_ref()
            .filter(|_| mine)
            .and_then(|output| rows(output, cx));
        column()
            .gap(px(6.))
            .pb(px(12.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(called(title))
                            .named(format!("pass {pass}")),
                    )
                    .child(state(kind_of(step), cx)),
            )
            .child(lead(took(step, node, cx), cx))
            .children(failure)
            .children(asks)
            .children(waiting)
            .children(awaiting)
            .children(decided)
            .children(table)
            .children(value(
                "flows.run.input",
                "step-input",
                &step.input_value,
                None,
            ))
            .children(value(
                "flows.run.output",
                "step-output",
                &step.output_value,
                seen::eye(run, at),
            ))
            .when(
                !mine && (step.input.is_some() || step.output.is_some()),
                |step| {
                    step.child(hint(
                        cx.text_with("flows.run.notYours", &[("name", actor.into())]),
                        cx,
                    ))
                },
            )
    }

    /// What a step waits for: a time, an event, or people. One it names answers here.
    fn awaits(&self, run: &Run, awaiting: &Awaiting, box_: Div, cx: &Context<Self>) -> Div {
        let until = awaiting
            .until
            .map(|until| words::when(until as i64, cx))
            .unwrap_or_default();
        let approvers = awaiting.approvers.clone().unwrap_or_default();
        let line = match awaiting.r#for.as_str() {
            "time" => cx.text_with("flows.run.waitsTime", &[("when", until.into())]),
            "event" => {
                let event = awaiting
                    .event
                    .as_deref()
                    .map(|event| words::of_event(event, None, cx));
                let event = event.unwrap_or_default();
                cx.text_with(
                    "flows.run.waitsEvent",
                    &[("event", event.into()), ("when", until.into())],
                )
            }
            _ => {
                let names = approvers
                    .iter()
                    .map(|one| one.name.clone().unwrap_or(one.id.clone()));
                let names = names.collect::<Vec<_>>().join(", ");
                cx.text_with(
                    "flows.run.waitsDecision",
                    &[("names", names.into()), ("when", until.into())],
                )
            }
        };
        let me = &Workspace::of(cx).me.user.id;
        let asked = awaiting.decision.clone().filter(|_| {
            run.state == "waiting" && approvers.iter().any(|approver| approver.id == *me)
        });
        let title = cx.text(&format!("flows.run.awaiting.{}", awaiting.r#for));
        box_.child(div().font_weight(ows_ui::MEDIUM).child(title))
            .child(line)
            .children(asked.map(|id| {
                let button = |key: &'static str, yes: bool| {
                    let id = id.clone();
                    let words = cx.text(&format!("flows.decision.{key}"));
                    let button = self.answers(key, words, yes, cx).on_click(cx.listener(
                        move |this, _, window, cx| this.answer(id.clone(), yes, window, cx),
                    ));
                    button.named(key)
                };
                row()
                    .gap(px(8.))
                    .child(button("approve", true))
                    .child(button("decline", false))
            }))
    }
}

/// What a step of a run is called: as large as the name of a panel, and lighter.
fn called(name: String) -> Div {
    title_of(name).font_weight(gpui::FontWeight::NORMAL)
}

/// The rows a step that read data shows of them: how many there are, and the first.
fn rows(output: &Value, cx: &App) -> Option<Div> {
    let paint = cx.paint();
    let columns: Vec<_> = output["columnNames"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let rows = output["sampleRows"].as_array()?;
    let total = output["rowCount"].as_i64()?;
    let counts = [("total", total.into()), ("sample", rows.len().into())];
    let line = |cells: Vec<String>, head: bool| {
        row()
            .border_b_1()
            .border_color(paint.divider_soft)
            .when(head, |line| {
                line.border_color(paint.divider)
                    .font_weight(ows_ui::MEDIUM)
                    .text_color(paint.on_surface_variant)
            })
            .children(cells.into_iter().map(|cell| {
                div()
                    .w(px(120.))
                    .flex_none()
                    .flex_grow(1.)
                    .p(px(8.))
                    .truncate()
                    .child(ows_ui::cut::cut(cell))
            }))
    };
    let shown = |row: &Value| {
        let cells = columns.iter().map(|column| match &row[*column] {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        });
        cells.collect::<Vec<_>>()
    };
    let head = columns.iter().map(|column| (*column).to_owned()).collect();
    let label = output["appliedLabelName"].as_str().map(|name| {
        let said = cx.text_with("flows.datasync.labelApplied", &[("name", name.into())]);
        chip(said, paint.surface_container, paint.on_surface_variant)
    });
    let count = cx.text_with("flows.datasync.runCounts", &counts);
    let count = div()
        .min_w_0()
        .font_weight(gpui::FontWeight::BOLD)
        .child(count);
    Some(
        column()
            .mt(px(8.))
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .child(count)
                    .children(label),
            )
            .child(
                div().id("rows").w_full().overflow_x_scroll().child(
                    column()
                        .min_w_full()
                        .text_size(px(12.))
                        .child(line(head, true))
                        .children(rows.iter().take(20).map(|row| line(shown(row), false))),
                ),
            ),
    )
}
