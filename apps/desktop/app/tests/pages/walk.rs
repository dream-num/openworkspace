//! The way through the client and its pages.

#[path = "../../src/apps.rs"]
mod apps;

use ows_ui::{Language, Route, Workspace, offer, open};
use ows_web::testing::{Stages, play};
use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc, time::Duration};

/// A person starts on the company home where the organization has one, and opens a file, which has a window of its own.
/// What they typed last is in the workspace before the client goes.
async fn leaving(stages: &Stages) {
    let stage = stages
        .shell(
            "client",
            "clear:light",
            Language::Chinese,
            (1280., 800.),
            apps::all(),
        )
        .await;
    let api = stage.update(|_, cx| {
        offer::before_leaving(ows_web::leave_all, cx);
        Workspace::of(cx).api.clone()
    });
    let call = |id: &str, input: Value| {
        api.call_value(id, &input)
            .unwrap_or_else(|error| panic!("{id}: {error}"))
    };
    let home = call("sites.home.check", json!({}));
    if home["landing"] == true && home["published"] == true {
        stage.wait("company").await;
        stage
            .page()
            .await
            .wait("document.body.innerText.length")
            .await;
        stage.pass(Duration::from_secs(2)).await;
        stage.shot("home").await;
    }
    stage.click("app all").await;
    stage.wait("card drive").await;
    let files = stage.update(|_, _| ows_ui::tour::Stands::place("card files").is_some());
    assert!(!files, "a file is no app");
    // Where there is no home for the person, the client does not offer one.
    let offered = stage.update(|_, _| ows_ui::tour::Stands::place("card company").is_some());
    assert_eq!(offered, home["open"] == true);

    // The agent's memory shows a card of another app, which has to read what it shows.
    let known = api.call_value("knowledge.expertise.mine", &json!({}));
    if known.is_ok_and(|known| known["enabled"] == true) {
        stage.update(|window, cx| open(Route::of(["agent", "memory"]), window, cx));
        stage.wait("contributions").await;
    }

    let made = call(
        "office.document.create",
        json!({ "kind": "doc", "name": "Leaving" }),
    );
    let id = made["id"].as_str().unwrap().to_owned();
    let file = stage.apart(Route::of(["file", &id])).await;
    file.wait("name Leaving").await;
    let page = file.page().await;
    page.wait("document.querySelector('canvas')").await;
    file.pass(Duration::from_millis(1500)).await;
    page.click_into_text(400., 250.).await;
    // An editor that is on the screen may not listen yet: once the workspace has a first word, it does.
    file.write("First. ").await;
    let text = || call("office.doc.read", json!({ "id": id })).to_string();
    file.until("the first word", async || {
        text().contains("First").then_some(())
    })
    .await;
    file.write("The last words").await;
    file.shot("typed").await;
    let gone = Rc::new(Cell::new(false));
    let goes = gone.clone();
    stage.update(move |window, cx| offer::leave(window, cx, move |_, _| goes.set(true)));
    stage
        .until("the client may go", async || gone.get().then_some(()))
        .await;
    assert!(text().contains("The last words"), "{}", text());
    call("drive.file.trash", json!({ "id": id }));
    stage.close();
}

pub fn main() {
    play(async |stages| {
        leaving(stages).await;
        println!("leaving ... ok");
    });
}
