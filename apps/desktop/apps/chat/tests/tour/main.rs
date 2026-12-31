//! The chat, walked through as a person while a second one writes: `OWS_TOUR=… OWS_TOUR_COOKIE=… OWS_TOUR_OTHER=…
//! cargo test -p ows-chat --test tour -- --ignored`. `OWS_TOUR_OTHER` holds the session of someone else there. Each
//! tour makes a space of its own, and takes it away again.

mod act;
mod agents;
mod answered;
mod apart;
mod asked;
mod bare;
mod began;
mod calls;
mod capture;
mod cards;
mod columns;
mod departed;
mod direct;
mod emoji;
mod enclose;
mod evidence;
mod feeds;
mod forwarding;
mod given;
mod groups;
mod guests;
mod invited;
mod kept;
mod kinds;
mod list;
mod lists;
mod long;
mod looks;
mod manage;
mod markdown;
mod marked;
mod more;
mod panes;
mod paste;
mod quoted;
mod readers;
mod replies;
mod secretary;
mod steps;
mod styled;
mod talk;
mod threads;
mod told;
mod translated;
mod unsent;
mod vanish;
mod voice;
mod write;

use ows_client::{Address, Api, Client};
use ows_shell::testing::{tour, tour_at};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// One walk at a time: they are the same person, whose list of conversations moves with each of them.
static ALONE: Mutex<()> = Mutex::new(());

struct Sample {
    _alone: MutexGuard<'static, ()>,
    me: Api,
    other: Api,
    /// The ids of the two.
    ada: String,
    grace: String,
    room: String,
    name: String,
}

/// Leaves the conversation that is open. Another list alone keeps it.
fn leave(tour: &mut Tour) {
    let chat = ows_ui::Route::of(["chat"]);
    tour.update(|window, cx| ows_ui::open(chat, window, cx));
    tour.wait_gone("room-title");
}

impl Sample {
    fn new(mark: &str) -> Option<Self> {
        let (address, cookie) = Tour::at()?;
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let other = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a file");
        let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER can be read");
        let api = |cookie: &str| {
            let address = Address::parse(&address).unwrap().unencrypted();
            Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
        };
        let (me, other) = (api(&cookie), api(&other));
        let asked = json!({ "query": "Grace", "kinds": ["member"] });
        let found = ask(&me, "chat.recipient.search", asked);
        let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
        let name = format!("Chat {mark} {}", now.as_secs());
        let grace = found["results"][0]["id"].as_str().unwrap().to_owned();
        let ada = ask(&me, "chat.conversation.self", json!({}));
        let ada = ada["people"][0]["id"].as_str().unwrap().to_owned();
        let people = [&grace];
        let made = json!({ "kind": "space", "name": name, "people": people });
        let made = ask(&me, "chat.conversation.create", made);
        let room = made["id"]
            .as_str()
            .expect("a conversation has an id")
            .to_owned();
        Some(Self {
            _alone: alone,
            me,
            other,
            ada,
            grace,
            room,
            name,
        })
    }

    /// A third person with their name: Bob, or one of those a sample workspace comes with.
    fn third(&self) -> Option<(String, String)> {
        ["Bob", "Priya", "Arjun"].into_iter().find_map(|name| {
            let named = json!({ "query": name, "kinds": ["member"] });
            let found = ask(&self.me, "chat.recipient.search", named);
            let text = |key: &str| found["results"][0][key].as_str().map(str::to_owned);
            Some((text("id")?, text("name")?))
        })
    }
    fn say(&self, who: &Api, text: &str) -> Value {
        let input = json!({ "conversation": self.room, "text": text });
        ask(who, "chat.message.send", input)
    }
    /// The workspace's id, which every address of a thing begins with.
    fn workspace(&self) -> String {
        let session: Value = self.me.get("/workspace-api/session").unwrap();
        let workspace = &session["principal"]["workspace"]["id"];
        workspace.as_str().unwrap().to_owned()
    }
    /// What was said last.
    fn last(&self) -> Value {
        let list = ask(
            &self.me,
            "chat.message.list",
            json!({ "conversation": self.room }),
        );
        let messages = list["messages"].as_array().cloned().unwrap_or_default();
        messages.last().cloned().unwrap_or_default()
    }
    /// One message, as the server has it now.
    fn message(&self, id: &str) -> Value {
        let input = json!({ "conversation": self.room, "message": id });
        ask(&self.me, "chat.message.get", input)
    }
    /// The conversation, as the server has it now.
    fn now(&self) -> Value {
        let input = json!({ "conversation": self.room });
        ask(&self.me, "chat.conversation.get", input)
    }
    fn replies(&self, thread: &str) -> Vec<Value> {
        let input = json!({ "conversation": self.room, "thread": thread });
        let list = ask(&self.me, "chat.message.list", input);
        list["messages"].as_array().cloned().unwrap_or_default()
    }
    /// The texts of the conversation, as the server has them.
    fn texts(&self) -> Vec<String> {
        let list = ask(
            &self.me,
            "chat.message.list",
            json!({ "conversation": self.room }),
        );
        let messages = list["messages"].as_array().cloned().unwrap_or_default();
        let texts = messages
            .iter()
            .filter_map(|message| message["text"].as_str());
        texts.map(str::to_owned).collect()
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        // The page can be looked at beside: whoever asked for that takes the rooms away.
        if std::env::var_os("OWS_TOUR_KEEP").is_some() {
            return;
        }
        // What was sent lies in a folder of the person's own Drive that is called like the conversation, and what a walk
        // made there carries the name, too. Each finds what the other shared as well, and clears away their own alone.
        for who in [&self.me, &self.other] {
            let asked = json!({ "query": self.name });
            let found = who.call_value("drive.file.search", &asked);
            let found = found
                .map(|found| found["files"].clone())
                .unwrap_or_default();
            for file in found.as_array().into_iter().flatten() {
                let name = file["name"].as_str().unwrap_or_default();
                if name.contains(&self.name) {
                    let _ = who.call_value("drive.file.trash", &json!({ "id": file["id"] }));
                }
            }
        }
        // So do the meetings that came of it, which would keep the two busy in every walk after this one.
        let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
        let now = i64::try_from(now.as_secs()).unwrap();
        let day = |days: i64| {
            let time = jiff::Timestamp::from_second(now + days * 86_400).unwrap();
            time.to_string()
        };
        for who in [&self.me, &self.other] {
            let asked = json!({ "from": day(-2), "to": day(390) });
            let found = who.call_value("calendar.event.list", &asked);
            let found = found.unwrap_or_default()["occurrences"].clone();
            for event in found.as_array().into_iter().flatten() {
                let title = event["title"].as_str().unwrap_or_default();
                if title.contains(&self.name) {
                    let event = json!({ "event": event["event"] });
                    let _ = who.call_value("calendar.event.delete", &event);
                }
            }
        }
        for who in [&self.me, &self.other] {
            let clear = |capability: &str, id: &str, remove: &str| {
                let things = who.call_value(capability, &json!({})).unwrap_or_default();
                for thing in things.as_array().into_iter().flatten() {
                    let name = thing["name"].as_str().unwrap_or_default();
                    if name.contains(&self.name) && (id == "section" || thing["role"] == "manager")
                    {
                        let gone = who.call_value(remove, &json!({ id: thing["id"] }));
                        let _ = gone.map_err(|error| eprintln!("{name} is still there: {error:?}"));
                    }
                }
            };
            clear(
                "chat.conversation.list",
                "conversation",
                "chat.conversation.delete",
            );
            clear("chat.section.list", "section", "chat.section.delete");
        }
    }
}
/// Tells the stand-in for a model, `tests/support/model-stub.mjs` at `OWS_TOUR_MODEL`, what a model answers next. False
/// where there is none.
fn script(model: &str, responses: Value) -> bool {
    let Ok(stub) = std::env::var("OWS_TOUR_MODEL") else {
        return false;
    };
    let address = Address::parse(&stub).expect("OWS_TOUR_MODEL is an address");
    let stub = Api::with_cookie(&Client::default(), address.unencrypted(), "", "en-US");
    let script = json!({ "model": model, "responses": responses });
    stub.post::<Value>("/stub/script", &script)
        .expect("the stand-in takes a script");
    true
}

fn ask(who: &Api, capability: &str, input: Value) -> Value {
    loop {
        match who.call_value(capability, &input) {
            Ok(answer) => return answer,
            // A person may only write so much in a minute, and several walks write as the same two.
            Err(error) if error.code() == "rate_limited" => {
                std::thread::sleep(Duration::from_secs(5));
            }
            Err(error) => panic!("{capability}: {error:?}"),
        }
    }
}

/// The same walk in both languages and both lights, each as a test of its own that needs a workspace that runs.
macro_rules! tours {
    ($walk:ident) => {
        #[test]
        #[ignore = "needs a workspace that runs"]
        fn light_in_chinese() {
            $walk(
                "clear:light",
                Language::Chinese,
                concat!(stringify!($walk), " zh"),
            );
        }
        #[test]
        #[ignore = "needs a workspace that runs"]
        fn dark_in_english() {
            $walk(
                "slack.emerald:dark",
                Language::English,
                concat!(stringify!($walk), " en"),
            );
        }
    };
}
use tours;

fn open(name: &str, look: &str, language: Language) -> Option<Tour> {
    let entries = vec![ows_chat::entry()];
    let mut tour = tour(name, look, language, (1280., 800.), entries)?;
    tour.wait("app chat");
    tour.click("app chat");
    Some(tour)
}

/// The same through a line of the test's own.
fn open_at(address: &str, name: &str, look: &str, language: Language) -> Tour {
    let (entries, cookie) = (vec![ows_chat::entry()], Tour::at().unwrap().1);
    let size = (1280., 800.);
    let mut tour = tour_at(address, &cookie, name, look, language, size, entries);
    tour.wait("app chat");
    tour.click("app chat");
    tour
}

/// A folder on this computer, for the files of a walk.
fn folder(mark: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("chat-tour-{mark}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A small drawing, a text and a photo, as files of the computer.
fn files(mark: &str) -> Vec<std::path::PathBuf> {
    let folder = folder(mark);
    let (picture, text) = (folder.join("plan.svg"), folder.join("notes.txt"));
    let drawn = "<svg xmlns='http://www.w3.org/2000/svg' width='320' height='180'>\
        <rect width='320' height='180' fill='#4285f4'/><circle cx='160' cy='90' r='50' fill='#fff'/></svg>";
    std::fs::write(&picture, drawn).unwrap();
    std::fs::write(&text, "The room is on the second floor.").unwrap();
    let photo = folder.join("van.png");
    std::fs::write(&photo, include_bytes!("van.png")).unwrap();
    vec![picture, text, photo]
}

#[test]
#[ignore = "needs a workspace that runs"]
fn shortcuts_in_a_conversation_and_its_window() {
    use ows_ui::{Workspace, shortcuts::Key};
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(mut tour) = open("chat-keys", "clear:dark", Language::English) else {
        return;
    };
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let name = format!("Keyboard {}", std::process::id());
    let room = ask(
        &api,
        "chat.conversation.create",
        json!({"kind":"space", "name":name, "people":[]}),
    );
    let id = &room["id"];
    tour.keys(Key::Settings.binding());
    tour.wait("settings personal");
    tour.update(|window, cx| {
        ows_ui::open(
            ows_ui::Route::of(["chat", "c", id.as_str().unwrap()]),
            window,
            cx,
        );
    });
    tour.click("field");
    tour.keys(Key::Search.binding());
    tour.wait("search-all");
    tour.keys("escape");
    tour.wait_gone("search-all");
    tour.click("field");
    tour.keys(Key::Back.binding());
    tour.wait("settings personal");
    tour.keys(Key::Forward.binding());
    tour.wait("timeline");
    tour.click("field");
    tour.keys(Key::FindChat.binding());
    tour.wait("find-words");
    tour.click("field");
    tour.write("Hello");
    tour.keys(Key::SelectAll.binding());
    tour.keys(Key::Link.binding());
    tour.wait("link-text");
    tour.keys("escape");
    tour.wait_gone("link-text");
    tour.click("field");
    tour.keys("secondary-a backspace");
    tour.keys(Key::Shortcuts.binding());
    tour.wait("keyboard-shortcuts");
    tour.shot("list");
    tour.keys("escape");
    tour.wait_gone("keyboard-shortcuts");
    tour.click("pop-out");
    tour.turn_to(1);
    tour.click("field");
    tour.keys(Key::Search.binding());
    tour.turn_to(0);
    tour.wait("search-all");
    tour.keys("escape");
    tour.wait_gone("search-all");
    tour.turn_to(1);
    tour.keys(Key::Settings.binding());
    tour.turn_to(0);
    tour.wait("settings personal");
    tour.turn_to(1);
    tour.click("field");
    tour.keys(Key::Close.binding());
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    ask(
        &api,
        "chat.conversation.delete",
        json!({"conversation": id}),
    );
}
