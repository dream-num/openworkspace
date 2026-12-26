//! What the head of a file says of its projects: one, several, the version that is kept for one, and the sources of a
//! report that was made from one.

use super::walk::{api, at, call, language, make, trash, uncovered};
use ows_client::Api;
use ows_ui::Route;
use ows_web::testing::{Stage, Stages};
use serde_json::json;
use std::time::Duration;

const FILE: &str = "drive.file";

/// A project that holds the file.
fn project(api: &Api, title: &str, file: &str) -> String {
    let made = call(api, "projects.project.create", json!({ "title": title }));
    let made = made.get("goal").unwrap_or(&made);
    let id = made["id"].as_str().unwrap().to_owned();
    holds(api, &id, file);
    id
}
fn holds(api: &Api, id: &str, file: &str) {
    let me = call(api, "projects.identity.me", json!({}));
    let input = json!({
        "projectId": id,
        "resource": { "type": FILE, "id": file, "workspace": me["workspaceId"] },
        "bindingRole": "supporting",
    });
    call(api, "projects.project.bind", input);
}
async fn shot(client: &Stage, name: &str) {
    client.pass(Duration::from_millis(400)).await;
    client.shot(&format!("projects-{name}")).await;
}
async fn opened(client: &Stage, id: &str) {
    let place = Route::of(["file", id]);
    client.update(|window, cx| ows_ui::open(place, window, cx));
    uncovered(client).await;
    client.wait("projects").await;
}

pub(crate) async fn linked(stages: &Stages) {
    let look = std::env::var("OWS_LOOK").unwrap_or("clear:light".to_owned());
    let client = at(stages, &look, language()).await;
    client.resize(1440., 900.).await;
    let api = api(&client);
    let (id, name) = make(&api, "sheet");
    let number = name.rsplit(' ').next().unwrap();
    let title = format!("Harbor opening {number}");
    let first = project(&api, &title, &id);
    opened(&client, &id).await;
    shot(&client, "one").await;
    client.click("projects").await;
    client.wait("open-project").await;
    shot(&client, "one-open").await;
    client.click("pin").await;
    client.wait("project-said").await;
    shot(&client, "pinned").await;
    client.click("lock").await;
    client
        .until("the lock", async || {
            let input = json!({ "ids": [id] });
            let file = call(&api, "drive.file.list", input);
            file.to_string().contains("lockedBy").then_some(())
        })
        .await;
    shot(&client, "locked").await;
    let kept = call(&api, "projects.project.get", json!({ "projectId": first }));
    assert!(kept.to_string().contains("pinnedRevision"), "{kept}");
    // The page of a file that was just closed to changes may have the keyboard.
    client.click("projects").await;
    client.wait_gone("open-project").await;
    // A second project holds it too, and the person says which is meant.
    let other = format!("Summer season {number}");
    let second = project(&api, &other, &id);
    client.pass(Duration::from_millis(1500)).await;
    client.click("projects").await;
    client.wait(&format!("project {other}")).await;
    shot(&client, "several").await;
    client.click(&format!("project {other}")).await;
    client.wait("change-project").await;
    shot(&client, "chosen").await;
    client.key("escape").await;
    client.wait_gone("open-project").await;
    client.resize(1000., 800.).await;
    shot(&client, "narrow").await;
    client.resize(1440., 900.).await;
    // A report says what it was made from.
    let input = json!({ "projectId": first, "format": "doc", "useModel": false });
    let made = call(&api, "projects.project.report.generate", input);
    let report = made["report"].get("resource").or(made.get("resource"));
    let report = report.unwrap_or_else(|| panic!("{made}"))["id"].as_str();
    let report = report.unwrap().to_owned();
    holds(&api, &first, &report);
    opened(&client, &report).await;
    client.click("projects").await;
    client.wait("sources").await;
    shot(&client, "report").await;
    client.click("sources").await;
    client.wait("report-project").await;
    shot(&client, "sources").await;
    client.click("report-project").await;
    client.wait_gone("report-project").await;
    // One that has kept a version is never deleted.
    for project in [&first, &second] {
        let input = json!({ "projectId": project });
        call(&api, "projects.project.archive", input);
    }
    call(&api, "drive.file.unlock", json!({ "id": id }));
    for file in [&id, &report] {
        trash(&api, file);
    }
    client.close();
}
