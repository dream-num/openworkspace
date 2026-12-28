//! What happens elsewhere while somebody decides: what they look at stays, and is read again once they are done.
//! `OWS_TOUR_OTHER` is the session of whoever sends the request. The walk takes it back.

use crate::common::*;
use ows_client::{Address, Api, Client};
use ows_ui::{Route, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

fn other() -> Option<Api> {
    let (address, _) = Tour::at()?;
    let cookie = std::env::var("OWS_TOUR_OTHER").ok()?;
    let cookie = std::fs::read_to_string(&cookie).unwrap_or(cookie);
    let address = Address::parse(&address).expect("OWS_TOUR is an address");
    let client = Client::default();
    Some(Api::with_cookie(
        &client,
        address.unencrypted(),
        cookie.trim(),
        "en-US",
    ))
}
fn ask(who: &Api, capability: &str, input: Value) -> Value {
    who.call_value(capability, &input)
        .unwrap_or_else(|error| panic!("{capability}: {error:?}"))
}
/// A request that waits for the person of the walk.
fn asked(other: &Api, title: &str) -> Value {
    let templates = ask(other, "approvals.template.list", json!({}));
    let mut templates = templates["templates"].as_array().into_iter().flatten();
    let template = templates.find(|one| one["slug"] == "expense-claim");
    let template = template.expect("the template every workspace begins with");
    let lunch = json!({ "description": "Lunch", "category": "Meals", "amount": 48 });
    let values = json!({ "title": title, "currency": "USD", "items": [lunch] });
    let form = json!({ "templateId": template["id"], "title": title, "formValues": values });
    ask(other, "approvals.request.create", form)["id"].clone()
}

#[test]
#[ignore = "needs a workspace that runs"]
fn keeps_what_is_looked_at_until_it_is_decided() {
    let Some(other) = other() else { return };
    for (look, language) in LOOKS {
        let title = of_now("Meanwhile");
        let request = asked(&other, &title);
        let Some(mut tour) = begin("approvals-meanwhile", look, language) else {
            return;
        };
        let there = Route::of(["approvals", request.as_str().unwrap()]);
        go(&mut tour, there);
        tour.wait(&format!("open {title}"));
        settle(&mut tour);
        tour.shot("asked");
        // It is taken back while the dialog is open, and says so once the dialog is closed.
        tour.click("approve");
        opens(&mut tour, "decision-note");
        let withdraw = json!({ "id": request, "reason": "It is no longer needed" });
        ask(&other, "approvals.request.withdraw", withdraw);
        tour.pass(Duration::from_secs(2));
        assert!(
            tour.sees("decision-note"),
            "the question stays as it was asked"
        );
        assert!(
            tour.sees("approve"),
            "what it is asked about stays behind it"
        );
        tour.shot("asking");
        tour.keys("escape");
        tour.wait_gone("decision-note");
        tour.wait_gone("approve");
        settle(&mut tour);
        tour.shot("caught-up");
    }
}
