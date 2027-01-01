//! Everything a flow can start on or do here, with what each needs, gives and is used by.

use crate::{
    catalog::{Catalog, Choice, Entry, Made, external},
    draw::{code, marker, place},
    flow::{self, Flow, Plain},
    model::{schedule::Start, tree},
    picker::{Picked, Picker, What},
    words,
};
use gpui::{
    App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, scroll::ScrollableElement};
use ows_api::automation::{FlowList, TemplateList};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, open,
    parts::{button, column, framed, quiet, row, toast_problem},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// What uses a capability or an event: `(id, name)` of each flow or template.
type Uses = Vec<(String, SharedString, HashSet<String>)>;

pub struct Library {
    catalog: Entity<Catalog>,
    picker: Entity<Picker>,
    flows: Option<Uses>,
    /// Whether what a detail says has been asked for.
    learned: bool,
    templates: Uses,
    /// What the caller's token must hold for each capability.
    scopes: HashMap<String, String>,
    _subscriptions: [Subscription; 2],
}

impl Library {
    pub fn new(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let picker = cx.new(|cx| Picker::new(catalog.clone(), What::Library, window, cx));
        let show = |this: &mut Self,
                    _: &Entity<Picker>,
                    picked: &Picked,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            this.show(picked.0.clone(), window, cx);
        };
        let picked = cx.subscribe_in(&picker, window, show);
        let again = |this: &mut Self, cx: &mut Context<Self>| {
            if this.learned {
                this.read_flows(cx);
            }
        };
        let changed = flow::follow(None, again, cx);
        Self {
            catalog,
            picker,
            flows: None,
            learned: false,
            templates: vec![],
            scopes: HashMap::new(),
            _subscriptions: [picked, changed],
        }
    }

    /// Opens what there is to know of one of them.
    fn show(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        self.learn(cx);
        let title = entry.label.clone();
        let library = cx.entity();
        let details = cx.new(|cx| Details {
            _read: cx.observe(&library, |_, _, cx| cx.notify()),
            library,
            entry,
            technical: false,
            busy: false,
        });
        window.open_dialog(cx, move |dialog, _, _| {
            framed(dialog, title.clone(), 640.).child(details.clone())
        });
    }

    fn read_flows(&mut self, cx: &mut Context<Self>) {
        cx.call::<Plain<FlowList>>(json!({ "format": "document" }), |this, answer, cx| {
            let flows = answer.map(Flow::list).unwrap_or_default();
            let uses = flows.iter().map(|flow| {
                let used = used(&flow.definition, this.catalog.read(cx), cx);
                (flow.id.clone(), flow.name.clone().into(), used)
            });
            this.flows = Some(uses.collect());
            cx.notify();
        });
    }
    /// Reads who uses what and what each asks of a program, once the person looks at one of them.
    fn learn(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.learned, true) {
            return;
        }
        self.read_flows(cx);
        #[derive(Deserialize)]
        struct Known {
            id: String,
            requires: Requires,
        }
        #[derive(Deserialize)]
        struct Requires {
            scopes: Vec<String>,
        }
        cx.work(
            |api| api.get::<Vec<Known>>("/workspace-api/capabilities"),
            |this, answer, cx| {
                let known = answer.unwrap_or_default().into_iter();
                let scopes = known.filter(|one| !one.requires.scopes.is_empty());
                this.scopes = scopes
                    .map(|one| (one.id, one.requires.scopes.join(", ")))
                    .collect();
                cx.notify();
            },
        );
        cx.call::<Plain<TemplateList>>(json!({}), |this, answer, cx| {
            let answer = answer.unwrap_or_default();
            let templates = answer["templates"].as_array().into_iter().flatten();
            let uses = templates.filter_map(|template| {
                let definition = template.get("definition")?;
                let id = template["id"].as_str()?;
                let own = cx.language().text_if(&format!("flows.template.{id}.name"));
                let name = own
                    .unwrap_or_else(|| template["name"].as_str().unwrap_or(id).to_owned().into());
                Some((
                    id.to_owned(),
                    name,
                    used(definition, this.catalog.read(cx), cx),
                ))
            });
            this.templates = uses.collect();
            cx.notify();
        });
    }
}

/// What there is to know of one entry, in a dialog: what it does, what it needs, and what is made with it.
struct Details {
    library: Entity<Library>,
    entry: Entry,
    technical: bool,
    busy: bool,
    _read: Subscription,
}

impl Details {
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let entry = self.entry.clone();
        self.busy = true;
        let mut definition = flow::empty(&entry.label);
        begin(&mut definition, &entry, cx);
        let catalog = self.library.read(cx).catalog.clone();
        catalog.update(cx, |catalog, cx| catalog.used(&entry.id, cx));
        flow::create(
            &definition,
            &entry.label,
            window,
            cx,
            |this: &mut Self, error, window, cx| {
                this.busy = false;
                toast_problem(&error, window, cx);
                cx.notify();
            },
        );
    }
}

impl Render for Details {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let entry = self.entry.clone();
        let (function, event) = match &entry.choice {
            Choice::Call(function) => (Some(function.clone()), None),
            Choice::Event(event) => (None, Some(event.clone())),
            Choice::Control(..) | Choice::Webhook(_) => (None, None),
        };
        let (lead, in_english) = match (&function, &event) {
            (Some(_), _) if entry.operation.is_some() => (entry.hint.clone(), None),
            (Some(function), _) => (
                words::description(&entry.id, &function.description, cx),
                None,
            ),
            (_, Some(event)) => words::event_details(&event.r#type, &event.description, cx),
            _ => (entry.hint.clone(), None),
        };
        let effect = function.as_ref();
        let kinds = [
            Some(entry.source_label()).filter(|app| !app.is_empty()),
            Some(cx.text(entry.sort.label())),
            effect.map(|function| cx.text(&format!("flows.add.effect.{}", function.effect))),
        ];
        let kinds: Vec<_> = kinds.iter().flatten().map(SharedString::as_ref).collect();
        let part = |id: &str| div().font_weight(FontWeight::BOLD).says(cx.text(id));
        let refused = function.as_ref().filter(|_| !entry.is_ready());
        let refused = refused.map(|function| {
            let why = &function.availability;
            let why = words::unavailable(&why.state, why.reason.as_deref(), cx);
            div().text_color(paint.on_surface_variant).says(why)
        });
        let shape =
            |value: &Value| code(serde_json::to_string_pretty(value).unwrap_or_default(), cx);
        let output = function.as_ref().map(|one| &one.output);
        let output = match &entry.choice {
            Choice::Webhook(preset) => Some(&preset.schema),
            _ => output.or(event.as_ref().map(|one| &one.data)),
        };
        let input = entry
            .operation
            .as_ref()
            .map(|one| &one.schema)
            .or_else(|| function.as_ref().map(|one| &one.input));
        let fields = input.or(output).map(external::fields).unwrap_or_default();
        let parameters = (!fields.is_empty()).then(|| {
            let heading = if input.is_some() {
                "flows.panel.inputs"
            } else {
                "flows.catalog.eventFields"
            };
            column()
                .gap(px(4.))
                .child(part(heading))
                .children(fields.into_iter().map(|field| {
                    let text = if field.required {
                        format!("{} · {}", field.text, cx.text("flows.panel.required"))
                    } else {
                        field.text
                    };
                    div().child(text)
                }))
        });
        let technical = self.technical.then(|| {
            let shaped = |id: &str, value: &Value| {
                let part = column().gap(px(4.)).child(part(id));
                part.child(shape(value))
            };
            let id = function
                .as_ref()
                .map_or_else(|| entry.id.clone(), |one| one.name.clone());
            column()
                .gap(px(8.))
                .child(code(id, cx))
                .children(entry.operation.as_ref().map(|item| shape(&item.binding)))
                .children(in_english.map(|words| quiet(words, cx)))
                .children(input.map(|schema| shaped("flows.panel.inputs", schema)))
                .children(output.map(|output| shaped("flows.panel.availableOutputs", output)))
        });
        let fold = row()
            .id("technical")
            .role(Role::Button)
            .aria_label(cx.text("flows.panel.technicalDetails"))
            .aria_expanded(self.technical)
            .tab_index(0)
            .relative()
            .gap(px(4.))
            .cursor_pointer()
            .focus_visible(|fold| fold.underline())
            .child(marker(self.technical, 14.).ms(px(-3.)))
            .says(cx.text("flows.panel.technicalDetails"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.technical = !this.technical;
                cx.notify();
            }))
            .named("technical");
        let library = self.library.read(cx);
        let uses = |of: &Uses| -> Vec<(String, SharedString)> {
            let of = of.iter().filter(|(_, _, used)| used.contains(&entry.id));
            of.map(|(id, name, _)| (id.clone(), name.clone())).collect()
        };
        let flows = library.flows.as_ref().map(uses);
        let templates = uses(&library.templates);
        let scopes = function
            .as_ref()
            .and_then(|one| library.scopes.get(&one.id))
            .cloned();
        let access = function.is_some().then(|| {
            let scopes = scopes.unwrap_or_else(|| cx.text("flows.catalog.accessCheck").into());
            cx.text_with("flows.catalog.access", &[("scopes", scopes.into())])
        });
        let flows = match flows {
            None => ows_ui::parts::waiting(cx).into_any_element(),
            Some(flows) => {
                let count = cx.text_with("flows.catalog.used", &[("count", flows.len().into())]);
                let links = flows.into_iter().map(|(id, name)| {
                    let route = Route::of(["flows", "f", &id]);
                    div()
                        .id(SharedString::from(format!("user {id}")))
                        .role(Role::Link)
                        .aria_label(name.clone())
                        .py(px(4.))
                        .text_color(paint.primary)
                        .cursor_pointer()
                        .hover(|link| link.underline())
                        .says(name)
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            open(route.clone(), window, cx);
                        })
                });
                column()
                    .child(div().font_weight(FontWeight::BOLD).says(count))
                    .children(links)
                    .into_any_element()
            }
        };
        let make = button("create-with")
            .w_full()
            .loading(self.busy)
            .disabled(!entry.is_ready())
            .label(cx.text("flows.catalog.create"))
            .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
            .named("create-with");
        column()
            .id("entry-details")
            .max_h(px(560.))
            .gap(px(12.))
            .child(div().child(kinds.join(" \u{b7} ")))
            .child(div().text_color(paint.on_surface_variant).says(lead))
            .children(access)
            .children(parameters)
            .child(
                column()
                    .gap(px(8.))
                    .items_to_start()
                    .child(fold)
                    .children(technical),
            )
            .when(!templates.is_empty(), |detail| {
                let names = templates.into_iter();
                let names = names
                    .map(|(_, name)| row().gap(px(8.)).ps(px(8.)).child("\u{2022}").says(name));
                detail.child(
                    column()
                        .gap(px(2.))
                        .child(part("flows.catalog.examples"))
                        .children(names),
                )
            })
            .child(flows)
            .children(refused)
            .child(make)
            .overflow_y_scrollbar()
    }
}

/// The capabilities, events and blocks a definition is made of, by their ids.
fn used(definition: &Value, catalog: &Catalog, cx: &App) -> HashSet<String> {
    let mut used = Made::of(definition, catalog, cx).calls;
    if let Some(event) = crate::model::schedule::event(definition) {
        used.insert(event.to_owned());
    }
    if let Some(preset) = definition
        .pointer("/document/metadata/incomingWebhook/preset")
        .and_then(Value::as_str)
    {
        used.insert(preset.to_owned());
    }
    let nodes = tree::read(definition);
    for node in tree::walk(&nodes) {
        if definition
            .pointer("/document/metadata/connectorWatch")
            .and_then(Value::as_str)
            == Some(&node.name)
        {
            used.insert(format!(
                "watch:{}",
                external::operation_id(&node.task["with"])
            ));
        }
        let block = match &node.kind {
            tree::Kind::Branch(..) => "checkIf",
            tree::Kind::Loop(_) => "loop",
            tree::Kind::Wait => "wait",
            tree::Kind::Listen(event) => {
                used.extend(event.clone());
                "listen"
            }
            tree::Kind::Try(..) => "try",
            tree::Kind::Set if tree::Filter::of(&node.task).is_some() => "filter",
            _ => continue,
        };
        used.insert(block.to_owned());
    }
    used
}

/// The step an entry stands for, with the name it takes in a definition.
pub fn step_of(definition: &Value, entry: &Entry, cx: &App) -> Option<(String, Value)> {
    match &entry.choice {
        Choice::Call(function) => {
            let Some(operation) = &entry.operation else {
                return Some(tree::call(definition, &function.name));
            };
            let base: String = operation.binding["operation"]
                .as_str()?
                .chars()
                .take(50)
                .collect();
            let name = tree::unique_in(definition, &base);
            let task = json!({"call": function.name, "with": operation.binding, "export": tree::export(&name)});
            Some((name, task))
        }
        Choice::Control(control, list) => {
            let (yes, no) = (
                cx.text("flows.panel.yesPath"),
                cx.text("flows.panel.otherwisePath"),
            );
            Some(tree::control(
                definition,
                *control,
                list.as_deref(),
                (&yes, &no),
            ))
        }
        Choice::Event(_) | Choice::Webhook(_) => None,
    }
}

/// Puts the chosen starter or first step into the flow.
pub(crate) fn begin(definition: &mut Value, entry: &Entry, cx: &App) {
    if let Choice::Webhook(preset) = &entry.choice {
        preset.start(definition);
    } else if let Choice::Event(event) = &entry.choice {
        let zone = cx.time_zone();
        crate::model::schedule::choose(definition, Start::Event, Some(&event.r#type), &zone);
    } else if let Some((name, task)) = step_of(definition, entry, cx) {
        if entry.is_watch() {
            if let Some(key) = definition
                .pointer("/document/metadata/connectorWatch")
                .and_then(Value::as_str)
                .map(str::to_owned)
                && let Some(first) = definition["do"]
                    .get_mut(0)
                    .and_then(|item| item.get_mut(&key))
                && first["call"] == task["call"]
            {
                if ["connector", "operation", "connection"]
                    .iter()
                    .any(|field| first["with"][*field] != task["with"][*field])
                {
                    first["with"] = task["with"].clone();
                }
                return;
            }
            let zone = cx.time_zone();
            crate::model::schedule::choose(definition, Start::Timed, None, &zone);
            definition["schedule"] = json!({"every": "PT15M"});
            definition["document"]["metadata"]["connectorWatch"] = json!(name);
        }
        tree::insert(definition, &tree::slot(""), &name, task);
    }
}

/// The person's time zone, by its name.
pub trait Zone {
    fn time_zone(&self) -> String;
}
impl Zone for App {
    fn time_zone(&self) -> String {
        use ows_ui::When;
        let name = self.clock().zone.iana_name().map(str::to_owned);
        name.unwrap_or_else(|| "UTC".into())
    }
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let none = None::<Div>;
        place(
            cx.text("flows.catalog.title"),
            none,
            self.picker.clone(),
            cx,
        )
    }
}
