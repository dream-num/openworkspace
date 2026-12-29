//! An answer that is nothing but the one place it comes from stands there once, whole. The agent is made up: what the
//! workspace says of it is answered beside the workspace.

use crate::{Sample, ask, asked::first_source, open_at, tours};
use ows_shell::testing::Says;
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

tours!(quoted);

fn quoted(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let (address, cookie) = Tour::at().unwrap();
    let says = Says::to(&address, &cookie);
    let mut room = ask(
        &sample.me,
        "chat.conversation.get",
        json!({ "conversation": sample.room }),
    );
    room["mentionableOrganizationAgents"] = json!([{ "id": "atlas", "name": "Atlas" }]);
    says.answer("chat.conversation.get", room);
    let text = "Sundial reports are due on the last working day of the month. The owner of each area \
        writes their own part, and the lead of the project puts them together, reads them once more \
        and sends them to everybody who asked for them by noon. What comes later waits for the next \
        report, and the lead says so in the space on the same day.";
    let source = json!({ "id": "one", "revision": "1", "text": format!("{text}\n"), "score": 1,
        "resource": { "workspace": sample.workspace(), "type": "file", "id": "no-such-file" },
        "anchor": { "kind": "document" } });
    let answers = |answer: &str| {
        let reply = json!({ "found": true, "answer": answer, "sources": [source] });
        says.answer("chat.agent.ask", reply);
    };
    answers("On the last working day of the month.");
    let mut tour = open_at(&says.address, "chat-quoted", look, language);
    tour.click(&format!("room {}", sample.name));
    tour.wait("room-title");
    tour.pass(Duration::from_millis(300));
    tour.click("room-title");
    tour.wait("ask Atlas");
    tour.click("ask Atlas");
    tour.wait("agent-question");
    tour.pass(Duration::from_millis(400));
    tour.write("When are Sundial reports due?");
    tour.keys("enter");
    tour.wait("agent-answer");
    let named = first_source(&mut tour);
    let short = tour.wait(&named).size.height;
    tour.shot("own-words");
    answers(text);
    tour.keys("enter");
    tour.wait_gone("agent-answer");
    let named = first_source(&mut tour);
    tour.pass(Duration::from_millis(200));
    assert!(
        tour.wait(&named).size.height > short,
        "what is said nowhere else stands there whole"
    );
    tour.shot("only-quoted");
}
