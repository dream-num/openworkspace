//! The panel of a step that calls a capability: what it does, and its inputs. Most are drawn by the schema alone; a
//! file, a place in a spreadsheet or an outside account has a field that knows what it is.

use super::{
    Editor,
    fields::Field,
    files::Files,
    form::{hint, labeled, lead, reference},
    outside,
};
use crate::{
    catalog::{AGENT_STEP, Catalog, SEND_MESSAGE, WAIT_UNTIL},
    choose::{FEW, Offer, choice},
    draw::seeks,
    model::{
        inputs::{self, Attached},
        tree::Node,
    },
    told::Told,
    words,
};
use gpui::{App, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use ows_api::Capability;
use ows_api::automation::function_list::Function;
use ows_ui::{
    Paints, Sides, Words,
    parts::{column, failed, waiting_rows},
};
use serde_json::{Map, Value, json};
use std::rc::Rc;

const SUBMIT: &str = "office.tool.submit";
const AI_ASK: &str = "automation.ai.ask";

/// A capability with the place of its inputs in the definition.
pub struct Action {
    pub id: String,
    pub base: String,
    pub schema: Value,
}
impl Action {
    fn of(&self, key: &str) -> &Value {
        &self.schema["properties"][key]
    }
    fn requires(&self, key: &str) -> bool {
        let required = self.schema["required"].as_array();
        required.is_some_and(|all| all.iter().any(|one| one == key))
    }
}

/// A field for a text of the author, such as a JSON Schema, kept in a place of its own.
struct Raw<'a> {
    at: String,
    label: SharedString,
    hint: Option<&'a str>,
}

impl Editor {
    pub(super) fn call_panel(
        &mut self,
        node: &Node,
        function: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = words::id_of(function).to_owned();
        let known = self.catalog.read(cx).function(function).cloned();
        let base = format!("{}/with", node.pointer);
        let catalog = self.catalog.read(cx);
        if known.is_none() && !catalog.is_ready() {
            // Whether the workspace has the step is known only when its list is here.
            let Some(problem) = catalog.problem.clone() else {
                return waiting_rows(4);
            };
            let again = cx.listener(|this, _, _, cx| this.catalog.update(cx, Catalog::read));
            return failed(&problem, again, cx);
        }
        let Some(known) = known else {
            let name = words::step(function, cx).to_string();
            let said = cx.text_with("flows.panel.missingFunction", &[("name", name.into())]);
            let form = column().w_full().gap(px(16.));
            return form.child(lead(said, cx)).child(self.raw(
                Raw {
                    at: base,
                    label: cx.text("flows.panel.inputs"),
                    hint: None,
                },
                window,
                cx,
            ));
        };
        let paint = cx.paint();
        let effect = (known.effect != "none").then(|| {
            let mut said = cx
                .text(&format!("flows.effect.{}", known.effect))
                .to_string();
            if known.preview == Some(true) {
                said = format!("{said} {}", cx.text("flows.effect.previews"));
            }
            div()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .text_size(px(12.))
                .line_height(px(15.))
                .says(said)
        });
        // What it is stands close to its name, over the fields.
        let about = self.about(&known, cx).children(effect);
        let mut form = column().w_full().gap(px(16.)).child(about);
        let action = Rc::new(Action {
            schema: known.input.clone(),
            id: id.clone(),
            base: base.clone(),
        });
        // Fields that have a form of their own are left out of those drawn by the schema.
        let mut hidden: Vec<&str> = vec![];
        match id.as_str() {
            SEND_MESSAGE => return form.child(self.chat_send(&base, window, cx)),
            WAIT_UNTIL => return form.child(self.wait_until(&base, window, cx)),
            SUBMIT => return form.child(self.queued(&action, window, cx)),
            id if outside::is_connector(id) => {
                return form.child(self.connector(&action, window, cx));
            }
            id if outside::is_data(id) => {
                return form.child(self.data(&action, window, cx));
            }
            id if outside::is_service(id) => {
                form = form.child(self.service(&base, cx));
                hidden = vec!["connection", "operation", "schema"];
            }
            outside::QUERY => {
                form = form.child(self.database(&base, cx));
                hidden = vec!["connectionId"];
            }
            AGENT_STEP => hidden = vec!["output"],
            AI_ASK => hidden = vec!["skills"],
            _ => {}
        }
        form = form.child(self.inputs(&action, &hidden, window, cx));
        if id == AI_ASK {
            form = form.child(self.skills(&format!("{base}/skills"), cx));
        }
        let shape = match id.as_str() {
            AGENT_STEP => Some(("output", cx.text("flows.agentStep.output"))),
            id if outside::is_service(id) && action.of("schema").is_object() => Some((
                "schema",
                words::label(Some(&format!("{id}.schema")), "schema", cx),
            )),
            _ => None,
        };
        let Some((key, label)) = shape else {
            return form;
        };
        let said = match key {
            "output" => cx.text("flows.agentStep.outputHint"),
            _ => {
                let own = action.of(key)["description"].as_str().unwrap_or_default();
                words::of_input(Some(&format!("{id}.{key}")), "hint", own, cx)
            }
        };
        let raw = Raw {
            at: format!("{base}/{key}"),
            label,
            hint: Some(&said),
        };
        form.child(self.raw(raw, window, cx))
    }

    /// What the step does, and what it is to a program under that.
    fn about(&self, known: &Function, cx: &mut Context<Self>) -> Div {
        let description = words::description(&known.id, &known.description, cx);
        let said = words::hint(&known.id, &known.description, &known.effect, cx);
        let about = column().w_full().gap(px(8.)).child(lead(said.clone(), cx));
        let is_more = said != description;
        let (about, opened) = if is_more {
            let label = cx.text("flows.panel.actionDetails");
            let (head, open) = self.disclosure("details", label, cx);
            let about = about.child(head);
            (
                about.children(open.then(|| lead(description, cx).mt(px(-4.)))),
                open,
            )
        } else {
            (about, true)
        };
        if !opened {
            return about;
        }
        let label = cx.text("flows.panel.technicalDetails");
        let (head, open) = self.disclosure("technical", label, cx);
        let id = open.then(|| hint(known.id.clone(), cx).font_family("Menlo"));
        about
            .child(head.when(is_more, |head| head.mt(px(-4.))))
            .children(id)
    }

    fn raw(&mut self, raw: Raw, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let json = self.pretty(&raw.at, window, cx);
        let hints = raw.hint.map(|text| hint(text.to_owned(), cx));
        let field = column().w_full().gap(px(4.)).children(hints).child(json);
        labeled(raw.label, field)
    }

    /// The inputs of a capability, in its own order. Those that name a place in a spreadsheet stand together.
    pub(super) fn inputs(
        &mut self,
        action: &Rc<Action>,
        hidden: &[&str],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let sheet = inputs::sheet(&action.id);
        let keys: Vec<String> = action.schema["properties"]
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .filter(|key| !hidden.contains(&key.as_str()))
            .cloned()
            .collect();
        let linked: Vec<&'static str> = sheet
            .map(|sheet| {
                let all = sheet.keys.iter().copied();
                all.filter(|key| keys.iter().any(|one| one == key))
                    .collect()
            })
            .unwrap_or_default();
        let mut form = column().w_full().gap(px(16.));
        let mut placed = false;
        for key in &keys {
            if !linked.contains(&key.as_str()) {
                form = form.child(self.input(action, key, window, cx));
            } else if !placed && let Some(sheet) = sheet {
                placed = true;
                form = form.children(self.sheet_fields(action, sheet, &linked, window, cx));
            }
        }
        form
    }

    /// One input of a capability.
    pub(super) fn input(
        &mut self,
        action: &Rc<Action>,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = format!("{}/{key}", action.base);
        let schema = action.of(key);
        let value = self.at(&at);
        let most = schema["maxItems"].as_u64();
        let given = self.definition.pointer(&at);
        if key == "attachments"
            && let Some(attached) = Attached::of(&action.id, given)
        {
            let files = Files {
                key: at.clone(),
                target: inputs::Target::File,
                label: cx.text("flows.drive.attachments"),
                hint: None,
                required: false,
                many: Some(most.unwrap_or(u64::MAX)),
                value: attached.ids().into(),
            };
            let place = at.clone();
            let write = move |this: &mut Self, ids: Option<Value>, cx: &mut Context<Self>| {
                let ids = ids.as_ref().and_then(Value::as_array).cloned();
                this.put(&place, Some(attached.with(&ids.unwrap_or_default())), cx);
            };
            let field = self.drive(files, write, window, cx);
            // What the capability itself takes, for those who write it.
            let label = cx.text("flows.panel.technicalDetails");
            let (head, open) = self.disclosure(&format!("technical {at}"), label, cx);
            let raw = open.then(|| {
                let label = cx.text("flows.drive.attachments");
                self.raw(
                    Raw {
                        at,
                        label,
                        hint: None,
                    },
                    window,
                    cx,
                )
            });
            return field.child(head).children(raw);
        }
        let of_template = matches!(
            action.id.as_str(),
            "office.template.org.use" | "office.template.org.cover"
        );
        if of_template && key == "id" && reference(&value).is_none() {
            return self.template(&at, cx);
        }
        if let Some(target) = inputs::target(&action.id, key) {
            let path = format!("{}.{key}", action.id);
            let own = schema["description"].as_str();
            let own = own.filter(|_| matches!(key, "sources" | "sample" | "attachments"));
            let files = Files {
                key: at,
                target,
                label: cx.text(inputs::asked(target, key)),
                hint: own.map(|own| words::of_input(Some(&path), "hint", own, cx)),
                required: action.requires(key),
                many: (schema["type"] == "array").then(|| most.unwrap_or(u64::MAX)),
                value,
            };
            let (action, key) = (action.clone(), key.to_owned());
            let write = move |this: &mut Self, value: Option<Value>, cx: &mut Context<Self>| {
                let mut input = match this.at(&action.base) {
                    Value::Object(input) => input,
                    _ => Map::new(),
                };
                inputs::put_file(&action.id, &mut input, &key, value);
                this.put(&action.base, Some(input.into()), cx);
            };
            return self.drive(files, write, window, cx);
        }
        let field = Field::new(at, Some(action.id.clone()), key, schema);
        self.field(field.required(action.requires(key)), window, cx)
    }

    /// One of the organization's templates.
    fn template(&mut self, at: &str, cx: &mut Context<Self>) -> Div {
        let known = self.fact(ows_api::office::TemplateOrgList::ID, json!({}), cx);
        let failed = matches!(known, super::Fact::Failed);
        let known = known.ready();
        let list = known.as_ref().and_then(|known| known.as_array());
        let published = list
            .into_iter()
            .flatten()
            .filter(|one| one["status"] == "published");
        let text = |one: &Value, key: &str| one[key].as_str().unwrap_or_default().to_owned();
        let published: Vec<(String, SharedString)> = published
            .map(|one| (text(one, "id"), text(one, "title").into()))
            .collect();
        let value = self.at(at);
        let current = value.as_str().unwrap_or_default();
        let none = failed || known.is_some() && published.is_empty();
        let mut options = vec![(String::new(), cx.text("flows.panel.choose"))];
        if !current.is_empty() && !published.iter().any(|(id, _)| id == current) {
            options.push((current.to_owned(), cx.text("flows.drive.templateMissing")));
        }
        options.extend(published);
        let place = at.to_owned();
        let write = move |this: &mut Self, id: String, _: &mut Window, cx: &mut Context<Self>| {
            this.put(&place, (!id.is_empty()).then(|| id.into()), cx);
        };
        let at = at.to_owned();
        let choice = self.select_of(at.clone(), options, current, FEW, false, cx, write);
        let words = json!({ "type": "string" });
        let whole = self.whole(&at, &words, cx);
        labeled(format!("{} *", cx.text("flows.drive.template")), choice)
            .children(none.then(|| hint(cx.text("flows.drive.templateMissing"), cx)))
            .children(whole)
    }

    /// Long Office work: which tool, and the inputs the tool itself takes.
    fn queued(&mut self, action: &Rc<Action>, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let at = format!("{}/capability", action.base);
        let value = self.at(&action.base);
        let chosen = value["capability"].as_str().unwrap_or_default().to_owned();
        let tools = self.catalog.read(cx).functions();
        let tools: Vec<_> = tools
            .filter(|one| inputs::is_queued(&one.id))
            .cloned()
            .collect();
        let tool = tools.iter().find(|tool| tool.id == chosen).cloned();
        let input = &value["input"];
        if !chosen.is_empty() && tool.is_none() || !input.is_null() && !input.is_object() {
            return self.inputs(action, &[], window, cx);
        }
        // Which kind of file a tool works on is the group it stands in.
        let offers = tools.iter().map(|tool| {
            let target = inputs::target(&tool.id, "id").unwrap_or(inputs::Target::Office);
            Offer::new(tool.id.clone(), words::step(&tool.name, cx)).group(cx.text(target.label()))
        });
        let offers = offers.collect();
        let title = tool.as_ref().map(|tool| words::step(&tool.name, cx));
        let title = title.unwrap_or_else(|| cx.text("flows.panel.choose"));
        let name = cx.text("flows.drive.tool");
        let field = seeks(SharedString::from(format!("{at} field")), title, cx);
        let choice = if self.is_editable() {
            let (view, place) = (cx.entity(), action.base.clone());
            let write = move |id: String, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.put(&place, Some(json!({ "capability": id, "input": {} })), cx);
                });
            };
            choice(at.clone(), field, name.clone(), &chosen, offers, write, cx)
        } else {
            div().child(field.disabled(true))
        };
        // The tool may be known only when the flow runs.
        let whole = tool.is_none();
        let whole = whole.then(|| self.whole(&at, &json!({ "type": "string" }), cx));
        let form = column()
            .w_full()
            .gap(px(16.))
            .child(labeled(format!("{name} *"), choice).children(whole.flatten()));
        let Some(tool) = tool else {
            return form;
        };
        let inner = Rc::new(Action {
            schema: tool.input.clone(),
            id: tool.id.clone(),
            base: format!("{}/input", action.base),
        });
        form.child(self.inputs(&inner, &[], window, cx))
    }
}
