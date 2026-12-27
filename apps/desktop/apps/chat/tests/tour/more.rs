//! What goes around a message: copying it, finding it by its link, hearing of its thread, and the lines above a
//! conversation.

use crate::{Sample, ask, open, tours};
use ows_ui::{Language, Route};
use serde_json::json;
use std::time::Duration;

tours!(more);

fn more(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let first = sample.say(&sample.other, "Where is the *key*?");
    let first = first["id"].as_str().unwrap().to_owned();
    let gone = sample.say(&sample.other, "Under the mat");
    let gone = gone["id"].as_str().unwrap().to_owned();
    let input = json!({ "conversation": sample.room, "message": gone });
    ask(&sample.other, "chat.message.remove", input);
    let mut tour = open("chat-more", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    let asked = "message Where is the key?";
    tour.wait(asked);

    // Its text and its address go to the clipboard.
    let copied = |cx: &mut gpui::App| cx.read_from_clipboard().and_then(|item| item.text());
    tour.right_click(asked);
    tour.wait("act copy");
    tour.click("act copy");
    tour.until("the copied text", |cx| {
        copied(cx).filter(|text| text.contains("Where is the") && !text.contains("chat/c"))
    });
    tour.right_click(asked);
    tour.wait("act link");
    tour.click("act link");
    let link = tour.until("the copied link", |cx| {
        copied(cx).filter(|text| text.contains("chat/c/"))
    });
    assert!(
        link.contains(&sample.room) && link.contains(&first),
        "{link}"
    );

    // Who wrote it: their card opens where the pointer rests, and goes with it.
    let card = "card Grace Hopper";
    tour.hover("sender Grace Hopper");
    tour.wait(card);
    tour.hover("field");
    tour.wait_gone(card);
    // From one straight to another, where the pointer stays: the first card goes and the second comes.
    let own = "card Ada Lovelace";
    sample.say(&sample.me, "Not there either");
    tour.wait("sender Ada Lovelace");
    tour.hover("sender Grace Hopper");
    tour.wait(card);
    tour.hover("sender Ada Lovelace");
    tour.wait(own);
    assert!(!tour.sees(card));
    tour.hover("field");
    tour.wait_gone(own);
    // A press leaves it open, wherever the pointer goes. Beside it are the chats both are in.
    tour.click("sender Grace Hopper");
    tour.wait("act message");
    tour.hover("field");
    tour.pass(Duration::from_millis(600));
    assert!(tour.sees(card), "it was pressed for");
    // It goes with the page that names them, however one leaves that.
    let go = |tour: &mut ows_ui::tour::Tour, to: Route| {
        tour.update(|window, cx| ows_ui::open(to, window, cx));
    };
    go(&mut tour, Route::of(["chat"]));
    tour.wait_gone("sender Grace Hopper");
    tour.wait_gone(card);
    go(&mut tour, Route::of(["chat", "c", sample.room.as_str()]));
    tour.click("sender Grace Hopper");
    tour.wait("act message");
    tour.hover("field");
    tour.click("common");
    let common = format!("common {}", sample.name);
    tour.wait(&common);
    tour.pass(Duration::from_millis(400));
    tour.shot("person");
    tour.click(&common);
    tour.wait_gone(card);
    tour.wait(asked);

    // Marked as unread it waits in the list, until the conversation is opened again.
    tour.right_click(asked);
    tour.wait("act unread");
    tour.click("act unread");
    let read = |capability: &str| {
        let input = json!({ "conversation": sample.room });
        ask(&sample.me, capability, input)
    };
    tour.until("the mark", |_| {
        let room = read("chat.conversation.get");
        (room["unread"] != 0 || room["markedUnread"] == true).then_some(())
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("unread");

    // Its thread: followed by whoever answers, no longer followed, and done.
    tour.hover(asked);
    tour.click("button act thread");
    tour.wait("thread-field");
    tour.write("On the shelf");
    tour.keys("enter");
    tour.wait("follow-thread");
    let replies = || sample.message(&first)["replies"].clone();
    tour.until("the follower", |_| {
        (replies()["following"] == true).then_some(())
    });
    tour.pass(Duration::from_millis(400));
    tour.click("follow-thread");
    tour.until("the end of following", |_| {
        (replies()["following"] != true).then_some(())
    });
    tour.click("resolve-thread");
    tour.until("the end of the thread", |_| {
        replies()["resolved"].is_object().then_some(())
    });
    tour.wait_gone("resolve-thread");
    tour.shot("resolved");
    tour.click("close-thread");
    tour.wait_gone("thread");

    // A link to what is removed opens the conversation and says so.
    let link = format!("#/chat/c/{}/m/{gone}", sample.room);
    let link = Route::parse(&link, "").unwrap();
    tour.update(|window, cx| ows_ui::open(link, window, cx));
    tour.wait("banner-gone");
    tour.wait(asked);
    tour.shot("gone");
    tour.click("close-gone");
    tour.wait_gone("banner-gone");

    // Where no history is kept, a line above the conversation says how long a message stays.
    let input = json!({ "conversation": sample.room, "historyEnabled": false });
    ask(&sample.me, "chat.conversation.history.set", input);
    tour.wait("banner-history");
    tour.shot("no-history");
}
