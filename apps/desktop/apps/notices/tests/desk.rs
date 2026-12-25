//! The widgets of this app on the Workbench's desk, drawn in every size and worked with as a person: `OWS_TOUR=…
//! OWS_TOUR_COOKIE=… cargo test -p ows-notices --test desk -- --ignored`. `OWS_SAMPLE=1` draws them with the made-up
//! content of the dialogs. What is decided here was made for the walk.

use jiff::Timestamp;
use ows_client::Api;
use ows_shell::testing::desk;
use ows_ui::{Language, Workspace, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const DECISIONS: &str = "notifications.decisions";
const STATISTICS: &str = "notifications.statistics";
const HOUR: i64 = 3_600_000;

type How = (&'static str, &'static str, Language);
const LIGHT: How = ("light", "clear:light", Language::English);
const DARK: How = ("dark", "clear:dark", Language::Chinese);

fn api(tour: &mut Tour) -> Api {
    tour.update(|_, cx| Workspace::of(cx).api.clone())
}
fn ask(api: &Api, capability: &str, input: Value) -> Value {
    let answer = api.call_value(capability, &input);
    answer.unwrap_or_else(|error| panic!("{capability}: {error}"))
}
/// The workspace learns from what a person puts off and dismisses, and lowers its kind. This lets it begin anew, for the
/// widget asks for the first hundred only.
fn hear(api: &Api, kind: &str) {
    let wanted = ask(api, "notifications.attention.preferences.get", json!({}));
    let lowered = wanted["kindAdjustments"][kind]["levelDelta"].as_i64();
    if lowered.is_none_or(|by| by >= 0) {
        return;
    }
    let muted = wanted["mutedKinds"].as_array().into_iter().flatten();
    let muted: Vec<_> = muted.filter(|one| *one != kind).collect();
    ask(
        api,
        "notifications.attention.mutekind",
        json!({ "kind": kind }),
    );
    let back = json!({ "mutedKinds": muted });
    ask(api, "notifications.attention.preferences.update", back);
}
/// What a walk made. It goes with the walk, also when that fails.
struct Made {
    api: Api,
    notices: Vec<String>,
    rest: Vec<(&'static str, Value)>,
}
impl Made {
    fn new(tour: &mut Tour) -> Self {
        Self {
            api: api(tour),
            notices: vec![],
            rest: vec![],
        }
    }
    /// Something to decide, `hours` before it is too late, for the days say what comes first, with whatever else `more` says of it.
    fn decision(&mut self, title: &str, hours: i64, more: Value) -> String {
        let now = Timestamp::now().as_millisecond();
        let mut input = json!({
            "kind": "admin.incident.open", "title": format!("{title} {now}"), "level": "P1", "decision": true,
            "deadlineAt": now + hours * HOUR,
            "actions": [
                { "id": "yes", "label": "Approve", "capability": "notifications.attention.act", "fingerprint": "a", "primary": true },
                { "id": "no", "label": "Decline", "capability": "notifications.attention.act", "fingerprint": "b", "requiresNote": true },
            ],
        });
        for (name, value) in more.as_object().into_iter().flatten() {
            input[name] = value.clone();
        }
        hear(&self.api, input["kind"].as_str().unwrap_or_default());
        let answer = ask(&self.api, "notifications.attention.create", input);
        let id = answer["ids"][0].as_str().expect("an item").to_owned();
        self.notices.push(id.clone());
        id
    }
    fn item(&self, id: &str) -> Value {
        ask(
            &self.api,
            "notifications.attention.get",
            json!({ "id": id }),
        )["item"]
            .clone()
    }
    fn state(&self, id: &str) -> String {
        self.item(id)["state"].as_str().unwrap_or_default().into()
    }
}
impl Drop for Made {
    fn drop(&mut self) {
        for (capability, input) in self.rest.drain(..).rev() {
            let _ = self.api.call_value(capability, &input);
        }
        let input = json!({ "ids": self.notices });
        let _ = (self.api).call_value("notifications.notification.remove", &input);
    }
}

fn open(name: &str, (_, look, language): How, width: f32, shown: &[(&str, Size)]) -> Option<Tour> {
    desk(
        name,
        look,
        language,
        width,
        vec![ows_notices::entry()],
        shown,
    )
}
/// Waits for what is read, and for the pictures of people.
fn rest(tour: &mut Tour) {
    tour.pass(Duration::from_millis(1500));
}
/// A card that comes up by itself would lie over the widgets.
fn put_away(tour: &mut Tour) {
    for _ in 0..6 {
        if tour.first("card P").is_some() {
            tour.keys("escape");
        }
        tour.pass(Duration::from_millis(250));
    }
}

fn sizes(how: How) {
    let all = [
        (DECISIONS, Size::Icon),
        (STATISTICS, Size::Icon),
        (DECISIONS, Size::Small),
        (STATISTICS, Size::Small),
        (DECISIONS, Size::Medium),
        (STATISTICS, Size::Medium),
        (DECISIONS, Size::Large),
        (STATISTICS, Size::Large),
        (DECISIONS, Size::Xlarge),
    ];
    for (name, width) in [("six", 1160.), ("four", 800.), ("two", 366.)] {
        let name = format!("notices-desk-{name}-{}", how.0);
        let Some(mut tour) = open(&name, how, width, &all) else {
            return;
        };
        rest(&mut tour);
        put_away(&mut tour);
        tour.shot("sizes");
    }
}
#[test]
#[ignore = "needs a workspace that runs"]
fn sizes_light_in_english() {
    sizes(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn sizes_dark_in_chinese() {
    sizes(DARK);
}

/// The one that is shown, which is one of the walk's own.
fn shown(tour: &Tour, made: &Made) -> String {
    let name = tour.first("decision ").expect("a decision");
    let id = name.trim_start_matches("decision ").to_owned();
    assert!(made.notices.contains(&id), "another one is shown: {id}");
    id
}

/// One press decides one, the next takes its place, and what is shown stays under the hand.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_decision_is_made_where_it_stands() {
    let Some(mut tour) = open(
        "notices-desk-decide",
        LIGHT,
        1160.,
        &[(DECISIONS, Size::Medium)],
    ) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made::new(tour);
    let figure = json!({
        "effect": {
            "canUndo": false, "question": "Raise the budget of the launch?",
            "figure": { "value": "$8,600", "label": "Requested" }, "because": "The testing costs more than planned.",
        },
    });
    let first = made.decision("Raise", 2, figure);
    let second = made.decision("Let in", 30, json!({}));
    let third = made.decision(
        "Pay",
        54,
        json!({ "facts": { "kind": "request", "summaryLines": [], "amounts": ["EUR 1.500,00"] } }),
    );
    tour.wait(&format!("decision {first}"));
    put_away(tour);
    tour.shot("first");

    // The hand is on it: something more urgent waits behind it until the hand has gone.
    tour.hover("decide-yes");
    let urgent = made.decision("Urgent", -30, json!({}));
    tour.pass(Duration::from_millis(1500));
    put_away(tour);
    assert_eq!(shown(tour, &made), first);
    tour.hover_at(gpui::point(gpui::px(90.), gpui::px(60.)));
    tour.wait(&format!("decision {urgent}"));
    // Whatever was meant for the one before does not reach it.
    tour.click("decide-yes");
    tour.pass(Duration::from_millis(900));
    assert_eq!(made.state(&urgent), "new");
    tour.shot("urgent");

    // A double click decides one.
    tour.double_click("decide-yes");
    tour.wait_gone(&format!("decision {urgent}"));
    tour.shot("decided");
    tour.pass(Duration::from_millis(1200));
    assert_eq!(made.state(&urgent), "decided");
    let left = [&first, &second, &third].map(|id| made.state(id));
    assert!(left.iter().all(|state| state != "decided"), "{left:?}");

    // The person turns to another, and can press at once.
    let before = shown(tour, &made);
    tour.click("decide-next");
    tour.wait_gone(&format!("decision {before}"));
    let after = shown(tour, &made);
    tour.shot("turned");

    // No without a reason is not taken: it is asked for in place, and Escape takes that back.
    tour.click("decide-no");
    tour.wait("write");
    tour.shot("reason");
    tour.keys("escape");
    tour.wait_gone("write");
    tour.click("decide-no");
    tour.wait("write");
    tour.write("Too many already");
    tour.shot("reason-written");
    tour.keys("enter");
    tour.wait_gone("write");
    tour.wait_gone(&format!("decision {after}"));
    let done = made.item(&after);
    assert_eq!(done["state"], "decided");
    assert_eq!(done["decidedAction"], "no", "{done}");
    tour.shot("declined");
}

/// All about one, a reminder later, and another one first.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_decision_can_wait() {
    let Some(mut tour) = open(
        "notices-desk-later",
        DARK,
        1160.,
        &[(DECISIONS, Size::Large)],
    ) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made::new(tour);
    let read = json!({
        "requiresDetailReview": true, "body": "Everyone outside could write to it.",
        "facts": { "kind": "request", "summaryLines": [], "amounts": ["USD 48,000"] },
    });
    let first = made.decision("Open", 2, read);
    let second = made.decision("Second", 30, json!({}));
    tour.wait(&format!("decision {first}"));
    put_away(tour);
    // What has to be read in full first is not decided from here.
    assert!(!tour.sees("decide-yes"));
    tour.shot("read-first");
    tour.click("decide-read");
    tour.wait_gone("decide-read");
    tour.pass(Duration::from_millis(800));
    tour.shot("details");
    assert!(made.item(&first)["openedAt"].is_number());
    tour.keys("escape");
    tour.wait("decide-yes");

    tour.click(&format!("decide-first {second}"));
    tour.wait(&format!("decision {second}"));
    tour.click("decide-later");
    tour.wait("decide-in-hour");
    tour.pass(Duration::from_millis(300));
    tour.shot("later");
    tour.click("decide-in-hour");
    tour.wait_gone(&format!("decision {second}"));
    let item = made.item(&second);
    assert_eq!(item["state"], "snoozed");
    let until = item["snoozeUntil"].as_f64().expect("a time") as i64;
    let wanted = Timestamp::now().as_millisecond() + HOUR;
    assert!((until - wanted).abs() < 60_000, "{until} is not {wanted}");
    tour.shot("put-off");
}

/// What can be taken back is offered to be.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_decision_is_taken_back() {
    let Some(mut tour) = open(
        "notices-desk-undo",
        LIGHT,
        1160.,
        &[(DECISIONS, Size::Small)],
    ) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made::new(tour);
    let todo =
        json!({ "title": format!("Walk of the desk {}", Timestamp::now().as_millisecond()) });
    let todo = ask(&made.api, "todos.item.create", todo)["id"].clone();
    let todo = json!({ "item": todo });
    made.rest.push(("todos.item.delete", todo.clone()));
    let id = made.decision(
        "Send the minutes",
        -60,
        json!({
            "kind": "todos.task.due", "canUndo": true,
            "actions": [{
                "id": "done", "label": "Mark completed", "capability": "todos.item.complete", "input": todo,
                "fingerprint": "a", "primary": true,
            }],
        }),
    );
    let state = |made: &Made| ask(&made.api, "todos.item.get", todo.clone())["state"].clone();
    tour.wait(&format!("decision {id}"));
    put_away(tour);
    tour.click("decide-yes");
    tour.wait("toast-action");
    tour.shot("done");
    assert_eq!(state(&made), "done");
    tour.click("toast-action");
    tour.until("the to-do is open again", |_| {
        (state(&made) == "open").then_some(())
    });
}

/// The rows of the day lead to one app's part of the list, and from there back to all.
#[test]
#[ignore = "needs a workspace that runs"]
fn the_day_leads_to_the_list() {
    let shown = [(STATISTICS, Size::Large)];
    let Some(mut tour) = open("notices-desk-day", LIGHT, 1160., &shown) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made::new(tour);
    let day = || ask(&made.api, "notifications.attention.summary", json!({}));
    let before = day();
    made.decision("Lift", 3, json!({}));
    let now = ask(&made.api, "notifications.attention.summary", json!({}));
    assert_eq!(
        now["total"].as_i64(),
        before["total"].as_i64().map(|total| total + 1)
    );
    tour.pass(Duration::from_millis(900));
    put_away(tour);
    tour.hover("hour 0");
    tour.pass(Duration::from_millis(900));
    tour.shot("hour");
    let row = tour.first("day-app ").expect("an app");
    tour.click(&row);
    tour.wait("app-filter");
    rest(tour);
    tour.shot("list");
    tour.click("app-filter");
    tour.wait_gone("app-filter");
}

/// Whether a kind only goes to the list.
fn muted(api: &Api, kind: &str) -> bool {
    let wanted = ask(api, "notifications.attention.preferences.get", json!({}));
    let muted = wanted["mutedKinds"].as_array().into_iter().flatten();
    muted.into_iter().any(|one| one == kind)
}

/// What interrupted often and was left alone goes to the list only at a press, and that can be taken back.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_noisy_kind_goes_to_the_list_only() {
    let kind = "notifications.notice";
    let shown = [(STATISTICS, Size::Large)];
    let Some(mut tour) = open("notices-desk-noise", LIGHT, 1160., &shown) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made::new(tour);
    assert!(!muted(&made.api, kind), "the kind interrupts");
    // Three are a habit, unless others of the kind were taken up today.
    for at in 0..12 {
        let day = ask(&made.api, "notifications.attention.summary", json!({}));
        if day["suggestion"]["kind"] == kind {
            break;
        }
        let now = Timestamp::now().as_millisecond();
        let input = json!({ "kind": kind, "title": format!("Noise {at} {now}"), "level": "P2" });
        let answer = ask(&made.api, "notifications.attention.create", input);
        let id = answer["ids"][0].as_str().expect("an item").to_owned();
        made.notices.push(id.clone());
        let input = json!({ "id": id });
        ask(&made.api, "notifications.attention.present", input);
    }
    tour.wait("day-silence");
    put_away(tour);
    rest(tour);
    tour.shot("offered");
    tour.click("day-silence");
    tour.wait("toast-action");
    tour.wait_gone("day-silence");
    assert!(muted(&made.api, kind), "the server has it");
    tour.shot("silent");
    tour.click("toast-action");
    tour.wait("day-silence");
    assert!(!muted(&made.api, kind), "and it is taken back");
}
