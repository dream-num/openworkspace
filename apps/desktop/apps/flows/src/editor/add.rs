//! Puts a step in: the library beside the chart, with what fits the place on top, or what a model suggests for a goal
//! said in words. The model reads the goal and the names of the steps before, and nothing a step was given.

use super::{
    Editor,
    form::{hint, link, round, title_of},
};
use crate::{
    catalog::{Catalog, Suggested},
    draw::NARROW,
    library::step_of,
    model::{
        expression::Part,
        schedule::{self, Start},
        tree::{self, Kind, Slot},
    },
    picker::{Picked, Picker, What},
    words,
};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, Focusable, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::automation::StepSuggest;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{column, row},
};
use serde_json::{Value, json};
use std::collections::HashSet;

/// A step was chosen, or none.
pub struct Closed(Option<crate::catalog::Entry>);

pub struct Add {
    picker: Entity<Picker>,
    goal: Entity<InputState>,
    /// What a model is told beside the goal.
    starter: String,
    previous: Vec<String>,
    /// What fits the place, without a model.
    usual: Vec<Suggested>,
    /// The ways that lead to the place, and when the last of them is taken.
    way: (Vec<SharedString>, Option<SharedString>),
    catalog: Entity<Catalog>,
    /// Whether a model can be asked here, and whether it is.
    may_ask: bool,
    asks: bool,
    busy: bool,
    none: bool,
    _subscriptions: [Subscription; 2],
}
impl EventEmitter<Closed> for Add {}

/// What starts the flow, by the name the server knows it by.
fn starter(definition: &Value) -> String {
    let name = match Start::of(definition) {
        Start::Event => return schedule::event(definition).unwrap_or_default().to_owned(),
        Start::ByHand => "manual",
        Start::Timed => "schedule",
        Start::Webhook => "incoming_webhook",
        Start::Agent => "agent",
    };
    name.to_owned()
}

impl Add {
    pub fn open(
        editor: &Editor,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Entity<Self> {
        let catalog = editor.catalog.clone();
        let definition = editor.definition.clone();
        let known = catalog.read(cx);
        let usual = known.suggested(&definition, &slot, cx);
        // Only steps whose results can be read here: what stands on another path is none of the model's business.
        let visible = known.variables(&definition, &slot);
        let visible: HashSet<String> = visible
            .into_iter()
            .filter(|one| one.reference.variable == "context")
            .filter_map(|one| match one.reference.path.into_iter().next()? {
                Part::Name(name) => Some(name),
                Part::At(_) => None,
            })
            .collect();
        let calls = tree::walk(&editor.nodes).into_iter();
        let calls = calls.filter(|node| visible.contains(&node.name));
        let mut previous: Vec<String> = calls
            .filter(|node| matches!(node.kind, Kind::Call(_)))
            .filter_map(|node| node.capability().map(str::to_owned))
            .collect();
        previous.drain(..previous.len().saturating_sub(3));
        let starter = starter(&definition);
        let way = editor.way_to(&slot, cx);
        let add = cx.new(|cx| {
            let picker = cx.new(|cx| Picker::new(catalog.clone(), What::Steps, window, cx));
            picker.update(cx, |picker, cx| picker.suggest(usual.clone(), None, cx));
            picker.focus_handle(cx).focus(window, cx);
            let hint = cx.text("flows.suggest.goal");
            let goal = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            let subscriptions = [
                cx.subscribe(&picker, |_, _, picked: &Picked, cx| {
                    cx.emit(Closed(Some(picked.0.clone())));
                }),
                cx.subscribe(&goal, |this: &mut Self, _, event, cx| match event {
                    InputEvent::PressEnter { .. } => this.ask(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }),
            ];
            cx.work(
                |api| {
                    let path = "/workspace-api/capabilities?availability=automation.step.suggest";
                    api.get::<Value>(path)
                },
                |this, answer, cx| {
                    let state = answer.unwrap_or_default();
                    this.may_ask = state[0]["availability"]["state"] == "ready";
                    cx.notify();
                },
            );
            Self {
                picker,
                goal,
                starter,
                previous,
                usual,
                way,
                catalog,
                may_ask: false,
                asks: false,
                busy: false,
                none: false,
                _subscriptions: subscriptions,
            }
        });
        let heard = cx.subscribe_in(&add, window, move |this, _, closed: &Closed, window, cx| {
            let slot = slot.clone();
            this.chosen(closed.0.clone(), slot, window, cx);
        });
        // As long as the picker itself.
        add.update(cx, |_, cx| cx.on_release(move |_, _| drop(heard)).detach());
        add
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let goal = self.goal.read(cx).value().trim().to_owned();
        if goal.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        self.none = false;
        cx.notify();
        let ask = json!({
            "goal": goal.chars().take(500).collect::<String>(),
            "starter": self.starter,
            "previous": self.previous,
        });
        cx.call::<crate::flow::Plain<StepSuggest>>(ask, |this, answer, cx| {
            this.busy = false;
            let answer = answer.unwrap_or_default();
            let found = answer["suggestions"].as_array().into_iter().flatten();
            let entries = this.catalog.read(cx).entries.clone();
            let found = found.filter_map(|one| {
                let id = one["id"].as_str()?;
                let known = entries.iter().find(|entry| entry.id == id)?;
                known.is_ready().then(|| Suggested {
                    id: id.to_owned(),
                    reason: one["reason"].as_str().unwrap_or_default().to_owned().into(),
                    list: None,
                })
            });
            let found: Vec<_> = found.collect();
            this.none = found.is_empty();
            let (shown, title) = match this.none {
                true => (this.usual.clone(), "flows.suggest.title"),
                false => (found, "flows.suggest.results"),
            };
            this.picker
                .update(cx, |picker, cx| picker.suggest(shown, Some(title), cx));
            cx.notify();
        });
    }

    fn turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asks = !self.asks;
        self.none = false;
        let usual = self.usual.clone();
        let title = self.asks.then_some("flows.suggest.title");
        self.picker
            .update(cx, |picker, cx| picker.suggest(usual, title, cx));
        let field = match self.asks {
            true => self.goal.focus_handle(cx),
            false => self.picker.focus_handle(cx),
        };
        field.focus(window, cx);
        cx.notify();
    }
}

impl Editor {
    /// Where a step would be put in: the ways that lead there, and when the last of them is taken.
    fn way_to(&self, slot: &Slot, cx: &App) -> (Vec<SharedString>, Option<SharedString>) {
        let leads = |sequence: &str| {
            let inside = format!("{sequence}/");
            slot.sequence == sequence || slot.sequence.starts_with(&inside)
        };
        let asked = words::asked_for(&self.definition);
        let (mut way, mut said) = (vec![], None);
        for node in tree::walk(&self.nodes) {
            if !leads(&node.pointer) {
                continue;
            }
            match &node.kind {
                Kind::Branch(_, paths) => {
                    let Some(path) = paths.iter().find(|path| leads(&path.sequence)) else {
                        continue;
                    };
                    way.push(path.label.clone().into());
                    if path.sequence == slot.sequence {
                        said = Some(match &path.when {
                            Some(when) => words::condition(when, asked, cx).into(),
                            None => cx.text("flows.condition.fallback"),
                        });
                    }
                }
                Kind::Loop(_) => way.push(cx.text("flows.step.forEach")),
                Kind::Group(_) => way.push(node.name.clone().into()),
                Kind::Try(..) => {
                    way.push(cx.text(if leads(&format!("{}/catch/do", node.pointer)) {
                        "flows.chart.catchBody"
                    } else {
                        "flows.chart.tryBody"
                    }))
                }
                _ => {}
            }
        }
        // After a choice every way comes to the same place, and after a loop its last round.
        let before = slot.index.checked_sub(1);
        let nodes = tree::walk(&self.nodes);
        let before = before.and_then(|index| {
            let mut nodes = nodes.into_iter();
            nodes.find(|node| node.pointer == tree::pointer(&slot.sequence, index, &node.name))
        });
        match before.map(|node| &node.kind) {
            Some(Kind::Branch(..)) => {
                way.push(cx.text("flows.condition.merge"));
                said = Some(cx.text("flows.add.afterPaths"));
            }
            Some(Kind::Loop(_)) => {
                way.push(cx.text("flows.step.afterLoop"));
                said = None;
            }
            _ => {}
        }
        (way, said)
    }

    fn chosen(
        &mut self,
        entry: Option<crate::catalog::Entry>,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.adding = None;
        self.chart.update(cx, |chart, cx| chart.insert_at(None, cx));
        let step = entry
            .as_ref()
            .and_then(|entry| step_of(&self.definition, entry, cx));
        let Some((entry, (name, task))) = entry.zip(step) else {
            return cx.notify();
        };
        self.catalog
            .update(cx, |catalog, cx| catalog.used(&entry.id, cx));
        let mut added = None;
        self.change(
            "",
            |definition| added = tree::insert(definition, &slot, &name, task),
            cx,
        );
        if let Some(added) = added {
            self.reveal(&added, window, cx);
        }
    }
}

impl Render for Add {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let ask = self.may_ask.then(|| {
            let label = if self.asks {
                "flows.suggest.browse"
            } else {
                "flows.suggest.ask"
            };
            link("suggest", "", cx.text(label), cx)
                .on_click(cx.listener(|this, _, window, cx| this.turn(window, cx)))
                .named("suggest")
        });
        let close = round("close-add", "close", cx.text("flows.add.close"), cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed(None))));
        let head = row()
            .flex_none()
            .child(
                title_of(cx.text("flows.add.title"))
                    .flex_1()
                    .font_weight(gpui::FontWeight::NORMAL),
            )
            .children(ask)
            .child(div().relative().child(close).named("close-add"));
        let (way, said) = &self.way;
        let way = (!way.is_empty()).then(|| {
            let way: Vec<_> = way.iter().map(|one| one.to_string()).collect();
            let way = div()
                .px(px(12.))
                .py(px(4.))
                .rounded(px(16.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .font_weight(ows_ui::MEDIUM)
                .child(way.join(" \u{203a} "));
            let said = said.clone().map(|said| div().min_w_0().says(said));
            row()
                .flex_none()
                .flex_wrap()
                .gap_x(px(10.))
                .gap_y(px(4.))
                .mt(px(6.))
                .mb(px(8.))
                .text_color(paint.on_surface_variant)
                .child(way)
                .children(said)
                .named("add-place")
        });
        let goal = self.asks.then(|| {
            let send = cx.text(match self.busy {
                true => "flows.suggest.pending",
                false => "flows.suggest.send",
            });
            let send = link("send-goal", "", send, cx)
                .loading(self.busy)
                // Without a goal it does nothing, and looks as it always does: the page's way.
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.ask(cx)));
            let field = Styled::h(ows_ui::parts::input(&self.goal, cx), px(NARROW))
                .ps(px(24.))
                .bg(paint.surface_tonal)
                .border_color(paint.surface_tonal)
                .disabled(self.busy)
                .suffix(div().relative().child(send.named("send-goal")));
            let field = div().relative().mb(px(4.)).child(field).named("goal");
            column()
                .flex_none()
                .mt(px(12.))
                .child(field)
                .child(hint(cx.text("flows.suggest.notice"), cx))
                .when(self.none, |form| {
                    form.child(hint(cx.text("flows.suggest.fallback"), cx))
                })
        });
        column()
            .size_full()
            .p(px(24.))
            .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(Closed(None));
                }
            }))
            .child(head)
            .children(way)
            .children(goal)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(!self.asks, |list| list.mt(px(12.)))
                    .child(self.picker.clone()),
            )
            .named(SharedString::from("add-step"))
    }
}
