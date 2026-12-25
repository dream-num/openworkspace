//! A page outside with its picture. The workspace fetches it, so that this walk asks for one only where the workspace has
//! a stand-in for the web: the address is of a name that nobody can have, and a workspace without one finds nothing.

use super::{enter, said, still};
use crate::{Sample, ask, tours};
use ows_ui::Language;
use serde_json::json;

tours!(outside);

fn outside(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let grace = &sample.other;
    let address = "https://guide.example/visit";
    let input = json!({ "url": address, "conversation": sample.room });
    let found = ask(grace, "chat.link.preview", input);
    if found["preview"]["imageKey"].is_null() {
        eprintln!("this workspace has no stand-in for the web");
        return;
    }
    let mut tour = enter(&sample, "chat-kind", look, language);

    let say = |text: &str, page: &serde_json::Value| {
        let mut input = json!({ "conversation": sample.room, "text": text });
        if !page.is_null() {
            input["linkPreview"] = page.clone();
        }
        ask(grace, "chat.message.send", input)
    };
    let sent = say(&format!("Read this {address}"), &found["preview"]);
    tour.wait("page Visitor guide");
    // Whoever took the preview away sends the address alone.
    say(&format!("Only the address {address}?plain"), &json!(null));
    said(&mut tour, "Only the address");
    still(&mut tour, "link-outside-picture");

    // Without the address there is no page any more.
    let edited =
        json!({ "conversation": sample.room, "message": sent["id"], "text": "Never mind" });
    ask(grace, "chat.message.edit", edited);
    said(&mut tour, "Never mind");
    tour.wait_gone("page Visitor guide");
}
