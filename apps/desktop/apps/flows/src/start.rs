//! What a flow asks for before it runs.

use crate::{
    draw::{entered, offered},
    editor::form::{hint, labeled},
    flow::{Flow, Plain},
};
use gpui::{
    App, Context, Div, Entity, Render, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_api::automation::FlowRun;
use ows_ui::{
    Calls, Paints, Sides, Words,
    parts::{Ask, column},
};
use serde_json::{Map, Value, json};

/// Asks for the values a flow wants and runs it, or runs it at once where it wants none. `then` gets the run.
pub fn run(
    flow: &Flow,
    then: impl FnOnce(&str, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let schema = flow
        .definition
        .pointer("/input/schema/document")
        .cloned()
        .unwrap_or_default();
    let fields = Fields::new(&schema, window, cx);
    let id = flow.id.clone();
    let form = cx.new(|_| Starting {
        id,
        fields,
        busy: false,
        problem: None,
        then: Some(Box::new(then)),
    });
    let title = cx.text_with("flows.mine.run", &[("name", (&flow.name).into())]);
    let shown = form.clone();
    Ask::new(title, cx.text("flows.mine.runNow")).open(
        move |_, _| shown.clone().into_any_element(),
        move |window, cx| {
            form.update(cx, |form, cx| form.submit(window, cx));
            false
        },
        window,
        cx,
    );
}

/// The values a flow that a person starts asks for.
pub struct Fields(Vec<Asked>);
struct Asked {
    name: String,
    /// What it is called for people.
    title: Option<String>,
    kind: String,
    hint: Option<String>,
    required: bool,
    input: Entity<InputState>,
}
impl Asked {
    fn control(&self, cx: &App) -> Div {
        let name = format!("value {}", self.name);
        if self.kind != "boolean" {
            return entered(&name, &self.input, cx);
        }
        let values = ["", "true", "false"];
        let labels = [
            "\u{2014}".into(),
            cx.text("flows.panel.yes"),
            cx.text("flows.panel.no"),
        ];
        let current = self.input.read(cx).value();
        let at = values.iter().position(|value| current == *value);
        let at = at.unwrap_or_default();
        let offers = labels.iter().enumerate();
        let offers = offers.map(|(one, label)| (one == at, label.clone()));
        let input = self.input.clone();
        let chosen = move |at: usize, window: &mut Window, cx: &mut App| {
            input.update(cx, |input, cx| input.set_value(values[at], window, cx));
            window.refresh();
        };
        offered(name, labels[at].clone(), offers.collect(), cx, chosen)
    }
}
impl Fields {
    pub fn new(schema: &Value, window: &mut Window, cx: &mut App) -> Self {
        let required = schema["required"].as_array().cloned().unwrap_or_default();
        let fields = schema["properties"].as_object().into_iter().flatten();
        Self(
            fields
                .map(|(name, field)| Asked {
                    name: name.clone(),
                    title: field["title"].as_str().map(str::to_owned),
                    kind: field["type"].as_str().unwrap_or("string").to_owned(),
                    hint: field["description"].as_str().map(str::to_owned),
                    required: required.iter().any(|one| one == name),
                    input: cx.new(|cx| InputState::new(window, cx)),
                })
                .collect(),
        )
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Tells the view as the values change.
    pub fn follow<V: 'static>(
        &self,
        changed: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Vec<Subscription> {
        let inputs = self.0.iter();
        let heard = inputs.map(|asked| {
            cx.subscribe(&asked.input, move |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    changed(this, cx);
                }
            })
        });
        heard.collect()
    }
    pub fn values(&self, cx: &App) -> Value {
        let mut values = Map::new();
        for field in &self.0 {
            let text = field.input.read(cx).value().trim().to_owned();
            if text.is_empty() {
                continue;
            }
            let value = match field.kind.as_str() {
                "number" | "integer" => serde_json::from_str::<serde_json::Number>(&text)
                    .map_or(Value::String(text), Value::Number),
                "boolean" => Value::Bool(text == "true"),
                _ => Value::String(text),
            };
            values.insert(field.name.clone(), value);
        }
        Value::Object(values)
    }
    /// The fields under each other. One who starts the flow reads the names it knows them by and what each is for, one
    /// who tries it what they are called.
    pub fn draw(&self, tries: bool, cx: &App) -> Div {
        column()
            .w_full()
            .gap(px(16.))
            .children(self.0.iter().map(|asked| {
                let mark = if asked.required { " *" } else { "" };
                let title = asked
                    .title
                    .as_ref()
                    .filter(|title| tries && !title.is_empty());
                let name = title.unwrap_or(&asked.name);
                let said = asked.hint.clone().filter(|_| !tries);
                let control = column().w_full().gap(px(4.));
                let control = control.children(said.map(|said| hint(said, cx)));
                labeled(format!("{name}{mark}"), control.child(asked.control(cx)))
            }))
    }
}

/// What follows once the flow runs.
type Then = Box<dyn FnOnce(&str, &mut Window, &mut App)>;
struct Starting {
    then: Option<Then>,
    id: String,
    fields: Fields,
    busy: bool,
    problem: Option<SharedString>,
}
impl Starting {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let input = json!({ "id": self.id, "mode": "live", "input": self.fields.values(cx) });
        cx.call_in::<Plain<FlowRun>>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(started) => {
                    gpui_component::WindowExt::close_dialog(window, cx);
                    let run = started["run"].as_str().unwrap_or_default();
                    if let Some(then) = this.then.take() {
                        then(run, window, cx);
                    }
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
}
impl Render for Starting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        column()
            .gap(px(12.))
            .child(self.fields.draw(false, cx))
            .when(self.fields.is_empty(), |form| {
                form.says(cx.text("flows.starter.manualLine"))
            })
            .children(
                self.problem
                    .clone()
                    .map(|problem| div().text_color(paint.error).says(problem)),
            )
    }
}
