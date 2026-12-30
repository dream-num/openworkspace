//! What a text can look like: marks, code, quotes, lists, cells, links, names and emoji, and what the page leaves as it
//! was typed.

use super::{enter, said, still};
use crate::{Sample, ask, tours};
use ows_ui::Language;
use serde_json::json;

tours!(formats);

fn formats(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let grace = &sample.other;
    let say = |text: &str| sample.say(grace, text);
    let mut tour = enter(&sample, "chat-kind", look, language);

    say(
        "*Bold*, _italic_, [u]underlined[/u], ~struck~ and `inline code`.\n*Bold with _italic_ inside* and [color=red]red[/color], \
         [color=blue]blue[/color], [color=green]green[/color], [color=yellow]yellow[/color], [color=grey]grey[/color].",
    );
    say(
        "Before the code\n```\nfn main() {\n    println!(\"Hello\");\n    let long = \"a line that goes on and on until it is \
         wider than any message can be, so that one has to see where it ends in the card\";\n}\n```\nand after it",
    );
    say("```\nconst answer = 42;\n```");
    say("> A quote of one line\nThe answer to it");
    say("> A quote with *bold* and a second line\n> that belongs to it");
    said(&mut tour, "> A quote with bold");
    still(&mut tour, "marks");

    say(
        "Three things:\n- The first\n- The second with *bold* and a line that is long enough to go on in a second line when the window is as narrow as this one is, or so\n- The third",
    );
    say("1. One\n2. Two\n3. Three");
    say("Region\tSeats\tShare\nNorth\t120\t48 %\nSouth and the islands\t130\t52 %");
    said(&mut tour, "Region");
    still(&mut tour, "lists");

    let ada = "@Ada Lovelace";
    let person = |id: &str, start: usize, length: usize| {
        let workspace = sample.workspace();
        json!({ "ref": { "kind": "person", "id": id, "resource": {
            "workspace": workspace, "type": "chat.conversation", "id": sample.room } }, "start": start, "length": length })
    };
    let names = format!("{ada} and @Grace Hopper, please look");
    let mentions = [
        person(&sample.ada, 0, ada.len()),
        person(&sample.grace, ada.len() + 5, "@Grace Hopper".len()),
    ];
    ask(
        grace,
        "chat.message.send",
        json!({ "conversation": sample.room, "text": names, "mentions": mentions }),
    );
    let input = json!({ "conversation": sample.room, "text": "@all The doors open at nine", "everyone": true });
    ask(grace, "chat.message.send", input);
    say(
        "https://example.invalid/a/path?with=words#and-a-part and [a link with a name](https://example.invalid/plan), www.example.invalid too",
    );
    say(
        "https://example.invalid/an-address-without-any-room-to-break/that-goes-on-and-on-and-on/until-it-is-wider-than-the-message-can-be/and-then-some-more-of-it/index.html",
    );
    said(&mut tour, "https://example.invalid/an-address");
    still(&mut tour, "names");

    say("\u{1f389}");
    say("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{1f3fd}");
    say("\u{1f389}\u{1f680}\u{2764}\u{fe0f}");
    say("Well done \u{1f44d}\u{1f3fd} \u{1f1eb}\u{1f1f7} 1\u{fe0f}\u{20e3} \u{2764}\u{fe0f}");
    still(&mut tour, "emoji");

    say(
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{643}\u{645} \u{641}\u{64a} \u{627}\u{644}\u{627}\u{62c}\u{62a}\u{645}\u{627}\u{639} 12 \u{628}\u{639}\u{62f} \u{627}\u{644}\u{638}\u{647}\u{631}",
    );
    say(
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} Ada, \u{5d4}\u{5e4}\u{5d2}\u{5d9}\u{5e9}\u{5d4} \u{5d1}-10:30",
    );
    say(&"Donaudampfschifffahrtsgesellschaft".repeat(8));
    say(
        "\u{660e}\u{5929}10:30\u{5728}3\u{697c}\u{4f1a}\u{8bae}\u{5ba4}\u{5f00}kickoff\u{ff0c}\u{8bf7}\u{5e26}\u{4e0a}Q3\u{9884}\u{7b97}\u{8868}\u{3002}\u{5bf9}\u{4e86}\u{ff0c}*\u{91cd}\u{70b9}*\u{662f}API v2\u{7684}\u{53d1}\u{5e03}\u{65e5}\u{671f}\u{ff0c}_\u{4e0d}\u{662f}_\u{8bbe}\u{8ba1}\u{7a3f}\u{ff1b}\u{8be6}\u{89c1}https://example.invalid/plan\u{3002}",
    );
    still(&mut tour, "scripts");

    say(
        "# A heading\n## A smaller one\n- [ ] Open\n- [x] Done\n  - Inside\n---\n> > Twice quoted\n| a | b |\n| - | - |\n| 1 | 2 |\n$x^2$",
    );
    say("**Two stars** and __two lines__ and ~~two waves~~ and ||hidden||");
    said(&mut tour, "Two stars and");
    still(&mut tour, "typed");

    let long = (1..=60)
        .map(|line| format!("Line {line} of a message that is longer than the window."))
        .collect::<Vec<_>>();
    say(&long.join("\n"));
    said(&mut tour, "Line 1 of");
    still(&mut tour, "long");
}
