//! The emoji that the page draws itself: alone and large, in a line, under a message, on the bar over it, in the picker
//! and in the list a colon opens. Each is seen in three moments of its motion, and once it stands still.

use super::{enter, said, still};
use crate::{Sample, ask, tours};
use gpui::point;
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

tours!(moving);

const ALL: [&str; 24] = [
    "\u{1f44d}",
    "\u{2764}\u{fe0f}",
    "\u{1f602}",
    "\u{1f389}",
    "\u{1f525}",
    "\u{1f60d}",
    "\u{1f680}",
    "\u{1f440}",
    "\u{2b50}",
    "\u{1f600}",
    "\u{1f609}",
    "\u{1f60e}",
    "\u{1f62e}",
    "\u{1f622}",
    "\u{1f621}",
    "\u{1f4a1}",
    "\u{2705}",
    "\u{1f44b}",
    "\u{1f44f}",
    "\u{1f64c}",
    "\u{2728}",
    "\u{1f4af}",
    "\u{1f3af}",
    "\u{1f973}",
];

/// Three pictures a third of a second of the client's time apart.
fn moments(tour: &mut Tour, shot: &str) {
    for moment in ["first", "second", "third"] {
        tour.picture(&format!("{shot}-{moment}"));
        tour.pass(Duration::from_millis(130));
    }
}

fn moving(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let grace = &sample.other;
    // The words stand in bubbles, whatever look the workspace has.
    let bubbles = json!({ "preset": "google" });
    ask(&sample.me, "chat.style.update", bubbles);
    for alone in ["\u{1f389}", "\u{1f44b}", "\u{1f622}"] {
        sample.say(grace, alone);
    }
    let line = format!("All of them: {}", ALL.concat());
    sample.say(grace, &line);
    let sent = sample.say(grace, "Seen \u{1f680}, *well* \u{1f44f}\u{1f3fd} done")["id"].clone();
    for emoji in ["\u{1f44d}", "\u{1f525}", "\u{1f3af}", "\u{1f64f}"] {
        let react = json!({ "conversation": sample.room, "message": sent, "emoji": emoji });
        ask(grace, "chat.reaction.add", react);
    }
    let mut tour = enter(&sample, "chat-kind", look, language);
    said(&mut tour, "Seen");
    moments(&mut tour, "moving");
    tour.pass(Duration::from_secs(4));
    still(&mut tour, "moving-still");

    // As long as the mouse is on its button, one goes on.
    tour.hover("reaction \u{1f525}");
    tour.pass(Duration::from_millis(2000));
    moments(&mut tour, "moving-reaction");
    let quick = tour.first("quick ").expect("the bar has some emoji");
    tour.hover(&quick);
    tour.pass(Duration::from_millis(300));
    tour.picture("moving-bar");

    // What is copied has the emoji, not the room it is drawn over.
    let message = tour.first("message All of them").unwrap();
    let place = tour.wait(&message);
    // The words begin within the bubble, on its one line. The bar of the message below lies over them until the mouse
    // has left it.
    tour.hover("composer");
    tour.pass(Duration::from_millis(300));
    let from = point(place.left() + gpui::px(13.), place.center().y);
    let to = point(place.right() - gpui::px(4.), place.center().y);
    tour.drag_between(from, to, |_| {});
    tour.picture("moving-chosen");
    tour.keys("secondary-c");
    let copied = tour.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(line.as_str()));

    tour.click("emoji");
    tour.wait("emoji \u{1f389}");
    moments(&mut tour, "moving-picker");
    tour.keys("escape");
    tour.wait_gone("emoji \u{1f389}");
    tour.click("field");
    tour.write(":rocket");
    tour.wait("offer \u{1f680}");
    tour.picture("moving-offers");
    ask(&sample.me, "chat.style.update", json!({ "reset": true }));
}
