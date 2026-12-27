//! Who has read a message: the count at it, and the list of those who did and of those who did not yet.

use crate::{Sample, ask, open, tours};
use ows_ui::Language;
use serde_json::json;
use std::time::Duration;

tours!(readers);

fn readers(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let mut people = vec![];
    for word in ["Arjun", "Tessa", "Leah", "Eli", "Alex", "Priya", "Bob"] {
        let named = json!({ "query": word, "kinds": ["member"] });
        let found = ask(&sample.me, "chat.recipient.search", named);
        people.extend(found["results"][0]["id"].as_str().map(str::to_owned));
    }
    let more = json!({ "conversation": sample.room, "people": people });
    ask(&sample.me, "chat.member.add", more);
    sample.say(&sample.other, "Shall we meet at ten?");
    let mine = sample.say(&sample.me, "Ten is fine");
    let mut tour = open("chat-readers", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("message Ten is fine");
    tour.wait("readers 0");
    tour.shot("none");
    let read = json!({ "conversation": sample.room, "message": mine["id"] });
    ask(&sample.other, "chat.read.mark", read);
    tour.wait("readers 1");

    tour.click("readers 1");
    tour.wait("reader Grace Hopper");
    tour.pass(Duration::from_millis(500));
    let (list, beside) = (tour.wait("readers-list"), tour.wait("readers 1"));
    assert!(list.right() < beside.left(), "it stands beside the count");
    tour.shot("read");
    // Their card stands beside the list, which it does not hide and which a press on the card leaves open.
    tour.hover("reader Grace Hopper");
    let card = tour.wait("card Grace Hopper");
    assert!(!card.intersects(&list), "{card:?} hides {list:?}");
    tour.pass(Duration::from_millis(400));
    tour.shot("card");
    tour.click("common");
    let common = format!("common {}", sample.name);
    tour.wait(&common);
    // Escape takes one after the other: the chats, the card, and only then the list.
    tour.keys("escape");
    tour.wait_gone(&common);
    tour.keys("escape");
    tour.wait_gone("card Grace Hopper");
    assert!(tour.sees("readers-list"));
    tour.click("readers-unread");
    tour.wait_gone("reader Grace Hopper");
    tour.pass(Duration::from_millis(500));
    assert_eq!(tour.wait("readers-list").size, list.size);
    tour.shot("unread");
    tour.keys("escape");
    tour.wait_gone("readers-list");

    // Without room beside the count it stands under or over it.
    tour.resize(760., 640.);
    tour.pass(Duration::from_millis(600));
    tour.wait("readers 1");
    tour.click("readers 1");
    tour.wait("reader Grace Hopper");
    tour.pass(Duration::from_millis(500));
    tour.shot("tight");
    tour.click("reader Grace Hopper");
    tour.wait_gone("readers-list");
    tour.wait("room-title");
    tour.pass(Duration::from_millis(600));
    tour.shot("reached");
}
