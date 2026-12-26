//! What one does with a message, with the mouse and by the keyboard, and what stands beside it meanwhile.

use super::{enter, made::id_of, said, still};
use crate::{Sample, ask, tours};
use ows_ui::Language;
use serde_json::json;

tours!(acts);

fn acts(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let (ada, grace) = (&sample.me, &sample.other);
    let react = |who, message: &str, emoji: &str| {
        let input = json!({ "conversation": sample.room, "message": message, "emoji": emoji });
        ask(who, "chat.reaction.add", input);
    };
    let first = id_of(&sample.say(grace, "The hall is ours from nine"));
    sample.say(grace, "And the stage from ten");
    let own = id_of(&sample.say(ada, "I bring the microphones"));
    sample.say(ada, "And two spare cables");
    let mut tour = enter(&sample, "chat-kind", look, language);
    said(&mut tour, "And two spare cables");

    // The buttons over a message, and the time beside one that follows another.
    tour.hover("message And the stage from ten");
    tour.wait("more");
    still(&mut tour, "act-bar");
    tour.hover("message And two spare cables");
    tour.wait("button act edit");
    still(&mut tour, "act-bar-own");

    // Who reacted.
    react(ada, &first, "\u{1f44d}");
    react(grace, &first, "\u{1f44d}");
    react(grace, &first, "\u{1f680}");
    tour.wait("reaction \u{1f680}");
    tour.hover("reaction \u{1f44d}");
    tour.pass(std::time::Duration::from_millis(900));
    still(&mut tour, "act-reacted");

    // What can be done with somebody else's message, and with one's own.
    tour.right_click("message The hall is ours from nine");
    tour.wait("act readers");
    still(&mut tour, "act-menu");
    tour.keys("escape");
    tour.wait_gone("act readers");
    tour.right_click("message I bring the microphones");
    tour.wait("act edit");
    still(&mut tour, "act-menu-own");
    tour.keys("escape");
    tour.wait_gone("act edit");

    // The same by the keyboard: Tab goes from message to message, and Enter opens the menu there.
    tour.click("field");
    tour.keys("shift-tab");
    let mut steps = 0;
    let mut opened = false;
    while !opened {
        tour.keys("enter");
        tour.pass(std::time::Duration::from_millis(200));
        opened = tour.sees("act react");
        if !opened {
            tour.keys("shift-tab");
        }
        steps += 1;
        assert!(steps < 12, "no message is reached by Tab");
    }
    still(&mut tour, "act-keys-menu");
    tour.click("act react");
    tour.wait("emoji-picker");
    still(&mut tour, "act-keys-emoji");
    tour.keys("escape");
    tour.wait_gone("emoji-picker");

    // A quote leads to what it quotes.
    for number in 1..=24 {
        sample.say(grace, &format!("Line {number} of the plan"));
    }
    let quoted = json!({ "conversation": sample.room, "text": "This one, please", "quote": own });
    ask(grace, "chat.message.send", quoted);
    said(&mut tour, "This one, please");
    still(&mut tour, "act-quote");
    tour.click("quote I bring the microphones");
    tour.wait("message I bring the microphones");
    tour.wait("latest");
    still(&mut tour, "act-led");

    // What arrives while one reads further up does not move what one reads, and is told of.
    sample.say(grace, "Something new at the end");
    tour.pass(std::time::Duration::from_millis(1500));
    tour.wait("missed 1");
    assert!(tour.sees("message I bring the microphones"));
    still(&mut tour, "act-away");
    tour.click("latest");
    said(&mut tour, "Something new at the end");

    // Changed and taken away, by whoever wrote it and by whoever looks after the space.
    let edited =
        json!({ "conversation": sample.room, "message": own, "text": "I bring four microphones" });
    ask(ada, "chat.message.edit", edited);
    let gone = id_of(&sample.say(grace, "Not for here"));
    said(&mut tour, "Not for here");
    ask(
        grace,
        "chat.message.remove",
        json!({ "conversation": sample.room, "message": gone }),
    );
    let other = id_of(&sample.say(grace, "Nor this"));
    said(&mut tour, "Nor this");
    ask(
        ada,
        "chat.message.remove",
        json!({ "conversation": sample.room, "message": other }),
    );
    let changed = id_of(&sample.say(grace, "At nine"));
    let edited =
        json!({ "conversation": sample.room, "message": changed, "text": "At half past nine" });
    ask(grace, "chat.message.edit", edited);
    said(&mut tour, "At half past nine");
    tour.wait_gone("message Nor this");
    still(&mut tour, "act-changed");
}
