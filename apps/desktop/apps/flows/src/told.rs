//! What a card says of its step in one line: the first of what it is given, with files, people and connections by their
//! names. The editor and the page of a run say the same.

use crate::{
    catalog::{ASK, Catalog},
    chart::Face,
    editor::{AGENT, Fact},
    model::{
        ends::PREVIEW,
        expression::is_expression,
        inputs,
        schedule::Start,
        tree::{Filter, Kind, Node, STARTER, walk},
    },
    words,
};
use gpui::{App, Context, Entity, SharedString};
use ows_api::Capability;
use ows_ui::Words;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// What a list or an event that nobody has chosen yet is written as.
pub const NO_LIST: &str = "${ [] }";

pub trait Told: Sized + 'static {
    fn catalog(&self) -> &Entity<Catalog>;
    /// What a read of the server answered, once it did. What asks for it is drawn again then.
    fn fact(&mut self, id: &'static str, input: Value, cx: &mut Context<Self>) -> Fact;

    /// The card of every step, and of what starts the flow.
    fn told(
        &mut self,
        definition: &Value,
        nodes: &[Node],
        cx: &mut Context<Self>,
    ) -> HashMap<String, Face> {
        let asked = words::asked_for(definition);
        let mut faces = HashMap::new();
        for node in walk(nodes) {
            let note = match &node.kind {
                Kind::Call(function) if words::id_of(function) == ASK => {
                    let none = Map::new();
                    let input = node.task["with"].as_object().unwrap_or(&none).clone();
                    self.asks(&input, cx).1
                }
                _ => String::new(),
            };
            let line = shortened(self.line(node, asked, cx)).into();
            let note = shortened(note).into();
            let face = Face {
                line,
                note,
                ..Face::default()
            };
            faces.insert(node.pointer.clone(), face);
        }
        let start = Face {
            line: self.start_line(definition, cx).into(),
            ..Face::default()
        };
        faces.insert(STARTER.to_owned(), start);
        faces
    }

    fn files(&mut self, cx: &mut Context<Self>) -> Fact {
        self.fact(ows_api::drive::FileList::ID, json!({}), cx)
    }
    fn file_name(&mut self, id: &str, cx: &mut Context<Self>) -> Option<SharedString> {
        let files = self.files(cx).ready()?;
        let file = files.as_array()?.iter().find(|file| file["id"] == id)?;
        file["name"].as_str().map(|name| name.to_owned().into())
    }
    fn person_name(&mut self, id: &str, cx: &mut Context<Self>) -> Option<SharedString> {
        let input = json!({ "ids": [id] });
        let found = self
            .fact(ows_api::organization::MemberList::ID, input, cx)
            .ready()?;
        let member = found.as_array()?.iter().find(|one| one["userId"] == id)?;
        member["name"].as_str().map(|name| name.to_owned().into())
    }

    fn start_line(&self, definition: &Value, cx: &App) -> String {
        match Start::of(definition) {
            Start::Agent => {
                let any = definition.pointer("/schedule/on/any");
                let count = any.and_then(Value::as_array).map_or(0, Vec::len);
                let condition = &definition["document"]["metadata"][AGENT]["condition"];
                let condition = condition.as_str().unwrap_or_default().to_owned();
                let said = [("condition", condition.into()), ("count", count.into())];
                cx.text_with("flows.starter.agentLine", &said).into()
            }
            Start::Webhook => cx.text("flows.starter.incomingWebhookLine").into(),
            Start::ByHand => cx.text("flows.starter.manualLine").into(),
            Start::Timed => words::schedule(definition, cx),
            Start::Event => {
                let app = words::starter_app(definition, cx);
                let filter = definition.pointer("/schedule/on/one/with/data");
                let filter = filter.and_then(Value::as_object).into_iter().flatten();
                let filter: Vec<_> = filter
                    .map(|(key, value)| format!("{key} = {}", plain(value)))
                    .collect();
                let filter = (!filter.is_empty()).then(|| filter.join(", "));
                let said = app.map(String::from).into_iter().chain(filter);
                said.collect::<Vec<_>>().join(" \u{b7} ")
            }
        }
    }

    fn line(&mut self, node: &Node, asked: &Value, cx: &mut Context<Self>) -> String {
        let task = &node.task;
        match &node.kind {
            Kind::Call(function) => {
                let action = words::id_of(function).to_owned();
                let none = Map::new();
                let input = task["with"].as_object().unwrap_or(&none).clone();
                match action.as_str() {
                    ASK => self.asks(&input, cx).0,
                    _ if function == PREVIEW => cx.text("flows.paths.check").into(),
                    _ => self.given(&action, function, &input, cx),
                }
            }
            Kind::Branch(_, paths) => match paths.first().and_then(|path| path.when.as_deref()) {
                _ if paths.len() > 2 => {
                    let count = [("count", paths.len().into())];
                    cx.text_with("flows.condition.first", &count).into()
                }
                Some(when) => words::condition(when, asked, cx),
                None => String::new(),
            },
            Kind::Loop(_) => match task["for"]["in"].as_str() {
                None | Some(NO_LIST) => cx.text("flows.step.chooseList").into(),
                Some(_) => {
                    let source = words::value(&task["for"]["in"], None, &Value::Null, cx);
                    cx.text_with("flows.step.loopLine", &[("source", source.into())])
                        .into()
                }
            },
            Kind::Wait => {
                let length = words::length(&task["wait"], cx);
                cx.text_with("flows.step.waitLine", &[("duration", length.into())])
                    .into()
            }
            Kind::Listen(event) => {
                let event = event.as_deref().filter(|event| !event.is_empty());
                let name = match event {
                    Some(kind) => {
                        let known = self.catalog().read(cx).event(kind).cloned();
                        let known = known.as_ref().map(|event| event.description.as_str());
                        words::of_event(kind, known, cx)
                    }
                    None => cx.text("flows.step.chooseEvent"),
                };
                let limit = match task["timeout"].get("after") {
                    Some(after) => {
                        let length = words::length(after, cx);
                        cx.text_with("flows.step.limit", &[("duration", length.into())])
                    }
                    None => cx.text("flows.step.defaultLimit"),
                };
                format!("{name} \u{b7} {limit}")
            }
            Kind::Try(..) => cx.text("flows.step.tryLine").into(),
            Kind::Set => match Filter::of(task) {
                Some(filter) => {
                    let list = match filter.list.as_str() {
                        NO_LIST => cx.text("flows.step.chooseList").into(),
                        list => words::value(&list.into(), None, &Value::Null, cx),
                    };
                    let condition = crate::model::condition::read(&filter.when, true);
                    let chosen = condition.filter(|condition| condition.left.is_some());
                    match chosen {
                        Some(condition) => {
                            let condition = words::comparison(&condition, asked, cx);
                            let keep = [("condition", condition.into())];
                            format!("{list} \u{b7} {}", cx.text_with("flows.step.keep", &keep))
                        }
                        None => list,
                    }
                }
                None => words::value(&task["set"], None, &Value::Null, cx),
            },
            Kind::Unknown(what) => cx
                .text_with("flows.chart.unknown", &[("kind", (*what).into())])
                .into(),
            Kind::Raise | Kind::Group(_) => String::new(),
        }
    }

    /// The first two inputs of a step, files and connections by their names.
    fn given(
        &mut self,
        action: &str,
        function: &str,
        input: &Map<String, Value>,
        cx: &mut Context<Self>,
    ) -> String {
        let schema = self.catalog().read(cx).function(function).cloned();
        let schema = schema.map(|function| function.input["properties"].clone());
        let schema = schema.unwrap_or_default();
        let mut said = vec![];
        for (key, value) in inputs::on_card(action, input) {
            if action == "office.tool.submit" {
                said.push(match value.as_str() {
                    Some(id) if !is_expression(id) => words::step(id, cx).to_string(),
                    _ => words::value(value, None, &Value::Null, cx),
                });
                continue;
            }
            let attached =
                inputs::Attached::of(action, Some(value)).filter(|_| key == "attachments");
            let (value, target) = match attached {
                Some(attached) => (Value::Array(attached.ids()), Some(inputs::Target::File)),
                None => (value.clone(), inputs::target(action, key)),
            };
            let known = schema.get(key).map(|_| format!("{action}.{key}"));
            let known = known.as_deref();
            let label = match target {
                Some(target) => cx.text(inputs::label(target, key)),
                None => words::of_input(known, "label", key, cx),
            };
            let shown = if target.is_some() {
                let items = match &value {
                    Value::Array(items) => items.clone(),
                    one => vec![one.clone()],
                };
                let mut names = vec![];
                for item in &items {
                    names.push(match item.as_str().filter(|id| !is_expression(id)) {
                        Some(id) => self
                            .file_name(id, cx)
                            .unwrap_or_else(|| cx.text("flows.drive.reference"))
                            .to_string(),
                        None => words::value(item, None, &Value::Null, cx),
                    });
                }
                names.join(", ")
            } else {
                let literal = value.as_str().filter(|text| !is_expression(text));
                match literal.and_then(|id| self.connection_name(action, key, id, cx)) {
                    Some(name) => name.into(),
                    None => words::value(&value, known, &schema[key], cx),
                }
            };
            let line = [("label", label.to_string().into()), ("value", shown.into())];
            said.push(cx.text_with("flows.panel.inputSummary", &line).into());
        }
        said.join(" \u{b7} ")
    }

    /// Whom an approval asks and how long it waits, and what it says.
    fn asks(&mut self, input: &Map<String, Value>, cx: &mut Context<Self>) -> (String, String) {
        let mut said: Vec<String> = vec![];
        match input.get("approvers") {
            Some(Value::Array(people)) if !people.is_empty() => {
                let mut names = vec![];
                for person in people {
                    names.push(match person.as_str() {
                        Some(id) if !is_expression(id) => {
                            self.person_name(id, cx).map(String::from)
                        }
                        _ => Some(words::value(person, None, &Value::Null, cx)),
                    });
                }
                let all: Option<Vec<_>> = names.into_iter().collect();
                said.push(match all.filter(|names| names.len() <= 3) {
                    Some(names) => names.join(", "),
                    None => cx
                        .text_with("flows.step.approvers", &[("count", people.len().into())])
                        .into(),
                });
                if people.len() > 1 {
                    said.push(cx.text("flows.step.firstReply").into());
                }
            }
            Some(whom @ Value::String(_)) => said.push(words::value(whom, None, &Value::Null, cx)),
            _ => said.push(cx.text("flows.step.runner").into()),
        }
        if input.get("requirePerson") == Some(&Value::Bool(true)) {
            said.push(cx.text("flows.step.inPerson").into());
        }
        let limit = match input.get("timeoutSeconds") {
            Some(Value::Number(seconds)) => words::length(&json!({ "seconds": seconds }), cx),
            Some(other) => words::value(other, None, &Value::Null, cx),
            None => String::new(),
        };
        said.push(if limit.is_empty() {
            cx.text("flows.step.defaultLimit").into()
        } else {
            cx.text_with("flows.step.limit", &[("duration", limit.into())])
                .into()
        });
        let message = input.get("message");
        let message = message.map(|message| words::value(message, None, &Value::Null, cx));
        (said.join(" \u{b7} "), message.unwrap_or_default())
    }

    /// The name of an outside account, a service or a data node a step names by its id.
    fn connection_name(
        &mut self,
        action: &str,
        key: &str,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        use crate::editor::{is_connector, is_service};
        let named = |list: &Value, id: &str| {
            let found = list.as_array()?.iter().find(|entry| entry["id"] == id)?;
            found["name"]
                .as_str()
                .map(|name| SharedString::from(name.to_owned()))
        };
        match key {
            "connector" | "connection" if is_connector(action) => {
                let offered = self
                    .fact(ows_api::automation::ConnectorList::ID, json!({}), cx)
                    .ready()?;
                let connectors = offered["connectors"].as_array()?;
                let linked = connectors
                    .iter()
                    .find_map(|connector| named(&connector["organization"], id));
                named(&offered["connectors"], id).or(linked)
            }
            "connection" if is_service(action) => {
                let list = self
                    .fact(ows_api::automation::ConnectionList::ID, json!({}), cx)
                    .ready()?;
                named(&list, id)
            }
            "nodeId" => {
                let list = self
                    .fact(ows_api::automation::DatanodeList::ID, json!({}), cx)
                    .ready()?;
                named(&list["nodes"], id)
            }
            "connectionId" => {
                let input = json!({ "layer": "personal" });
                let list = self
                    .fact(ows_api::automation::DataconnectionList::ID, input, cx)
                    .ready()?;
                named(&list["connections"], id)
            }
            _ => None,
        }
    }
}

fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
fn shortened(line: String) -> String {
    match line.char_indices().nth(120) {
        Some((end, _)) => line[..end].to_owned(),
        None => line.replace('\n', " "),
    }
}
