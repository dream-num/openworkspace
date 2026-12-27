//! Everything that happened, the mentions, the stars, the threads and the search.

use crate::{Sample, ask, open, tours};
use ows_ui::Language;
use serde_json::{Value, json};
use std::time::Duration;

tours!(lists);

fn lists(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let first = sample.say(&sample.other, "The *violet* folder is on your desk");
    let session: Value = sample.me.get("/workspace-api/session").unwrap();
    let workspace = &session["principal"]["workspace"]["id"];
    let input = json!({
        "conversation": sample.room, "text": "@Ada Lovelace please read it",
        "mentions": [{ "ref": {
            "kind": "person", "id": sample.ada,
            "resource": { "workspace": workspace, "type": "chat.conversation", "id": sample.room },
        }, "start": 0, "length": 13 }],
    });
    ask(&sample.other, "chat.message.send", input);
    let input = json!({ "conversation": sample.room, "message": first["id"] });
    ask(&sample.me, "chat.message.star", input);
    let input =
        json!({ "conversation": sample.room, "thread": first["id"], "text": "Violet, not blue" });
    ask(&sample.other, "chat.message.send", input);

    let mut tour = open("chat-lists", look, language).unwrap();
    tour.wait("go home");
    tour.wait(&format!("room {}", sample.name));
    // One's own agent stands first among the agents, as on the page, and leads to the conversation with it.
    tour.wait("own-agent");
    tour.shot("home");
    tour.click("own-agent");
    // The assistant's app draws it, which this walk has not. The lists stay beside it, and no browser opens.
    tour.pass(Duration::from_millis(300));
    assert!(tour.opened().is_empty() && tour.sees("own-agent"));
    // The notice of the mention comes in its own time and lies over the buttons of Home: it comes and goes first.
    tour.until("the mention", |_| {
        let mentions = ask(&sample.me, "chat.mention.list", json!({ "limit": 5 }));
        mentions.to_string().contains(&sample.room).then_some(())
    });
    tour.pass(std::time::Duration::from_secs(8));
    tour.click("only-threads");
    tour.wait(&format!("home-thread {}", sample.name));
    tour.wait_gone(&format!("room {}", sample.name));
    tour.shot("threads");
    tour.click("only-threads");
    tour.wait(&format!("room {}", sample.name));
    tour.click("only-unread");
    tour.wait(&format!("room {}", sample.name));
    tour.click("go star");
    tour.wait("found The violet folder is on your desk");
    tour.shot("starred");
    tour.click("go search");
    tour.wait("find-words");
    tour.write("violet");
    tour.keys("enter");
    tour.wait("found The violet folder is on your desk");
    tour.shot("search");
    tour.click("found The violet folder is on your desk");
    tour.wait("timeline");
    tour.wait("message The violet folder is on your desk");
    tour.pass(std::time::Duration::from_millis(500));
    tour.shot("jumped");

    // A mention counts only after the time the organization gives it to be changed.
    tour.click("go alternate_email");
    tour.wait("found @Ada Lovelace please read it");
    tour.shot("mentions");
    // It was read as the conversation was open.
    tour.click("mentions-unread");
    tour.wait_gone("found @Ada Lovelace please read it");
    tour.click("mentions-all");
    tour.wait("found @Ada Lovelace please read it");

    // The settings.
    tour.click("chat-settings");
    tour.wait("setting-receipts");
    tour.pass(std::time::Duration::from_millis(400));
    tour.shot("settings");
    let receipts = || ask(&sample.me, "chat.preference.update", json!({}))["readReceipts"].clone();
    let before = receipts();
    for _ in ["the other way", "and back"] {
        let was = receipts();
        tour.click("setting-receipts");
        tour.until("the choice about receipts", |_| {
            (receipts() != was).then_some(())
        });
    }
    assert_eq!(receipts(), before);
    tour.keys("escape");
    tour.wait_gone("setting-receipts");
}
