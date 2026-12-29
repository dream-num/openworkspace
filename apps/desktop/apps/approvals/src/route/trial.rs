//! Trying the route with made-up answers: which steps they lead to. The conditions are weighed here, by the rules of
//! `platform/core/src/approvals.ts`; who the people are is asked of the server, by the trial over the chart.

use crate::{
    amount,
    designer::{Designer, share},
    edit::{list, text},
};
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use ows_api::Value;
use ows_ui::{
    Named, Sides, Words,
    parts::{column, field, input, quiet, row},
};
use std::collections::HashMap;

/// The fields the conditions of a route go by, each once, in the order they are met.
fn asked(nodes: &[Value], all: &mut Vec<String>) {
    fn collect(one: &Value, all: &mut Vec<String>) {
        match text(one, "/kind") {
            "not" => collect(&one["condition"], all),
            "and" | "or" => {
                for one in list(one, "/conditions") {
                    collect(one, all);
                }
            }
            _ => {
                let field = text(one, "/field").to_owned();
                if !all.contains(&field) {
                    all.push(field);
                }
            }
        }
    }
    for node in nodes {
        for branch in list(node, "/branches") {
            collect(&branch["when"], all);
            asked(list(branch, "/steps"), all);
        }
        asked(list(node, "/defaultSteps"), all);
    }
}

/// A value as a text, as the page compares it.
fn said(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.to_lowercase(),
        other => other.to_string().to_lowercase(),
    }
}
fn holds(one: &Value, given: &HashMap<String, String>) -> bool {
    match text(one, "/kind") {
        "and" => list(one, "/conditions").iter().all(|one| holds(one, given)),
        "or" => list(one, "/conditions").iter().any(|one| holds(one, given)),
        "not" => !holds(&one["condition"], given),
        _ => {
            let actual = given
                .get(text(one, "/field"))
                .map(|text| text.to_lowercase())
                .unwrap_or_default();
            let expected = said(&one["value"]);
            let compared = |fits: fn(f64, f64) -> bool| {
                let number = |text: &str| text.trim().parse::<f64>().ok();
                let both = number(&actual).zip(number(&expected));
                both.is_some_and(|(actual, expected)| fits(actual, expected))
            };
            match text(one, "/op") {
                "eq" => actual == expected,
                "neq" => actual != expected,
                "gt" => compared(|a, b| a > b),
                "gte" => compared(|a, b| a >= b),
                "lt" => compared(|a, b| a < b),
                "lte" => compared(|a, b| a <= b),
                "in" => list(one, "/value").iter().any(|one| said(one) == actual),
                "contains" => actual.contains(&expected),
                _ => false,
            }
        }
    }
}
/// The steps that answers lead to, one after another.
fn way<'a>(nodes: &'a [Value], given: &HashMap<String, String>) -> Vec<&'a Value> {
    let steps = nodes.iter().flat_map(|node| {
        if text(node, "/kind") != "branch" {
            return vec![node];
        }
        let met = list(node, "/branches")
            .iter()
            .find(|branch| holds(&branch["when"], given));
        let next = met.map_or_else(|| list(node, "/defaultSteps"), |met| list(met, "/steps"));
        way(next, given)
    });
    steps.collect()
}

impl Designer {
    pub(super) fn draw_way_through(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (open, head) = self.fold("trial", cx.text("approvals.routing.test"), false, cx);
        let whole = column().child(head);
        if !open {
            return whole;
        }
        let nodes = list(&self.design, super::NODES).to_vec();
        let mut ids = vec![];
        asked(&nodes, &mut ids);
        let fields = ids.iter().map(|id| {
            let known = self.fields().iter().find(|field| text(field, "/id") == id);
            let label = known.map_or(id.as_str(), |field| text(field, "/label"));
            let label = label.to_owned();
            let state = self.tries.entry(id.clone()).or_insert_with(|| {
                let state = cx.new(|cx| InputState::new(window, cx));
                let heard = cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                });
                (state, heard)
            });
            let line = div()
                .relative()
                .child(input(&state.0, cx))
                .named(format!("try {id}"));
            share(1., field(label, line, cx)).max_w(px(240.))
        });
        let fields: Vec<_> = fields.collect();
        let given = self.tries.iter();
        let given: HashMap<_, _> = given
            .map(|(id, (state, _))| (id.clone(), state.read(cx).value().to_string()))
            .collect();
        let steps = way(&nodes, &given);
        let none = steps
            .is_empty()
            .then(|| div().says(cx.text("approvals.routing.empty")));
        let steps = steps.into_iter().enumerate().map(|(at, node)| {
            let kind = match amount::rule(&node["target"]) {
                Some(_) => "amount",
                None => text(node, "/target/kind"),
            };
            let who = cx.text(&format!("approvals.target.{kind}"));
            row()
                .items_baseline()
                .gap(px(4.))
                .child(div().w(px(22.)).flex_none().child(format!("{}.", at + 1)))
                .child(div().font_weight(FontWeight::BOLD).child(self.node_label(
                    super::NODES,
                    node,
                    cx,
                )))
                .child(format!("\u{b7} {who}"))
        });
        let steps: Vec<_> = steps.collect();
        whole.child(
            column()
                .gap(px(12.))
                .pb(px(8.))
                .child(quiet(cx.text("approvals.routing.sample"), cx).text_size(px(14.)))
                .children(
                    (!fields.is_empty()).then(|| row().flex_wrap().gap(px(10.)).children(fields)),
                )
                .child(
                    div()
                        .relative()
                        .child(column().gap(px(4.)).children(steps).children(none))
                        .named("way-through"),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn answers_lead_to_the_steps_of_the_first_branch_that_fits() {
        let step = |id: &str| json!({ "id": id, "kind": "step" });
        let leaf = |field: &str, op: &str, value: Value| json!({ "kind": "leaf", "field": field, "op": op, "value": value });
        let nodes = [
            step("first"),
            json!({ "id": "b", "kind": "branch",
                "branches": [
                    { "when": leaf("sum", "gt", 100.into()), "steps": [step("high")] },
                    { "when": { "kind": "and", "conditions": [
                        leaf("kind", "in", json!(["Travel", "Meals"])), { "kind": "not", "condition": leaf("sum", "lte", 10.into()) },
                    ] }, "steps": [step("some")] },
                ],
                "defaultSteps": [step("else")] }),
        ];
        let mut ids = vec![];
        asked(&nodes, &mut ids);
        assert_eq!(ids, ["sum", "kind"]);
        let led = |sum: &str, kind: &str| {
            let given = [("sum", sum), ("kind", kind)];
            let given = given.map(|(id, value)| (id.to_owned(), value.to_owned()));
            let steps = way(&nodes, &given.into());
            steps
                .iter()
                .map(|step| text(step, "/id").to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(led("250", ""), ["first", "high"]);
        assert_eq!(led("50", "travel"), ["first", "some"]);
        assert_eq!(led("5", "Travel"), ["first", "else"]);
        assert_eq!(led("", ""), ["first", "else"]);
    }
}
