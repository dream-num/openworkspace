//! How messages look: the panel in the settings, each preset in a conversation, one's own mix, and an organization
//! that decides for its people.

use crate::{Sample, ask, open, tours};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

tours!(styled);

fn panel(tour: &mut Tour) {
    tour.click("chat-settings");
    tour.wait("settings-chat");
    tour.click("settings-chat");
    tour.wait("style-panel");
    tour.pass(Duration::from_millis(400));
}
fn close(tour: &mut Tour) {
    tour.keys("escape");
    tour.wait_gone("style-panel");
    tour.pass(Duration::from_millis(300));
}

fn styled(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let style = || ask(&sample.me, "chat.style.get", json!({}));
    let unset = || {
        ask(
            &sample.me,
            "chat.style.policy.update",
            json!({ "reset": true, "personal": null }),
        );
        ask(&sample.me, "chat.style.update", json!({ "reset": true }));
    };
    unset();
    // Where nobody chose, the workspace's own look says how messages stand. The walk begins with bubbles.
    let begins = json!({ "preset": "google" });
    ask(&sample.me, "chat.style.policy.update", begins);
    let plan = "The launch plan is ready for review. It has the dates of all three teams, the open questions, and \
                who answers which of them until Friday.";
    sample.say(&sample.other, plan);
    let dates = sample.say(&sample.other, "Could you check the dates on page 3?");
    sample.say(&sample.me, "On it.");
    sample.say(&sample.me, "You will have it by noon.");
    let answer = json!({ "conversation": sample.room, "text": "Page 3 is right, page 4 is not",
        "quote": dates["id"] });
    ask(&sample.me, "chat.message.send", answer);
    let react =
        json!({ "conversation": sample.room, "message": dates["id"], "emoji": "\u{1f44d}" });
    ask(&sample.me, "chat.reaction.add", react);
    sample.say(&sample.other, "Thank you!");

    let mut tour = open("chat-style", look, language).unwrap();
    // High enough for the whole panel.
    tour.resize(1280., 960.);
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    let (theirs, mine) = (
        "message Could you check the dates on page 3?",
        "message On it.",
    );
    tour.wait(theirs);
    // Pointed at, each message has its buttons where the style puts them.
    let look_at = |tour: &mut Tour, name: &str| {
        for (at, of) in [(theirs, "theirs"), (mine, "mine")] {
            tour.hover(at);
            tour.wait("more");
            tour.pass(Duration::from_millis(400));
            tour.shot(&format!("{name}-{of}"));
        }
        let (theirs, mine) = (tour.wait(theirs), tour.wait(mine));
        let tools = tour.wait("more");
        (theirs, mine, tools)
    };
    let (other, own, tools) = look_at(&mut tour, "google");
    assert!(
        own.left() > other.right(),
        "one's own stand at the end: {own:?} {other:?}"
    );
    assert!(
        tools.bottom() < own.bottom(),
        "the buttons stand above: {tools:?}"
    );

    panel(&mut tour);
    tour.shot("panel-google");
    tour.wait_gone("own neutral");
    tour.click("style custom");
    tour.wait("own neutral");
    assert_eq!(style()["chosen"], false);
    tour.click("style slack");
    tour.wait_gone("own neutral");
    tour.until("Slack's look on the server", |_| {
        (style()["preset"] == "slack").then_some(())
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("panel-slack");
    close(&mut tour);
    let (other, own, tools) = look_at(&mut tour, "slack");
    assert_eq!(own.left(), other.left(), "everyone stands at the start");
    assert!(
        tools.left() > own.right(),
        "the buttons stand at the end of the row: {tools:?}"
    );

    panel(&mut tour);
    tour.click("style lark");
    tour.until("Lark's look on the server", |_| {
        (style()["preset"] == "lark").then_some(())
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("panel-lark");
    close(&mut tour);
    // The time of whichever message is looked at stands over the first one of its row.
    let (other, own, tools) = look_at(&mut tour, "lark");
    assert_eq!(own.left(), other.left());
    assert!(
        tools.left() > own.left() && tools.bottom() <= own.bottom(),
        "{tools:?} {own:?}"
    );
    tour.wait("time");

    // One's own mix is what differs from every preset. What cannot go together gives way.
    panel(&mut tour);
    tour.wait_gone("own neutral");
    tour.click("style custom");
    tour.wait("own neutral");
    tour.click("own neutral");
    tour.click("is end");
    tour.until("a mix on the server", |_| {
        let style: Value = style();
        (style["preset"] == "custom" && style["style"]["menu"] == "above").then_some(())
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("panel-custom");
    close(&mut tour);
    look_at(&mut tour, "custom");

    // The organization decides. What the person chose is kept, and shows that it is.
    panel(&mut tour);
    tour.wait("own neutral");
    ask(
        &sample.me,
        "chat.style.policy.update",
        json!({ "personal": false }),
    );
    tour.wait("style-locked");
    tour.wait_gone("own neutral");
    tour.pass(Duration::from_millis(400));
    tour.shot("panel-locked");
    ask(
        &sample.me,
        "chat.style.policy.update",
        json!({ "personal": null }),
    );
    tour.wait_gone("style-locked");
    // Restoring a custom style expands the panel. Longer labels can put the reset button below the fold.
    tour.scroll("own neutral", 320.);
    tour.wait("from person");
    tour.click("reset-style");
    tour.wait_gone("own neutral");
    tour.until("the default again", |_| {
        (style()["chosen"] == false).then_some(())
    });
    close(&mut tour);
    tour.wait(mine);
    unset();
}
