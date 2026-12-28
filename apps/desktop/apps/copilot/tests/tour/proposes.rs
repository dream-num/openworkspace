//! Answers that are meant for a place: a reply for a conversation of Chat, a summary for a document.

use crate::{
    looks,
    seen::{chat, files},
    support::{call, go, script, stamp, start_with, until},
};
use ows_ui::{Language, Workspace, origin, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(700);

/// The draft of a conversation as the client keeps it.
fn draft(tour: &mut Tour, room: &str, thread: &str) -> String {
    let name = format!("chat.draft/{room}/{thread}");
    let kept = tour.update(|_, cx| Workspace::of(cx).own::<Value>(&name));
    kept.map_or(String::new(), |kept| {
        kept["text"].as_str().unwrap_or_default().to_owned()
    })
}

/// The assistant answers in a field of its own.
fn written(words: &str) -> Value {
    json!({ "text": json!({ "text": words }).to_string() })
}

fn replies(look: &str, language: Language) {
    let others = vec![files(), chat()];
    let Some(mut tour) = start_with("copilot-replies", look, language, others) else {
        return;
    };
    let title = format!("Line 4 {}", stamp());
    let input = json!({ "kind": "space", "name": title, "people": [] });
    let room = call("chat.conversation.create", input);
    let room = room["id"].as_str().expect("a conversation").to_owned();
    let say = |words: &str, thread: Option<&str>| {
        let mut input = json!({ "conversation": room, "text": words });
        if let Some(thread) = thread {
            input["thread"] = thread.into();
        }
        let sent = call("chat.message.send", input);
        sent["message"]["id"]
            .as_str()
            .or(sent["id"].as_str())
            .unwrap()
            .to_owned()
    };
    let first = say("Line 4 stopped twice. Who looks at the hinge?", None);
    say("The spare hinge is in store 2.", Some(&first));

    // A thread is asked about as a thread.
    go(&mut tour, &format!("chat/c/{room}/t/{first}"));
    tour.wait("a file");
    go(&mut tour, "copilot?new=1");
    tour.wait("suggest draftChatReply");
    tour.pass(SOON);
    tour.shot("thread");
    let reply = "I look at it at ten. The spare hinge is in store 2.";
    let place = json!({ "conversation": room, "thread": first });
    // It reads the thread first.
    let reads = json!({ "toolCalls": [{ "name": "chat_message_list", "arguments": place }] });
    script(json!([reads, written(reply)]));
    tour.click("suggest draftChatReply");
    tour.wait("use-reply");
    tour.pass(SOON);
    tour.shot("reply");
    assert_eq!(
        draft(&mut tour, &room, &first),
        "",
        "nothing goes there by itself"
    );
    tour.click("use-reply");
    tour.wait("proposal-stands");
    tour.pass(SOON);
    tour.shot("used");
    assert_eq!(draft(&mut tour, &room, &first), reply);
    assert_eq!(draft(&mut tour, &room, ""), "", "it is the thread's");
    let name = format!("chat.draft/{room}/{first}");
    let origin = tour.update(|_, cx| origin::take(&name, cx));
    assert!(origin.is_some(), "which answer it is goes with the draft");

    // What is unread of a conversation is asked about from Chat's list.
    go(&mut tour, &format!("copilot?new=1&unread={room}"));
    tour.wait("suggest summarizeUnreadChat");
    tour.pass(SOON);
    tour.shot("unread");
    call("chat.conversation.delete", json!({ "conversation": room }));
}

fn summary(look: &str, language: Language) {
    let others = vec![files()];
    let Some(mut tour) = start_with("copilot-summary", look, language, others) else {
        return;
    };
    let name = format!("Hinge review {}", stamp());
    let text = "The hinge of line 4 broke twice in December. The mould runs four degrees too warm. We change the \
        thermostat on Monday and measure for a week. If the hinge holds, order 1042 leaves on Friday.";
    let input = json!({ "kind": "doc", "name": name, "text": text });
    let made = call("office.document.create", input);
    let id = made["id"].as_str().expect("a document").to_owned();
    let read = || call("office.doc.read", json!({ "id": id })).to_string();
    let ask = |tour: &mut Tour| {
        go(tour, &format!("file/{id}"));
        tour.wait("a file");
        go(tour, "copilot?new=1");
        tour.wait("suggest inlineDocumentSummary");
        tour.pass(SOON);
    };
    ask(&mut tour);
    tour.shot("suggested");
    let short =
        "The hinge broke twice because the mould is too warm. A new thermostat comes on Monday.";
    script(json!([written(short)]));
    tour.click("suggest inlineDocumentSummary");
    tour.wait("take-summary");
    tour.pass(SOON);
    tour.shot("summary");
    assert!(
        !read().contains(short),
        "the document changes when the person says so"
    );
    tour.click("take-summary");
    until("the summary is in the document", || read().contains(short));
    tour.wait("proposal-stands");
    tour.pass(SOON);
    tour.shot("taken");
    // One that is not wanted goes.
    ask(&mut tour);
    script(json!([written("Another one.")]));
    tour.click("suggest inlineDocumentSummary");
    tour.click("drop-summary");
    tour.wait_gone("proposal");
    assert!(!read().contains("Another one."));
    crate::support::trash(&id);
}

looks! {
    proposes_replies: replies;
    proposes_summary: summary;
}
