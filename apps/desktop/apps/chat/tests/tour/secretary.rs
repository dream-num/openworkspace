//! One's own secretary, asked in a conversation: what it prepares is seen by nobody else until it is sent.
//!
//! It needs a workspace with the assistant, where a model answers `When do we sail`, `invitation card`,
//! `newsletter card` and `Thank them`, as below. Where that is
//! `tests/support/model-stub.mjs`, at `OWS_TOUR_MODEL`, the walk tells it the answers.

use crate::{
    Sample, ask,
    kinds::made::{Maker, id_of},
    leave, open, script, tours,
};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

tours!(secretary);

fn secretary(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let own = sample.me.call_value("copilot.agent.get", &json!({}));
    let own = own.unwrap_or_default();
    let (Some(name), Some(own_id)) = (own["name"].as_str(), own["id"].as_str()) else {
        return;
    };
    let card = json!({
        "title": "Harbour tour",
        "lead": "Come and see the harbour from the water.",
        "points": [
            { "label": "When", "detail": "Thursday at 14:00, for two hours" },
            { "label": "Where", "detail": "The pier behind the station" },
            { "label": "Bring", "detail": "A warm coat, even in summer" },
        ],
        "resources": [0, 1],
    });
    let news = json!({
        "title": "News of the harbour",
        "lead": "What the crew wrote this month.",
        "points": [{ "label": "Read", "detail": "The plan first, then the numbers behind it" }],
        "resources": [0, 1],
    });
    // A model is told what was said before as well: what is asked last is looked for first.
    script(
        "gpt-4.1",
        json!([
            { "promptIncludes": "Thank them", "text": "Thank you all for coming." },
            { "promptIncludes": "newsletter card", "text": news.to_string() },
            { "promptIncludes": "invitation card", "text": card.to_string() },
            { "promptIncludes": "When do we sail", "text": "We sail on Thursday at 14:00.", "delayMs": 700 },
        ]),
    );
    let allow = json!({ "conversation": sample.room, "settings": { "personalSecretaries": true } });
    ask(&sample.me, "chat.conversation.update", allow);
    let mut tour = open("chat-secretary", look, language).unwrap();
    let room = format!("room {}", sample.name);
    tour.wait(&room);
    tour.click(&room);
    let asks = |tour: &mut Tour, words: &str| {
        tour.click("field");
        tour.write(&format!("@{}", &name[..3]));
        tour.wait(&format!("offer {name}"));
        tour.keys("enter");
        tour.write(words);
        tour.keys("enter");
    };
    let says = |tour: &mut Tour, words: &str| {
        asks(tour, words);
        tour.wait("draft-review");
        tour.pass(Duration::from_millis(500));
    };

    // While it is at it there are dots beside its face. What they open is the assistant's own (`app/tests/at_work.rs`).
    asks(&mut tour, "When do we sail");
    tour.wait("secretary-works");
    tour.wait("secretary-received");
    tour.shot("asked");
    // Only the person who asked sees what was prepared.
    tour.wait("draft-review");
    tour.wait_gone("secretary-works");
    tour.shot("draft");
    let list = json!({ "conversation": sample.room });
    let seen = ask(&sample.other, "chat.message.list", list);
    assert!(!seen.to_string().contains("Thursday"), "{seen}");
    tour.click("draft-send");
    tour.wait("message We sail on Thursday at 14:00.");
    tour.wait_gone("draft-review");
    // It goes out in the name of the secretary, who says whose it is.
    assert_eq!(sample.last()["sender"]["id"], own_id);
    tour.shot("sent");

    // A poll that was prepared waits, wherever one goes meanwhile.
    says(
        &mut tour,
        "Create a poll: \"Which day?\" options: Tuesday, Thursday",
    );
    tour.shot("poll-draft");
    for number in 1..=14 {
        sample.say(&sample.other, &format!("Another thing, number {number}"));
    }
    tour.wait("message Another thing, number 14");
    tour.wait("draft-waits");
    tour.shot("waits");
    leave(&mut tour);
    tour.wait(&format!("draft-in {}", sample.name));
    tour.shot("marked");
    tour.click(&format!("draft-in {}", sample.name));
    tour.wait("draft-review");
    tour.pass(Duration::from_millis(500));
    tour.click("draft-send");
    tour.wait("poll Which day?");
    tour.pass(Duration::from_millis(500));
    tour.shot("poll");

    // An invitation is set as one card, with the cover of the site it leads to and the way to its form.
    let maker = Maker::new(&sample);
    let site = json!({ "name": maker.named("Site"), "template": "event" });
    let site = id_of(&ask(&sample.me, "sites.project.create", site));
    let form = json!({ "title": maker.named("Sign up") });
    let form = id_of(&ask(&sample.me, "forms.form.create", form));
    for id in [&site, &form] {
        maker.goes(&sample.me, "drive.file.trash", json!({ "id": id }));
    }
    let site = maker.address(&format!("sites/{site}"));
    let form = maker.address(&format!("forms/{form}/respond"));
    says(
        &mut tour,
        &format!("Draft an invitation card for the harbour: {site} {form}"),
    );
    tour.shot("card-draft");
    tour.click("draft-send");
    tour.wait_gone("draft-review");
    tour.pass(Duration::from_millis(700));
    tour.shot("card");

    // Two documents stand beside each other, each with its cover.
    let documents = [("Plan", "doc"), ("Numbers", "sheet")].map(|(name, kind)| {
        let id = maker.document(&sample.me, name, kind, json!({}));
        maker.goes(&sample.me, "drive.file.trash", json!({ "id": id }));
        maker.address(&format!("file/{id}"))
    });
    says(
        &mut tour,
        &format!("Draft a newsletter card: {}", documents.join(" ")),
    );
    tour.click("draft-send");
    tour.wait_gone("draft-review");
    tour.pass(Duration::from_millis(700));
    tour.shot("card-files");

    // What one does not like is discarded, and nobody hears of it.
    says(&mut tour, "Thank them");
    tour.click("draft-discard");
    tour.wait_gone("draft-review");
    assert_ne!(sample.last()["text"], "Thank you all for coming.");
}
