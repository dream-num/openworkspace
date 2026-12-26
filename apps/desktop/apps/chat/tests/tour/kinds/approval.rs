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
    let Some(template) = templates.find(|one| one["slug"] == "contract-review") else {
        eprintln!("this workspace has no template for contracts");
        return;
    };
    let values = json!({ "counterparty": "The hall", "contractType": "NDA", "currency": "USD", "contractValue": 100,
        "effectiveDate": "2027-01-04", "summary": "For the tour of the chat" });
    let form = json!({ "templateId": template["id"], "title": sample.name, "formValues": values });
    let request = ask(&sample.other, "approvals.request.create", form)["id"].clone();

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
}
