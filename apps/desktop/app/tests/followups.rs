//! What the person's agent follows up, in the notifications: the card, the list under the bell and the page of them, and
//! the steps it proposes, down to a mail that is taken back. The notifications and the agent do not know each other, so
//! this is walked in the whole client, in a workspace with a mailbox where a script answers for the model
//! (`tests/support/model-stub.mjs`): `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_MODEL=… cargo test -p ows-desktop
//! --test followups -- --ignored`.

#[path = "../src/apps.rs"]
mod apps;

use ows_client::Api;
use ows_shell::testing::tour;
use ows_ui::{Language, Route, Workspace, open, tour::Tour};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};

const FROM: &str = "alice@openworkspace.test";
const TO: &str = "bob@openworkspace.test";
/// What the agent is asked to do, by which its plan is scripted.
const ABOUT: &str = "Draft a progress report, then prepare an email";

fn ask(api: &Api, id: &str, input: Value) -> Value {
    let answer = api.call_value(id, &input);
    answer.unwrap_or_else(|error| panic!("{id}: {error:?}"))
}
fn settle(tour: &mut Tour) {
    tour.pass(Duration::from_millis(500));
}
fn go(tour: &mut Tour, address: &str) {
    let route = Route::parse(&format!("#/{address}"), "").expect("an address");
    tour.update(|window, cx| open(route, window, cx));
}
fn until(tour: &mut Tour, what: &str, done: impl Fn() -> bool) {
    for _ in 0..100 {
        if done() {
            return;
        }
        tour.pass(Duration::from_millis(200));
    }
    panic!("it never became so: {what}");
}
fn messages(api: &Api, folder: &str) -> Vec<Value> {
    let found = json!({ "mailbox": FROM, "folder": folder });
    let found = ask(api, "mail.message.search", found);
    found["messages"].as_array().cloned().unwrap_or_default()
}

/// A project that is behind, for which the agent proposes a report and then a mail with it.
fn behind(api: &Api, title: &str, task: &str) -> Value {
    let project = json!({ "title": title, "summary": ABOUT });
    let project = ask(api, "projects.project.create", project);
    let task = json!({ "list": project["scheduleId"], "title": task });
    let task = ask(api, "todos.item.create", task);
    let one = json!({ "projectId": project["id"] });
    let now = ask(api, "projects.project.get", one);
    let baseline = json!({ "taskId": task["id"], "start": "2026-12-14", "end": "2026-12-18" });
    let plan = json!({ "baselines": [baseline], "dependencies": [], "milestones": [] });
    let update = json!({
        "projectId": project["id"], "expectedVersion": now["version"], "plan": plan,
    });
    ask(api, "projects.project.update", update);
    project
}
/// Puts whatever would come as a card into the list, where it is found as before.
fn nothing_waits(tour: &mut Tour, api: &Api) {
    // The workspace tells ever more quietly of a kind that a person leaves unread, as earlier walks did. One that was
    // muted begins afresh.
    let kind = "notifications.notice";
    ask(
        api,
        "notifications.attention.mutekind",
        json!({ "kind": kind }),
    );
    let prefs = ask(api, "notifications.attention.preferences.get", json!({}));
    let muted = prefs["mutedKinds"].as_array().into_iter().flatten();
    let muted: Vec<_> = muted.filter(|one| *one != kind).collect();
    let muted = json!({ "mutedKinds": muted });
    ask(api, "notifications.attention.preferences.update", muted);
    for _ in 0..100 {
        let next = ask(api, "notifications.attention.nextcard", json!({}));
        let Some(id) = next["item"]["id"].as_str() else {
            tour.wait_gone("card-close");
            return;
        };
        ask(api, "notifications.attention.collapse", json!({ "id": id }));
    }
}
/// The other projects of the workspace have no brief: the answer has to name each that has one.
fn script(model: &str) {
    let plan = json!({ "p0": {
        "first": "report · Draft a progress report", "next": "mail · then prepare an email",
        "last": "none",
    } });
    for name in ["gpt-4.1", "gpt-4.1-mini"] {
        let answers = json!([{ "promptIncludes": ABOUT, "text": plan.to_string() }]);
        ureq::post(format!("{model}/stub/script"))
            .send_json(json!({ "model": name, "responses": answers }))
            .expect("the stand-in takes its script");
    }
}

fn walk(look: &str, language: Language) {
    let Ok(model) = std::env::var("OWS_TOUR_MODEL") else {
        return;
    };
    let Some(mut tour) = tour("followups", look, language, (1280., 860.), apps::all()) else {
        return;
    };
    let tour = &mut tour;
    tour.wait("online");
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let mark = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_millis() % 1_000_000;
    let title = format!("Harbor launch {mark}");
    let project = behind(&api, &title, "Check the inventory");
    script(&model);
    let sent = messages(&api, "sent").len();
    go(tour, "files");
    nothing_waits(tour, &api);
    ask(&api, "copilot.agent.wake", json!({}));

    let mailbox = &format!("mailbox {FROM}");
    // It comes as a card, over whatever is open: what is behind, since when, and the first step.
    tour.wait("notice-review");
    tour.wait("follow-up-state");
    settle(tour);
    tour.shot("card");
    tour.click("notice-review");
    tour.wait("text");
    settle(tour);
    tour.shot("report");
    tour.click("cancel");
    tour.wait_gone("text");
    // Looked at, it waits in the list, where nothing was lost.
    tour.wait_gone("notice-review");
    let line = format!("follow-up {title}");
    tour.click("bell");
    tour.wait(&line);
    settle(tour);
    tour.shot("bell");
    let menu = tour.first("follow-ups-menu").expect("its actions");
    tour.click(&menu);
    settle(tour);
    tour.shot("bell-menu");
    tour.keys("escape");
    tour.click(&line);
    tour.wait("text");
    // The list closed for the dialog.
    assert!(!tour.sees(&line));
    tour.click("confirm");

    // The next step begins with what the first one made.
    tour.wait(mailbox);
    settle(tour);
    tour.shot("mail");
    tour.click("cancel");
    tour.wait_gone(mailbox);
    go(tour, "notifications");
    tour.wait(&line);
    settle(tour);
    tour.shot("list");
    let mail = |tour: &mut Tour| {
        tour.click(&line);
        tour.wait(mailbox);
        tour.click("to");
        tour.write(TO);
        tour.keys("enter");
        tour.wait(&format!("chosen {TO}"));
        settle(tour);
    };
    mail(tour);
    tour.shot("mail-ready");
    // Only now, and on the person's word, does it go; and it can be taken back.
    tour.click("confirm");
    tour.wait("toast");
    settle(tour);
    tour.shot("queued");
    tour.click("toast-action");
    tour.wait(&line);
    settle(tour);
    tour.shot("undone");
    // As a draft it stays with the person, and that was the last step.
    mail(tour);
    tour.click("also");
    tour.wait_gone(mailbox);
    tour.wait_gone(&line);
    settle(tour);
    tour.shot("done");
    // The time the agent proposes for the task is taken the same way, and then nothing is left.
    let time = "follow-up Check the inventory";
    tour.click(time);
    tour.wait("confirm");
    settle(tour);
    tour.shot("time");
    tour.click("confirm");
    tour.wait_gone(time);
    settle(tour);
    tour.shot("scheduled");
    let drafts = |api: &Api| {
        let all = messages(api, "drafts").into_iter();
        let ours = all.filter(|one| one["subject"].as_str().unwrap_or_default().contains(&title));
        ours.collect::<Vec<_>>()
    };
    until(tour, "the draft is kept", || !drafts(&api).is_empty());
    assert_eq!(messages(&api, "sent").len(), sent, "a mail went");

    for draft in drafts(&api) {
        let away = json!({ "mailbox": FROM, "messages": [draft["id"]], "to": "trash" });
        let _ = api.call_value("mail.message.move", &away);
    }
    let made = ask(&api, "drive.file.search", json!({ "query": title }));
    for file in made["files"].as_array().into_iter().flatten() {
        let _ = api.call_value("drive.file.trash", &json!({ "id": file["id"] }));
    }
    let one = json!({ "projectId": project["id"] });
    let now = ask(&api, "projects.project.get", one);
    let gone = json!({
        "projectId": project["id"], "expectedVersion": now["version"], "state": "cancelled",
    });
    ask(&api, "projects.project.update", gone);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_english() {
    walk("clear:light", Language::English);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_chinese() {
    walk("slack.emerald:dark", Language::Chinese);
}
