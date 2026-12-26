//! The page of one run: its flow as a chart with what became of each step, and the step that is looked at.

use super::{Moved, Watched, faces};
use crate::{
    chart::{Act, Chart},
    editor::{PANEL, both},
    flow::{Flow, Plain},
    model::tree::read,
};
use gpui::{
    AnyElement, App, Context, Entity, Pixels, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_api::automation::FlowGet;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words, apart,
    cards::Tone,
    open,
    pane::Pane,
    parts::{Worded, column, glyph, icon_button, measured, small_button, waiting},
    place::Head,
};
use serde_json::{Value, json};

/// From how much room on the buttons of the head have words.
const WORDS_FROM: f32 = 680.;

/// `#/flows/r/<run>`: a run that is open.
pub struct RunPage {
    watched: Entity<Watched>,
    chart: Entity<Chart>,
    flow: Option<Flow>,
    /// The definition the run used, once it is read.
    definition: Option<Value>,
    /// How much room it has at the right of the list, or in a window of its own.
    room: Pixels,
    pane: Pane,
    _subscriptions: Vec<Subscription>,
}
impl RunPage {
    pub fn new(id: &str, cx: &mut Context<Self>) -> Self {
        let watched = cx.new(|cx| Watched::new(id, cx));
        let chart = cx.new(Chart::new);
        let subscriptions = vec![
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
        if self.definition.is_none() {
            self.definition = Some(Value::Null);
            let input = json!({ "id": run.flow, "revision": run.revision });
            cx.call::<Plain<FlowGet>>(input, |this, answer, cx| {
                if let Some(flow) = answer.ok().and_then(Flow::read) {
                    let nodes = read(&flow.definition);
                    this.watched.update(cx, |watched, _| watched.nodes = nodes);
                    this.definition = Some(flow.definition);
                    this.moved(cx);
                }
            });
            cx.call::<Plain<FlowGet>>(json!({ "id": run.flow }), |this, answer, cx| {
                this.flow = answer.ok().and_then(Flow::read);
                cx.notify();
            });
        }
        if let Some(definition) = self.definition.clone().filter(Value::is_object) {
            let faces = faces(&run, &self.watched.read(cx).nodes, cx);
            self.chart
                .update(cx, |chart, cx| chart.show(&definition, faces, cx));
        }
        if let Some(next) = self.watched.update(cx, |watched, _| watched.next()) {
            self.look(Some(next), cx);
        }
        cx.notify();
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
        let tone = match run.state.as_str() {
            "done" => Tone::Good,
            "failed" => Tone::Bad,
            "waiting" | "retrying" => Tone::Look,
            _ => Tone::Plain,
        };
        head.badges = vec![(cx.text(&format!("flows.state.{}", run.state)), tone)];
        head.route = Some(Route::of(["flows", "r", &run.id]));
        let trace = Route::of(["flows", "traces"]).with("run", &run.id);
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
        let trace = act("open-trace", "history", "flows.nav.traces", trace);
        let flow = flow.map(|flow| act("open-flow", "conversion_path", "flows.run.openFlow", flow));
        head.actions = [trace].into_iter().chain(flow).collect();
        head.draw(room, window, cx)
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
            (watched.summary(flow.as_ref(), true, cx), watched.detail(cx))
        });
        let chart = div().size_full().child(self.chart.clone());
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
    }
}
