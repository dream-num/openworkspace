//! Steps that read and write connected data: the person's own sources, and what the organization offers.

use super::{
    Editor, Fact,
    call::Action,
    fields::Field,
    form::{hint, labeled, soft, wrong},
    outside::{NODES, PERSONAL, READ, SYNC, Trial, WRITE, badge, list, text},
    text::{Kind, Line},
};
use crate::told::Told;
use crate::{choose::FEW, connections::data, draw::OVER, model::expression::is_expression};
use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px};
use ows_api::Capability;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{column, row},
};
use serde_json::{Value, json};
use std::rc::Rc;

/// The page keeps the parts of this form closer to each other than the fields of others.
pub(super) const GAP: f32 = 10.;

/// The published nodes a step may read or write.
struct Offer<'a> {
    nodes: &'a [Value],
    is_known: bool,
    /// What says where the data comes from, which another choice takes away.
    source: &'static [&'static str],
    problem: Option<Div>,
}

impl Editor {
    /// The person's own data connections that a step can use.
    fn sources(
        &mut self,
        sql_only: bool,
        write: bool,
        cx: &mut Context<Self>,
    ) -> (Vec<Value>, bool) {
        const POLICY: &str = ows_api::automation::DataconnectionPersonalPolicy::ID;
        let policy = self.fact(POLICY, json!({}), cx).ready();
        let policy = policy.as_deref().unwrap_or(&Value::Null).clone();
        let asks = policy["outboundWritePolicy"] == "ask_first";
        let known = self
            .fact(PERSONAL, json!({ "layer": "personal" }), cx)
            .ready();
        let allowed = policy["allowed"] == true;
        let mut sources = list(&known, "connections");
        sources.retain(|one| {
            let http = one["kind"] == "http";
            allowed
                && one["enabled"] == true
                && !(sql_only && http)
                && (!write || asks && (http || one["accessMode"] == "read_write"))
        });
        (sources, allowed && (!write || asks))
    }

    fn data_label(one: &Value, cx: &Context<Self>) -> SharedString {
        let kind = cx.text(&format!("flows.datasync.kind.{}", text(one, "kind")));
        format!("{} \u{b7} {kind}", text(one, "name")).into()
    }

    /// Asks for a new connection of the person's own, and uses it.
    fn add_source(
        sql_only: bool,
        write: bool,
        chosen: impl Fn(&mut Self, Value, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let chosen = Rc::new(chosen);
        let button = soft("add-source", "", cx.text("flows.datasync.personal.add"), cx);
        let button = button.on_click(cx.listener(move |_, _, window, cx| {
            let (editor, chosen) = (cx.entity().downgrade(), chosen.clone());
            let made = move |id: String, _: &mut Window, cx: &mut gpui::App| {
                let chosen = chosen.clone();
                editor
                    .update(cx, |this, cx| {
                        this.forget(PERSONAL);
                        // The step needs the kind of the new connection, which its list says.
                        cx.work(
                            |api| api.call_value(PERSONAL, &json!({ "layer": "personal" })),
                            move |this, answer, cx| {
                                let known = answer.ok().map(Rc::new);
                                let found = list(&known, "connections");
                                let found = found.into_iter().find(|one| text(one, "id") == id);
                                if let Some(found) = found {
                                    chosen(this, found, cx);
                                }
                            },
                        );
                    })
                    .ok();
            };
            data::add(write, sql_only, made, window, cx);
        }));
        div().child(button.named("add-source"))
    }

    fn try_source(&mut self, one: &Value, cx: &mut Context<Self>) -> [Option<AnyElement>; 2] {
        let input = json!({ "id": one["id"] });
        self.trial(
            Trial::Service,
            ows_api::automation::DataconnectionTest::ID,
            input,
            |answer| answer["ok"] == true,
            cx,
        )
    }

    /// The database a query written in the step goes to.
    pub(super) fn database(&mut self, base: &str, cx: &mut Context<Self>) -> Div {
        let (sources, may_add) = self.sources(true, false, cx);
        let nodes = self.fact(NODES, json!({}), cx);
        let failed = matches!(nodes, Fact::Failed);
        let nodes = list(&nodes.ready(), "nodes");
        let at = format!("{base}/connectionId");
        let value = self.at(&at);
        let chosen = value.as_str().unwrap_or_default();
        let mut options: Vec<(String, SharedString)> = sources
            .iter()
            .map(|one| (text(one, "id").to_owned(), Self::data_label(one, cx)))
            .collect();
        if !options.is_empty() {
            options.insert(0, (OVER.to_owned(), cx.text("flows.hub.personal")));
        }
        let own = options.len();
        // A published node may let its connection be asked other questions too.
        for node in nodes.iter().filter(|node| node["allowAdhocSql"] == true) {
            let id = text(node, "adhocConnectionId");
            if !id.is_empty() && !options.iter().any(|(known, _)| known == id) {
                options.push((id.to_owned(), text(node, "name").to_owned().into()));
            }
        }
        if options.len() > own {
            options.insert(own, (OVER.to_owned(), cx.text("flows.hub.nodes")));
        }
        let known = options.iter().any(|(id, _)| id == chosen);
        let none = cx.text(if chosen.is_empty() {
            "flows.panel.choose"
        } else {
            "flows.connectors.unavailable"
        });
        options.insert(0, (String::new(), none));
        let place = at.clone();
        let current = if known { chosen } else { "" };
        let write = move |this: &mut Self, id: String, _: &mut Window, cx: &mut Context<Self>| {
            this.put(&place, (!id.is_empty()).then(|| id.into()), cx);
        };
        let select = self.select_of(at.clone(), options, current, FEW, false, cx, write);
        let place = at.clone();
        let add = may_add.then(|| {
            let write = move |this: &mut Self, one: Value, cx: &mut Context<Self>| {
                this.put(&place, Some(one["id"].clone()), cx);
            };
            Self::add_source(true, false, write, cx)
        });
        let trial = known.then(|| self.try_source(&json!({ "id": chosen }), cx));
        let has_more = add.is_some() || trial.is_some();
        let more = self.beside().children(add);
        let more = more.children(trial.into_iter().flatten().flatten());
        let step = base.trim_end_matches("/with");
        labeled(format!("{} *", cx.text("flows.hub.database")), select)
            .children(has_more.then_some(more))
            .children(failed.then(|| wrong(cx.text("flows.hub.loadFailed"), cx)))
            .children(self.problem_of(&[&at, step], cx))
    }

    /// A step that reads or writes data: through a connection of the person's own, or a published node. A node shows
    /// its name, its labels and what it asks for, and never where the data is.
    pub(super) fn data(
        &mut self,
        action: &Rc<Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        const SOURCE: [&str; 7] = [
            "connectionId",
            "nodeId",
            "nodeVersion",
            "queryTemplate",
            "parameters",
            "http",
            "approvalRequestId",
        ];
        let base = action.base.as_str();
        let write = action.id == WRITE;
        let input = self.at(base);
        let (sources, may_add) = self.sources(false, write, cx);
        let known = self.fact(NODES, json!({}), cx);
        let failed = matches!(known, Fact::Failed);
        let known = known.ready();
        let mode = if write { "write" } else { "read" };
        let nodes: Vec<Value> = list(&known, "nodes")
            .into_iter()
            .filter(|node| node["accessMode"] == mode)
            .collect();
        let source = sources
            .iter()
            .find(|one| one["id"] == input["connectionId"])
            .cloned();
        let pick = {
            let place = base.to_owned();
            Rc::new(
                move |this: &mut Self, one: &Value, cx: &mut Context<Self>| {
                    let mut set = vec![("connectionId", one["id"].clone())];
                    if one["kind"] == "http" {
                        let method = if write { "POST" } else { "GET" };
                        set.push(("http", json!({ "method": method, "path": "/" })));
                    }
                    this.exchange(&place, &SOURCE, &set, cx);
                },
            )
        };
        // One error is said of the whole block, and both of its choices are marked with it.
        let step = base.trim_end_matches("/with").to_owned();
        let problem = self.problem_of(&[&format!("{base}/nodeId"), &step], cx);
        let is_wrong = problem.is_some();
        let mut form = column().w_full().gap(px(GAP));
        if !write || may_add || !sources.is_empty() || !input["connectionId"].is_null() {
            let none = if input["connectionId"].is_null() {
                "flows.hub.useNode"
            } else {
                "flows.connectors.unavailable"
            };
            let mut options = vec![(String::new(), cx.text(none))];
            options.extend(
                sources
                    .iter()
                    .map(|one| (text(one, "id").to_owned(), Self::data_label(one, cx))),
            );
            let current = source.as_ref().map_or("", |one| text(one, "id"));
            let (all, choose, place) = (sources.clone(), pick.clone(), base.to_owned());
            let select = self.select_of(
                format!("{base}/connectionId"),
                options,
                current,
                FEW,
                is_wrong,
                cx,
                move |this, id, _, cx| match all.iter().find(|one| text(one, "id") == id) {
                    Some(one) => choose(this, one, cx),
                    None => this.exchange(&place, &SOURCE, &[], cx),
                },
            );
            let choose = pick.clone();
            let add = may_add.then(|| {
                let used = move |this: &mut Self, one: Value, cx: &mut Context<Self>| {
                    choose(this, &one, cx);
                };
                Self::add_source(false, write, used, cx)
            });
            let trial = source.as_ref().map(|one| self.try_source(one, cx));
            let has_more = add.is_some() || trial.is_some();
            let more = self.beside().children(add);
            let more = more.children(trial.into_iter().flatten().flatten());
            form = form.child(
                labeled(cx.text("flows.hub.personal"), select)
                    .gap(px(GAP))
                    .children(has_more.then_some(more)),
            );
        }
        form = form.children(failed.then(|| wrong(cx.text("flows.hub.loadFailed"), cx)));
        if let Some(source) = &source {
            let personal = self.own_query(base, source["kind"] == "http", write, window, cx);
            form = form.child(personal).children(problem);
        } else {
            let offer = Offer {
                nodes: &nodes,
                is_known: known.is_some(),
                source: &SOURCE,
                problem,
            };
            form = form.child(self.published(base, write, offer, window, cx));
        }
        if action.id == SYNC {
            form = form.child(self.input(action, "targetFileId", window, cx));
        }
        form
    }

    /// What is asked of a connection of the person's own: a request, or a query.
    fn own_query(
        &mut self,
        base: &str,
        http: bool,
        write: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut form = column().w_full().gap(px(GAP));
        if http {
            let request = format!("{base}/http");
            if write {
                let at = format!("{request}/method");
                let value = self.at(&at);
                let methods = ["POST", "PUT", "PATCH", "DELETE"];
                let options = methods.map(|name| (name.to_owned(), name.into())).to_vec();
                let current = value.as_str().unwrap_or("POST");
                let place = at.clone();
                let select = self.select(at, options, current, cx, move |this, name, _, cx| {
                    this.put(&place, Some(name.into()), cx);
                });
                form = form.child(labeled(cx.text("flows.datasync.httpMethod"), select));
            }
            let mut fields = vec![
                ("path", "flows.datasync.httpPath", false),
                ("rowsPath", "flows.hub.rowsPath", false),
                ("queryParams", "flows.hub.queryParams", true),
            ];
            if write {
                fields.push(("bodyTemplate", "flows.hub.body", true));
            }
            for (key, label, is_json) in fields {
                let at = format!("{request}/{key}");
                let control = if is_json {
                    self.pretty(&at, window, cx)
                } else {
                    let value = match self.at(&at) {
                        Value::Null if key == "path" => "/".into(),
                        value => value,
                    };
                    let place = at.clone();
                    let line = Line::new(&at, Kind::Plain, value);
                    self.plain(line, window, cx, move |this, text, cx| {
                        let kept = key == "path" || !text.is_empty();
                        this.put(&place, kept.then(|| text.into()), cx);
                    })
                };
                let field = labeled(cx.text(label), control);
                form = form.child(field);
            }
        } else {
            let at = format!("{base}/queryTemplate");
            let example = cx.text("flows.hub.sqlExample");
            let (value, place) = (self.at(&at), at.clone());
            let line = Line::new(&at, Kind::Plain, value).rows(4).hint(example);
            let query = self.plain(line, window, cx, move |this, text, cx| {
                this.put(&place, Some(text.into()), cx);
            });
            let said = hint(cx.text("flows.hub.sqlParams"), cx);
            let query = column().w_full().gap(px(4.)).child(said).child(query);
            let field = labeled(format!("{} *", cx.text("flows.hub.sql")), query);
            form = form.child(field);
        }
        let open = json!({ "type": "object", "additionalProperties": true });
        let at = format!("{base}/parameters");
        let values = self.object(&at, None, &open, true, window, cx);
        form.child(labeled(cx.text("flows.hub.parameters"), values))
    }

    fn published(
        &mut self,
        base: &str,
        write: bool,
        offer: Offer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Offer {
            nodes,
            is_known,
            source,
            problem,
        } = offer;
        let input = self.at(base);
        let chosen = text(&input, "nodeId");
        let node = nodes.iter().find(|node| text(node, "id") == chosen);
        let mut options = vec![(String::new(), cx.text("flows.panel.choose"))];
        if !chosen.is_empty() && node.is_none() {
            options.push((chosen.to_owned(), cx.text("flows.connectors.unavailable")));
        }
        options.extend(nodes.iter().map(|node| {
            let label = format!("{} (v{})", text(node, "name"), node["currentVersion"]);
            (text(node, "id").to_owned(), label.into())
        }));
        let (place, all) = (base.to_owned(), nodes.to_vec());
        let at = format!("{base}/nodeId");
        let write_node =
            move |this: &mut Self, id: String, _: &mut Window, cx: &mut Context<Self>| {
                let found = all.iter().find(|node| text(node, "id") == id);
                let set = found.map(|node| {
                    vec![
                        ("nodeId", node["id"].clone()),
                        ("nodeVersion", node["currentVersion"].clone()),
                    ]
                });
                this.exchange(&place, source, &set.unwrap_or_default(), cx);
            };
        let is_wrong = problem.is_some();
        let select = self.select_of(at, options, chosen, FEW, is_wrong, cx, write_node);
        let none = is_known && nodes.is_empty();
        let label = format!("{} *", cx.text("flows.datasync.step.node"));
        let field = labeled(label, select)
            .gap(px(GAP))
            .children(none.then(|| hint(cx.text("flows.datasync.step.noNodes"), cx)));
        let form = column().w_full().gap(px(GAP));
        let Some(node) = node else {
            return form.child(field.children(problem));
        };
        // A write is never tried for real, nor a read whose values are known only when the flow runs.
        let values = &input["parameters"];
        let given = values.as_object().into_iter().flatten();
        let open = given
            .filter_map(|(_, value)| value.as_str())
            .any(is_expression);
        let trial = if write || open {
            let id = chosen.to_owned();
            let is_there = move |answer: &Value| {
                let nodes = answer["nodes"].as_array().into_iter().flatten();
                nodes.into_iter().any(|node| node["id"] == id.as_str())
            };
            self.trial(Trial::Access, NODES, json!({}), is_there, cx)
        } else {
            let ask = json!({
                "nodeId": chosen,
                "nodeVersion": input["nodeVersion"],
                "parameters": if values.is_object() { values.clone() } else { json!({}) },
            });
            self.trial(Trial::Read, READ, ask, |_| true, cx)
        };
        let version = match &input["nodeVersion"] {
            Value::Null => &node["currentVersion"],
            version => version,
        };
        let label = node["sensitivityLabelName"].as_str().map(|label| {
            let words = [("name", label.to_owned().into())];
            cx.text_with("flows.datasync.labelBadge", &words)
        });
        let bound = node["callerBoundFields"].as_array().into_iter().flatten();
        let bound: Vec<_> = bound.filter_map(Value::as_str).collect();
        let bound = (!bound.is_empty()).then(|| {
            let words = [("fields", bound.join(", ").into())];
            hint(cx.text_with("flows.datasync.step.callerBound", &words), cx)
        });
        let said = text(node, "description").to_owned();
        let card = column()
            .gap(px(4.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(cx.paint().outline_variant)
            .bg(cx.paint().surface_container_low)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .says(text(node, "name").to_owned()),
                    )
                    .child(badge(format!("v{version}").into(), cx))
                    .children(label.map(|label| badge(label, cx))),
            )
            .children((!said.is_empty()).then(|| hint(said, cx)))
            .children(bound);
        let trial = self.beside().children(trial.into_iter().flatten());
        let mut form = form.child(field.child(trial).children(problem)).child(card);
        let asked = node["parameterSchema"].as_array().cloned();
        for one in asked.unwrap_or_default() {
            let name = text(&one, "name").to_owned();
            let mut schema = match text(&one, "type") {
                kind @ ("number" | "integer" | "boolean") => json!({ "type": kind }),
                _ => json!({ "type": "string" }),
            };
            let options = one["options"].as_array().filter(|all| !all.is_empty());
            if let (Some(options), "string") = (options, text(&schema, "type")) {
                schema["enum"] = options.clone().into();
            }
            if !text(&one, "description").is_empty() {
                schema["description"] = one["description"].clone();
            }
            let label = match text(&one, "label") {
                "" => name.clone(),
                label => label.to_owned(),
            };
            let at = format!("{base}/parameters/{}", crate::model::tree::escaped(&name));
            let field = Field::new(at, None, &label, &schema);
            let field = self.field(field.required(one["required"] == true), window, cx);
            form = form.child(field.gap(px(GAP)));
        }
        form
    }
}
