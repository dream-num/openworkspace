//! A flat `switch` whose cases jump to steps of the same sequence: the last steps read as its numbered paths where every
//! one of them is a case's own and ends the flow, and nothing before the switch can jump into the middle of one.

use super::{
    condition::{Join, parts},
    expression::{body, is_expression},
    guard::{self, Guard, Unfit, compared},
    tree::{Kind, Node},
};
use serde_json::{Map, Value, json};

pub const PREVIEW: &str = "approvals.request.preview:1@default";
const SUBMIT: &str = "approvals.request.create:1@default";
const VALUES: &str = "${ $workflow.input.values }";
/// The largest whole number a script holds exactly, which stands for "no limit".
const MOST: i64 = 9_007_199_254_740_991;

#[derive(Clone, Debug)]
pub struct End<'a> {
    /// The name of its case, by which a run records it.
    pub name: &'a str,
    pub when: Option<&'a str>,
    pub target: &'a Node,
    pub approval: Option<Approval>,
    /// It stops the flow for a person to look at.
    pub review: bool,
}

/// Who approves a stage: any one, or all, of whom the guard may say how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Any,
    All(Option<usize>),
}

/// A path that submits one approval request: what its guard asks of the values, who approves then, and values that
/// meet it. The guard as a whole is still there to read, since only comparisons of a known form are told in short.
#[derive(Clone, Debug)]
pub struct Approval {
    pub conditions: Vec<String>,
    pub stages: Vec<Stage>,
    pub template: String,
    pub values: Map<String, Value>,
    version: Option<Value>,
    guard: Guard,
}
impl Approval {
    /// Whether a route that was previewed for these values is the one this path is taken for.
    pub fn matches(&self, route: &Value) -> Result<bool, Unfit> {
        let version = self.version.as_ref();
        let same = route["templateId"] == *self.template
            && version.is_some_and(|version| compared(version, &route["templateVersion"]).is_eq());
        if !same {
            return Ok(false);
        }
        let known = json!({
            "context": { "route": route },
            "workflow": { "input": { "values": self.values } },
        });
        let Value::Object(known) = known else {
            return Err(Unfit);
        };
        Ok(self.guard.worked_out(&known)? == Value::Bool(true))
    }
}

/// The choice these steps end with, by its place among them, and its paths.
pub fn last(nodes: &[Node]) -> Option<(usize, Vec<End<'_>>)> {
    let is_choice = |node: &Node| matches!(node.kind, Kind::Unknown("switch"));
    let index = nodes.iter().position(is_choice)?;
    Some((index, ends(nodes, &nodes[index].pointer)?))
}

/// The paths of the switch at `pointer`, in the order they are tried. The last is taken when no other is.
pub fn ends<'a>(nodes: &'a [Node], pointer: &str) -> Option<Vec<End<'a>>> {
    let index = nodes.iter().position(|node| node.pointer == pointer)?;
    let (before, after) = (&nodes[..index], &nodes[index + 1..]);
    let node = &nodes[index];
    let rules = node.task.get("switch")?.as_array()?;
    let lacks = |node: &Node, key: &str| node.task.get(key).is_none();
    let plain = |node: &Node| matches!(node.kind, Kind::Call(_) | Kind::Set);
    let named_once = nodes
        .iter()
        .enumerate()
        .all(|(at, node)| nodes[..at].iter().all(|one| one.name != node.name));
    let fits = matches!(node.kind, Kind::Unknown("switch"))
        && rules.len() >= 2
        && rules.len() == after.len()
        && lacks(node, "if")
        && lacks(node, "then")
        && named_once
        && before.iter().all(|node| lacks(node, "then") && plain(node));
    if !fits {
        return None;
    }
    let mut left: Vec<_> = after.iter().collect();
    let mut found = vec![];
    for (at, rule) in rules.iter().enumerate() {
        let case = rule.as_object().filter(|case| case.len() == 1)?;
        let (name, rule) = case.iter().next()?;
        let to = rule.get("then")?.as_str()?;
        let target = left.remove(left.iter().position(|node| node.name == to)?);
        if !lacks(target, "if") || target.task["then"] != "exit" || !plain(target) {
            return None;
        }
        let when = match rule.get("when") {
            None if at + 1 == rules.len() => None,
            Some(Value::String(when)) if at + 1 < rules.len() => Some(when.as_str()),
            _ => return None,
        };
        found.push(End {
            name,
            when,
            target,
            approval: when
                .filter(|_| index == 1)
                .and_then(|when| approval(&nodes[0], target, when)),
            review: matches!(target.kind, Kind::Set)
                && target.task["set"]["needsReview"] == Value::Bool(true),
        });
    }
    Some(found)
}

fn approval(first: &Node, target: &Node, when: &str) -> Option<Approval> {
    let calls = |node: &Node, what: &str| matches!(&node.kind, Kind::Call(name) if name == what);
    if !calls(first, PREVIEW) || !calls(target, SUBMIT) || !is_expression(when) {
        return None;
    }
    let (asked, given) = (&first.task["with"], &target.task["with"]);
    let template = given["templateId"].as_str()?;
    let same = given["requireHumanReview"] == Value::Bool(true)
        && asked["templateId"] == template
        && given["formValues"] == VALUES
        && asked["formValues"] == VALUES;
    let all = parts(body(when)).filter(|all| all.join != Some(Join::Any));
    let all = all.filter(|_| same)?;
    let (mut conditions, mut stages, mut values) = (vec![], vec![], Map::new());
    for part in &all.parts {
        if let Some((field, sign, right)) = asks(part) {
            let right: Value = serde_json::from_str(right).ok()?;
            let (sign, right) = if sign == "==" {
                let words = right.as_str()?.to_owned();
                values.insert(field.to_owned(), words.clone().into());
                ("=", words)
            } else {
                let number = whole(&right)?;
                match sign {
                    ">" => _ = values.insert(field.to_owned(), (number + 1).into()),
                    ">=" => _ = values.insert(field.to_owned(), number.into()),
                    _ if number == MOST => continue,
                    _ => {}
                }
                let sign = match sign {
                    "<=" => "\u{2264}",
                    ">=" => "\u{2265}",
                    sign => sign,
                };
                (sign, number.to_string())
            };
            conditions.push(format!("{field} {sign} {right}"));
            continue;
        }
        if let Some((at, mode)) = part
            .strip_prefix("$context.route.steps[")
            .and_then(|rest| rest.split_once("].mode == "))
            && place(at) == Some(stages.len())
        {
            match mode {
                "\"any_one\"" => stages.push(Stage::Any),
                "\"all\"" => stages.push(Stage::All(None)),
                _ => {}
            }
        }
        if let Some((at, count)) = part
            .strip_prefix("($context.route.steps[")
            .and_then(|rest| rest.split_once("].approvers | length) == "))
            && let (Some(at), Some(count)) = (place(at), place(count))
            && let Some(Stage::All(many)) = stages.get_mut(at)
        {
            *many = Some(count).filter(|count| *count > 0);
        }
        let of_route = part.strip_prefix('(').unwrap_or(part);
        if !of_route.starts_with("$context.route.") {
            return None;
        }
    }
    if conditions.is_empty() || stages.is_empty() {
        return None;
    }
    Some(Approval {
        conditions,
        stages,
        template: template.to_owned(),
        values,
        version: given.get("expectedTemplateVersion").cloned(),
        guard: guard::read(body(when))?,
    })
}

/// What a part of a guard asks of a value the flow is started with: the value's name, the sign and what is right of it.
fn asks(part: &str) -> Option<(&str, &str, &str)> {
    let rest = part.strip_prefix("$workflow.input.values.")?;
    let (field, rest) = rest.split_once(' ')?;
    let (sign, right) = rest.split_once(' ')?;
    let named = !field.is_empty()
        && field
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == b'_');
    let known = matches!(sign, "==" | ">" | ">=" | "<=");
    (named && known && !right.is_empty() && !right.contains(['\n', '\r']))
        .then_some((field, sign, right))
}
/// A number in a list's brackets or after a count.
fn place(text: &str) -> Option<usize> {
    let digits = !text.is_empty() && text.bytes().all(|letter| letter.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}
/// A whole number as a script holds it.
fn whole(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    (number.fract() == 0. && number.abs() <= MOST as f64).then_some(number as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tree::read;

    const WHEN: &str = "${ $context.route.templateVersion == 2 and $workflow.input.values.cost > 75 and $workflow.input.values.risk == \"new and urgent\" and $context.route.steps[0].mode == \"all\" and ($context.route.steps[0].approvers | length) == 2 }";
    const POINTER: &str = "/do/1/choose";

    /// A flow that previews a request, sends it when the guard holds and stops for a person when it does not.
    fn flow(when: &str) -> Value {
        json!({ "do": [
            { "route": { "call": PREVIEW, "with": { "templateId": "purchase", "formValues": VALUES } } },
            { "choose": { "switch": [
                { "pair": { "when": when, "then": "send" } },
                { "other": { "then": "review" } },
            ] } },
            { "review": { "set": { "needsReview": true }, "then": "exit" } },
            { "send": {
                "call": SUBMIT,
                "with": {
                    "templateId": "purchase",
                    "formValues": VALUES,
                    "expectedTemplateVersion": 2,
                    "requireHumanReview": true,
                },
                "then": "exit",
            } },
        ] })
    }
    fn route(version: i64, approvers: &[&str]) -> Value {
        let approvers: Vec<_> = approvers.iter().map(|id| json!({ "userId": id })).collect();
        json!({
            "templateId": "purchase",
            "templateVersion": version,
            "steps": [{ "mode": "all", "approvers": approvers }],
        })
    }
    /// Whether the switch is drawn as paths once something in the flow is another one.
    fn stands_with(change: impl FnOnce(&mut Value)) -> bool {
        let mut flow = flow(WHEN);
        change(&mut flow);
        ends(&read(&flow), POINTER).is_some()
    }

    #[test]
    fn a_switch_with_an_end_for_each_case_has_its_paths() {
        let nodes = read(&flow(WHEN));
        let paths = ends(&nodes, POINTER).unwrap();
        let to: Vec<_> = paths.iter().map(|path| &*path.target.pointer).collect();
        assert_eq!(to, ["/do/3/send", "/do/2/review"]);
        assert_eq!((paths[0].name, paths[1].name), ("pair", "other"));
        assert_eq!((paths[0].when, paths[1].when), (Some(WHEN), None));
        assert_eq!((paths[0].review, paths[1].review), (false, true));
        assert!(paths[1].approval.is_none());
        let approval = paths[0].approval.as_ref().unwrap();
        assert_eq!(approval.conditions, ["cost > 75", "risk = new and urgent"]);
        assert_eq!(approval.stages, [Stage::All(Some(2))]);
        let values = Value::Object(approval.values.clone());
        assert_eq!(values, json!({ "cost": 76, "risk": "new and urgent" }));
        assert_eq!(approval.matches(&route(2, &["one", "two"])), Ok(true));
        assert_eq!(approval.matches(&route(3, &["one", "two"])), Ok(false));
        assert_eq!(approval.matches(&route(2, &[])), Ok(false));
        let mut other = route(2, &["one", "two"]);
        other["templateId"] = "travel".into();
        assert_eq!(approval.matches(&other), Ok(false));
        other["templateId"] = "purchase".into();
        other["steps"] = "none".into();
        assert_eq!(approval.matches(&other), Err(Unfit));
    }

    #[test]
    fn a_switch_that_could_be_left_in_the_middle_has_none() {
        assert!(stands_with(|_| {}));
        assert!(!stands_with(
            |flow| flow["do"][3]["send"]["then"] = "continue".into()
        ));
        assert!(!stands_with(
            |flow| flow["do"][3]["send"]["if"] = "${ true }".into()
        ));
        assert!(!stands_with(
            |flow| flow["do"][0]["route"]["then"] = "review".into()
        ));
        assert!(!stands_with(
            |flow| flow["do"][0]["route"] = json!({ "wait": "PT1M" })
        ));
        assert!(!stands_with(
            |flow| flow["do"][1]["choose"]["if"] = Value::Null
        ));
        assert!(!stands_with(
            |flow| flow["do"][1]["choose"]["then"] = "send".into()
        ));
        let rule = |at: usize, rule: Value| {
            move |flow: &mut Value| flow["do"][1]["choose"]["switch"][at] = rule
        };
        assert!(!stands_with(rule(
            1,
            json!({ "other": { "then": "send" } })
        )));
        assert!(!stands_with(rule(1, json!({ "other": { "then": "end" } }))));
        assert!(!stands_with(rule(
            1,
            json!({ "other": { "when": "${ true }", "then": "review" } })
        )));
        assert!(!stands_with(rule(0, json!({ "pair": { "then": "send" } }))));
        assert!(!stands_with(rule(
            0,
            json!({ "pair": { "when": WHEN, "then": "send" }, "more": {} })
        )));
        assert!(!stands_with(|flow| {
            let steps = flow["do"].as_array_mut().unwrap();
            steps.push(json!({ "after": { "set": {}, "then": "exit" } }));
        }));
        assert!(!stands_with(|flow| {
            let last = flow["do"][3]["send"].clone();
            flow["do"][3] = json!({ "route": last });
        }));
        assert!(ends(&read(&flow(WHEN)), "/do/0/route").is_none());
        assert!(ends(&read(&flow(WHEN)), "/do/9/none").is_none());
    }

    #[test]
    fn only_a_guard_of_a_known_form_is_told_in_short() {
        let approval = |guard: &str| {
            let nodes = read(&flow(&format!("${{ {guard} }}")));
            ends(&nodes, POINTER).unwrap().remove(0).approval
        };
        let steps = "$context.route.steps[0].mode == \"any_one\"";
        let said = |guard: &str| {
            let found = approval(&format!("{guard} and {steps}"));
            found.map(|found| (found.conditions.join(", "), Value::Object(found.values)))
        };
        let cost = "$workflow.input.values.cost";
        assert_eq!(
            said(&format!("{cost} >= 0 and {cost} <= 1000")),
            Some((
                "cost \u{2265} 0, cost \u{2264} 1000".into(),
                json!({ "cost": 0 })
            ))
        );
        assert_eq!(
            said(&format!("{cost} > 1000 and {cost} <= 9007199254740991")),
            Some(("cost > 1000".into(), json!({ "cost": 1001 })))
        );
        // A number is no text and a text no number, and half a unit is none that can be counted on.
        for guard in [
            "== 5",
            "> \"5\"",
            "> 0.5",
            "< 5",
            "!= 5",
            "> 9007199254740992",
        ] {
            assert_eq!(said(&format!("{cost} {guard}")), None, "{guard}");
        }
        assert_eq!(said("$context.route.templateVersion == 2"), None);
        assert_eq!(
            said(&format!("{cost} > 5 and $workflow.input.id == 1")),
            None
        );
        assert!(
            approval(&format!("{cost} > 5")).is_none(),
            "nobody approves"
        );
        assert!(approval(&format!("{cost} > 5 or {steps}")).is_none());
        let stages = |guard: &str| {
            let found = approval(&format!("{cost} > 5 and {guard}"));
            found.map(|found| found.stages)
        };
        assert_eq!(
            stages(
                "$context.route.steps[0].mode == \"all\" and $context.route.steps[1].mode == \"any_one\""
            ),
            Some(vec![Stage::All(None), Stage::Any])
        );
        assert_eq!(
            stages(&format!(
                "{steps} and $context.route.steps[2].mode == \"all\""
            )),
            Some(vec![Stage::Any]),
            "a stage out of its order is not told"
        );
    }

    #[test]
    fn an_approval_without_a_person_or_its_own_values_is_not_told() {
        let told = |change: &dyn Fn(&mut Value)| {
            let mut flow = flow(WHEN);
            change(&mut flow);
            ends(&read(&flow), POINTER).unwrap()[0].approval.is_some()
        };
        assert!(told(&|_| {}));
        for (at, name) in [(0, "route"), (3, "send")] {
            assert!(!told(&|flow| {
                flow["do"][at][name]["with"]["formValues"] = json!({ "cost": 80 });
            }));
            assert!(!told(&|flow| {
                flow["do"][at][name]["with"]["templateId"] = "travel".into();
            }));
            assert!(!told(&|flow| {
                flow["do"][at][name]["call"] = "drive.item.get:1@default".into();
            }));
        }
        assert!(!told(&|flow| {
            flow["do"][3]["send"]["with"]["requireHumanReview"] = "yes".into();
        }));
        // The preview is read where nothing else comes before the choice.
        let mut flow = flow(WHEN);
        let steps = flow["do"].as_array_mut().unwrap();
        steps.insert(1, json!({ "more": { "set": {} } }));
        let nodes = read(&flow);
        let paths = ends(&nodes, "/do/2/choose").unwrap();
        assert!(paths[0].approval.is_none());
    }
}
