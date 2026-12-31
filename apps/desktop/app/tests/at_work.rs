//! Work that a mention of the own assistant in Chat gives to a program on the person's own computer (decision 0152),
//! with a stand-in for that computer: it is connected over HTTP as the client connects one, and no program is started.
//! The assistant draws the window of it and Chat gives it its place, so both apps are here.
//!
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=… cargo test -p ows-desktop --test at_work -- --ignored`. The
//! workspace has a model, and lets programs on people's computers change files and run commands outside their sandbox.
//!
//! `preparing` is what the assistant does itself (decision 0153). It needs the stand-in for a model,
//! `tests/support/model-stub.mjs`, at `OWS_TOUR_MODEL`.

#[path = "../src/apps.rs"]
mod apps;

use ows_client::{Address, Api, Client};
use ows_shell::testing::tour;
use ows_ui::{Language, Route, open, tour::Tour};
use serde_json::{Value, json};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// The person has one such computer, and each walk connects it anew.
static ALONE: Mutex<()> = Mutex::new(());

fn ask(api: &Api, id: &str, input: Value) -> Value {
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}

/// The person's computer, as far as the workspace sees it.
struct Computer {
    api: Api,
    id: Value,
    key: Value,
}
impl Computer {
    /// `asks` is when it asks the person.
    fn connect(api: &Api, asks: &str) -> Self {
        let model =
            json!({ "id": "stub", "name": "Stub", "efforts": ["low", "high"], "effort": "low" });
        let made = json!({
            "device": "computer-of-the-walk", "deviceName": "Studio Mac", "agent": "codex", "version": "1.2.3",
            "folder": "website", "models": [model], "changes": true, "outside": true, "handover": true,
            "asks": asks,
        });
        let made = ask(api, "copilot.device.bind", made);
        let this = Self {
            api: api.clone(),
            id: made["device"]["id"].clone(),
            key: made["key"].clone(),
        };
        this.seen(json!({}));
        this
    }
    /// `/api/copilot/devices/…`, as the program of the computer it is.
    fn says(&self, route: &str, mut what: Value) -> Value {
        what["id"] = self.id.clone();
        what["key"] = self.key.clone();
        let answer = self
            .api
            .post(&format!("/api/copilot/devices/{route}"), &what);
        answer.unwrap_or_else(|error| panic!("{route}: {error}"))
    }
    fn seen(&self, report: Value) -> Value {
        self.says("seen", report)
    }
    /// Waits for a piece of work and takes it.
    fn takes(&self) -> Turn<'_> {
        let task = wait_for("a piece of work", || {
            let task = self.seen(json!({}))["tasks"][0].clone();
            task.is_string().then_some(task)
        });
        let taken = self.says("work", json!({ "task": task }));
        let attempt = taken["work"]["attempt"].clone();
        assert!(!attempt.is_null(), "{taken}");
        Turn {
            computer: self,
            task,
            attempt,
            said: 0,
        }
    }
}
impl Drop for Computer {
    fn drop(&mut self) {
        let _ = self
            .api
            .call_value("copilot.device.remove", &json!({ "id": self.id }));
    }
}

struct Turn<'a> {
    computer: &'a Computer,
    task: Value,
    attempt: Value,
    said: usize,
}
impl Turn<'_> {
    fn says(&mut self, messages: impl IntoIterator<Item = Value>) {
        let said: Vec<_> = messages
            .into_iter()
            .map(|message| {
                self.said += 1;
                json!({ "seq": self.said, "message": message })
            })
            .collect();
        self.work(json!({ "said": said }));
    }
    fn work(&self, mut ask: Value) -> Value {
        ask["task"] = self.task.clone();
        ask["attempt"] = self.attempt.clone();
        ask["after"] = json!(0);
        self.computer.says("work", ask)
    }
    /// What the workspace told the program about `id`.
    fn told(&self, kind: &str, id: &str) -> Value {
        wait_for(kind, || {
            let answer = self.work(json!({ "wait": 1 }));
            let told = answer["told"].as_array()?;
            let mut messages = told.iter().map(|entry| &entry["message"]);
            let message = messages.find(|one| one["type"] == kind && one["id"] == id)?;
            Some(message.clone())
        })
    }
    /// What the person decided about the question `id`.
    fn answered(&self, id: &str) -> bool {
        self.told("answer", id)["allow"].as_bool().unwrap()
    }
}

fn wait_for<T>(what: &str, mut done: impl FnMut() -> Option<T>) -> T {
    for _ in 0..80 {
        if let Some(found) = done() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    panic!("{what}");
}

fn command(id: &str, title: &str) -> Value {
    json!({ "type": "step", "id": id, "kind": "command", "title": title })
}
fn ended(mut step: Value) -> Value {
    step["ended"] = "done".into();
    step
}

struct Walk {
    _alone: MutexGuard<'static, ()>,
    me: Api,
    other: Api,
    grace: String,
    secretary: String,
    tour: Tour,
    english: bool,
}
impl Walk {
    fn begin(name: &str, look: &str, language: Language) -> Option<Self> {
        let (address, cookie) = Tour::at()?;
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let other = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a file");
        let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER can be read");
        let api = |cookie: &str| {
            let address = Address::parse(&address).unwrap().unencrypted();
            Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
        };
        let (me, other) = (api(&cookie), api(&other));
        let grace = json!({ "query": "Grace", "kinds": ["member"] });
        let grace = ask(&me, "chat.recipient.search", grace)["results"][0]["id"].clone();
        let secretary = ask(&me, "copilot.agent.get", json!({}))["name"].clone();
        let mut tour = tour(name, look, language, (1320., 860.), apps::all())?;
        tour.wait("online");
        // A card of something else has the place in which the work stands.
        for _ in 0..100 {
            let next = ask(&me, "notifications.attention.nextcard", json!({}));
            let Some(id) = next["item"]["id"].as_str() else {
                break;
            };
            ask(&me, "notifications.attention.collapse", json!({ "id": id }));
        }
        tour.wait_gone("card-close");
        Some(Self {
            _alone: alone,
            grace: grace.as_str().expect("a colleague").to_owned(),
            secretary: secretary.as_str().expect("an assistant").to_owned(),
            english: language == Language::English,
            me,
            other,
            tour,
        })
    }

    /// A conversation in which people may ask their own assistants, and what a colleague wrote there. It is open.
    fn room(&mut self, name: &str, wrote: &str) -> String {
        let made = json!({ "kind": "space", "name": name, "people": [self.grace] });
        let room = ask(&self.me, "chat.conversation.create", made)["id"].clone();
        let wrote = json!({ "conversation": room, "text": wrote });
        ask(&self.other, "chat.message.send", wrote);
        let id = room.as_str().unwrap().to_owned();
        self.opens(&id);
        // Their work is followed from the moment they may be asked, also in a conversation that is open already.
        let allow = json!({ "conversation": room, "settings": { "personalSecretaries": true } });
        ask(&self.me, "chat.conversation.update", allow);
        self.tour.pass(Duration::from_millis(600));
        id
    }
    fn opens(&mut self, room: &str) {
        let route = Route::of(["chat", "c", room]);
        self.tour.update(|window, cx| open(route, window, cx));
        self.tour.wait("room-title");
        self.tour.pass(Duration::from_millis(600));
    }

    fn mentions(&mut self, words: &str) {
        self.asks(words);
        self.tour.wait("work");
    }
    fn asks(&mut self, words: &str) {
        self.tour.click("field");
        self.tour.write(&format!("@{}", &self.secretary[..3]));
        self.tour.wait(&format!("offer {}", self.secretary));
        self.tour.keys("enter");
        self.tour.write(words);
        self.tour.keys("enter");
    }
    /// The window is there as it says, at the width it always has.
    fn stands(&mut self, state: &str, picture: &str) {
        self.tour.wait(&format!("work-is {state}"));
        self.tour.pass(Duration::from_millis(500));
        let frame = self.tour.wait("work");
        // Within its line at both sides.
        assert!((f32::from(frame.size.width) - 418.).abs() < 1., "{frame:?}");
        self.tour.shot(picture);
    }
    /// The steps in sight, from the top.
    fn steps(&mut self) -> Vec<String> {
        let names = self.tour.names();
        let steps = names
            .into_iter()
            .filter(|name| name.starts_with("work-step "));
        let mut steps: Vec<_> = steps
            .map(|name| (f32::from(self.tour.wait(&name).top()), name))
            .collect();
        steps.sort_by(|one, two| one.0.total_cmp(&two.0));
        let said = steps
            .iter()
            .filter_map(|(_, name)| name.strip_prefix("work-step "));
        said.map(str::to_owned).collect()
    }
}

/// From the mention to the answer that is sent, with a command that leaves the sandbox on the way.
fn hands_over(look: &str, language: Language) {
    let Some(mut walk) = Walk::begin("at-work", look, language) else {
        return;
    };
    let computer = Computer::connect(&walk.me, "outside");
    let said = match walk.english {
        true => "The export button does nothing in Safari.",
        false => {
            "\u{5bfc}\u{51fa}\u{6309}\u{94ae}\u{5728} Safari \u{91cc}\u{6ca1}\u{6709}\u{53cd}\u{5e94}\u{3002}"
        }
    };
    let room = walk.room("Launch with Codex", said);
    walk.mentions("let Codex file this as an issue");
    walk.tour.wait("work-is running");
    let mut turn = computer.takes();
    let search = "gh issue list --search \"export Safari\" --state all --limit 20 --json number,title,state,labels";
    let read =
        json!({ "type": "step", "id": "s2", "kind": "read", "title": "src/export/download.ts" });
    turn.says([
        ended(command("s1", "rg \"exportCsv\" src")),
        ended(read),
        command("s3", search),
    ]);
    walk.tour.wait(&format!("work-step {search}"));
    // The newest two, one line each. The rest is a press away, and whole.
    assert_eq!(walk.steps(), ["src/export/download.ts", search]);
    walk.stands("running", "running");
    walk.tour.click("work-steps");
    walk.tour.wait("work-step rg \"exportCsv\" src");
    walk.stands("running", "running-open");
    walk.tour.click("work-steps");
    // Which messages it was given, each as it is now and a way to where it stands.
    walk.tour.click("given");
    walk.tour.wait(&format!("given {said}"));
    walk.stands("running", "given");
    walk.tour.click("given");
    walk.tour.wait_gone(&format!("given {said}"));
    // It folds into the dots beside the assistant's face.
    walk.tour.click("secretary-works");
    walk.tour.wait_gone("work");
    walk.tour.click("secretary-works");
    walk.tour.wait("work");

    let create = "gh issue create --title \"Export does nothing in Safari\" --label bug --body-file issue.md";
    let asks =
        json!({ "type": "ask", "id": "a1", "kind": "command", "title": create, "outside": true });
    turn.says([ended(command("s3", search)), asks]);
    walk.tour.wait("work-ask");
    walk.tour.wait("ask-outside");
    walk.stands("waiting", "asking");
    // What waits is the question itself, and no step beside it.
    assert!(!walk.steps().iter().any(|step| step == create));
    // The others see that it was asked, and nothing of what it does.
    let place = json!({ "app": "chat", "place": room });
    let seen = ask(&walk.other, "copilot.device.work.list", place);
    assert_eq!(seen["work"], json!([]));
    walk.tour.click("hold");
    walk.tour.wait_gone("work-ask");
    assert!(turn.answered("a1"));
    // The same command is not asked a second time, and another one is.
    let label = "gh issue edit 128 --add-label safari";
    let once_more = |id: &str, title: &str| json!({ "type": "ask", "id": id, "kind": "command", "title": title, "outside": true });
    turn.says([ended(command("a1", create)), once_more("a2", create)]);
    assert!(turn.answered("a2"));
    turn.says([ended(command("a2", create)), once_more("a3", label)]);
    walk.tour.wait("work-ask");
    walk.tour.click("allow");
    walk.tour.wait_gone("work-ask");
    assert!(turn.answered("a3"));

    // It answers in Markdown, and what is sent has Chat's own marks.
    let answer = "Filed as **issue 128** with the label `bug`.\n\n- Safari 26 only\n- The steps are in `issue.md`";
    turn.says([
        ended(command("a3", label)),
        json!({ "type": "said", "message": "m", "text": answer }),
        json!({ "type": "done", "state": "done" }),
    ]);
    // One quiet line over the answer, which waits for the person as every other of their assistant does.
    walk.tour.wait("draft-review");
    walk.stands("done", "done");
    assert_eq!(walk.steps(), Vec::<String>::new());
    assert!(!walk.tour.sees("work-stop"));
    walk.tour.click("work-steps");
    walk.tour.wait(&format!("work-step {label}"));
    walk.stands("done", "done-open");
    walk.tour.click("draft-send");
    let sent = |tour: &mut Tour| tour.first("message Filed as issue 128 with the label bug.");
    let mut again = 0;
    while sent(&mut walk.tour).is_none() {
        again += 1;
        assert!(again < 80, "{:?}", walk.tour.names());
        walk.tour.pass(Duration::from_millis(100));
    }
    // All of it is in the assistant, beside the conversation it was asked in.
    walk.tour.click("work-open");
    walk.tour.wait("beside-close");
    walk.tour.pass(Duration::from_millis(900));
    walk.tour.shot("beside");
    assert!(walk.tour.sees("work"));
}

/// A change that is long, a stop, a failure and a computer that is not there.
fn goes_wrong(look: &str, language: Language) {
    let Some(mut walk) = Walk::begin("at-work", look, language) else {
        return;
    };
    let computer = Computer::connect(&walk.me, "always");
    let room = walk.room(
        "Fix with Codex",
        "The download is blocked by the cross-origin rule.",
    );
    walk.mentions("let Codex fix it and push a branch");
    let mut turn = computer.takes();
    let lines = (1..=24).map(|line| match line % 3 {
        0 => format!("-  window.open(url{line});"),
        1 => format!("+  link{line}.click();"),
        _ => "   const link = document.createElement(\"a\");".to_owned(),
    });
    let change = lines.collect::<Vec<_>>().join("\n");
    turn.says([
        ended(command("s1", "git switch -c fix/export")),
        json!({ "type": "ask", "id": "a1", "kind": "edit", "title": "src/export/download.ts", "detail": change }),
    ]);
    walk.tour.wait("work-ask");
    walk.stands("waiting", "asking-long");
    // All of it can be read before the answer.
    walk.tour.scroll("ask-command", 4000.);
    walk.stands("waiting", "asking-long-end");
    walk.tour.click("deny");
    walk.tour.wait_gone("work-ask");
    assert!(!turn.answered("a1"));
    walk.tour.click("work-stop");
    walk.stands("cancelled", "stopped");
    assert!(!walk.tour.sees("draft-review"));

    walk.mentions("let Codex look at it again");
    let mut turn = computer.takes();
    let limit = "Your plan's limit is reached.";
    turn.says([json!({ "type": "done", "state": "failed", "error": limit })]);
    walk.stands("failed", "failed");

    computer.seen(json!({ "leaving": true }));
    let empty = walk.room("Try with Codex", "It still fails.");
    walk.mentions("let Codex try once more");
    walk.stands("failed", "unstarted");
    assert!(!walk.tour.sees("work-stop") && !walk.tour.sees("work-open"));
    // Each stands under its own message when the conversation is opened again.
    walk.opens(&room);
    walk.stands("failed", "again");
    walk.opens(&empty);
    walk.tour.wait("work");
}

/// It wants to write in the workspace: the person reads what, and nothing speaks of the computer.
fn writes_there(look: &str, language: Language) {
    let Some(mut walk) = Walk::begin("at-work", look, language) else {
        return;
    };
    let computer = Computer::connect(&walk.me, "outside");
    let room = walk.room("Report with Codex", "Which reports are open?");
    walk.mentions("let Codex post the list here");
    let mut turn = computer.takes();
    let sends = |id: &str, text: &str| {
        let input = json!({ "conversation": room, "text": text });
        json!({ "type": "call", "id": id, "tool": "chat_message_send", "input": input })
    };
    let lines = (1..=40).map(|line| format!("{line}. Report {line} waits for an answer."));
    let long = lines.collect::<Vec<_>>().join("\n");
    turn.says([
        ended(command("s1", "gh issue list --state open")),
        sends("c1", &long),
    ]);
    walk.tour.wait("work-ask");
    walk.tour.wait("ask-written");
    assert!(!walk.tour.sees("ask-command") && !walk.tour.sees("ask-outside"));
    walk.stands("waiting", "writing-long");
    walk.tour.click("deny");
    walk.tour.wait_gone("work-ask");
    assert_eq!(turn.told("result", "c1")["isError"], json!(true));

    let short = "Two reports are open: the export in Safari and the empty invoice.";
    turn.says([sends("c2", short)]);
    walk.tour.wait("ask-written");
    walk.stands("waiting", "writing");
    walk.tour.click("allow");
    walk.tour.wait_gone("work-ask");
    let result = turn.told("result", "c2");
    assert_eq!(result["isError"], json!(false), "{result}");
    walk.tour.wait(&format!("message {short}"));
    turn.says([json!({ "type": "done", "state": "done", "answer": "Posted." })]);
    walk.tour.wait("work-is done");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("written");
}

/// Without a program's name the assistant prepares the answer itself.
fn prepares(look: &str, language: Language) {
    let Ok(stub) = std::env::var("OWS_TOUR_MODEL") else {
        return;
    };
    let Some(mut walk) = Walk::begin("at-work", look, language) else {
        return;
    };
    let answer =
        "We sail on Thursday at 14:00, from the pier behind the station. Bring a warm coat.";
    let answers = json!([{ "promptIncludes": "When do we sail", "text": answer, "delayMs": 700 }]);
    let stub = Address::parse(&stub).expect("OWS_TOUR_MODEL is an address");
    let stub = Api::with_cookie(&Client::default(), stub.unencrypted(), "", "en-US");
    stub.post::<Value>(
        "/stub/script",
        &json!({ "model": "gpt-4.1", "responses": answers }),
    )
    .expect("the stand-in takes a script");

    let room = walk.room("Harbour tour", "Does anybody know the date?");
    walk.asks("When do we sail?");
    walk.tour.wait("secretary-works");
    walk.tour.wait("secretary-received");
    assert!(!walk.tour.sees("work"));
    walk.tour.shot("preparing");
    // The dots open what it does and what it writes.
    walk.tour.click("secretary-works");
    walk.tour.wait("work-written");
    walk.stands("running", "preparing-open");
    // The others see that it is at it, and nothing of what it does.
    let place = json!({ "app": "chat", "place": room });
    let seen = ask(&walk.other, "copilot.device.work.list", place);
    assert_eq!(seen["work"], json!([]));
    let seen = ask(
        &walk.other,
        "chat.message.list",
        json!({ "conversation": room }),
    );
    let messages = seen["messages"].as_array().unwrap();
    assert_eq!(messages.last().unwrap()["secretary"], "working");
    // The draft takes the place of the window, which can be opened again.
    walk.tour.wait("draft-review");
    walk.tour.wait_gone("work");
    walk.tour.wait("secretary-did");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("prepared");
    walk.tour.click("secretary-did");
    walk.stands("done", "prepared-open");
    assert_eq!(walk.steps().len(), 1);
    walk.tour.click("secretary-did");
    walk.tour.wait_gone("work");
    // It goes out in the assistant's name, with the face of whose it is.
    walk.tour.click("draft-send");
    walk.tour.wait(&format!("message {answer}"));
    walk.tour.wait("agent-of-owner");
    walk.tour.pass(Duration::from_millis(700));
    walk.tour.shot("prepared-sent");
}

/// A choice fills only the private field. The same mention also receives edits to the draft.
fn continues(look: &str, language: Language) {
    let Ok(stub) = std::env::var("OWS_TOUR_MODEL") else {
        return;
    };
    let Some(mut walk) = Walk::begin("private-reply", look, language) else {
        return;
    };
    let address = Address::parse(&stub).unwrap().unencrypted();
    let stub = Api::with_cookie(&Client::default(), address, "", "en-US");
    let question = "Which entrance?\n```workspace-choices\nEast gate\nWest gate\n```";
    let answers = json!([
        { "promptIncludes": "Include Ada", "text": "Meet Ada at the east gate." },
        { "promptIncludes": "East gate", "text": "Meet at the east gate." },
        { "promptIncludes": "Where should we meet", "text": question },
    ]);
    stub.post::<Value>(
        "/stub/script",
        &json!({ "model": "gpt-4.1", "responses": answers }),
    )
    .unwrap();
    let room = walk.room("Visitors", "The tour starts at nine.");
    walk.asks("Where should we meet?");
    walk.tour.wait("reply East gate");
    assert!(!walk.tour.sees("draft-send"));
    walk.tour.click("reply East gate");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("private-choice");
    walk.tour.click("draft-continue");
    walk.tour.wait("draft-change");
    walk.tour.click("draft-change");
    walk.tour.wait("secretary-feedback");
    // Return from the public message field before writing a private correction.
    walk.tour.click("field");
    walk.tour.click("secretary-feedback");
    walk.tour.write("Include Ada");
    walk.tour.shot("request-changes");
    walk.tour.click("draft-continue");
    walk.tour.wait("draft-send");
    let seen = ask(
        &walk.other,
        "chat.message.list",
        json!({ "conversation": room }),
    );
    assert!(!seen.to_string().contains("East gate"));
    assert!(!seen.to_string().contains("Include Ada"));
    walk.tour.click("draft-send");
    walk.tour.wait("message Meet Ada at the east gate.");
}

macro_rules! looks {
    ($($name:ident: $walk:ident;)*) => {$(
        mod $name {
            use super::*;
            #[test]
            #[ignore = "needs a workspace and a screen"]
            fn light_in_english() {
                $walk("clear:light", Language::English);
            }
            #[test]
            #[ignore = "needs a workspace and a screen"]
            fn dark_in_chinese() {
                $walk("clear:dark", Language::Chinese);
            }
        }
    )*};
}
looks! {
    at_work: hands_over;
    at_fault: goes_wrong;
    at_writing: writes_there;
    preparing: prepares;
    continuing: continues;
}
