//! A flow whose last choice leads each of its cases to a last step of its own: numbered paths on the chart, what each
//! asks for in the panel, who would decide now, the path a run took, and what the workspace hears of a result that
//! somebody looked at.

use crate::{Server, begin, entries, go, left_out, own_name, place};
use ows_client::Store;
use ows_shell::testing::{Says, tour_again};
use ows_ui::Language;
use serde_json::{Value, json};
use std::time::Duration;

const LEARNS: &str = "models.learning.capture.record";

/// Who decides about a purchase, by what it costs, with a copy to a third.
fn template(server: &Server, people: &[String]) -> String {
    let step = |id: &str, mode: &str, who: &[String]| {
        json!({ "id": id, "kind": "step", "label": id, "mode": mode,
            "target": { "kind": "users", "userIds": who } })
    };
    let small = json!({ "id": "small", "label": "Small", "steps": [step("Lead", "any_one", &people[..1])],
        "when": { "kind": "leaf", "field": "cost", "op": "lte", "value": 1000 } });
    let made = server.call(
        "approvals.template.create",
        json!({ "name": own_name("purchase"), "category": "finance", "publish": true,
            "formSchema": { "fields": [
                { "id": "cost", "label": "Cost", "type": "number", "required": true },
                { "id": "risk", "label": "Supplier", "type": "short_text", "required": false },
            ] },
            "chainSpec": { "copyToUserIds": [people[2]], "nodes": [
                { "kind": "branch", "id": "size", "branches": [small], "defaultSteps": [
                    step("Finance", "all", &people[..2]), step("Head", "any_one", &people[2..3]),
                ] },
            ] } }),
    );
    made["id"].as_str().expect("an id").to_owned()
}

/// The flow over it. The third path asks for one reviewer where the template has two steps, and the fourth reads what
/// no preview has.
fn routed(server: &Server, template: &str) -> String {
    let guard = |parts: &[&str]| {
        let mut all = vec![
            "$context.route.templateVersion == 1",
            "($context.route.blockingErrors | length) == 0",
        ];
        all.extend(parts);
        format!("${{ {} }}", all.join(" and "))
    };
    let one = [
        "$context.route.steps[0].mode == \"any_one\"",
        "$context.route.steps[0].target.kind == \"users\"",
        "$context.route.steps[0].autoPassCandidate != true",
        "($context.route.steps[0].approvers | length) > 0",
        "($context.route.steps | length) == 1",
    ];
    let cost = "$workflow.input.values.cost";
    let (low, high) = (format!("{cost} <= 1000"), format!("{cost} > 1000"));
    let (above, under) = (format!("{cost} >= 0"), format!("{cost} <= 20000"));
    let over = format!("{cost} > 20000");
    let risk = |is: &str| format!("$workflow.input.values.risk == \"{is}\"");
    let (new, known) = (risk("new supplier"), risk("known supplier"));
    let guards = [
        guard(&[&[above.as_str(), &low], &one[..]].concat()),
        guard(&[
            &high,
            &under,
            &new,
            "($context.route.steps | length) == 2",
            "$context.route.steps[0].mode == \"all\"",
            "($context.route.steps[0].approvers | length) == 2",
            "$context.route.steps[1].mode == \"any_one\"",
        ]),
        guard(&[&[high.as_str(), &known], &one[..]].concat()),
        guard(&[
            &over,
            "$context.route.steps[0].mode == \"all\"",
            "$context.route.templateName.owner == \"x\"",
        ]),
    ];
    let asked = json!({ "templateId": template, "formValues": "${ $workflow.input.values }" });
    let mut sent = asked.clone();
    sent["expectedTemplateVersion"] = 1.into();
    sent["requireHumanReview"] = true.into();
    let (mut cases, mut last) = (vec![], vec![]);
    for (at, when) in guards.iter().enumerate() {
        let (case, step) = (format!("route_{at}"), format!("submit_{at}"));
        cases.push(json!({ case: { "when": when, "then": step } }));
        last.push(
            json!({ step: { "call": "approvals.request.create:1@default", "with": sent, "then": "exit" } }),
        );
    }
    cases.push(json!({ "changed": { "then": "review" } }));
    let mut steps = vec![
        json!({ "route": { "call": "approvals.request.preview:1@default", "with": asked,
            "export": { "as": "${ $context + { route: . } }" } } }),
        json!({ "choose": { "switch": cases } }),
        json!({ "review": { "set": { "needsReview": true }, "then": "exit" } }),
    ];
    steps.extend(last);
    let values = json!({ "type": "object", "required": ["cost"], "properties": {
        "risk": { "type": "string" }, "cost": { "type": "integer", "minimum": 0 } } });
    let input = json!({ "schema": { "format": "json", "document": {
        "type": "object", "required": ["values"], "properties": { "values": values } } } });
    server.flow(
        &own_name("routes"),
        json!({ "input": input }),
        Value::Array(steps),
    )
}

/// A flow that needs nobody: it goes the first path for what costs much, and sets one value either way.
fn small(server: &Server) -> String {
    let input = json!({ "schema": { "format": "json", "document": {
        "type": "object", "properties": { "total": { "type": "integer" } } } } });
    let steps = json!([
        { "choose": { "switch": [
            { "large": { "when": "${ $workflow.input.total != 1 }", "then": "submit" } },
            { "changed": { "then": "review" } },
        ] } },
        { "review": { "set": { "needsReview": true }, "then": "exit" } },
        { "submit": { "set": { "needsReview": false }, "then": "exit" } },
    ]);
    server.flow(&own_name("ends"), json!({ "input": input }), steps)
}

fn paths(look: &str, language: Language) {
    let Some(mut tour) = begin("flows-paths", look, language) else {
        return;
    };
    let server = Server::new();
    let session = server.0.get::<Value>("/workspace-api/session");
    let me = session.expect("somebody tours it")["principal"]["user"]["id"].clone();
    let members = server.call("organization.member.list", json!({}));
    let ids = members.as_array().into_iter().flatten();
    let ids = ids.filter_map(|one| one["userId"].as_str());
    let people: Vec<_> = ids.filter(|id| me != *id).map(str::to_owned).collect();
    if people.len() < 3 {
        return left_out(
            "flows-paths",
            look,
            "three other members are needed to decide",
        );
    }
    let template = template(&server, &people);
    let flow = routed(&server, &template);
    go(&mut tour, ["flows", "f", &flow]);
    tour.wait("end route_0");
    tour.scroll("chart", 300.);
    let second = tour.wait("end route_1");
    let first = tour.wait("end route_0");
    assert!(
        first.bottom() < second.top(),
        "a slim chart has one column of paths"
    );
    tour.click("step choose");
    tour.wait("end-form route_0");
    tour.resize(1900., 1100.);
    tour.pass(Duration::from_millis(400));
    let first = tour.wait("end route_0");
    let second = tour.wait("end route_1");
    assert!(first.top() == second.top() && first.right() < second.left());
    let (third, last) = (tour.wait("end route_2"), tour.wait("end changed"));
    assert!(
        last.left() == third.left() && last.right() == second.right(),
        "the odd one lies under both columns"
    );
    tour.shot("chart");
    // Who would decide now is asked for one path at a time, and nothing is sent.
    for (case, state) in [
        ("route_0", "now"),
        ("route_1", "now"),
        ("route_2", "changed"),
        ("route_3", "failed"),
    ] {
        let button = format!("preview {case}");
        tour.bring(&button);
        tour.click(&button);
        tour.wait(&format!("looked {case} {state}"));
    }
    assert!(
        !tour.sees("preview changed"),
        "what stops for a person has nothing to preview"
    );
    tour.shot("previewed");
    tour.bring("guard route_0");
    tour.click("guard route_0");
    tour.pass(Duration::from_millis(300));
    tour.shot("condition");
    let asked = server.call("approvals.request.list", json!({}));
    assert!(
        !asked.to_string().contains(&template),
        "a preview sends nothing"
    );
    server.remove(&flow);
    server.call("approvals.template.archive", json!({ "id": template }));
}

fn taken(look: &str, language: Language) {
    let Some(mut tour) = begin("flows-taken", look, language) else {
        return;
    };
    let server = Server::new();
    let flow = small(&server);
    let run = server.run(&flow);
    server.ended(&run);
    tour.resize(1900., 1000.);
    go(&mut tour, ["flows", "r", &run]);
    tour.wait("end large");
    tour.click("step submit");
    tour.wait("step-output");
    tour.pass(Duration::from_millis(400));
    tour.shot("taken");
    server.remove(&flow);
}

/// The workspace hears once of a result that stayed in sight, and not of one that was passed by.
fn opened(look: &str, language: Language) {
    let Some((address, cookie)) = place("flows-opened", look) else {
        return;
    };
    let server = Server::new();
    let flow = small(&server);
    let run = server.run(&flow);
    server.ended(&run);
    let says = Says::to(&address, &cookie);
    let ready = json!([{ "id": LEARNS, "availability": { "state": "ready" } }]);
    says.say("/workspace-api/capabilities", Some(ready));
    says.answer(LEARNS, json!({}));
    let kept = (says.address.as_str(), cookie.as_str(), Store::in_memory());
    let mut tour = tour_again(
        kept,
        "flows-opened",
        look,
        language,
        (1360., 860.),
        entries(),
    );
    tour.resize(1900., 1000.);
    go(&mut tour, ["flows", "r", &run]);
    tour.wait("end large");
    tour.click("step submit");
    tour.wait("step-output");
    tour.pass(Duration::from_millis(700));
    tour.click("step review");
    tour.wait_gone("step-output");
    tour.pass(Duration::from_millis(2000));
    assert!(says.heard(LEARNS).is_empty(), "it was only passed by");
    tour.click("step submit");
    tour.wait("step-output");
    tour.pass(Duration::from_millis(1800));
    tour.until("the workspace hears of it", |_| {
        (!says.heard(LEARNS).is_empty()).then_some(())
    });
    tour.pass(Duration::from_millis(2500));
    let heard = says.heard(LEARNS);
    assert_eq!(heard.len(), 1, "it is told once");
    assert_eq!(heard[0]["sourceResourceId"], run.as_str());
    assert_eq!(heard[0]["objectTypes"], json!(["report_opened"]));
    assert_eq!(heard[0]["audience"], "private");
    server.remove(&flow);
}

walks!(paths, taken, opened);
