//! The page of one run: its flow as a chart with what became of each step, and the step that is looked at.

use super::{Moved, Watched, went};
use crate::{
    catalog::Catalog,
    chart::{Act, Chart},
    editor::{Fact, PANEL, both},
    flow::{Flow, Plain},
    model::tree::read,
    told::Told,
    traces::Traces,
};
use gpui::{
    AnyElement, App, Context, Div, Entity, Pixels, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_api::automation::FlowGet;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words, apart, open,
    pane::Pane,
    parts::{Pressed, Worded, column, glyph, icon_button, measured, row, small_button, waiting},
    place::Head,
};
use serde_json::{Value, json};
use std::{collections::HashMap, rc::Rc};

/// From how much room on the buttons of the head have words.
const WORDS_FROM: f32 = 680.;

/// `#/flows/r/<run>`: a run that is open.
pub struct RunPage {
    watched: Entity<Watched>,
    chart: Entity<Chart>,
    flow: Option<Flow>,
    /// The definition the run used, once it is read.
    definition: Option<Value>,
    /// What the run did outside of its steps, under them.
    trace: Entity<Traces>,
    catalog: Entity<Catalog>,
    /// What the cards name: files, people and connections, by what was asked for.
    facts: HashMap<String, Fact>,
    /// How much room it has at the right of the list, or in a window of its own.
    room: Pixels,
    pane: Pane,
    _subscriptions: Vec<Subscription>,
}
impl RunPage {
    pub fn new(id: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let trace = cx.new(|cx| Traces::of_run(id, window, cx));
        let watched = cx.new(|cx| Watched::new(id, cx));
        let chart = cx.new(Chart::new);
        let catalog = Catalog::shared(cx);
        let subscriptions = vec![
            cx.observe(&catalog, |this, _, cx| this.moved(cx)),
            cx.subscribe(&watched, |this, _, _: &Moved, cx| this.moved(cx)),
            cx.subscribe(&chart, |this, _, act, cx| {
                if let Act::Select(pointer) = act {
                    this.look(Some(pointer.clone()), cx);
                }
            }),
        ];
        Self {
            watched,
            chart,
            flow: None,
            definition: None,
            trace,
            catalog,
            facts: HashMap::new(),
            room: px(0.),
            pane: Pane::kept("flows", PANEL, cx),
            _subscriptions: subscriptions,
        }
    }
    fn look(&mut self, pointer: Option<String>, cx: &mut Context<Self>) {
        self.chart
            .update(cx, |chart, cx| chart.select(pointer.clone(), cx));
        self.watched.update(cx, |watched, cx| {
            watched.selected = pointer;
            cx.notify();
        });
        cx.notify();
    }
    fn moved(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.watched.read(cx).run.ready().cloned() else {
            return cx.notify();
        };
        self.trace.update(cx, Traces::answered);
        if self.definition.is_none() {
            self.definition = Some(Value::Null);
            let input = json!({ "id": run.flow, "revision": run.revision });
            cx.call::<Plain<FlowGet>>(input, |this, answer, cx| {
                let flow = answer.ok().and_then(Flow::read);
                let nodes = flow.as_ref().map(|flow| read(&flow.definition));
                this.watched.update(cx, |watched, _| {
                    watched.bare = nodes.is_none();
                    watched.nodes = nodes.unwrap_or_default();
                });
                this.definition = flow.map(|flow| flow.definition).or(Some(Value::Null));
                this.moved(cx);
            });
            cx.call::<Plain<FlowGet>>(json!({ "id": run.flow }), |this, answer, cx| {
                this.flow = answer.ok().and_then(Flow::read);
                cx.notify();
            });
        }
        if let Some(definition) = self.definition.clone().filter(Value::is_object) {
            let nodes = self.watched.read(cx).nodes.clone();
            let mut faces = self.told(&definition, &nodes, cx);
            went(&run, &nodes, &mut faces, cx);
            let event = self.catalog.read(cx).starts(&definition).cloned();
            self.chart.update(cx, |chart, cx| {
                let event = event.as_ref().map(|event| event.description.as_str());
                chart.show(&definition, event, faces, cx);
            });
        }
        if let Some(next) = self.watched.update(cx, |watched, _| watched.next()) {
            self.look(Some(next), cx);
        }
        cx.notify();
    }
}

impl Told for RunPage {
    fn catalog(&self) -> &Entity<Catalog> {
        &self.catalog
    }
    fn fact(&mut self, id: &'static str, input: Value, cx: &mut Context<Self>) -> Fact {
        let name = format!("{id} {input}");
        if let Some(fact) = self.facts.get(&name) {
            return fact.clone();
        }
        self.facts.insert(name.clone(), Fact::Waiting);
        cx.work(
            move |api| api.call_value(id, &input),
            move |this, answer, cx| {
                let fact = answer.map_or(Fact::Failed, |value| Fact::Ready(Rc::new(value)));
                this.facts.insert(name, fact);
                this.moved(cx);
            },
        );
        Fact::Waiting
    }
}

impl RunPage {
    /// What it is called: as its flow is now, or as it was when it ran.
    pub fn called(&self, cx: &App) -> Option<SharedString> {
        let flow = self.flow.as_ref().map(|flow| flow.name.clone());
        let run = self.watched.read(cx).run.ready();
        let name = flow.or_else(|| run?.name.clone())?;
        Some(name.into())
    }

    pub fn head(&mut self, room: Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        self.room = room;
        let name = self.called(cx);
        let name = name.unwrap_or_else(|| cx.text("flows.run.title"));
        let mut head = Head::of("flows", name);
        let Some(run) = self.watched.read(cx).run.ready() else {
            return head.draw(room, window, cx);
        };
        head.route = Some(Route::of(["flows", "r", &run.id]));
        let flow = self.flow.as_ref();
        let flow = flow.map(|flow| Route::of(["flows", "f", &flow.id]));
        let act = |id: &'static str, icon: &str, label: &str, to: Route| {
            let button = if room >= px(WORDS_FROM) {
                small_button(id)
                    .ghost()
                    .icon(glyph(icon))
                    .worded(cx.text(label))
            } else {
                icon_button(id, icon, cx.text(label))
            };
            button
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(id)
                .into_any_element()
        };
        let flow = flow.map(|flow| act("open-flow", "conversion_path", "flows.run.openFlow", flow));
        head.actions = flow.into_iter().collect();
        head.draw(room, window, cx)
    }
}

impl RunPage {
    /// The steps of a run whose flow is gone, in the order they went.
    fn steps(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let watched = self.watched.read(cx);
        let steps = watched.run.ready().map(|run| run.steps.clone());
        let selected = watched.selected.clone();
        let lines = steps.unwrap_or_default().into_iter().enumerate();
        let lines = lines.map(|(at, step)| {
            let name = step.name.clone().unwrap_or_default();
            let state = cx.text(&format!("flows.state.{}", step.state));
            let label = SharedString::from(format!("{name} \u{b7} {state}"));
            let pointer = step.pointer.clone();
            let holds = selected.as_deref() == Some(&*step.pointer);
            row()
                .id(("went", at))
                .role(gpui::Role::Button)
                .aria_label(label.clone())
                .aria_selected(holds)
                .relative()
                .w_full()
                .min_h(px(44.))
                .px(px(16.))
                .justify_center()
                .rounded(px(12.))
                .cursor_pointer()
                .pressed(paint.focus_ring)
                .child(div().min_w_0().truncate().child(ows_ui::cut::cut(label)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.look(Some(pointer.clone()), cx);
                }))
                .named(format!("went {name}"))
        });
        let list = column()
            .id("went")
            .size_full()
            .overflow_y_scroll()
            .children(lines.collect::<Vec<_>>());
        div().size_full().bg(paint.surface_container).child(list)
    }
}

impl Render for RunPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let apart = apart::is_apart(window, cx);
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                cx.notify();
            }
        };
        let page = column()
            .relative()
            .size_full()
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .child(measured(room, cx))
            .children((!apart).then(|| self.head(self.room, window, cx)));
        match &self.watched.read(cx).run {
            Loaded::Waiting => return page.child(waiting(cx)),
            Loaded::Failed(error) => {
                let error = error.clone();
                let again = cx.listener(|this, _, _, cx| {
                    this.watched.update(cx, |watched, cx| watched.read(cx));
                });
                return page.child(crate::draw::unread(&error, "flows.gone.run", again, cx));
            }
            Loaded::Ready(_) => {}
        }
        let flow = self.flow.clone();
        let (summary, detail) = self.watched.update(cx, |watched, cx| {
            (watched.summary(flow.as_ref(), cx), watched.detail(cx))
        });
        let chart = if self.watched.read(cx).bare {
            self.steps(cx)
        } else {
            div().size_full().child(self.chart.clone())
        };
        let detail = div()
            .size_full()
            .child(
                div()
                    .id("details")
                    .size_full()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(detail),
            )
            .named("detail")
            .into_any_element();
        page.child(
            div()
                .px(px(16.))
                .py(px(10.))
                .border_b_1()
                .border_color(paint.divider)
                .children(summary),
        )
        .child(both(&self.pane, |this| &mut this.pane, chart, detail, cx))
        .child(
            div()
                .id("trace")
                .flex_none()
                .max_h(gpui::relative(0.4))
                .overflow_y_scroll()
                .px(px(24.))
                .py(px(16.))
                .border_t_1()
                .border_color(paint.divider)
                .child(self.trace.clone()),
        )
    }
}
