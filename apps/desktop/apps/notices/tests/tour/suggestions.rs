//! What the assistant suggests: each kind in the list and under the bell, how it stands now, and what is decided of
//! it. A workspace learns for weeks before it suggests anything, so the answers are samples, `suggestions.json`.

use super::*;
use ows_shell::testing::{Says, tour_at};
use std::cell::Cell;

const SAMPLES: &str = include_str!("suggestions.json");
/// Each by its name in the samples, and the kind it is of.
const KINDS: [(&str, &str); 6] = [
    ("weekly", "flow"),
    ("route", "flow"),
    ("method", "skill"),
    ("preference", "memory"),
    ("sources", "assets"),
    ("terms", "knowledge"),
];
const DECIDE: &str = "models.learning.proposals.decide";

fn samples() -> Value {
    serde_json::from_str(SAMPLES).expect("the samples are JSON")
}
fn suggested(samples: &Value, language: Language, at: usize) -> Value {
    let (id, kind) = KINDS[at];
    let nth = usize::from(language == Language::Chinese);
    let is_flow = kind == "flow";
    let (app, about, told, level) = match is_flow {
        true => (
            "models",
            "models.learning".to_owned(),
            "models.learning.proposal",
            "P2",
        ),
        false => (
            "copilot",
            format!("copilot.learning.{kind}"),
            "copilot.learning",
            "P3",
        ),
    };
    let names: &[&str] = match id {
        "weekly" => &["accept", "enable", "decline"],
        "route" => &["accept", "decline"],
        _ => &[],
    };
    let action = |name: &&str| {
        let is_first = *name == "accept";
        json!({
            "id": name, "label": samples["actions"][name][nth], "primary": is_first,
            "style": if is_first { "primary" } else { "outlined" }, "capability": DECIDE,
        })
    };
    let when = Timestamp::now().as_millisecond() - 420_000 * at as i64;
    json!({
        "id": id, "app": app, "kind": told, "title": samples["titles"][id][nth],
        "workspaceId": "default", "userId": "local-user", "state": "new", "at": when, "updatedAt": when,
        "category": if is_flow { "proposal" } else { "message" }, "resource": { "type": about, "id": id },
        "level": level, "baseLevel": level, "decision": is_flow, "evidence": [], "secondLevelLinks": [],
        "escalatedCount": 0, "popupSuppressed": true, "canUndo": false, "requiresDetailReview": false,
        "link": format!("/#/notifications?source={app}"), "actions": names.iter().map(action).collect::<Vec<_>>(),
    })
}

/// The client beside a workspace that suggests something of every kind.
fn suggests(name: &str, (look, language): How, size: (f32, f32)) -> Option<(Says, Tour)> {
    let (address, cookie) = Tour::at()?;
    let says = Says::to(&address, &cookie);
    let all = samples();
    let items: Vec<_> = (0..KINDS.len())
        .map(|at| suggested(&all, language, at))
        .collect();
    says.answer(
        "notifications.attention.list",
        json!({ "items": items, "unread": items.len() }),
    );
    says.answer("notifications.attention.nextcard", json!({ "unread": 6 }));
    says.answer("notifications.attention.open", json!({}));
    says.answer("notifications.notification.read", json!({}));
    for (capability, answer) in [
        ("models.learning.mine", "mine"),
        ("copilot.assets.list", "catalog"),
        ("knowledge.ontology.suggestions", "topics"),
        ("copilot.agent.conversation.get", "conversation"),
        ("approvals.template.get", "template"),
    ] {
        says.answer(capability, all[answer].clone());
    }
    let mine = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.with_borrow_mut(|held| *held = Some(mine));
    let entries = vec![ows_notices::entry(), ows_agents::learning()];
    let mut tour = tour_at(&says.address, &cookie, name, look, language, size, entries);
    tour.wait("bell");
    go(&mut tour, "#/notifications");
    tour.wait("notice weekly");
    Some((says, tour))
}
/// Presses one of them in the list, and waits until it says how it stands now.
fn look_at(tour: &mut Tour, says: &Says, how: How, at: usize) {
    let (id, kind) = KINDS[at];
    let item = suggested(&samples(), how.1, at);
    says.answer(
        "notifications.attention.get",
        json!({ "item": item, "history": [] }),
    );
    tour.click(&format!("notice {id}"));
    tour.wait("suggested");
    tour.wait(&format!("suggestion {kind}"));
    tour.pass(Duration::from_millis(400));
}
fn close(tour: &mut Tour) {
    tour.keys("escape");
    tour.wait_gone("suggested");
}

/// Every kind as it opens, and what unfolds in it.
fn each(name: &str, how: How, size: (f32, f32)) {
    let Some((says, mut tour)) = suggests(name, how, size) else {
        return;
    };
    let tour = &mut tour;
    tour.shot("list");
    look_at(tour, &says, how, 0);
    // The least of the choices stands apart at the left, the first of them at the right.
    let [decline, enable, accept] =
        ["decline", "enable", "accept"].map(|name| tour.wait(&format!("action {name}")));
    assert!(decline.right() < enable.left() && enable.right() < accept.left());
    tour.shot("weekly");
    close(tour);

    look_at(tour, &says, how, 1);
    tour.wait("action accept");
    tour.shot("route");
    close(tour);

    look_at(tour, &says, how, 2);
    assert!(!tour.sees("accept-method"));
    tour.click("learned method");
    tour.wait("accept-method");
    tour.click("details method");
    tour.pass(Duration::from_millis(300));
    tour.shot("method");
    close(tour);

    look_at(tour, &says, how, 3);
    tour.wait("remember");
    tour.shot("preference");
    close(tour);

    look_at(tour, &says, how, 4);
    tour.shot("sources");
    for (line, button) in [
        ("learned skill:sk-post", "confirm-source 0"),
        ("learned skill:sk-summary", "open-skills"),
        ("learned skill:sk-reorder", "to-organization m-1"),
        ("learned skill:sk-old", "retire-asset"),
        ("learned flow:fl-inbox", "dismiss-asset"),
        ("learned flow:fl-travel", "open-flow"),
        ("learned memory:me-1", "restore-asset"),
    ] {
        tour.bring(line);
        tour.click(line);
        tour.wait(button);
        tour.pass(Duration::from_millis(200));
        tour.shot(&line[8..].replace(':', "-"));
    }
    close(tour);

    look_at(tour, &says, how, 5);
    tour.click("learned topics");
    tour.wait("review-knowledge");
    tour.pass(Duration::from_millis(200));
    tour.shot("terms");
    close(tour);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn each_light_in_chinese() {
    each("notices-suggestions", LIGHT, (1440., 900.));
}
#[test]
#[ignore = "needs a workspace that runs"]
fn each_dark_in_english() {
    each("notices-suggestions", DARK, (1440., 900.));
}
#[test]
#[ignore = "needs a workspace that runs"]
fn each_in_a_narrow_window() {
    each(
        "notices-suggestions-narrow",
        ("google:light", Language::English),
        (700., 800.),
    );
}

/// What is decided goes to the workspace as the page sends it.
#[test]
#[ignore = "needs a workspace that runs"]
fn what_is_decided_of_them() {
    let how = ("clear:light", Language::English);
    let Some((says, mut tour)) = suggests("notices-suggestions-decided", how, (1440., 900.)) else {
        return;
    };
    let tour = &mut tour;
    let sent = Cell::new(0);
    let hears = |tour: &mut Tour, capability: &str, expected: Value| {
        settle(tour, capability, || {
            says.heard(capability).last() == Some(&expected)
        });
        sent.set(sent.get() + 1);
    };

    // The draft of a flow is an action of the notification itself, and closes the card.
    let mut done = suggested(&samples(), how.1, 0);
    done["state"] = json!("decided");
    says.answer("notifications.attention.act", json!({ "item": done }));
    look_at(tour, &says, how, 0);
    tour.click("action accept");
    let acted = json!({ "id": "weekly", "actionId": "accept", "via": "panel" });
    hears(tour, "notifications.attention.act", acted);
    tour.wait_gone("suggested");

    // A skill is made in the card, which says what became of it.
    says.answer(
        DECIDE,
        json!({ "proposal": { "title": "Check the balance" }, "createdSkillId": "sk-new",
            "draftedSkill": { "name": "Check the balance" } }),
    );
    look_at(tour, &says, how, 2);
    tour.click("learned method");
    tour.click("accept-method");
    hears(
        tour,
        DECIDE,
        json!({ "id": "method", "decision": "accept" }),
    );
    tour.wait("skill-made");
    tour.pass(Duration::from_millis(300));
    tour.shot("made");
    close(tour);

    says.answer("copilot.memory.save", json!({ "id": "me-2" }));
    look_at(tour, &says, how, 3);
    tour.click("remember");
    let words = json!({ "text": "I prefer tables for dispatch reports." });
    hears(tour, "copilot.memory.save", words);
    tour.wait("suggestion-said");
    tour.shot("remembered");
    close(tour);

    says.answer("copilot.assets.review", json!({ "reviewed": true }));
    look_at(tour, &says, how, 4);
    tour.click("learned skill:sk-post");
    tour.click("confirm-source 0");
    let target = |kind: &str, id: &str| json!({ "kind": kind, "id": id });
    let input = json!({
        "target": target("skill", "sk-post"), "source": target("knowledge", "f-limits"),
        "version": "v1", "reviewOnly": true,
    });
    hears(tour, "copilot.assets.review", input);
    tour.wait_gone("confirm-source 0");
    tour.click("learned skill:sk-old");
    tour.click("retire-asset");
    let input = json!({
        "target": target("skill", "sk-old"), "version": "v1", "reviewOnly": true, "action": "retire",
    });
    hears(tour, "copilot.assets.review", input);
    close(tour);
    assert_eq!(sent.get(), 5);
}

/// Under the bell it opens over whatever is there. One that is decided for somebody else has all its details, and one
/// that has nothing left says so without a choice.
#[test]
#[ignore = "needs a workspace that runs"]
fn from_the_bell_and_for_others() {
    let how = ("clear:light", Language::English);
    let Some((says, mut tour)) = suggests("notices-suggestions-bell", how, (1440., 900.)) else {
        return;
    };
    let tour = &mut tour;
    go(tour, "#/requests");
    tour.wait_gone("notice weekly");
    tour.click("bell");
    look_at(tour, &says, how, 3);
    tour.wait("remember");
    tour.shot("over");
    close(tour);

    let mut mine = samples()["mine"].clone();
    mine["pendingProposals"] = json!([]);
    says.answer("models.learning.mine", mine);
    tour.click("bell");
    look_at(tour, &says, how, 0);
    tour.wait("outdated");
    assert!(!tour.sees("action accept"));
    tour.shot("outdated");
    close(tour);

    says.answer("models.learning.mine", samples()["mine"].clone());
    let mut item = suggested(&samples(), how.1, 0);
    item["onBehalfOfUserId"] = json!("grace");
    item["onBehalfOfUserName"] = json!("Grace Hopper");
    let list = json!({ "items": [item], "unread": 1 });
    says.answer("notifications.attention.list", list);
    says.answer(
        "notifications.attention.get",
        json!({ "item": item, "history": [] }),
    );
    go(tour, "#/notifications?status=unread");
    tour.wait("notice weekly");
    tour.pass(Duration::from_millis(600));
    tour.click("notice weekly");
    tour.wait("details");
    tour.wait("suggestion flow");
    tour.pass(Duration::from_millis(300));
    tour.shot("for-somebody-else");
    assert!(!tour.sees("suggested"));
}
