//! Files without a network.

use super::walk::{file, language, make, text_of, trash, uncovered};
use ows_client::{Address, Api, Client, Store};
use ows_shell::testing::{Line, shell_at};
use ows_ui::{
    Route,
    tour::{Stands, Tour},
};
use ows_web::testing::{OnPage, Stage, Stages, end_door};
use std::time::Duration;

const LOOK: &str = "google:light";

/// Writes at the end of the first line, in a file that has just been opened.
async fn write(stage: &Stage, text: &str) {
    stage.wait("acts").await;
    uncovered(stage).await;
    let page = stage.page().await;
    page.wait("document.querySelector('.univer-host canvas')")
        .await;
    stage.pass(Duration::from_millis(1500)).await;
    page.click_into_text(400., 250.).await;
    stage.write(text).await;
}
async fn has(stage: &Stage, api: &Api, id: &str, text: &str) {
    stage
        .until(&format!("{text} in the workspace"), async || {
            text_of(api, id).contains(text).then_some(())
        })
        .await;
}
/// Closes the window as a person does. Nothing is asked.
async fn close(client: &Stage, stage: &Stage, id: &str) {
    stage.press_close();
    let place = Route::of(["file", id]);
    client
        .until("the file closes", async || {
            client.window_of(&place).is_none().then_some(())
        })
        .await;
}

/// What was opened opens again after a start, and takes what is written. That goes out as soon as the workspace is back,
/// also where the file was closed before. A file that was never opened says so, and opens by itself then.
pub(crate) async fn offline(stages: &Stages) {
    let (address, cookie) = Tour::at().expect("OWS_TOUR");
    let direct = Address::parse(&address).unwrap().unencrypted();
    let api = Api::with_cookie(&Client::default(), direct, &cookie, language().tag());
    let line = Line::to(&address);
    let store = Store::in_memory();
    let start = async || {
        ows_files::offer();
        let shell = shell_at(
            &line.address,
            &cookie,
            LOOK,
            language(),
            vec![],
            store.clone(),
        );
        let size = (1180., 760.);
        let client = stages.open("files", LOOK, language(), size, shell).await;
        client.update(ows_web::get_editors);
        client
    };
    let [doc, other, never] = ["doc"; 3].map(|kind| make(&api, kind).0);

    let client = start().await;
    let stage = file(&client, &doc).await;
    write(&stage, "Agenda for Monday").await;
    has(&client, &api, &doc, "Agenda for Monday").await;
    close(&client, &stage, &doc).await;
    let stage = file(&client, &other).await;
    write(&stage, "The crane comes").await;
    has(&client, &api, &other, "The crane comes").await;

    line.cut();
    stage.write(" at ten").await;
    stage.pass(Duration::from_secs(2)).await;
    stage.shot("offline-written").await;
    close(&client, &stage, &other).await;
    client.close();

    let client = start().await;
    let stage = file(&client, &doc).await;
    write(&stage, " and Tuesday").await;
    stage.shot("offline-opened").await;
    let unknown = client.apart(Route::of(["file", &never])).await;
    unknown.wait("retry").await;
    unknown.shot("offline-never").await;
    assert!(!text_of(&api, &doc).contains("Tuesday"), "the line is cut");

    line.mend();
    has(&client, &api, &doc, "Agenda for Monday and Tuesday").await;
    has(&client, &api, &other, "The crane comes at ten").await;
    write(&unknown, "Nobody had opened this").await;
    has(&client, &api, &never, "Nobody had opened this").await;
    assert!(Stands::place("retry").is_none());
    let page = unknown.page().await;
    stage.pass(Duration::from_secs(1)).await;
    stage.shot("online-again").await;

    // Something on the computer ends the door. The page that was got ready before that never shows the file, and another
    // one comes in its place, from the workspace itself.
    let from = async |page: &OnPage| page.run("return location.origin").await;
    let here = from(&page).await;
    assert_ne!(here, line.address);
    client.update(|_, cx| end_door(cx));
    let last = make(&api, "doc").0;
    let stage = file(&client, &last).await;
    write(&stage, "Without the door").await;
    has(&client, &api, &last, "Without the door").await;
    assert_eq!(from(&stage.page().await).await, line.address);
    trash(&api, &last);
    for id in [&doc, &other, &never] {
        trash(&api, id);
    }
    client.close();
}
