//! Approvals of a file and of a form. Both are asked about once more, since they lock what was approved.

use super::*;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ows_ui::{
    Named, Page,
    apart::{self, Alone, Kind},
    page,
    review::{Reading, UNDER},
};

/// Stands for the place where Drive shows what was submitted, and says what it was asked for.
struct Submitted(String);
impl Submitted {
    fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self(String::new())
    }
}
impl Page for Submitted {
    fn go(&mut self, route: &Route, _: &mut Window, cx: &mut Context<Self>) {
        let reading = Reading::read(route).expect("what is to be read");
        let shown = reading.files.iter().find(|one| one.file == reading.at);
        let version = shown.and_then(|one| one.version);
        self.0 = format!("reads {} {version:?}", reading.at);
        cx.notify();
    }
}
impl Render for Submitted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = div().size_full().named(self.0.clone());
        div().relative().size_full().child(shown)
    }
}

fn file(how: How) {
    let Some((grace, _)) = other() else { return };
    let Some(mut tour) = open("notices-file", how) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    let me = who(&ada);
    // One is attached that the person may read, and one that nobody told them of.
    let terms = made.file(&grace, &own("terms"));
    let secret = made.file(&grace, &own("forecast"));
    let reader = json!({ "kind": "user", "id": me });
    let input = json!({ "id": terms, "subject": reader, "role": "viewer" });
    ask(&grace, "drive.access.grant", input);
    let mut files = vec![];
    let ids = [own("contract"), own("price list")].map(|name| {
        let file = made.file(&grace, &name);
        let input = json!({
            "fileId": file, "approvers": [{ "kind": "user", "userId": me }],
            "message": "Please check the numbers on the second page",
            "attachmentIds": [terms, secret],
        });
        files.push(file);
        text(&ask(&grace, "drive.approval.request", input), "requestId")
    });
    apart::alone(Alone {
        under: &UNDER,
        module: "drive",
        kind: Kind::FILE,
        page: page!(Submitted),
    });
    for id in &ids {
        forget(&ada, &mut made, id);
    }
    put_away(tour);
    put_away(tour);
    go(tour, &format!("#/requests/{}", ids[0]));
    tour.wait("approve");
    // The name of what is attached comes a moment later, where the person may know it.
    tour.pass(Duration::from_millis(900));
    tour.shot("asked");
    // The file and what is attached to it open in the version that was sent.
    let version = request(&ada, &ids[0])["shown"]["targetVersion"].clone();
    let version: i64 = version.as_str().unwrap().parse().unwrap();
    tour.click("open-file");
    tour.wait(&format!("reads {} Some({version})", files[0]));
    go(tour, &format!("#/requests/{}", ids[0]));
    tour.wait(&format!("material {terms}"));
    tour.click(&format!("material {terms}"));
    tour.wait(&format!("reads {terms} Some(1)"));
    go(tour, &format!("#/requests/{}", ids[0]));
    tour.wait("approve");
    tour.click("approve");
    tour.wait("confirm");
    tour.pass(Duration::from_millis(400));
    tour.shot("once-more");
    tour.click("cancel");
    tour.wait_gone("confirm");
    assert_eq!(request(&ada, &ids[0])["state"], "waiting");
    tour.pass(Duration::from_millis(400));
    tour.click("approve");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait("state approved");
    // The next one that waits is offered.
    tour.wait("toast-action");
    tour.shot("approved");
    assert_eq!(request(&ada, &ids[0])["state"], "approved");
    tour.click("toast-action");
    tour.wait("decline");
    tour.shot("next");

    go(tour, &format!("#/requests/{}", ids[1]));
    tour.wait("add-reason");
    tour.click("add-reason");
    tour.wait("reason");
    tour.click("reason");
    tour.write("The second page is out of date.");
    tour.click("decline");
    tour.wait("confirm");
    tour.pass(Duration::from_millis(400));
    tour.shot("declining");
    tour.click("confirm");
    tour.wait("state declined");
    assert_eq!(request(&ada, &ids[1])["state"], "declined");
}
#[test]
#[ignore = "needs a workspace that runs"]
fn file_light_in_chinese() {
    file(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn file_dark_in_english() {
    file(DARK);
}

fn form(how: How) {
    let Some((grace, _)) = other() else { return };
    let Some(mut tour) = open("notices-form", how) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    let templates = ask(&ada, "approvals.template.list", json!({}));
    let mut templates = templates["templates"].as_array().into_iter().flatten();
    let Some(template) = templates.find(|one| one["slug"] == "contract-review") else {
        return;
    };
    let input = json!({
        "templateId": template["id"], "title": own("contract"),
        "formValues": {
            "counterparty": "Globex", "contractType": "MSA", "currency": "USD", "contractValue": 48000,
            "effectiveDate": "2027-01-10", "summary": "Two years, with a price that holds for the first.",
        },
    });
    let asked = text(&ask(&grace, "approvals.request.create", input), "id");
    made.then(&grace, "approvals.request.withdraw", json!({ "id": asked }));
    let waiting = ask(&ada, "workspace.request.list", json!({ "role": "decider" }));
    let waiting = waiting.as_array().into_iter().flatten();
    let mut waiting = waiting.filter(|one| one.to_string().contains(&asked));
    let id = text(waiting.next().expect("a request"), "id");
    forget(&ada, &mut made, &id);
    put_away(tour);
    go(tour, &format!("#/requests/{id}"));
    tour.wait("approve");
    tour.shot("asked");
    tour.click("approve");
    tour.wait("confirm");
    tour.pass(Duration::from_millis(400));
    tour.shot("once-more");
    tour.click("confirm");
    tour.wait("state approved");
    tour.shot("approved");
    assert_eq!(request(&ada, &id)["state"], "approved");
}
#[test]
#[ignore = "needs a workspace that runs"]
fn form_light_in_chinese() {
    form(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn form_dark_in_english() {
    form(DARK);
}
