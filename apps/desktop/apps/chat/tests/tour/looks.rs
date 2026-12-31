//! What is written has its look at once: in the field, and as it is sent.

use crate::{Sample, open, tours};
use ows_ui::{Language, tour::Tour};
use std::time::Duration;

tours!(looks);

/// The message that was sent last, once it reads so.
fn sent(tour: &mut Tour, sample: &Sample, text: &str) {
    tour.until(
        &format!("on the server: {text:?}, not {:?}", sample.last()["text"]),
        |_| (sample.last()["text"] == text).then_some(()),
    );
}

fn looks(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    sample.say(&sample.other, "Dress it up");
    let mut tour = open("chat", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    tour.wait("message Dress it up");
    tour.click("format");
    tour.wait("formats");

    // Part of a Chinese line, which has no space to begin and end a mark at.
    tour.write("\u{827e}\u{5e08}\u{5085}\u{8bf7}\u{68c0}\u{67e5}\u{6587}\u{6863}");
    tour.keys("home right right right shift-right shift-right shift-right");
    tour.click("bold");
    tour.click("underline");
    tour.shot("chinese");
    tour.click("send");
    let bold = "\u{827e}\u{5e08}\u{5085}[b][u]\u{8bf7}\u{68c0}\u{67e5}[/u][/b]\u{6587}\u{6863}";
    sent(&mut tour, &sample, bold);

    // Every look, said before it is typed and taken away again.
    for (button, words) in [
        ("bold", "Bold"),
        ("italic", "italic"),
        ("underline", "under"),
    ] {
        tour.click(button);
        tour.write(words);
        tour.click(button);
        tour.write(" ");
    }
    tour.click("strike");
    tour.write("struck");
    tour.click("strike");
    tour.write(" ");
    tour.click("color");
    tour.wait("color red");
    tour.shot("colors");
    tour.click("color red");
    tour.write("red");
    tour.click("color");
    tour.wait("color red");
    tour.click("color red");
    tour.write(" ");
    tour.click("code");
    tour.write("code");
    tour.click("code");
    tour.write(" *typed* :3d_fire: \u{1f680}");
    tour.shot("marks");

    // Enter goes on with the message, and with a list in it. The main modifier sends it.
    tour.keys("enter");
    tour.click("bullets");
    tour.write("First");
    tour.keys("enter");
    tour.write("Second");
    tour.keys("enter");
    tour.keys("enter");
    tour.click("numbers");
    tour.write("One");
    tour.keys("enter");
    tour.write("Two");
    tour.keys("enter enter");
    tour.click("quote-line");
    tour.write("Said before");
    tour.keys("enter enter");
    tour.click("code-block");
    tour.write("let a = *1*;");
    tour.keys("enter");
    tour.write("let b;");
    tour.shot("lines");
    let all = "*Bold* _italic_ [u]under[/u] ~struck~ [color=red]red[/color] `code` *typed* :3d_fire: \u{1f680}\n\
        - First\n- Second\n1. One\n2. Two\n> Said before\n```\nlet a = *1*;\nlet b;\n```";
    tour.keys("secondary-enter");
    sent(&mut tour, &sample, all);
    tour.pass(Duration::from_millis(600));
    tour.shot("sent");

    // It comes back into the field as it looks, is changed there, and the change is taken back.
    let message = tour.first("message Bold italic").unwrap();
    tour.hover(&message);
    tour.wait("more");
    tour.click("more");
    tour.click("act edit");
    tour.wait("above-field");
    tour.shot("anew");
    tour.keys("secondary-a");
    tour.keys("backspace");
    tour.keys("secondary-z");
    tour.pass(Duration::from_millis(100));
    tour.keys("left shift-right shift-right shift-right shift-right");
    tour.keys("secondary-b");
    tour.keys("secondary-enter");
    sent(&mut tour, &sample, &all.replacen("*Bold*", "Bold", 1));
    // The server can show the edit before the client has restored the previous draft.
    tour.wait_gone("above-field");

    // Words keep their look on the way over the clipboard, and what is taken back comes again.
    tour.write("one *two* three");
    tour.keys("secondary-a secondary-c end");
    tour.write(" ");
    tour.keys("secondary-v");
    tour.keys("secondary-z secondary-shift-z");
    tour.pass(Duration::from_millis(100));
    tour.shot("pasted");
    tour.click("send");
    sent(&mut tour, &sample, "one *two* three one *two* three");

    // A name and a link take a look like any word, and the link is asked for again with what it has.
    tour.write("Ask @gra");
    tour.wait("offer Grace Hopper");
    tour.keys("enter");
    tour.keys("secondary-a");
    tour.click("bold");
    // The space after the name has no look, and so neither has what follows.
    tour.keys("end");
    tour.write("in ");
    tour.click("link");
    tour.wait("link-text");
    tour.click("link-text");
    tour.write("Plan");
    tour.click("link-address");
    tour.keys("secondary-a");
    tour.write("https://example.invalid/plan");
    tour.click("confirm");
    tour.wait_gone("link-text");
    tour.keys("shift-left");
    tour.click("link");
    tour.wait("link-text");
    tour.shot("link again");
    tour.click("link-text");
    tour.keys("secondary-a");
    tour.write("The plan");
    tour.click("confirm");
    tour.wait_gone("link-text");
    tour.shot("name and link");
    tour.keys("secondary-enter");
    let named = "*Ask @Grace Hopper* in [The plan](https://example.invalid/plan)";
    sent(&mut tour, &sample, named);
    assert_eq!(sample.last()["mentions"][0]["ref"]["id"], sample.grace);

    // A long message is scrolled in the field, and what is written is seen.
    tour.click("code-block");
    for line in 1..=14 {
        tour.write(&format!("line {line}"));
        tour.keys("enter");
    }
    tour.write("the last of them is long enough to be broken, since the field is narrower than what stands in it by a word or two and more");
    tour.shot("long");
    tour.keys("secondary-a backspace");
}
