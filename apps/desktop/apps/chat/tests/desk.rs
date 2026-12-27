//! Chat's widget of the Workbench's desk, in every size, on a real workspace: `OWS_TOUR_OTHER` holds the session of
//! someone else there, who writes. See `apps/desktop/AGENTS.md`.

use ows_chat::entry;
use ows_client::{Address, Api, Client};
use ows_shell::testing::desk;
use ows_ui::{Language, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

const ID: &str = "chat.messages";
const SIZES: [(&str, Size); 5] = [
    (ID, Size::Icon),
    (ID, Size::Small),
    (ID, Size::Medium),
    (ID, Size::Large),
    (ID, Size::Xlarge),
];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];
const THUMB: &str = "\u{1f44d}";

/// One walk at a time: they are the same person, whose conversations move with each of them.
static ALONE: Mutex<()> = Mutex::new(());

/// A space of the walk alone, in which someone else says something. It is gone when the walk is over, however that ends.
struct Own {
    _alone: MutexGuard<'static, ()>,
    ada: Api,
    grace: Api,
    room: String,
}
impl Own {
    fn new() -> Option<Self> {
        let (address, cookie) = Tour::at()?;
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let other = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a file");
        let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER can be read");
        let api = |cookie: &str| {
            let address = Address::parse(&address).expect("an address").unencrypted();
            Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
        };
        let (ada, grace) = (api(&cookie), api(&other));
        let own = call(&ada, "chat.conversation.self", &json!({}));
        let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let made = json!({
            "kind": "space",
            "name": format!("Harbor {}", now.as_millis() % 1_000_000),
            "people": [own["people"][0]["id"]],
        });
        let made = call(&grace, "chat.conversation.create", &made);
        let room = made["id"].as_str().expect("a conversation").to_owned();
        Some(Self {
            _alone: alone,
            ada,
            grace,
            room,
        })
    }
    fn says(&self, text: &str) -> String {
        let input = json!({ "conversation": self.room, "text": text });
        let said = call(&self.grace, "chat.message.send", &input);
        said["id"].as_str().expect("a message").to_owned()
    }
    /// The conversation as the person at the desk has it.
    fn unread(&self) -> bool {
        let input = json!({ "conversation": self.room });
        let room = call(&self.ada, "chat.conversation.get", &input);
        room["unread"].as_i64().unwrap_or(0) > 0 || room["markedUnread"] == true
    }
    fn texts(&self) -> Vec<String> {
        let input = json!({ "conversation": self.room });
        let list = call(&self.ada, "chat.message.list", &input);
        let posts = list["messages"].as_array().cloned().unwrap_or_default();
        let posts = posts.iter().filter(|post| post["removed"].is_null());
        let texts = posts.filter_map(|post| post["text"].as_str());
        texts.map(str::to_owned).collect()
    }
    fn liked(&self, message: &str) -> bool {
        let input = json!({ "conversation": self.room, "message": message });
        let post = call(&self.ada, "chat.message.get", &input);
        let reactions = post["reactions"].as_array().cloned().unwrap_or_default();
        reactions.iter().any(|reaction| reaction["emoji"] == THUMB)
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        let input = json!({ "conversation": self.room });
        let gone = self.grace.call_value("chat.conversation.delete", &input);
        let _ = gone.map_err(|error| eprintln!("the space is still there: {error:?}"));
    }
}
fn call(who: &Api, id: &str, input: &Value) -> Value {
    who.call_value(id, input).expect("an answer")
}
fn becomes(tour: &mut Tour, what: &str, is: impl Fn() -> bool) {
    for _ in 0..40 {
        if is() {
            return;
        }
        tour.pass(Duration::from_millis(150));
    }
    tour.picture("lost");
    panic!("{what} did not come");
}

/// Every size on a desk of six columns, of four, and of the small square places.
#[test]
#[ignore = "needs a workspace that runs"]
fn every_size() {
    let own = (std::env::var("OWS_SAMPLE").is_err())
        .then(Own::new)
        .flatten();
    if let Some(own) = &own {
        own.says("The crane is booked for Monday morning.");
        own.says("Can you confirm the crew for the first shift, and who has the keys to the site?");
    }
    for (name, look, language) in LOOKS {
        for (width, columns) in [(1160., "wide"), (800., "four"), (366., "small")] {
            let title = format!("{name}-{columns}");
            let Some(mut tour) = desk(&title, look, language, width, vec![entry()], &SIZES) else {
                return;
            };
            tour.wait(if columns == "wide" {
                "chat-desk-list-0"
            } else {
                "chat-desk-other-0"
            });
            // The faces and the pictures come by themselves.
            tour.pass(Duration::from_millis(1800));
            tour.hover("chat.messages small");
            tour.shot("sizes");
        }
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_reply_where_it_stands() {
    let Some(own) = Own::new() else { return };
    let asked = own.says("Can you confirm the crew?");
    let size = [(ID, Size::Small)];
    let Some(mut tour) = desk(
        "small",
        "clear:light",
        Language::English,
        1160.,
        vec![entry()],
        &size,
    ) else {
        return;
    };
    tour.wait("write");
    tour.pass(Duration::from_millis(600));
    // The thumb stays beside the words for a while, and can be taken back.
    tour.hover("chat-desk-bubble");
    tour.shot("quick");
    tour.click("chat-desk-like");
    becomes(&mut tour, "the thumb", || own.liked(&asked));
    tour.wait("toast-action");
    assert!(!own.unread(), "a message with a thumb is read");
    tour.shot("liked");
    tour.click("toast-action");
    becomes(&mut tour, "no thumb", || !own.liked(&asked));
    becomes(&mut tour, "unread again", || own.unread());

    // An answer is said at once. Taken back, it stands in the line again.
    tour.pass(Duration::from_millis(400));
    tour.click("write");
    tour.write("Yes, six people.");
    tour.shot("written");
    tour.keys("enter");
    becomes(&mut tour, "the answer", || {
        own.texts().iter().any(|text| text == "Yes, six people.")
    });
    tour.wait("toast-action");
    assert!(!own.unread(), "an answered message is read");
    tour.shot("answered");
    tour.click("toast-action");
    becomes(&mut tour, "no answer", || {
        own.texts().iter().all(|text| text != "Yes, six people.")
    });
    becomes(&mut tour, "unread again", || own.unread());
    tour.pass(Duration::from_millis(400));
    tour.shot("taken-back");
    tour.keys("end");
    tour.write(" At seven.");
    tour.keys("enter");
    becomes(&mut tour, "the better answer", || {
        own.texts()
            .iter()
            .any(|text| text == "Yes, six people. At seven.")
    });
}

#[test]
#[ignore = "needs a workspace that runs"]
fn one_of_a_row() {
    let Some(own) = Own::new() else { return };
    own.says("The crane is here.");
    let size = [(ID, Size::Medium)];
    let Some(mut tour) = desk(
        "medium",
        "clear:light",
        Language::English,
        1160.,
        vec![entry()],
        &size,
    ) else {
        return;
    };
    tour.wait("chat-desk-bubble-0");
    tour.pass(Duration::from_millis(600));
    tour.hover("chat-desk-bubble-0");
    tour.shot("row");
    tour.click("chat-desk-tick-0");
    becomes(&mut tour, "read", || !own.unread());
    tour.click("toast-action");
    becomes(&mut tour, "unread again", || own.unread());
    tour.pass(Duration::from_millis(500));

    // The face opens the card of whoever wrote, and the desk stays.
    let face = format!("chat-desk-face {}", own.room);
    tour.hover(&face);
    tour.wait("card Grace Hopper");
    tour.click(&face);
    tour.pass(Duration::from_millis(600));
    assert!(tour.sees("card Grace Hopper") && tour.sees("bench"));
    tour.shot("card");
    tour.keys("escape");
    tour.wait_gone("card Grace Hopper");

    tour.click("chat-desk-bubble-0");
    tour.wait("write");
    tour.shot("answer");
    // Escape goes back to everyone, and the keyboard to the bubble.
    tour.keys("escape");
    tour.wait("chat-desk-bubble-0");
    tour.keys("enter");
    tour.wait("write");
    tour.write("On my way.");
    tour.click("write-send");
    becomes(&mut tour, "the answer", || {
        own.texts().iter().any(|text| text == "On my way.")
    });
    tour.shot("answered");
    // After a while the next one takes the place.
    tour.wait("chat-desk-bubble-0");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_conversation_carried_on() {
    let Some(own) = Own::new() else { return };
    own.says("The crane is here.");
    let size = [(ID, Size::Xlarge)];
    let Some(mut tour) = desk(
        "xlarge",
        "clear:light",
        Language::English,
        1160.,
        vec![entry()],
        &size,
    ) else {
        return;
    };
    tour.wait("chat-desk-list-0");
    tour.pass(Duration::from_millis(600));
    tour.click("write");
    tour.write("Good. We start at seven.");
    tour.keys("enter");
    becomes(&mut tour, "the answer", || {
        let texts = own.texts();
        texts.iter().any(|text| text == "Good. We start at seven.")
    });
    // What comes meanwhile is there without a word.
    own.says("Then I will open the gate at half past six.");
    tour.pass(Duration::from_millis(1500));
    tour.shot("talk");
    tour.click("chat-desk-mark");
    becomes(&mut tour, "read", || !own.unread());
    tour.click("chat-desk-list-1");
    tour.pass(Duration::from_millis(800));
    tour.shot("another");
    tour.click("chat-desk-list-0");
    tour.pass(Duration::from_millis(300));
    tour.click("chat-desk-who");
    let page = |tour: &mut Tour| {
        tour.pass(Duration::from_millis(1500));
        !tour.sees("bench")
    };
    assert!(page(&mut tour), "the head leads to the conversation");
    tour.shot("opened");
}
