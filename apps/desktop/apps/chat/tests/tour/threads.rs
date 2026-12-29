//! The thread beside a conversation: a short one begins at the top with the message it is about, and a long one opens
//! where it was left.

use crate::{Sample, ask, open, tours};
use gpui::px;
use ows_ui::{Language, Route};
use serde_json::json;
use std::time::Duration;

tours!(threads);

/// More replies than the workspace answers with at once.
const MANY: usize = 70;

fn threads(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let begin = |text: &str| {
        let said = sample.say(&sample.other, text);
        said["id"].as_str().unwrap().to_owned()
    };
    let (short, long) = (begin("Who has the keys?"), begin("What is on the list?"));
    let reply = |thread: &str, number: usize, text: &str| {
        let who = if number.is_multiple_of(3) {
            &sample.me
        } else {
            &sample.other
        };
        let input = json!({ "conversation": sample.room, "thread": thread, "text": text });
        let said = ask(who, "chat.message.send", input);
        said["id"].as_str().unwrap().to_owned()
    };
    reply(&short, 1, "I do");
    reply(&short, 2, "Both of them");
    let all: Vec<String> = (1..=MANY)
        .map(|number| reply(&long, number, &format!("Thing {number}")))
        .collect();
    let route = |rest: &str| {
        let to = format!("#/chat/c/{}/t/{rest}", sample.room);
        Route::parse(&to, "").unwrap()
    };

    // Short: from the top on, without the name of a day, and the count goes up as a reply comes.
    let mut tour = open("chat-threads", look, language).unwrap();
    let to = route(&short);
    tour.update(|window, cx| ows_ui::open(to, window, cx));
    let count = tour.wait("thread-count 2");
    let place = tour.wait("timeline");
    assert!(count.top() < place.top() + px(130.), "{count:?} {place:?}");
    let first = tour.wait("message I do");
    assert!(first.top() > count.top() && first.top() < count.top() + px(50.));
    tour.pass(Duration::from_millis(600));
    tour.shot("short");
    reply(&short, 1, "They are in the van");
    tour.wait("message They are in the van");
    assert_eq!(tour.wait("thread-count 3").top(), count.top());
    tour.shot("one-more");

    // Long: at its end, and what is new is followed.
    let to = route(&long);
    tour.update(|window, cx| ows_ui::open(to, window, cx));
    tour.wait(&format!("message Thing {MANY}"));
    tour.pass(Duration::from_millis(600));
    assert!(!tour.sees(&format!("thread-count {MANY}")));
    assert!(!tour.sees("latest"));
    tour.shot("long");
    reply(&long, 1, "One more thing");
    tour.wait("message One more thing");
    tour.until("the reply to be read", |_| {
        let input = json!({ "conversation": sample.room, "message": long });
        let root = ask(&sample.me, "chat.message.get", input);
        (root["replies"]["unread"].as_i64().unwrap_or(0) == 0).then_some(())
    });

    // Up through all of it: older replies come, down to the message it is about.
    let mut steps = 0;
    while !tour.sees(&format!("thread-count {}", MANY + 1)) {
        tour.scroll("timeline", -700.);
        tour.pass(Duration::from_millis(60));
        steps += 1;
        assert!(steps < 200, "the beginning did not come");
    }
    tour.wait("message Thing 1");
    tour.wait("latest");
    tour.shot("beginning");
    // What comes meanwhile pulls nobody away, and is counted as new.
    reply(&long, 1, "And the last");
    tour.wait("missed 1");
    tour.wait(&format!("thread-count {}", MANY + 2));
    tour.click("latest");
    tour.wait("message And the last");
    tour.wait_gone("latest");
    let reacted = |reply: &serde_json::Value| {
        let reactions = reply["reactions"].as_array();
        reactions.is_some_and(|reactions| !reactions.is_empty())
    };
    assert!(
        !sample.replies(&long).iter().any(reacted) && !reacted(&sample.message(&all[8])),
        "the click went to the message below the button as well"
    );

    // A link leads to one reply far back.
    let to = route(&short);
    tour.update(|window, cx| ows_ui::open(to, window, cx));
    tour.wait("thread-count 3");
    let to = route(&format!("{long}/m/{}", all[4]));
    tour.update(|window, cx| ows_ui::open(to, window, cx));
    tour.wait("message Thing 5");
    tour.wait("latest");
    tour.pass(Duration::from_millis(600));
    tour.shot("led-back");

    // Among all threads those that name the person, and those that wait for their answer.
    let named = json!({
        "conversation": sample.room, "thread": short, "text": "@Ada Lovelace can you bring them?",
        "mentions": [{ "ref": {
            "kind": "person", "id": sample.ada,
            "resource": { "workspace": sample.workspace(), "type": "chat.conversation", "id": sample.room },
        }, "start": 0, "length": 13 }],
    });
    ask(&sample.other, "chat.message.send", named);
    tour.click("close-thread");
    tour.wait_gone("close-thread");
    tour.click("tool-threads");
    let (keys, list) = ("found Who has the keys?", "found What is on the list?");
    tour.wait(keys);
    tour.wait(list);
    tour.click("threads-mentions");
    tour.wait_gone(list);
    tour.wait(keys);
    tour.shot("mentions-me");
    tour.click("threads-awaiting");
    tour.wait(keys);
    tour.shot("awaiting");
    reply(&short, 3, "On my way");
    tour.wait_gone(keys);
    tour.shot("answered");
    tour.click("threads-all");
    tour.wait(keys);
    tour.wait(list);
}
