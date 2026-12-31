//! The pages about who acts for the person, used as a person does, against a workspace that runs. Without one in the
//! environment every tour is passed over. `Tour` in `ows-ui` says how to run them and where the pictures go.

mod support;

use ows_shell::testing::{Says, tour_at};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;
use support::{App, call, entries, go, stamp, start};

/// Both looks and both languages, once each.
macro_rules! both {
    ($name:ident) => {
        mod $name {
            use super::*;
            #[test]
            #[ignore = "needs a workspace that runs"]
            fn light_in_chinese() {
                super::$name("clear:light", Language::Chinese);
            }
            #[test]
            #[ignore = "needs a workspace that runs"]
            fn dark_in_english() {
                super::$name("slack.emerald:dark", Language::English);
            }
        }
    };
}
both!(permissions);
both!(looks_after);
both!(connects);
both!(learns);

const SOON: Duration = Duration::from_millis(500);

fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..60 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    panic!("{what}");
}

/// An app one connected: what it may do and what it did, undone, narrowed, taken back and disconnected.
fn permissions(look: &str, language: Language) {
    let Some(mut tour) = start("agents", look, language) else {
        return;
    };
    let mark = stamp();
    let (name, folder) = (format!("Helper {mark}"), format!("Quotes {mark}"));
    let app = App::connected(&name);
    assert!(app.makes(&folder), "the app makes a folder");
    let agents = || call("identity.agent.list", json!({}))["agents"].clone();
    let items = || {
        let agents = agents();
        let one = agents.as_array().unwrap().iter();
        let one = one.clone().find(|agent| agent["name"] == name.as_str());
        one.map_or(json!([]), |agent| agent["items"].clone())
    };
    let given = |act: &str| {
        let items = items();
        let mut all = items.as_array().unwrap().iter();
        let one = all.find(|item| item["acts"][0] == act);
        one.expect("a permission")["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (making, looking) = (given("create"), given("reach"));

    go(&mut tour, "agents");
    let agent = format!("agent {name}");
    tour.wait(&agent);
    tour.shot("access");
    tour.bring(&agent);
    tour.shot("app");

    // Narrowed: it asks before each use from now on.
    let narrow = format!("narrow {looking}");
    tour.bring(&narrow);
    tour.click(&narrow);
    tour.wait("confirm");
    tour.click("ask");
    tour.shot("narrow");
    tour.click("confirm");
    tour.wait_gone("confirm");
    until("the permission is narrower", || {
        let items = items();
        let mut all = items.as_array().unwrap().iter();
        all.any(|item| item["confirm"] == true)
    });
    tour.pass(SOON);

    // What it did, with its steps, and undone.
    let activity = format!("activity {name}");
    tour.bring(&activity);
    tour.click(&activity);
    let ours = |name: &String| name.starts_with("task ") && name.contains(&folder);
    let task = (0..30).find_map(|_| {
        tour.pass(SOON);
        tour.names().into_iter().find(ours)
    });
    let task = task.expect("what the app did");
    tour.shot("activity");
    tour.click(&task);
    tour.wait("undo");
    tour.shot("task");
    tour.click("undo");
    tour.wait_gone("undo");
    tour.pass(SOON);
    tour.shot("undone");
    until("the folder is in the trash", || {
        let files = call("drive.file.search", json!({ "query": folder }));
        files["files"].as_array().is_none_or(Vec::is_empty)
    });

    // Taken back, after which the app may not, and then disconnected.
    go(&mut tour, "agents");
    let take = format!("take back {making}");
    tour.bring(&take);
    tour.click(&take);
    tour.wait_gone(&take);
    assert!(!app.makes(&folder), "the permission was taken back");
    let disconnect = format!("disconnect {name}");
    tour.bring(&disconnect);
    tour.click(&disconnect);
    tour.wait("confirm");
    tour.shot("disconnect");
    tour.click("confirm");
    tour.wait_gone(&agent);
    tour.pass(SOON);

    // One's own agent pauses and goes on.
    let own = |state: &str| {
        let agents = agents();
        let mut all = agents.as_array().unwrap().iter();
        all.any(|agent| agent["kind"] == "inside" && agent["state"] == state)
    };
    tour.bring("pause");
    tour.click("pause");
    tour.wait("confirm");
    tour.shot("pause");
    tour.click("confirm");
    until("the agent is paused", || own("paused"));
    tour.wait_gone("confirm");
    tour.pass(SOON);
    tour.shot("paused");
    tour.click("pause");
    until("the agent goes on", || own("active"));

    // A rule nobody locked leads to where the person changes it. Without the app of the agent beside this one, the
    // browser opens the place.
    let rule = "rule agentMemory";
    tour.bring(rule);
    tour.pass(SOON);
    tour.shot("rules");
    tour.opened();
    tour.click(rule);
    let address = tour.opened().pop().expect("the settings of the agent open");
    assert!(address.ends_with("#/agent/permissions"), "{address}");
}

/// An agent of the organization one looks after.
fn looks_after(look: &str, language: Language) {
    let Some(mut tour) = start("agents-shared", look, language) else {
        return;
    };
    let name = format!("Front desk {}", stamp());
    let one = || {
        let all = call("identity.sharedagent.list", json!({}));
        let all = all["accounts"].as_array().unwrap().clone();
        let one = all.into_iter().find(|one| one["name"] == name.as_str());
        one.unwrap_or_default()
    };
    go(&mut tour, "agents/shared");
    tour.click("new-shared");
    tour.wait("confirm");
    tour.click("responsible");
    tour.write("Ada");
    tour.click("found Ada Lovelace");
    tour.click("name");
    tour.write(&name);
    tour.click("purpose");
    tour.write("Answers what visitors ask at the front desk");
    tour.shot("new");
    tour.click("confirm");
    tour.wait("turn-shared");
    tour.pass(SOON);
    tour.shot("one");

    let face = one()["agentProfile"]["face"].clone();
    tour.click("edit-shared");
    tour.wait("confirm");
    tour.shot("edit");
    tour.click("face");
    tour.shot("another-face");
    tour.click("confirm");
    tour.wait_gone("confirm");
    until("another face", || one()["agentProfile"]["face"] != face);
    tour.pass(SOON);

    tour.click("add-maintainer");
    tour.wait("confirm");
    tour.click("who");
    tour.write("Grace");
    tour.click("found Grace Hopper");
    tour.click("confirm");
    tour.wait("remove Grace Hopper");
    tour.pass(SOON);
    tour.shot("people");
    let away = "add-maintainer";
    tour.knows("who Grace Hopper", "Grace Hopper", away);
    tour.click("remove Grace Hopper");
    tour.wait("confirm");
    tour.shot("remove");
    tour.click("confirm");
    tour.wait_gone("remove Grace Hopper");
    tour.pass(SOON);

    tour.click("shared-activity");
    tour.pass(SOON);
    tour.shot("activity");
    go(&mut tour, "agents/shared");
    let row = format!("shared {name}");
    tour.bring(&row);
    tour.click(&row);
    tour.click("turn-shared");
    tour.wait("confirm");
    tour.shot("disable");
    tour.click("confirm");
    until("it is off", || one()["state"] == "disabled");
    tour.pass(SOON);
    tour.shot("list");
}

/// The address and the lines an assistant or a terminal needs.
fn connects(look: &str, language: Language) {
    let Some(mut tour) = start("connect", look, language) else {
        return;
    };
    go(&mut tour, "connect");
    tour.wait("mcp");
    tour.shot("core");
    tour.click("tools all");
    tour.click("examples");
    tour.wait("terminal");
    tour.shot("all");
    tour.bring("program");
    tour.shot("program");
    tour.bring("access");
    tour.shot("access");
    tour.click("access");
    // The page of permissions, which the settings' list has beside it.
    tour.wait("connect-one");
    let assistant = tour.update(|_, cx| {
        let workspace = ows_ui::Workspace::of(cx);
        workspace.has("copilot")
            && workspace
                .me
                .workspace
                .as_ref()
                .is_some_and(|here| here.role != "guest")
    });
    assert_eq!(tour.sees("pending-changes"), !assistant);
}

/// What the pages say of somebody the organization learns from. A demo workspace learns nothing, so they are samples:
/// those of the suggestions, which the notifications show.
const SAMPLES: &str = include_str!("../../../notices/tests/tour/suggestions.json");

/// The client beside a workspace that learns from the person, and has feedback of theirs.
fn learned(name: &str, look: &str, language: Language, size: (f32, f32)) -> Option<(Says, Tour)> {
    let (address, cookie) = Tour::at()?;
    let says = Says::to(&address, &cookie);
    let samples: Value = serde_json::from_str(SAMPLES).expect("the samples are JSON");
    says.answer("models.learning.mine", samples["mine"].clone());
    let hides = json!({ "preferences": { "hideBadgesOwnView": false } });
    says.answer("models.disclosure.preferences.get", hides.clone());
    says.answer("models.disclosure.preferences.set", hides);
    let asks = json!({ "requestsEnabled": true });
    says.answer("copilot.feedback.preferences.get", asks.clone());
    says.answer("copilot.feedback.preferences.set", asks);
    let given = |id: &str, kind: &str, verdict: &str, reasons: Value, note: &str| {
        json!({
            "id": id, "workspace": "default", "outputId": "run-1", "outputKind": kind, "level": 1, "channel": "web",
            "verdict": verdict, "reasons": reasons, "note": note, "knowledgeSources": [],
            "evalCandidateState": "none", "createdAt": 1_798_000_000_000_i64,
        })
    };
    let far = "The budget is from March; the board approved a new one in June.";
    let items = [
        given(
            "f-1",
            "copilot_answer",
            "bad",
            json!(["out_of_date", "missing_sources"]),
            far,
        ),
        given("f-2", "generated_doc", "good", json!([]), ""),
    ];
    says.answer("copilot.feedback.list", json!({ "items": items }));
    for done in [
        "models.learning.optout.set",
        "models.learning.erasure.request",
        "copilot.feedback.delete",
    ] {
        says.answer(done, json!({}));
    }
    let tour = tour_at(
        &says.address,
        &cookie,
        name,
        look,
        language,
        size,
        entries(),
    );
    Some((says, tour))
}

/// What of one's work was used for learning, and what one leaves out of it. Nothing is suggested here.
fn learns(look: &str, language: Language) {
    let Some((says, mut tour)) = learned("my-learning", look, language, (1440., 900.)) else {
        return;
    };
    go(&mut tour, "my-learning");
    tour.wait("switches");
    tour.pass(SOON);
    tour.shot("page");
    // The choices are kept together, once the person says so.
    let kept = || says.heard("models.learning.optout.set");
    tour.bring("leave-structure");
    tour.click("leave-structure");
    tour.pass(SOON);
    assert!(kept().is_empty(), "nothing is kept yet");
    tour.bring("save-choices");
    tour.click("save-choices");
    until("the choice", || kept().len() == 1);
    assert_eq!(kept()[0]["structureOptOut"], true);
    assert_eq!(kept()[0]["contentOptOut"], false);
    tour.pass(SOON);
    tour.bring("erase");
    tour.click("reason");
    tour.write("I change teams");
    tour.shot("choices");
    tour.click("erase");
    tour.wait("confirm");
    tour.shot("erase");
    // Thinking better of it leaves the words where they were.
    tour.keys("escape");
    tour.wait_gone("confirm");
    let erased = || says.heard("models.learning.erasure.request");
    assert!(erased().is_empty(), "nothing is erased yet");
    tour.click("erase");
    tour.wait("confirm");
    tour.click("confirm");
    until("the request", || erased().len() == 1);
    assert_eq!(erased()[0]["reason"], "I change teams");
    tour.pass(SOON);
    tour.bring("delete-feedback f-2");
    tour.shot("feedback");
    tour.click("delete-feedback f-2");
    let deleted = || says.heard("copilot.feedback.delete");
    until("the feedback", || deleted().len() == 1);
    assert_eq!(deleted()[0]["id"], "f-2");
}

/// The same beside a narrow window, and in a workspace that has no model to learn anything.
#[test]
#[ignore = "needs a workspace that runs"]
fn learns_in_a_narrow_window() {
    let narrow = (700., 900.);
    let look = "google:light";
    let Some((says, mut tour)) = learned("my-learning-narrow", look, Language::English, narrow)
    else {
        return;
    };
    go(&mut tour, "my-learning");
    tour.wait("switches");
    tour.shot("page");
    tour.bring("delete-feedback f-2");
    tour.shot("feedback");
    let (address, cookie) = Tour::at().unwrap();
    let session = ureq::get(format!("{address}/workspace-api/session"));
    let mut session = session.header("cookie", cookie.trim()).call().unwrap();
    let mut session: Value = session.body_mut().read_json().unwrap();
    session["modelsConfigured"] = false.into();
    says.say("/workspace-api/session", Some(session));
    go(&mut tour, "connect");
    tour.wait("mcp");
    go(&mut tour, "my-learning");
    tour.wait("no-model");
    tour.wait_gone("switches");
    tour.wait("hide-badges");
    tour.shot("without-a-model");
}
