//! Printing the list, those who are chosen, and one contact.

use ows_ui::{Language, Workspace};
use ows_web::testing::{Stage, Stages, play, print_into};
use serde_json::json;
use std::{path::PathBuf, time::Duration};

/// Who is there to be printed, besides whoever is there already.
const PEOPLE: [(&str, &str, &str); 3] = [
    ("Iris Falk", "Northwind", "iris@northwind.example"),
    ("Mara Quill", "Northwind", "mara@northwind.example"),
    ("Tomas Reed", "Harbor & Co.", "tomas@harbor.example"),
];

/// The names on the paper that is shown before it is printed.
async fn names(stage: &Stage) -> Vec<String> {
    let page = stage.page().await;
    let said = page
        .run("return [...document.querySelectorAll('tbody tr:not(.letter) td:first-child')].map(one => one.textContent).join('\\n')")
        .await;
    said.lines().map(str::to_owned).collect()
}
/// Presses "Print" in the dialog. What the printer would get is in a file afterwards.
async fn printed(stage: &Stage, file: PathBuf) {
    let _ = std::fs::remove_file(&file);
    print_into(&file);
    stage.click("confirm").await;
    let there = async || {
        let pdf = std::fs::read(&file).ok()?;
        pdf.starts_with(b"%PDF").then_some(())
    };
    stage.until("the printed list", there).await;
    stage.click("cancel").await;
    stage.wait_gone("paper").await;
}

async fn prints(stages: &Stages, look: &'static str, language: Language) {
    let entries = vec![ows_contacts::entry()];
    let stage = stages
        .shell("contacts", look, language, (1360., 860.), entries)
        .await;
    let api = stage.update(|_, cx| Workspace::of(cx).api.clone());
    let own = PEOPLE.map(|(name, company, email)| {
        let contact = json!({ "name": { "full": name }, "company": company, "emails": [email] });
        let made = api.call_value("contacts.contact.create", &json!({ "contact": contact }));
        made.unwrap()["id"].clone()
    });
    let list = api.call_value("contacts.contact.list", &json!({ "limit": 100 }));
    let list = list.unwrap();
    let all = list["contacts"].as_array().unwrap().iter();
    let all = all.map(|one| one["name"]["full"].as_str().unwrap().to_owned());
    let all: Vec<_> = all.collect();
    let folder = std::env::temp_dir().join(format!("ows-contacts-print-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();

    stage.wait(&format!("contact {}", all[0])).await;
    stage.click("print-list").await;
    stage.wait("web-text").await;
    stage.pass(Duration::from_millis(800)).await;
    stage.shot("print-list").await;
    let there = names(&stage).await;
    assert!(there.len() >= all.len() && all.iter().all(|one| there.contains(one)));
    printed(&stage, folder.join("list.pdf")).await;

    // Only those who are chosen.
    for one in &all[..2] {
        stage.click(&format!("tick {one}")).await;
    }
    stage.click("print-list").await;
    stage.wait("web-text").await;
    stage.pass(Duration::from_millis(500)).await;
    assert_eq!(names(&stage).await, all[..2]);
    stage.shot("print-chosen").await;
    printed(&stage, folder.join("chosen.pdf")).await;
    stage.click("clear").await;

    // One of them, from the menu of the line.
    stage.click(&format!("menu {}", all[0])).await;
    stage.wait("print").await;
    stage.click("print").await;
    stage.wait("web-text").await;
    stage.pass(Duration::from_millis(500)).await;
    assert_eq!(names(&stage).await, all[..1]);
    printed(&stage, folder.join("one.pdf")).await;
    println!("printed into {}", folder.display());
    let list = api.call_value("contacts.contact.list", &json!({ "limit": 100 }));
    let list = list.unwrap();
    let ours = list["contacts"].as_array().unwrap().iter();
    let ours = ours.filter(|one| own.contains(&one["id"]));
    let ours = ours.map(|one| json!({ "id": one["id"], "version": one["version"] }));
    let ours = json!({ "contacts": ours.collect::<Vec<_>>() });
    api.call_value("contacts.contact.trash", &ours).unwrap();
    stage.close();
}

pub fn main() {
    play(async move |stages| {
        prints(stages, "clear:light", Language::Chinese).await;
        prints(stages, "slack.emerald:dark", Language::English).await;
        println!("printing ... ok");
    });
}
