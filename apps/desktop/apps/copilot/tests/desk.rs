//! The secretary on the Workbench's desk, in every size, on a real workspace. What it does is walked where
//! `OWS_TOUR_MODEL` names a model stand-in. See `apps/desktop/AGENTS.md`.

#[path = "tour/support.rs"]
mod support;

use ows_copilot::copilot;
use ows_shell::testing::desk;
use ows_ui::{Language, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;
use support::{answers, call, finds, model, stamp, tool, until};

const ID: &str = "copilot.secretary";
const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];
const SOON: Duration = Duration::from_millis(500);

fn opens(name: &str, look: usize, width: f32, sizes: &[Size]) -> Option<Tour> {
    let (of, look, language) = LOOKS[look];
    let sizes: Vec<_> = sizes.iter().map(|size| (ID, *size)).collect();
    let name = format!("{name}-{of}");
    desk(&name, look, language, width, vec![copilot()], &sizes)
}
/// Waits for the workspace while the client goes on.
fn becomes(tour: &mut Tour, what: &str, done: impl Fn() -> bool) {
    for _ in 0..80 {
        if done() {
            return;
        }
        tour.pass(Duration::from_millis(250));
    }
    panic!("{what}");
}
/// Waits for the client itself.
fn becomes_on(tour: &mut Tour, what: &str, done: impl Fn(&Tour) -> bool) {
    for _ in 0..80 {
        if done(tour) {
            return;
        }
        tour.pass(Duration::from_millis(250));
    }
    panic!("{what}");
}
/// The agent has nothing to do any more.
fn rests() {
    until("the agent rests", || {
        let status = call("copilot.agent.status", json!({}));
        status["current"].as_array().is_none_or(Vec::is_empty)
    });
}
/// Hands it a task through the widget, and what the model answers.
fn hands_over(tour: &mut Tour, task: &str, steps: Vec<Value>) {
    answers(task, steps);
    tour.click("write");
    tour.write(task);
    tour.pass(SOON);
    tour.click("write-send");
}

/// How the widget looks at the three widths a desk has.
#[test]
#[ignore = "needs a workspace that runs"]
fn looks() {
    for look in 0..LOOKS.len() {
        for width in [1160., 800., 366.] {
            let Some(mut tour) = opens(&format!("{width}"), look, width, &SIZES) else {
                return;
            };
            tour.pass(Duration::from_secs(3));
            tour.shot("widgets");
        }
    }
}

/// What an agent writes stands in a draft only where the workspace has them on, which an administrator says.
fn has_drafts() {
    let key = "features.worktree.enabled";
    let settings = call("admin.setting.list", json!({ "scope": "organization" }));
    let mut settings = settings.as_array().unwrap().iter();
    let own = settings.find(|one| one["key"] == key).unwrap()["own"].clone();
    if own["value"] != true {
        let version = own["version"].as_i64().unwrap_or(0);
        let change = json!({ "key": key, "value": true, "expectedVersion": version });
        call("admin.setting.change", change);
    }
}

/// A sheet that takes nothing without a review, so that what the agent writes stands in a draft. It is gone when the
/// walk is over, however that ends.
struct Quote(String);
impl Quote {
    fn new(mark: &str) -> Self {
        let rows = json!([
            ["Item", "Price", "Ready"],
            ["Desk", 1250, "June"],
            ["Shelf", 90, "May"],
            ["Lamp", 40, "May"]
        ]);
        let sheet = json!({ "kind": "sheet", "name": format!("Quote {mark}"), "rows": rows });
        let made = call("office.document.create", sheet);
        let id = made["id"].as_str().expect("a sheet").to_owned();
        let review = json!({ "id": id, "expectedVersion": 0, "enabled": true });
        call("office.review.update", review);
        Self(id)
    }
    fn has(&self, word: &str) -> bool {
        let read = call("office.sheet.read", json!({ "id": self.0 }));
        read["values"].to_string().contains(word)
    }
    fn writes(&self, item: &str) -> Value {
        let rows = json!([[item, 60, "July"]]);
        let write = json!({ "id": self.0, "cell": "A5", "rows": rows });
        tool("office_sheet_write", write)
    }
    /// Whether a draft of it lies with the agent again.
    fn is_sent_back(&self) -> bool {
        let input = json!({ "targetId": self.0, "statuses": ["changes_requested"] });
        let list = call("copilot.pendingchange.list", input);
        list["items"]
            .as_array()
            .is_some_and(|items| items.len() == 1)
    }
}
impl Drop for Quote {
    fn drop(&mut self) {
        // A draft waits on when its file is gone, so it is sent back first.
        let input = json!({ "targetId": self.0, "statuses": ["pending"] });
        let list = call("copilot.pendingchange.list", input);
        for item in list["items"].as_array().into_iter().flatten() {
            let input = json!({ "id": item["id"], "note": "Not needed any more." });
            call("copilot.pendingchange.requestchanges", input);
        }
        rests();
        call("drive.file.trash", json!({ "id": self.0 }));
    }
}

/// A task is given, watched, and what it brings accepted, taken back, and sent back with a note.
#[test]
#[ignore = "needs a workspace, a model stand-in and a screen"]
fn brings_a_draft() {
    for look in 0..LOOKS.len() {
        if model().is_none() {
            return;
        }
        rests();
        has_drafts();
        let mark = stamp();
        let quote = Quote::new(&mark);
        let Some(mut tour) = opens("draft", look, 1160., &[Size::Large]) else {
            return;
        };
        tour.wait("write");
        tour.pass(Duration::from_secs(1));
        tour.shot("free");
        let mut write = quote.writes("Chair");
        write["delayMs"] = 2500.into();
        let said =
            json!({ "text": format!("Added a chair to the quote {mark}."), "delayMs": 4000 });
        let task = format!("Add a chair to the quote {mark}");
        hands_over(&mut tour, &task, vec![finds("write a sheet"), write, said]);
        tour.pass(SOON);
        tour.shot("starting");
        tour.wait("secretary-stop");
        tour.pass(Duration::from_secs(5));
        tour.shot("working");

        tour.wait("secretary-yes");
        rests();
        tour.pass(Duration::from_secs(5));
        tour.shot("brought");
        tour.hover("secretary-item");
        tour.shot("underlined");
        assert!(!quote.has("Chair"), "a draft changes nothing");
        tour.click("secretary-yes");
        becomes(&mut tour, "the draft is taken in", || quote.has("Chair"));
        tour.wait("toast-action");
        tour.pass(SOON);
        tour.shot("accepted");
        tour.click("toast-action");
        becomes(&mut tour, "it is taken back", || !quote.has("Chair"));
        tour.pass(Duration::from_secs(1));
        tour.shot("taken-back");

        let said = json!({ "text": format!("Added a table to the quote {mark}.") });
        let task = format!("Add a table to the quote {mark}");
        let steps = vec![finds("write a sheet"), quote.writes("Table"), said];
        hands_over(&mut tour, &task, steps);
        tour.wait("secretary-no");
        rests();
        tour.pass(Duration::from_secs(1));
        tour.click("secretary-no");
        tour.pass(SOON);
        tour.shot("asked-why");
        // Escape gives up, and nothing is sent.
        tour.keys("escape");
        tour.wait("secretary-no");
        tour.click("secretary-no");
        tour.pass(SOON);
        let note = format!("Write the wood too {mark}");
        answers(
            &note,
            [json!({ "text": "I will add the wood.", "delayMs": 1500 })],
        );
        tour.write(&note);
        tour.pass(SOON);
        tour.shot("note");
        tour.keys("enter");
        tour.wait_gone("secretary-no");
        assert!(quote.is_sent_back());
        tour.pass(SOON);
        tour.shot("sent-back");
        rests();
        tour.pass(Duration::from_secs(5));
        tour.shot("revised");
    }
}

/// It asks before it goes on: once the person says no, and once yes.
#[test]
#[ignore = "needs a workspace, a model stand-in and a screen"]
fn asks_first() {
    for (look, size) in [Size::Small, Size::Medium].into_iter().enumerate() {
        if model().is_none() {
            return;
        }
        rests();
        let mark = stamp();
        let title = format!("Intake review {mark}");
        let there = || {
            let day = json!({ "from": "2027-06-01T00:00:00Z", "to": "2027-06-02T00:00:00Z" });
            let found = call("calendar.event.list", day);
            let mut all = found["occurrences"].as_array().unwrap().iter();
            all.find(|event| event["title"] == title.as_str()).cloned()
        };
        let time = json!({ "kind": "zoned", "start": "2027-06-01T15:00", "end": "2027-06-01T15:30", "timeZone": "UTC" });
        let create = || {
            tool(
                "calendar_event_create",
                json!({ "title": title, "time": time }),
            )
        };
        let proposes = |round: &str| {
            let task = format!("Propose a review {round} {mark}");
            let said = json!({ "text": format!("I proposed an intake review {round}.") });
            answers(&task, [finds("make a calendar event"), create(), said]);
            call("copilot.agent.wake", json!({ "task": task }));
            rests();
        };
        proposes("first");
        let Some(mut tour) = opens("wish", look, 1160., &[size]) else {
            return;
        };
        tour.wait("secretary-no");
        tour.pass(Duration::from_secs(1));
        tour.shot("asks");
        tour.click("secretary-no");
        tour.wait_gone("secretary-no");
        tour.pass(SOON);
        tour.shot("refused");
        assert!(there().is_none(), "what is refused is not done");
        proposes("again");
        tour.wait("secretary-yes");
        tour.click("secretary-yes");
        becomes(&mut tour, "the event is there", || there().is_some());
        tour.wait_gone("secretary-yes");
        tour.pass(SOON);
        tour.shot("allowed");
        let event = there().unwrap();
        call("calendar.event.delete", json!({ "event": event["event"] }));
    }
}

/// What it did is taken back from the day's list; a task is stopped and begun again; and the secretary that was
/// stopped goes on.
#[test]
#[ignore = "needs a workspace, a model stand-in and a screen"]
fn takes_back_and_stops() {
    for look in 0..LOOKS.len() {
        if model().is_none() {
            return;
        }
        rests();
        let mark = stamp();
        let name = format!("Invoices {mark}");
        let there = || {
            let all = call("drive.file.list", json!({}));
            let mut all = all.as_array().unwrap().iter();
            all.any(|file| file["name"] == name.as_str())
        };
        let task = format!("Make a folder for invoices {mark}");
        let create = tool("drive_folder_create", json!({ "name": name }));
        let said = json!({ "text": format!("Made the folder **{name}**.\nIt is empty.") });
        answers(&task, [finds("make a folder"), create, said]);
        call("copilot.agent.wake", json!({ "task": task }));
        rests();
        assert!(there());
        let Some(mut tour) = opens("day", look, 1160., &[Size::Large]) else {
            return;
        };
        // The newest stands last, and only what can be taken back has a button.
        let undo = |tour: &Tour| {
            let mut places = (0..6).rev().map(|at| format!("undo-{at}"));
            places.find(|name| tour.sees(name))
        };
        becomes_on(&mut tour, "it can be taken back", |tour| {
            undo(tour).is_some()
        });
        tour.pass(Duration::from_secs(1));
        tour.shot("done");
        let last = undo(&tour).unwrap();
        tour.click(&last);
        becomes(&mut tour, "the folder is gone", || !there());
        tour.pass(Duration::from_secs(2));
        tour.shot("undone");

        let task = format!("Read all invoices {mark}");
        let slow = json!({ "text": "They are all paid.", "delayMs": 12_000 });
        hands_over(&mut tour, &task, vec![slow.clone()]);
        tour.wait("secretary-stop");
        let runs = || call("copilot.agent.status", json!({}))["current"][0]["run"].clone();
        assert!(runs().is_string());
        tour.click("secretary-stop");
        becomes(&mut tour, "the run is stopped", || runs().is_null());
        tour.wait("toast-action");
        tour.pass(SOON);
        tour.shot("stopped");
        answers(&task, [slow]);
        tour.click("toast-action");
        becomes(&mut tour, "it is begun again", || runs().is_string());
        tour.wait("secretary-stop");
        tour.click("secretary-stop");
        becomes(&mut tour, "it is stopped again", || runs().is_null());

        call("copilot.agent.stop", json!({}));
        tour.wait("secretary-resume");
        tour.pass(SOON);
        tour.shot("paused");
        tour.click("secretary-resume");
        becomes(&mut tour, "it goes on", || {
            call("copilot.agent.status", json!({}))["state"] != "stopped"
        });
        tour.wait("write");
    }
}

/// A starting point fills the line without sending it, and the words lead to where the work is. For somebody whose
/// secretary has done nothing yet today.
#[test]
#[ignore = "needs a workspace, a model stand-in and a screen"]
fn leads_on() {
    if model().is_none() {
        return;
    }
    rests();
    let Some(mut tour) = opens("ideas", 0, 1160., &[Size::Medium]) else {
        return;
    };
    tour.wait("idea-1");
    tour.pass(Duration::from_secs(1));
    tour.shot("ideas");
    tour.click("idea-1");
    tour.pass(SOON);
    tour.shot("filled");
    assert!(call("copilot.agent.status", json!({}))["current"][0].is_null());

    // What it did without touching anything leads to the list of its tasks.
    let mark = stamp();
    let task = format!("Say good morning {mark}");
    let said = format!("Good morning {mark}");
    answers(&task, [json!({ "text": said })]);
    call("copilot.agent.wake", json!({ "task": task }));
    rests();
    tour.wait("secretary-last");
    tour.pass(Duration::from_secs(1));
    tour.shot("said");
    tour.click("secretary-last");
    tour.pass(Duration::from_secs(1));
    let at = tour.update(|_, cx| ows_ui::Workspace::at(cx));
    let at = at.map(|at| at.to_string()).unwrap_or_default();
    assert_eq!(at, "#/copilot/tasks");
    tour.shot("tasks");
}
