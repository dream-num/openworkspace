//! The card of a request that waits for an approval. The app writes it into the direct messages of the two.

use super::{enter, still};
use crate::{Sample, ask, tours};
use ows_ui::Language;
use serde_json::json;

tours!(approval);

fn approval(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let templates = ask(&sample.other, "approvals.template.list", json!({}));
    let mut templates = templates["templates"].as_array().into_iter().flatten();
    let template = templates.find(|one| one["slug"] == "expense-claim");
    let template = template.expect("the template every workspace begins with");
    let lunch = json!({ "description": "Lunch", "category": "Meals", "amount": 48 });
    let values = json!({ "title": sample.name, "currency": "USD", "items": [lunch] });
    let send = |title: &str| {
        let form = json!({ "templateId": template["id"], "title": title, "formValues": values });
        ask(&sample.other, "approvals.request.create", form)["id"].clone()
    };
    let request = send(&sample.name);

    let mut tour = enter(&sample, "chat-kind", look, language);
    tour.click("room Grace Hopper");
    tour.wait(&format!("approval {}", sample.name));
    still(&mut tour, "approval-waits");
    // Where the line has no room, it ends in an ellipsis.
    tour.resize(760., 960.);
    still(&mut tour, "approval-narrow");
    tour.resize(1280., 960.);
    let decision = match language {
        Language::Chinese => "declined",
        _ => "approved",
    };
    let way = format!("{decision} {}", sample.name);
    tour.click(&way);
    tour.wait_gone(&way);
    still(&mut tour, "approval-given");
    let now = ask(
        &sample.other,
        "approvals.request.get",
        json!({ "id": request }),
    );
    assert_eq!(now["status"], decision, "the server has the decision");

    // One that is decided where requests are is a message nobody edited: its card follows all the same.
    let title = format!("{} elsewhere", sample.name);
    let request = send(&title);
    let way = format!("approved {title}");
    tour.wait(&way);
    let decide = json!({ "id": request, "decision": "approved" });
    ask(&sample.me, "approvals.request.decide", decide);
    tour.wait_gone(&way);
    still(&mut tour, "approval-elsewhere");
}
