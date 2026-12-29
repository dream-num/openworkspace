//! Who decides, step by step, with the conditions that lead another way: one method in the quick setup, a chart in the
//! advanced one, and the routes some departments have of their own.

mod canvas;
mod limits;
mod node;
mod parts;
mod stuck;
mod trial;

pub use canvas::Canvas;
pub use limits::{Limits, change_words, source_words};

use crate::{
    amount,
    departments::Asks,
    designer::{Designer, help, section, step, wrong},
    edit::{self, fresh, is_on, list, renew, text},
};
use gpui::{Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::Value;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, column, field, quiet, row, small_button},
};
use serde_json::json;

const NODES: &str = "/chainSpec/nodes";
/// Who a step can go to.
pub const TARGETS: [&str; 10] = [
    "manager",
    "users",
    "department_heads",
    "manager_chain",
    "amount",
    "department_head",
    "group",
    "role",
    "organization_head",
    "template_admins",
];
const OPERATORS: [&str; 8] = ["eq", "neq", "gt", "gte", "lt", "lte", "contains", "in"];

fn is_numeric(field: &Value) -> bool {
    matches!(
        text(field, "/type"),
        "currency" | "number" | "rating" | "linear_scale"
    )
}
fn blank_condition(field: &str) -> Value {
    json!({ "kind": "leaf", "field": field, "op": "eq", "value": "" })
}

/// Where the way up the managers ends.
fn stop(kind: &str) -> Value {
    match kind {
        "levels" => json!({ "kind": kind, "maxLevels": 2 }),
        "until_department_level" => json!({ "kind": kind, "targetDepth": 1 }),
        _ => json!({ "kind": kind, "title": "" }),
    }
}

impl Designer {
    fn amount(&self) -> Option<String> {
        Some(text(&self.design, "/formSchema/amountFieldId").to_owned()).filter(|id| !id.is_empty())
    }
    /// Whether the form asks for an amount that somebody could decide by.
    fn counts(&self) -> bool {
        !amount::fields(&self.design["formSchema"]).is_empty()
    }
    /// The kinds of people a step can go to, one of them by amount where there is one.
    fn targets(&self, now: &str, cx: &Context<Self>) -> Vec<(String, SharedString)> {
        let fits = |kind: &&&str| **kind != "amount" || now == "amount" || self.counts();
        let named = |kind: &&str| {
            (
                kind.to_string(),
                cx.text(&format!("approvals.target.{kind}")),
            )
        };
        TARGETS.iter().filter(fits).map(named).collect()
    }
    /// What a kind of target begins with.
    fn target(&self, kind: &str) -> Value {
        match kind {
            "users" => json!({ "kind": kind, "userIds": [] }),
            "department_heads" => json!({ "kind": kind, "departmentIds": [] }),
            "group" => json!({ "kind": kind, "groupId": "" }),
            "role" => {
                json!({ "kind": kind, "roleId": self.roles.first().map(|role| role.id.clone()).unwrap_or_default() })
            }
            "manager_chain" => json!({ "kind": kind, "stopRule": stop("levels") }),
            "amount" => amount::target(),
            "manager" => json!({ "kind": kind, "level": 1 }),
            _ => json!({ "kind": kind }),
        }
    }
    fn new_node(&self, kind: &str, cx: &Context<Self>) -> Value {
        if kind != "branch" {
            let mode = if kind == "department_heads" {
                "all"
            } else {
                "any_one"
            };
            return step(
                cx.text(&format!("approvals.target.{kind}")),
                mode,
                self.target(kind),
            );
        }
        let sum = self.amount();
        let first = self
            .fields()
            .first()
            .map(|field| text(field, "/id").to_owned())
            .unwrap_or_default();
        let when = match &sum {
            Some(field) => json!({ "kind": "leaf", "field": field, "op": "gt", "value": "" }),
            None => blank_condition(&first),
        };
        let target = if sum.is_some() {
            self.target("amount")
        } else {
            json!({ "kind": "manager", "level": 2 })
        };
        json!({
            "id": fresh(), "kind": "branch", "label": cx.text("approvals.draft.condition").as_ref(), "defaultSteps": [],
            "branches": [{ "id": fresh(), "label": cx.text("approvals.draft.branch").as_ref(), "when": when,
                "steps": [step(cx.text("approvals.draft.escalated"), "any_one", target)] }],
        })
    }
    /// The ways the quick setup offers. Any other route is a custom one.
    fn preset(&self) -> &'static str {
        fn kind(node: &Value) -> &str {
            if text(node, "/kind") == "branch" {
                return "";
            }
            if amount::rule(&node["target"]).is_some() {
                return "amount";
            }
            text(node, "/target/kind")
        }
        let kinds: Vec<_> = list(&self.design, NODES).iter().map(kind).collect();
        match kinds.as_slice() {
            ["manager"] => "manager",
            ["amount"] => "amount",
            ["department_head"] => "department_head",
            ["users"] => "users",
            ["department_heads"] => "department_heads",
            ["manager", "department_head"] => "sequence",
            _ => "custom",
        }
    }
    fn take_preset(&mut self, chosen: String, cx: &mut Context<Self>) {
        let now = self.design.pointer(NODES).cloned().unwrap_or_default();
        self.left.insert(self.preset().to_owned(), now);
        let kinds: &[&str] = match chosen.as_str() {
            "sequence" => &["manager", "department_head"],
            "custom" => &[],
            kind => &[kind],
        };
        let (nodes, made) = match self.left.get(&chosen) {
            Some(nodes) => (nodes.clone(), false),
            None => {
                let made = kinds.iter().map(|kind| self.new_node(kind, cx));
                (made.collect::<Vec<_>>().into(), true)
            }
        };
        self.change(cx, |design| {
            if made && chosen == "amount" {
                amount::choose(design);
            }
            edit::put(design, NODES, Some(nodes));
        });
    }

    pub fn draw_chain(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shows = "/chainSpec/showUpcomingProgress";
        let progress = self.tick(
            shows,
            cx.text("approvals.setup.progress"),
            is_on(&self.design, shows),
            cx,
        );
        let (title, acts) = match self.advanced {
            true => ("approvals.designer.chainHeading", vec![]),
            false => {
                let try_it = self.draw_try(cx).into_any_element();
                ("approvals.designer.nav.chain", vec![try_it])
            }
        };
        let body = match self.advanced {
            true => self.draw_whole_chain(window, cx),
            false => self.draw_simple_chain(window, cx),
        };
        let open = (!self.is_whole()).then(|| wrong(cx.text("approvals.routing.validation"), cx));
        let body = column()
            .gap(px(12.))
            .child(progress)
            .child(body)
            .children(open);
        section(cx.text(title), acts, body, cx)
    }
    fn draw_simple_chain(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const WAYS: [(&str, &str); 6] = [
            ("manager", "approvals.target.manager"),
            ("sequence", "approvals.routing.sequence"),
            ("amount", "approvals.target.amount"),
            ("department_head", "approvals.target.department_head"),
            ("users", "approvals.target.users"),
            ("department_heads", "approvals.target.department_heads"),
        ];
        let paint = cx.paint();
        let preset = self.preset();
        let counts = preset == "amount" || self.counts();
        let mut choices: Vec<_> = WAYS
            .iter()
            .filter(|(way, _)| counts || *way != "amount")
            .map(|(way, word)| (way.to_string(), cx.text(word)))
            .collect();
        if preset == "custom" || self.left.contains_key("custom") {
            choices.insert(0, ("custom".into(), cx.text("approvals.routing.custom")));
        }
        let way = self.choice(
            "route",
            preset,
            choices,
            |this, chosen, cx| this.take_preset(chosen, cx),
            cx,
        );
        let nodes = list(&self.design, NODES).to_vec();
        let labels: Vec<_> = nodes
            .iter()
            .map(|node| self.node_label(NODES, node, cx))
            .collect();
        let count = nodes.len();
        let whole =
            column()
                .gap(px(12.))
                .child(field(cx.text("approvals.routing.method"), way, cx));
        if preset == "custom" {
            // The quick setup has no words for this route, so it says what there is and leaves it alone.
            let words = cx.text_with("approvals.setup.preserved", &[("count", count.into())]);
            let steps = labels.into_iter().enumerate();
            let steps =
                steps.map(|(at, label)| div().ps(px(12.)).child(format!("{}. {label}", at + 1)));
            let steps: Vec<_> = steps.collect();
            let open = small_button("open-route")
                .ghost()
                .worded(cx.text("approvals.author.openRoute"))
                .text_color(paint.primary)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_up(true, cx);
                    this.show_route(cx);
                }))
                .named("open-route");
            return whole.child(
                help(words, cx).child(
                    column()
                        .mt(px(8.))
                        .gap(px(4.))
                        .children(steps)
                        .child(row().mt(px(4.)).child(open)),
                ),
            );
        }
        let steps = labels.into_iter().enumerate().map(|(at, label)| {
            column()
                .gap(px(10.))
                .px(px(14.))
                .py(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .child(div().font_weight(FontWeight::BOLD).says(label))
                .child(self.draw_target(&format!("{NODES}/{at}"), window, cx))
        });
        let steps: Vec<_> = steps.collect();
        whole.child(column().gap(px(12.)).children(steps))
    }
    fn draw_whole_chain(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let route = self.draw_canvas(NODES, window, cx);
        let (open, copies) = self.fold("copies", cx.text("approvals.author.cc"), false, cx);
        let copied = open.then(|| {
            let hint = cx.text("approvals.new.copyToPlaceholder");
            column()
                .gap(px(10.))
                .pb(px(8.))
                .child(quiet(cx.text("approvals.author.ccHelp"), cx).text_size(px(14.)))
                .child(self.people("/chainSpec/copyToUserIds", hint, window, cx))
        });
        let copies = column().child(copies).children(copied);
        // By amount the step itself says where an amount leads.
        let trial = (self.preset() != "amount").then(|| self.draw_way_through(window, cx));
        let others = self.draw_others(window, cx);
        column()
            .gap(px(12.))
            .child(route)
            .child(copies)
            .children(trial)
            .child(others)
    }

    /// The routes some departments have of their own.
    fn draw_others(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const OTHERS: &str = "/departmentOverrides";
        let title = cx.text("approvals.author.section.departmentOverrides");
        let (open, head) = self.fold("others", title, false, cx);
        let whole = column().child(head);
        if !open {
            return whole;
        }
        let count = list(&self.design, OTHERS).len();
        let others: Vec<_> = (0..count)
            .map(|at| self.draw_other(at, window, cx).into_any_element())
            .collect();
        let asks = Asks {
            label: cx.text("approvals.author.addOverride"),
            empty: Some(cx.text("approvals.author.addOverride")),
            ..Default::default()
        };
        // Another route begins as a copy of the main one.
        let add = |this: &mut Self, ids: Vec<String>, cx: &mut Context<Self>| {
            let Some(id) = ids.into_iter().next() else {
                return;
            };
            let known = list(&this.design, OTHERS).iter();
            this.twice = known.clone().any(|one| text(one, "/departmentId") == id);
            if this.twice {
                cx.notify();
                return;
            }
            let mut chain = this.design["chainSpec"].clone();
            for node in edit::list_mut(&mut chain, "/nodes") {
                renew(node);
            }
            let other =
                json!({ "departmentId": id, "includeDescendants": false, "chainSpec": chain });
            this.change(cx, |design| edit::list_mut(design, OTHERS).push(other));
        };
        let add = self.department("add-route", vec![], asks, add, cx);
        let twice = self
            .twice
            .then(|| wrong(cx.text("approvals.author.alreadyConfigured"), cx));
        whole.child(
            column()
                .gap(px(12.))
                .child(quiet(cx.text("approvals.author.overrideHelp"), cx).text_size(px(14.)))
                .children(others)
                .child(add)
                .children(twice),
        )
    }
    fn draw_other(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let path = format!("/departmentOverrides/{at}");
        let id = text(&self.design, &format!("{path}/departmentId")).to_owned();
        let known = self.about.read(cx).departments.iter();
        let name = known
            .clone()
            .find(|one| one.id == id)
            .map(|one| SharedString::from(one.path().to_owned()));
        let name = name.unwrap_or_else(|| cx.text("approvals.departments.unavailable"));
        let (open, head) = self.fold(&format!("route {name}"), name.clone(), false, cx);
        let body = open.then(|| {
            let below = format!("{path}/includeDescendants");
            let on = is_on(&self.design, &below);
            let below = self.tick(&below, cx.text("approvals.routing.sub"), on, cx);
            let own = format!("{path}/chainSpec");
            let own = self.design.pointer(&own).is_some_and(Value::is_object);
            let route = match own {
                true => self.draw_canvas(&format!("{path}/chainSpec/nodes"), window, cx),
                false => div().says(cx.text("approvals.author.inherited")),
            };
            let remove = small_button(("remove-other", at))
                .ghost()
                .worded(cx.text("approvals.author.removeOverride"))
                .text_color(paint.primary)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |design| {
                        drop(edit::list_mut(design, "/departmentOverrides").remove(at))
                    });
                    // Those after it stand at other places now.
                    this.canvases.retain(|root, _| root == NODES);
                }))
                .named(format!("remove-route {name}"));
            column()
                .gap(px(12.))
                .child(row().justify_between().child(below).child(remove))
                .child(route)
        });
        column()
            .gap(px(4.))
            .pt(px(8.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(head)
            .children(body)
    }
}
