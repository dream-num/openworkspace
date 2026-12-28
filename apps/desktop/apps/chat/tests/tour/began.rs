//! A draft that began as an answer of the assistant: once it is sent the workspace hears how it was changed, and nothing
//! of what stands in it. One that was written anew says nothing.

use crate::{Sample, open_at, tours};
use ows_shell::testing::Says;
use ows_ui::{Language, Workspace, drafts, origin, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const LEARNS: &str = "models.learning.capture.record";
const ANSWER: &str = "Return 6 units at 14:30.";

tours!(began);

fn began(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let (address, cookie) = Tour::at().unwrap();
    let says = Says::to(&address, &cookie);
    let ready = json!([{ "id": LEARNS, "availability": { "state": "ready" } }]);
    says.say("/workspace-api/capabilities", Some(ready));
    says.answer(LEARNS, json!({}));
    let mut tour = open_at(&says.address, "chat-began", look, language);
    tour.click(&format!("room {}", sample.name));
    tour.wait("composer");
    tour.pass(Duration::from_millis(500));

    // The assistant puts its answer into the draft, as `draft_in_chat` of its app does.
    let place = format!("chat.draft/{}/", sample.room);
    let put = |tour: &mut Tour| {
        tour.update(|_, cx| {
            let write = |draft: &mut Value| {
                draft["text"] = ANSWER.into();
                true
            };
            assert!(drafts::change(&place, write, cx));
            origin::note(place.clone(), "run-1", ANSWER, cx);
        });
        tour.pass(Duration::from_millis(500));
    };
    let hears = |tour: &mut Tour, count: usize| {
        tour.until("the workspace hears of it", |_| {
            (says.heard(LEARNS).len() == count).then_some(())
        });
        says.heard(LEARNS).pop().expect("the last")
    };
    let name = tour.update(|_, cx| Workspace::of(cx).me.user.name.clone());

    put(&mut tour);
    tour.shot("put");
    tour.keys("enter");
    let heard = hears(&mut tour, 1);
    assert_eq!(heard["objectTypes"], json!(["draft_sent"]));
    assert_eq!(heard["outcome"], "accepted");
    assert_eq!(heard["sourceResourceId"], "run-1");
    assert_eq!(heard["audience"], "private");

    put(&mut tour);
    tour.keys("shift-enter");
    tour.write(&name);
    tour.shot("signed");
    tour.keys("enter");
    let heard = hears(&mut tour, 2);
    assert_eq!(heard["objectTypes"], json!(["draft_sent:signature"]));
    assert_eq!(heard["outcome"], "edited");
    assert!(!heard.to_string().contains("units"), "the text stays here");

    put(&mut tour);
    tour.keys("secondary-a backspace");
    tour.write("Something else.");
    tour.keys("enter");
    tour.pass(Duration::from_millis(1500));
    assert_eq!(says.heard(LEARNS).len(), 2, "it is no answer any more");
}
