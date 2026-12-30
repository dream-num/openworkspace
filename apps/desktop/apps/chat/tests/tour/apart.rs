//! A conversation in a window of its own, a panel that takes the whole width, and what is asked of Copilot.

use crate::{Sample, ask, open, tours};
use gpui::App;
use ows_ui::{Language, Workspace};
use serde_json::{Value, json};
use std::time::Duration;

tours!(apart);

fn apart(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let first = sample.say(&sample.other, "Is the van loaded?");
    let mut tour = open("chat-apart", look, language).unwrap();

    // Copilot is asked about what is unread, from the list of what happened last.
    let line = format!("room {}", sample.name);
    tour.wait(&line);
    tour.hover(&line);
    tour.pass(Duration::from_millis(400));
    tour.shot("ask-unread");
    tour.opened();
    tour.click(&format!("ask {}", sample.name));
    let opened = tour.opened();
    let asked = |link: &String| link.contains("#/copilot?new=1&unread=");
    assert!(opened.iter().any(asked), "{opened:?}");

    let room = format!("room {}", sample.name);
    tour.click(&room);
    tour.wait("message Is the van loaded?");

    // A panel takes the conversation's place, and gives it back.
    tour.click("tool-members");
    tour.wait("grow-panel");
    tour.click("grow-panel");
    tour.wait_gone("composer");
    tour.pass(Duration::from_millis(400));
    tour.shot("wide");
    tour.click("grow-panel");
    tour.wait("composer");
    tour.click("close-panel");
    tour.wait_gone("panel");

    // In a window of its own the conversation goes on as it does here, and the client shows the others.
    tour.click("pop-out");
    tour.wait_gone("composer");
    tour.turn_to(1);
    tour.wait("message Is the van loaded?");
    tour.click("field");
    tour.write("Almost");
    tour.keys("enter");
    tour.until("the answer on the server", |_| {
        (sample.last()["text"] == "Almost").then_some(())
    });
    tour.wait("message Almost");
    tour.pass(Duration::from_millis(600));
    tour.shot("window");

    // A thread of it opens in the same window.
    let id = first["id"].as_str().unwrap();
    let answer =
        json!({ "conversation": sample.room, "text": "The chairs are missing", "thread": id });
    ask(&sample.other, "chat.message.send", answer);
    let thread = "replies 1";
    tour.wait(thread);
    tour.click(thread);
    tour.wait("message The chairs are missing");
    tour.pass(Duration::from_millis(400));
    tour.shot("window-thread");

    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));

    // A double click in a list takes a conversation out at once, and the client is left with its list.
    tour.wait(&line);
    tour.double_click(&line);
    tour.wait(&line);
    tour.wait_gone("composer");
    tour.turn_to(1);
    tour.wait("message Almost");
    tour.keys("secondary-w");
    tour.turn_to(0);
    tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
    tour.double_click(&room);
    tour.turn_to(1);
    tour.wait("message Almost");
    // Asked for again, it is the same window.
    tour.turn_to(0);
    tour.wait_gone("composer");
    tour.double_click(&room);
    tour.pass(Duration::from_millis(400));
    assert_eq!(tour.update(|_, cx| cx.windows().len()), 2);
    tour.shot("list");

    // Both windows can have the conversation, and then they have one draft: it is gone from both once it was sent.
    let name = format!("chat.draft/{}/", sample.room);
    let kept = |cx: &mut App| Workspace::of(cx).own::<Value>(&name);
    tour.click(&room);
    tour.wait("message Almost");
    tour.click("field");
    tour.write("One more thing");
    tour.until("the draft", |cx| {
        kept(cx).filter(|draft| draft["text"] == "One more thing")
    });
    tour.turn_to(1);
    tour.pass(Duration::from_millis(400));
    tour.shot("same-draft");
    tour.click("field");
    tour.keys("enter");
    tour.wait("message One more thing");
    tour.turn_to(0);
    tour.wait("message One more thing");
    tour.pass(Duration::from_millis(600));
    tour.shot("no-draft");
    tour.double_click(&room);
    tour.turn_to(0);
    tour.wait_gone("composer");
    assert_eq!(tour.update(|_, cx| kept(cx)), None);
}
