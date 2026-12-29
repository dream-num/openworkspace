//! What flows ask the person to decide, and what their flows did lately.

use crate::{
    choose::{FEW, Offer, choice},
    draw::{self, column_line, column_names, flow_tabs, nothing, place, state},
    editor::form::link,
    flow::{Flow, Plain, ended},
    short::{Short, Sign},
    words,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, Render, Role, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::automation::{
    DecisionAnswer, DecisionAnswerInput, DecisionList, FlowList, RunList, decision_list::Decision,
    run_list::RunListOutputItem2 as Run,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, Words,
    cut::cut,
    open,
    parts::{
        Pressed, Waits, button, column, failed, glyph, quiet, row, toast_problem, waiting_rows,
    },
    pick::choice_button,
};
use serde_json::json;
use std::time::Duration;

/// The most runs that the editor shows of its flow.
const FEW_RUNS: usize = 20;
/// How wide the columns are beside the chart, where the name has what is left.
const BESIDE: [f32; 2] = [92., 82.];
/// How wide the columns are. The state has what is left: it says why a run failed or waits.
const NAME: gpui::Pixels = px(250.);
const ACTOR: f32 = 150.;
const WHEN: f32 = 90.;

const STATES: [&str; 8] = [
    "",
    "done",
    "failed",
    "waiting",
    "running",
    "queued",
    "cancelled",
    "suppressed",
];

pub struct Activity {
    /// Someone looked at it: until then nothing is read.
    asked: bool,
    /// The one flow whose runs are shown, where the editor shows them.
    only: Option<String>,
    /// It stands at the side of something, the chart or a conversation: the few newest, with what became of each.
    small: bool,
    flows: Vec<(String, SharedString)>,
    flow: String,
    state: &'static str,
    runs: Loaded<Vec<Run>>,
    decisions: Vec<Decision>,
    answering: Option<String>,
    again: Option<Task<()>>,
    _changed: Subscription,
}

impl Activity {
    pub fn new(only: Option<String>, cx: &mut Context<Self>) -> Self {
        let changed = cx.follow(&["automation."], Self::again_read);
        let mut this = Self {
            asked: false,
            flow: only.clone().unwrap_or_default(),
            small: only.is_some(),
            only,
            flows: vec![],
            state: "",
            runs: Loaded::Waiting,
            decisions: vec![],
            answering: None,
            again: None,
            _changed: changed,
        };
        if this.only.is_some() {
            this.show(cx);
        }
        this
    }
    /// The runs of all flows and what they ask the person to decide, beside a conversation.
    pub fn small(cx: &mut Context<Self>) -> Self {
        Self {
            small: true,
            ..Self::new(None, cx)
        }
    }
    /// It comes to be looked at.
    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.asked = true;
        self.read(cx);
    }
    fn again_read(&mut self, cx: &mut Context<Self>) {
        if self.asked {
            self.read(cx);
        }
    }

    /// The runs beside one that is open: what became of each, the flow it is of, and when it was.
    pub fn shorts(&self, cx: &App) -> Option<Vec<Short>> {
        let short = |run: &Run| {
            let state = cx.text(&format!("flows.state.{}", run.state));
            let when = words::when(run.at as i64, cx);
            let test = (run.mode == "test").then(|| cx.text("flows.run.test").to_string());
            let lead = [Some(state.to_string()), test, Some(when)];
            Short {
                id: run.id.clone(),
                name: self.name_of(run, cx),
                lead: lead
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ")
                    .into(),
                sign: Sign::Became(run.state.clone()),
                troubled: false,
            }
        };
        Some(self.runs.ready()?.iter().map(short).collect())
    }
    /// What stands over them there: which of them are shown.
    pub fn over(&self, cx: &mut Context<Self>) -> Div {
        self.filters(cx)
            .flex_none()
            .px(px(10.))
            .pt(px(10.))
            .pb(px(4.))
    }
    /// What stands there instead of them.
    pub fn instead(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let runs = self.runs.ready();
        runs.is_none_or(Vec::is_empty).then(|| self.body(cx))
    }
    /// The name of the flow a run is of, as it is now or as it was then.
    fn name_of(&self, run: &Run, cx: &App) -> SharedString {
        let known = self.flows.iter().find(|(id, _)| *id == run.flow);
        let name = run.name.clone().map(SharedString::from);
        name.or_else(|| known.map(|(_, name)| name.clone()))
            .unwrap_or_else(|| cx.text("flows.activity.deleted"))
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let mut input =
            json!({ "format": "document", "limit": if self.small { FEW_RUNS } else { 100 } });
        if !self.flow.is_empty() {
            input["flow"] = self.flow.clone().into();
        }
        if !self.state.is_empty() {
            input["state"] = self.state.into();
        }
        let asked = (self.flow.clone(), self.state);
        let name = format!("{} {}", asked.0, asked.1);
        cx.read::<Plain<RunList>>(&name, input, move |this, answer, cx| {
            // An answer for another choice came too late.
            if asked != (this.flow.clone(), this.state) {
                return;
            }
            let runs = answer.map(|runs| {
                let runs = runs.as_array().cloned().unwrap_or_default();
                runs.into_iter()
                    .filter_map(|run| serde_json::from_value(run).ok())
                    .collect()
            });
            this.runs.take(runs);
            this.watch(cx);
        });
        if self.only.is_some() {
            return;
        }
        cx.read::<Plain<FlowList>>("", json!({ "format": "document" }), |this, answer, _| {
            if let Ok(flows) = answer {
                let flows = Flow::list(flows).into_iter();
                this.flows = flows
                    .map(|flow| (flow.id.clone(), flow.name.clone().into()))
                    .collect();
            }
        });
        cx.read::<DecisionList>("", Default::default(), |this, answer, _| {
            if let Ok(decisions) = answer {
                this.decisions = decisions;
            }
        });
    }
    /// A run tells nothing between its steps, so what is still going is asked for again.
    fn watch(&mut self, cx: &mut Context<Self>) {
        let going = self
            .runs
            .ready()
            .into_iter()
            .flatten()
            .any(|run| !ended(&run.state));
        self.again = going.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(2500))
                    .await;
                this.update(cx, Self::read).ok();
            })
        });
    }

    fn answer(&mut self, id: String, approved: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.answering = Some(id.clone());
        cx.notify();
        let input = DecisionAnswerInput {
            id: id.clone(),
            approved,
            note: None,
        };
        cx.call_in::<DecisionAnswer>(window, input, move |this, answer, window, cx| {
            this.answering = None;
            match answer {
                Ok(_) => this.decisions.retain(|decision| decision.id != id),
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
            cx.notify();
        });
    }

    fn decisions(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let cards: Vec<_> = self
            .decisions
            .iter()
            .map(|decision| {
                let id = decision.id.clone();
                let asked = words::when(decision.asked_at as i64, cx);
                let asked = cx.text_with(
                    "flows.decision.asked",
                    &[
                        ("name", (&decision.asker.name).into()),
                        ("when", asked.into()),
                    ],
                );
                // Where there is little room, by when it wants an answer is left to the run.
                let until = (!self.small).then(|| {
                    let until = words::when(decision.until as i64, cx);
                    let until = cx.text_with("flows.decision.until", &[("when", until.into())]);
                    format!(" \u{b7} {until}")
                });
                let until = until.unwrap_or_default();
                let flow = decision
                    .name
                    .clone()
                    .map_or_else(|| cx.text("flows.activity.deleted"), SharedString::from);
                let run = Route::of(["flows", "r", &decision.run]);
                let busy = self.answering.as_ref() == Some(&id);
                let button = |id: &str, yes: bool| {
                    let key = if yes { "approve" } else { "decline" };
                    let of = id.to_owned();
                    let button = button(SharedString::from(format!("{key} {id}")))
                        .icon(glyph(if yes { "check" } else { "close" }))
                        .label(cx.text(&format!("flows.decision.{key}")))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.answer(of.clone(), yes, window, cx);
                        }));
                    let button = if yes {
                        button.primary().waits(busy, cx)
                    } else {
                        button.disabled(busy)
                    };
                    button.named(format!("{key} {}", decision.message))
                };
                let answers = row().flex_none().gap(px(8.));
                let answers = answers.child(button(&id, true)).child(button(&id, false));
                let card = if self.small { column() } else { row() };
                card.gap(px(8.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .child(
                        column()
                            .when(!self.small, |words| words.flex_1())
                            .min_w_0()
                            .says(decision.message.clone())
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap_x(px(4.))
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(paint.on_surface_variant)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("run of {id}")))
                                            .relative()
                                            .aria_label(flow.clone())
                                            .pressed(cx.paint().focus_ring)
                                            .hover(|flow| flow.underline())
                                            .child(flow)
                                            .on_click(move |_, window, cx| {
                                                open(run.clone(), window, cx);
                                            })
                                            .named("decision-run"),
                                    )
                                    .child(format!("\u{b7} {asked}{until}")),
                            ),
                    )
                    .child(answers)
            })
            .collect();
        column()
            .gap(px(8.))
            .pb(px(4.))
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text("flows.decision.title")),
            )
            .children(cards)
    }

    fn filters(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let states = STATES.map(|state| {
            let id = if state.is_empty() {
                "flows.activity.allStates".to_owned()
            } else {
                format!("flows.state.{state}")
            };
            (state, cx.text(&id))
        });
        let all = cx.text("flows.activity.allFlows");
        let chosen = self.flows.iter().find(|(id, _)| *id == self.flow);
        let chosen = chosen.map_or_else(|| all.clone(), |(_, name)| name.clone());
        let flows = self.flows.clone();
        let of = this.clone();
        row()
            .flex_wrap()
            .gap(px(8.))
            .when(self.only.is_none(), |filters| {
                let mut offers = vec![Offer::new("", all.clone())];
                let named = flows.iter();
                offers.extend(named.map(|(id, name)| Offer::new(id.clone(), name.clone())));
                let set = move |id: String, _: &mut Window, cx: &mut App| {
                    of.update(cx, |this, cx| {
                        this.flow = id;
                        this.runs = Loaded::Waiting;
                        this.read(cx);
                        cx.notify();
                    });
                };
                if offers.len() <= FEW {
                    let offers = offers.into_iter();
                    let offers = offers.map(|offer| (offer.value, offer.label)).collect();
                    return filters.child(choice_button("activity-flow", &self.flow, offers, set));
                }
                let field = draw::seeks("activity-flow field", chosen, cx).h(px(36.));
                let what = cx.text("flows.activity.flow");
                let field = choice("activity-flow", field, what, &self.flow, offers, set, cx);
                filters.child(field.w(px(240.)))
            })
            .child(choice_button(
                "activity-state",
                &self.state,
                states.to_vec(),
                move |state, _, cx| {
                    this.update(cx, |this, cx| {
                        this.state = state;
                        this.runs = Loaded::Waiting;
                        this.read(cx);
                        cx.notify();
                    });
                },
            ))
    }
    fn line(&self, run: &Run, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let name = self.name_of(run, cx);
        let route = Route::of(["flows", "r", &run.id]);
        let test = (run.mode == "test").then(|| {
            let test = quiet(cx.text("flows.run.test"), cx).flex_none();
            if self.small {
                test.px(px(8.)).rounded_full().bg(paint.surface_tonal)
            } else {
                test
            }
        });
        let actor = run.actor.as_ref().map(|actor| actor.name.clone());
        let when = words::when(run.at as i64, cx);
        let id = SharedString::from(format!("run {}", run.id));
        let said = name.clone();
        let line = if self.small {
            let [state_wide, when_wide] = BESIDE;
            let name = div()
                .id("name")
                .min_w_0()
                .truncate()
                .child(cut(name.clone()))
                .group_hover("run", |name| name.underline());
            row()
                .id(id)
                .role(Role::Button)
                .aria_label(said)
                .group("run")
                .relative()
                .w_full()
                .h(px(37.))
                .px(px(8.))
                .gap(px(8.))
                .border_b_1()
                .border_color(paint.divider_soft)
                .pressed(paint.focus_ring)
                .child(row().flex_1().min_w_0().child(name).children(test))
                .child(
                    row()
                        .w(px(state_wide))
                        .flex_none()
                        .child(state(&run.state, cx)),
                )
                .child(
                    div()
                        .w(px(when_wide))
                        .flex_none()
                        .whitespace_nowrap()
                        .says(when),
                )
        } else {
            let error = run.error.as_ref();
            let error = error.map(|error| (error.message.clone(), paint.error));
            let waits = run.reason.clone().filter(|_| run.state == "waiting");
            let why = error.or(waits.map(|why| (why, paint.on_surface_variant)));
            let state = column()
                .items_to_start()
                .gap(px(2.))
                .child(state(&run.state, cx))
                .children(why.map(|(why, ink)| {
                    let why = div().text_size(px(12.)).line_height(px(16.)).says(why);
                    why.text_color(ink)
                }));
            let name = div().min_w_0().truncate().child(cut(name.clone()));
            column_line(id, said, 36., cx)
                .py(px(7.))
                .child(
                    row()
                        .w(NAME)
                        .flex_none()
                        .gap(px(16.))
                        .child(name)
                        .children(test),
                )
                .child(state.flex_1().min_w_0())
                .child(
                    div()
                        .w(px(ACTOR))
                        .flex_none()
                        .truncate()
                        .children(actor.map(cut)),
                )
                .child(div().w(px(WHEN)).flex_none().says(when))
        };
        line.on_click(move |_, window, cx| open(route.clone(), window, cx))
            .named(format!("run {name}"))
            .into_any_element()
    }

    /// Where no run fits, or there is none yet.
    fn none(&self, cx: &mut Context<Self>) -> Div {
        let filtered = self.only.is_none() && !self.flow.is_empty() || !self.state.is_empty();
        // Beside the chart it is two lines at the left, without the room of a page.
        let beside = |title: SharedString| {
            let title = div().font_weight(ows_ui::MEDIUM).says(title);
            let list = column().items_to_start().gap(px(8.)).child(title);
            list.text_color(cx.paint().on_surface_variant)
        };
        if !filtered {
            let title = cx.text("flows.activity.noActivity");
            let hint = cx.text("flows.activity.emptyHint");
            return if self.small {
                beside(title).says(hint)
            } else {
                nothing(title, hint, None, cx)
            };
        }
        let clear = cx.text("flows.activity.clearFilters");
        let clear = link("clear-filters", "", clear, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.flow = this.only.clone().unwrap_or_default();
                this.state = "";
                this.runs = Loaded::Waiting;
                this.read(cx);
                cx.notify();
            }))
            .named("clear-filters");
        let title = cx.text("flows.activity.noMatches");
        if self.small {
            return beside(title).child(clear);
        }
        nothing(title, SharedString::default(), Some(row().child(clear)), cx)
    }
    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.runs {
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(runs) if runs.is_empty() => self.none(cx).into_any_element(),
            Loaded::Ready(runs) => {
                let lines: Vec<_> = runs.iter().map(|run| self.line(run, cx)).collect();
                let wide = !self.small;
                let head = |id: &str| div().flex_none().says(cx.text(id));
                let heads = if wide {
                    column_names(cx)
                        .child(head("flows.mine.name").w(NAME))
                        .child(head("flows.activity.state").flex_1())
                        .child(head("flows.activity.as").w(px(ACTOR)))
                        .child(head("flows.activity.when").w(px(WHEN)))
                } else {
                    let [state, when] = BESIDE;
                    column_names(cx)
                        .h(px(34.))
                        .px(px(8.))
                        .gap(px(8.))
                        .child(head("flows.mine.name").flex_1())
                        .child(head("flows.activity.state").w(px(state)))
                        .child(head("flows.activity.when").w(px(when)))
                };
                column()
                    .when(wide, |list| list.gap(px(4.)))
                    .child(heads)
                    .children(lines)
                    .into_any_element()
            }
        }
    }
}

impl Render for Activity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let filters = self.filters(cx);
        let body = self.body(cx);
        let asks = (!self.decisions.is_empty()).then(|| self.decisions(cx));
        let body = column()
            .gap(px(12.))
            .children(asks)
            .child(filters)
            .child(body);
        if self.small {
            // The panel beside a conversation has room of its own around what it shows.
            return body.when(self.only.is_some(), |body| body.px(px(16.)).py(px(12.)));
        }
        let tabs = flow_tabs("activity", cx);
        place(cx.text("flows.nav.label"), Some(tabs), body, cx)
    }
}
