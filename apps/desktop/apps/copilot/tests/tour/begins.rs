//! What the page of a new agent says it does next, until the person has read it or a day has gone by. The agents of a
//! test workspace are older, so the one here is a sample.

use crate::{looks, support::go};
use ows_shell::testing::{Says, tour_at};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(700);
const HOUR: i64 = 3_600_000;

fn now() -> i64 {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    now.as_millis() as i64
}

/// The workspace has this agent from here on: how long ago it was made, and in what state it is.
fn has(says: &Says, (agent, status): &(Value, Value), id: &str, hours: i64, state: &str) {
    let (mut agent, mut status) = (agent.clone(), status.clone());
    agent["id"] = id.into();
    agent["state"] = "active".into();
    agent["createdAt"] = (now() - hours * HOUR).into();
    status["agent"]["id"] = id.into();
    status["state"] = state.into();
    status["current"] = json!([]);
    status["outputs"] = json!([]);
    status["failures"] = json!([]);
    status["proactive"] = json!({ "on": true, "level": "default" });
    status["nextWake"] = (now() + HOUR).into();
    says.answer("copilot.agent.get", agent);
    says.answer("copilot.agent.status", status);
}

fn begins(name: &str, look: &str, language: Language, size: (f32, f32)) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let says = Says::to(&address, &cookie);
    let known = (
        says.ask("copilot.agent.get"),
        says.ask("copilot.agent.status"),
    );
    has(&says, &known, "agent-new", 0, "idle");
    let entries = vec![ows_copilot::copilot(), ows_copilot::agent()];
    let mut tour = tour_at(&says.address, &cookie, name, look, language, size, entries);
    go(&mut tour, "agent");
    tour.wait("first-check");
    tour.pass(SOON);
    tour.shot("new");
    tour.click("first-check-settings");
    tour.wait_gone("first-check");
    tour.pass(SOON);
    tour.shot("background");
    go(&mut tour, "agent");
    tour.click("got-it");
    tour.wait_gone("first-check");
    tour.pass(SOON);
    tour.shot("read");
    // Once is enough for this agent, and another one is as new as it was.
    let mut shows = |id: &str, hours: i64, state: &str| {
        has(&says, &known, id, hours, state);
        go(&mut tour, "copilot");
        tour.wait_gone("standing idle");
        go(&mut tour, "agent");
        tour.wait(&format!("standing {state}"));
        tour.pass(SOON);
        tour.sees("first-check")
    };
    assert!(!shows("agent-new", 0, "idle"), "it was read");
    assert!(shows("agent-other", 23, "idle"), "it is still new");
    assert!(!shows("agent-other", 25, "idle"), "a day is over");
    assert!(!shows("agent-off", 0, "stopped"), "it does nothing next");
}

fn wide(look: &str, language: Language) {
    begins("agent-new", look, language, (1440., 900.));
}
looks! {
    begins_wide: wide;
}

#[test]
#[ignore = "needs a workspace that runs"]
fn narrow() {
    begins(
        "agent-new-narrow",
        "google:light",
        Language::English,
        (700., 800.),
    );
}
