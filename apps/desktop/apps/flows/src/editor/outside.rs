//! Accounts and data outside the workspace: which one a step uses, what it does there, and whether it can be reached.
//! A step names a connection and never an address or a key.

use super::{
    Editor, Fact,
    call::Action,
    form::{hint, labeled, link, soft, wrong},
};
use crate::{
    choose::FEW,
    connections::{self, Listed},
    draw::rests,
    told::Told,
};
use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use ows_api::Capability;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words,
    parts::{chip, column, row},
    workspace::open_in_browser,
};
use serde_json::{Value, json};
use std::rc::Rc;

/// A query written in the step itself.
pub const QUERY: &str = "automation.datasync.adhoc";
pub const READ: &str = "automation.datanode.read";
pub const WRITE: &str = "automation.datanode.write";
pub const SYNC: &str = "automation.datasync.sync";
const TEST: &str = "automation.admin.connection.test";
const CONNECTORS: &str = ows_api::automation::ConnectorList::ID;
const OPERATIONS: &str = ows_api::automation::ConnectionOperations::ID;
pub const PERSONAL: &str = ows_api::automation::DataconnectionList::ID;
pub const NODES: &str = ows_api::automation::DatanodeList::ID;

/// An operation of a connector the person signed in to.
pub fn is_connector(action: &str) -> bool {
    matches!(
        action,
        "automation.connection.read" | "automation.connection.write"
    )
}
/// A service the organization connected for its flows.
pub fn is_service(action: &str) -> bool {
    matches!(
        action,
        "automation.connection.call" | "automation.connection.wait"
    )
}
pub fn is_data(action: &str) -> bool {
    matches!(action, READ | WRITE | SYNC)
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}
pub fn list(fact: &Option<Rc<Value>>, key: &str) -> Vec<Value> {
    let Some(known) = fact else {
        return vec![];
    };
    let list = if key.is_empty() { known } else { &known[key] };
    list.as_array().cloned().unwrap_or_default()
}

pub fn badge(text: SharedString, cx: &Context<Editor>) -> Div {
    let paint = cx.paint();
    chip(text, paint.surface_container_high, paint.on_surface_variant)
}

/// How a connection is tried, and what is said of it.
#[derive(Clone, Copy)]
pub enum Trial {
    /// The service is asked.
    Service,
    /// Whether it is still the person's to use; nothing is asked of the service.
    Access,
    /// The data is read once.
    Read,
}
impl Trial {
    fn words(self) -> [&'static str; 3] {
        match self {
            Self::Service => ["flows.hub.test", "flows.hub.success", "flows.hub.failed"],
            Self::Access => [
                "flows.hub.checkAccess",
                "flows.hub.allowed",
                "flows.hub.denied",
            ],
            Self::Read => [
                "flows.hub.testRead",
                "flows.hub.readOK",
                "flows.hub.readFailed",
            ],
        }
    }
}

impl Editor {
    /// Reads again what the accounts offer, and gives the step the one that was just added.
    fn accounts_changed(&mut self, base: &str, reads: bool, cx: &mut Context<Self>) {
        let base = base.to_owned();
        let both = [CONNECTORS, OPERATIONS];
        let given = json!({});
        cx.work(
            move |api| both.map(|id| api.call_value(id, &given)),
            move |this, answers, cx| {
                this.catalog.update(cx, crate::catalog::Catalog::read);
                let name = |id: &str| format!("{id} {}", json!({}));
                let known = this.facts.get(&name(OPERATIONS));
                let known = known.and_then(|fact| fact.ready().cloned());
                for (id, answer) in both.into_iter().zip(answers) {
                    if let Ok(answer) = answer {
                        this.facts.insert(name(id), Loaded::Ready(Rc::new(answer)));
                    }
                }
                let now = this.facts.get(&name(OPERATIONS));
                let now = list(&now.and_then(|fact| fact.ready().cloned()), "");
                let before = list(&known, "");
                let added = now.iter().find(|one| {
                    let same = |other: &Value| {
                        other["reads"] == reads && other["connection"] == one["connection"]
                    };
                    one["reads"] == reads && !before.iter().any(same)
                });
                if let Some(one) = added.filter(|_| known.is_some()) {
                    let mut next = json!({ "connector": one["connector"] });
                    if one["kind"] == "organization" {
                        next["connection"] = one["connection"].clone();
                    }
                    this.put(&base, Some(next), cx);
                }
                this.faces(cx);
            },
        );
    }
    /// A button that tries a connection. `holds` reads the answer.
    pub(super) fn trial(
        &mut self,
        trial: Trial,
        id: &'static str,
        input: Value,
        holds: impl Fn(&Value) -> bool + 'static,
        cx: &mut Context<Self>,
    ) -> [Option<AnyElement>; 2] {
        let [ask, good, bad] = trial.words();
        let key = format!("trial {id} {input}");
        let state = self.manual.get(&key).cloned().unwrap_or_default();
        let busy = state == "busy";
        let label = cx.text(if busy {
            "flows.connections.testing"
        } else {
            ask
        });
        let holds = Rc::new(holds);
        let button = soft("try-connection", "", label, cx).disabled(busy);
        let button = button.on_click(cx.listener({
            let key = key.clone();
            move |this, _, _, cx| {
                if this.manual.get(&key).is_some_and(|state| state == "busy") {
                    return;
                }
                this.manual.insert(key.clone(), "busy".to_owned());
                let (input, key, holds) = (input.clone(), key.clone(), holds.clone());
                cx.work(
                    move |api| api.call_value(id, &input),
                    move |this, answer, cx| {
                        let good = answer.is_ok_and(|answer| holds(&answer));
                        let state = if good { "good" } else { "bad" };
                        this.manual.insert(key.clone(), state.to_owned());
                        cx.notify();
                    },
                );
                cx.notify();
            }
        }));
        let said = match state.as_str() {
            "good" => Some(hint(cx.text(good), cx).named("reached")),
            "bad" => Some(wrong(cx.text(bad), cx).named("not-reached")),
            _ => None,
        };
        [
            Some(button.named("try-connection").into_any_element()),
            said.map(|said| said.w_auto().max_w_full().into_any_element()),
        ]
    }
    /// The buttons under a connection, with what trying it came to beside them.
    pub(super) fn beside(&self) -> Div {
        row().gap(px(8.)).flex_wrap()
    }
    /// Whether the person has one of the duties of an administrator.
    pub(super) fn has_duty(&mut self, duties: &[&str], cx: &mut Context<Self>) -> bool {
        let me = self.fact(ows_api::admin::Me::ID, json!({}), cx).ready();
        me.is_some_and(|me| {
            let own = me["privileges"].as_array().into_iter().flatten();
            let mut own = own.filter_map(Value::as_str);
            me["isUnrestrictedAdmin"] == true || own.any(|own| duties.contains(&own))
        })
    }

    /// A step that calls a service of the organization: the connection, and one of its operations.
    pub(super) fn service(&mut self, base: &str, cx: &mut Context<Self>) -> Div {
        const USABLE: &str = ows_api::automation::ConnectionList::ID;
        let known = self.fact(USABLE, json!({}), cx).ready();
        let connections = list(&known, "");
        let input = self.at(base);
        let (chosen, operation) = (text(&input, "connection"), text(&input, "operation"));
        let connection = connections.iter().find(|one| text(one, "id") == chosen);
        let choose = (String::new(), cx.text("flows.panel.choose"));
        let mut options = vec![choose.clone()];
        if !chosen.is_empty() && connection.is_none() {
            options.push((chosen.to_owned(), cx.text("flows.connectors.unavailable")));
        }
        let named = connections.iter().map(|one| {
            let name = SharedString::from(text(one, "name").to_owned());
            (text(one, "id").to_owned(), name)
        });
        options.extend(named);
        let place = base.to_owned();
        // What is wrong with the operation is said, and marked, where the connection is.
        let (at, of) = (format!("{base}/connection"), format!("{base}/operation"));
        let is_wrong = self.is_wrong(&at) || self.is_wrong(&of);
        let select = self.select_of(
            at.clone(),
            options,
            chosen,
            FEW,
            is_wrong,
            cx,
            move |this, id, _, cx| {
                let clear = ["operation", "query", "body", "headers"];
                this.exchange(&place, &clear, &[("connection", id.into())], cx);
            },
        );
        let id = chosen.to_owned();
        let manages = self.has_duty(&["automation.connections.manage"], cx);
        let trial = connection.is_some().then(|| {
            if manages {
                let input = json!({ "id": id });
                let good = |answer: &Value| answer["ok"] == true;
                return self.trial(Trial::Service, TEST, input, good, cx);
            }
            let is_there = move |answer: &Value| {
                let all = answer.as_array();
                all.is_some_and(|all| all.iter().any(|one| one["id"] == id.as_str()))
            };
            self.trial(Trial::Access, USABLE, json!({}), is_there, cx)
        });
        // What the organization connects stands in Admin, which opens in the browser.
        let add = manages.then(|| {
            let add = soft("add-connection", "", cx.text("flows.connections.add"), cx);
            let add = add.on_click(|_, _, cx| {
                open_in_browser(&Route::of(["admin", "p", "automation.connections"]), cx);
            });
            add.named("add-connection")
        });
        let approval = connection.is_some_and(|one| one["needsApproval"] == true);
        let none = known.is_some() && connections.is_empty();
        let has_more = add.is_some() || trial.is_some();
        let more = self.beside().children(add);
        let more = more.children(trial.into_iter().flatten().flatten());
        let field = column()
            .w_full()
            .gap(px(4.))
            .child(hint(cx.text("flows.panel.connectionHint"), cx))
            .child(select);
        let first = labeled(format!("{} *", cx.text("flows.panel.connection")), field)
            .children(has_more.then_some(more))
            .children(none.then(|| hint(cx.text("flows.panel.noConnections"), cx)))
            .children(approval.then(|| hint(cx.text("flows.panel.connectionApproval"), cx)))
            .children(self.problem_of(&[&at, &of], cx));
        let mut options = vec![choose.clone()];
        let operations = connection.and_then(|one| one["operations"].as_array());
        let operations = operations.into_iter().flatten();
        let named: Vec<_> = operations
            .map(|one| {
                let (name, said) = (text(one, "name"), text(one, "description"));
                let label = match said {
                    "" => name.to_owned(),
                    said => format!("{name}: {said}"),
                };
                (name.to_owned(), SharedString::from(label))
            })
            .collect();
        if !operation.is_empty() && !named.iter().any(|(name, _)| name == operation) {
            options.push((operation.to_owned(), operation.to_owned().into()));
        }
        options.extend(named);
        let place = of.clone();
        let select = if chosen.is_empty() {
            div().child(rests(of, cx.text("flows.panel.choose"), cx))
        } else {
            let write =
                move |this: &mut Self, name: String, _: &mut Window, cx: &mut Context<Self>| {
                    this.put(&place, Some(name.into()), cx);
                };
            self.select_of(of, options, operation, FEW, false, cx, write)
        };
        let label = format!("{} *", cx.text("flows.panel.operation"));
        let form = column().w_full().gap(px(16.)).child(first);
        form.child(labeled(label, select))
    }

    /// A step that uses a connector: whose account, and which operation. A step without a connection uses the account
    /// of whoever runs the flow; another account is never put in its place.
    pub(super) fn connector(
        &mut self,
        action: &Rc<Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let base = action.base.as_str();
        let by_hand = format!("by hand {base}");
        let manual = self.manual.contains_key(&by_hand);
        let label = cx.text(if manual {
            "flows.connectors.chooseAccount"
        } else {
            "flows.connectors.manual"
        });
        let toggle = link("by-hand", "", label, cx);
        let toggle = toggle.on_click(cx.listener(move |this, _, _, cx| {
            if this.manual.remove(&by_hand).is_none() {
                this.manual.insert(by_hand.clone(), String::new());
            }
            cx.notify();
        }));
        let toggle = row().child(toggle.named("by-hand"));
        let form = column().w_full().gap(px(16.));
        if manual {
            return form
                .child(toggle)
                .child(self.inputs(action, &[], window, cx));
        }
        let (which, of) = (format!("{base}/connector"), format!("{base}/operation"));
        let problem = self.problem_of(&[&which, &of], cx);
        let reads = action.id == "automation.connection.read";
        let connectors = self.fact(CONNECTORS, json!({}), cx);
        let operations = self.fact(OPERATIONS, json!({}), cx);
        let waiting = matches!(operations, Fact::Waiting);
        let failed = matches!(operations, Fact::Failed);
        let connectors = list(&connectors.ready(), "connectors");
        let operations: Vec<Value> = list(&operations.ready(), "")
            .into_iter()
            .filter(|one| one["reads"] == reads)
            .collect();
        let input = self.at(base);
        let selected = operations.iter().find(|one| {
            one["connector"] == input["connector"]
                && match input["connection"].as_str() {
                    None => one["kind"] == "personal",
                    Some(connection) => one["connection"] == connection,
                }
        });
        // Each account once, however many operations it has.
        let mut accounts: Vec<&Value> = vec![];
        for one in &operations {
            if !accounts
                .iter()
                .any(|known| known["connection"] == one["connection"])
            {
                accounts.push(one);
            }
        }
        let name = |one: &Value| {
            let app = text(one, "connectorName").to_owned();
            let connector = connectors
                .iter()
                .find(|known| known["id"] == one["connector"]);
            let connector = connector.unwrap_or(&Value::Null);
            if one["kind"] == "organization" {
                let known = connector["organization"].as_array().into_iter().flatten();
                let mut known = known.filter(|known| known["id"] == one["connection"]);
                let name = known
                    .next()
                    .map_or(text(one, "connection"), |known| text(known, "name"));
                let words = [("app", app.into()), ("name", name.to_owned().into())];
                return cx
                    .text_with("flows.connectors.orgChoice", &words)
                    .to_string();
            }
            if connector["signIn"] == "none" {
                return app;
            }
            if one["connection"] != input["connection"] {
                let words = [("app", app.into())];
                return cx
                    .text_with("flows.connectors.runnerChoice", &words)
                    .to_string();
            }
            let account = connector["connection"]["account"].as_str();
            let personal = cx.text("flows.connectors.personal").to_string();
            format!("{app} \u{b7} {}", account.unwrap_or(&personal))
        };
        let names: Vec<_> = accounts.iter().map(|one| name(one)).collect();
        let mut options = vec![(
            String::new(),
            cx.text(if input["connector"].is_null() {
                "flows.panel.choose"
            } else {
                "flows.connectors.unavailable"
            }),
        )];
        for (one, name) in accounts.iter().zip(&names) {
            let id = text(one, "connection");
            let twice = names.iter().filter(|other| *other == name).count() > 1;
            let label = match twice {
                true => format!("{name} \u{b7} {id}"),
                false => name.clone(),
            };
            options.push((id.to_owned(), label.into()));
        }
        let current = selected.map_or("", |one| text(one, "connection"));
        let (place, all, before) = (base.to_owned(), operations.clone(), input.clone());
        let select = self.select_of(
            format!("{base}/connector"),
            options,
            current,
            FEW,
            false,
            cx,
            move |this, id, _, cx| {
                let Some(one) = all.iter().find(|one| text(one, "connection") == id) else {
                    return;
                };
                let mut next = json!({ "connector": one["connector"] });
                if one["kind"] == "organization" {
                    next["connection"] = one["connection"].clone();
                }
                // The operation stays where the other account offers it as well.
                let same = one["connector"] == before["connector"]
                    && all.iter().any(|other| {
                        other["connection"] == one["connection"]
                            && other["operation"] == before["operation"]
                    });
                if same {
                    next["operation"] = before["operation"].clone();
                    if let Some(arguments) = before.get("arguments") {
                        next["arguments"] = arguments.clone();
                    }
                }
                this.put(&place, Some(next), cx);
            },
        );
        let trial = selected.map(|one| {
            let connector = connectors
                .iter()
                .find(|known| known["id"] == one["connector"]);
            let is_server = connector.is_some_and(|known| known["kind"] == "mcp");
            if is_server {
                let input = json!({
                    "connector": one["connector"],
                    "connection": one["connection"],
                });
                let check = ows_api::automation::ConnectorCheck::ID;
                return self.trial(Trial::Service, check, input, |_| true, cx);
            }
            let one = one.clone();
            let is_there = move |answer: &Value| {
                answer.as_array().is_some_and(|all| {
                    all.iter().any(|other| {
                        ["reads", "connector", "connection"]
                            .iter()
                            .all(|key| other[key] == one[key])
                    })
                })
            };
            self.trial(Trial::Access, OPERATIONS, json!({}), is_there, cx)
        });
        let manage = soft("manage", "", cx.text("flows.hub.manage"), cx);
        let of = base.to_owned();
        let manage = manage.on_click(cx.listener(move |this, _, window, cx| {
            let view = connections::manage(window, cx);
            let of = of.clone();
            this.accounts = Some(cx.subscribe(&view, move |this, _, _: &Listed, cx| {
                this.accounts_changed(&of, reads, cx);
            }));
        }));
        let more = self.beside().child(manage.named("manage"));
        let more = more.children(trial.into_iter().flatten().flatten());
        let none = !waiting && !failed && accounts.is_empty();
        let label = format!("{} *", cx.text("flows.connectors.accountChoice"));
        let form = form.child(
            labeled(label, select)
                .child(more)
                .children(waiting.then(|| hint(cx.text("flows.loading"), cx)))
                .children(failed.then(|| wrong(cx.text("flows.hub.loadFailed"), cx)))
                .children(none.then(|| hint(cx.text("flows.connectors.noMatching"), cx)))
                .children(problem),
        );
        let offered = operations
            .iter()
            .filter(|one| !current.is_empty() && one["connection"] == current);
        let offered: Vec<&Value> = offered.collect();
        let chosen = text(&input, "operation");
        let operation = offered.iter().find(|one| text(one, "operation") == chosen);
        let mut options = vec![(String::new(), cx.text("flows.panel.choose"))];
        if !chosen.is_empty() && operation.is_none() {
            options.push((chosen.to_owned(), chosen.to_owned().into()));
        }
        options.extend(offered.iter().map(|one| {
            let name = text(one, "operation");
            let title = one["title"].as_str().unwrap_or(name);
            (name.to_owned(), title.to_owned().into())
        }));
        let place = base.to_owned();
        let at = format!("{base}/operation");
        let select = if selected.is_none() {
            div().child(rests(at, cx.text("flows.panel.choose"), cx))
        } else {
            let write =
                move |this: &mut Self, id: String, _: &mut Window, cx: &mut Context<Self>| {
                    this.exchange(&place, &["arguments"], &[("operation", id.into())], cx);
                };
            self.select_of(at, options, chosen, FEW, false, cx, write)
        };
        let said = operation.map(|one| text(one, "description").to_owned());
        let said = said.filter(|said| !said.is_empty());
        let form = form
            .child(
                labeled(format!("{} *", cx.text("flows.panel.operation")), select)
                    .children(said.map(|said| hint(said, cx))),
            )
            .child(toggle);
        if operation.is_none() && input.get("arguments").is_none() {
            return form;
        }
        let schema = operation.map(|one| one["input"].clone());
        let schema = schema.unwrap_or_else(|| json!({ "type": "object" }));
        let label = cx.text("flows.connectors.parameters");
        let at = format!("{base}/arguments");
        let object = self.object(&at, None, &schema, true, window, cx);
        form.child(labeled(label, object).children(self.problem_at(&at, cx)))
    }
}
