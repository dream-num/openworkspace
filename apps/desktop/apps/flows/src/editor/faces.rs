//! What the checks found, on the cards it is about and in the person's words.

use super::{Editor, Finding};
use crate::{
    chart::{Face, Problem},
    model::{
        inputs,
        tree::{Kind, Node, ROOT, STARTER, walk},
    },
    told::Told,
    words,
};
use gpui::{Context, SharedString};
use ows_ui::{Language, Words};
use serde_json::Value;
use std::collections::HashMap;

impl Editor {
    /// The cards while the flow is edited.
    pub(super) fn lines(&mut self, cx: &mut Context<Self>) -> HashMap<String, Face> {
        let nodes = self.nodes.clone();
        let definition = self.definition.clone();
        let mut faces = self.told(&definition, &nodes, cx);
        for finding in self.findings.iter().flatten() {
            let Some(card) = self.card_of(finding) else {
                continue;
            };
            let face = faces.entry(card).or_default();
            // The first that is wrong is said on the card; what a step does outside is behind its sign.
            let worse = face.problem.as_ref().is_none_or(|known| !known.error);
            if worse && (finding.error || face.problem.is_none()) {
                let said = match finding.error {
                    true => format!("{} {}", finding.message, finding.fix).into(),
                    false => finding.message.clone(),
                };
                let error = finding.error;
                face.problem = Some(Problem { error, said });
            }
        }
        faces
    }

    /// The card a finding is about: the innermost step its pointer leads into, or what starts the flow.
    pub(super) fn card_of(&self, finding: &Finding) -> Option<String> {
        let pointer = finding.pointer.as_str();
        let leads = |node: &&Node| {
            pointer == node.pointer
                || pointer
                    .strip_prefix(node.pointer.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let nodes = walk(&self.nodes);
        let step = nodes
            .into_iter()
            .filter(leads)
            .max_by_key(|node| node.pointer.len());
        if let Some(step) = step {
            return Some(step.pointer.clone());
        }
        // A flow without steps says so where its first is put in.
        if self.nodes.is_empty() && pointer == ROOT {
            return Some(ROOT.to_owned());
        }
        let starts = ["/schedule", "/input", "/document/metadata"];
        starts
            .iter()
            .any(|start| pointer.starts_with(start))
            .then(|| STARTER.to_owned())
    }

    /// A finding in the person's words, with what to do about it: the server's own words are English.
    pub(super) fn explained(&self, finding: &Value, cx: &Context<Self>) -> Finding {
        let text = |key: &str| finding[key].as_str().unwrap_or_default().to_owned();
        let (code, pointer) = (text("code"), text("pointer"));
        let own = |id: &str, detail: String| match cx.language() {
            Language::English if !detail.is_empty() => detail.into(),
            _ => cx.text(id),
        };
        let nodes = walk(&self.nodes);
        let (at, key) = pointer.split_once("/with/").unwrap_or((&pointer, ""));
        let step = nodes.iter().find(|node| node.pointer == at);
        let action = step.and_then(|step| match &step.kind {
            Kind::Call(function) => Some((function.as_str(), words::step(function, cx))),
            _ => None,
        });
        let both = |message: SharedString, fix: SharedString| (message, fix);
        let said = match (code.as_str(), action) {
            ("business_scope", _) => Some(both(
                cx.text("flows.checks.businessScope"),
                cx.text("flows.checks.restoreScope"),
            )),
            ("no_steps", _) => Some(both(
                cx.text("flows.checks.noSteps"),
                cx.text("flows.checks.addStep"),
            )),
            ("condition_incomplete", _) => Some(both(
                cx.text("flows.condition.incomplete"),
                cx.text("flows.condition.complete"),
            )),
            ("expression_invalid" | "variable_unavailable", _) => {
                let id = match code.as_str() {
                    "expression_invalid" => "flows.checks.expression",
                    _ => "flows.checks.unavailableVariable",
                };
                Some(both(
                    own(id, text("message")),
                    own("flows.checks.reselectVariable", text("fix")),
                ))
            }
            ("skills_unavailable", _) => Some(both(
                cx.text("flows.skills.unavailable"),
                cx.text("flows.skills.remove"),
            )),
            ("skill_off", _) => {
                let skill = finding["skillName"].as_str();
                let message = match (step, skill) {
                    (Some(step), Some(skill)) => cx.text_with(
                        "flows.skills.checkNamed",
                        &[
                            ("step", step.name.clone().into()),
                            ("name", skill.to_owned().into()),
                        ],
                    ),
                    _ => cx.text("flows.skills.checkMissing"),
                };
                Some(both(message, cx.text("flows.skills.reselect")))
            }
            ("acts_outside" | "cannot_undo", Some((_, name))) if key.is_empty() => {
                let id = match code.as_str() {
                    "acts_outside" => "flows.checks.external",
                    _ => "flows.checks.destructive",
                };
                Some(both(
                    cx.text_with(id, &[("action", name.to_string().into())]),
                    cx.text("flows.checks.testConfirm"),
                ))
            }
            (
                "input_missing" | "input_invalid" | "input_unknown" | "type_mismatch",
                Some((function, name)),
            ) if !key.is_empty() => Some(self.about_input(&code, function, name, key, cx)),
            _ => None,
        };
        let (message, fix) = said.unwrap_or_else(|| (text("message").into(), text("fix").into()));
        Finding {
            error: finding["severity"] == "error",
            pointer,
            message,
            fix,
        }
    }
    fn about_input(
        &self,
        code: &str,
        function: &str,
        name: SharedString,
        key: &str,
        cx: &Context<Self>,
    ) -> (SharedString, SharedString) {
        let action = words::id_of(function);
        let path = format!("{action}.{key}");
        let target = inputs::target(action, key);
        let field = match target {
            Some(target) => cx.text(inputs::label(target, key)),
            None => words::of_input(Some(&path), "label", key, cx),
        }
        .to_string();
        let one = |id: &str, field: String| cx.text_with(id, &[("field", field.into())]);
        let two = |id: &str, field: String| {
            let said = [("action", name.to_string().into()), ("field", field.into())];
            cx.text_with(id, &said)
        };
        match code {
            "input_unknown" => (
                two("flows.checks.unknownInput", key.to_owned()),
                one("flows.checks.removeInput", key.to_owned()),
            ),
            "type_mismatch" => (
                one("flows.checks.inputMismatch", field.clone()),
                one("flows.checks.changeVariable", field),
            ),
            "input_invalid" => {
                let schema = self.catalog.read(cx).function(function);
                let choices =
                    schema.and_then(|function| words::choices(&function.input["properties"][key]));
                let fix = match choices.filter(|choices| choices.len() <= 10) {
                    Some(choices) => {
                        let names = choices
                            .iter()
                            .map(|choice| words::option(Some(&path), choice, cx).to_string());
                        let names = names.collect::<Vec<_>>().join(" \u{b7} ");
                        let said = [("field", field.clone().into()), ("choices", names.into())];
                        cx.text_with("flows.checks.choiceInput", &said)
                    }
                    None => one("flows.checks.changeInput", field.clone()),
                };
                (one("flows.checks.invalidInput", field), fix)
            }
            _ => {
                let fix = match target {
                    Some(_) => cx.text("flows.drive.fix"),
                    None => one("flows.checks.fillInput", field.clone()),
                };
                (two("flows.checks.missingInput", field), fix)
            }
        }
    }
}
