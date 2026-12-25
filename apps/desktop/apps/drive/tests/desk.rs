//! The widget of this app on the Workbench's desk, drawn in every size and worked with as a person: `OWS_TOUR=…
//! OWS_TOUR_COOKIE=… cargo test -p ows-drive --test desk -- --ignored`. `OWS_SAMPLE=1` draws it with the made-up
//! content of the dialogs. The files that are changed here were made for the walk.

use ows_client::Api;
use ows_shell::testing::desk;
use ows_ui::{Language, Workspace, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};

const RECENT: &str = "drive.recent";
const FILES: &str = "/workspace-api/files";

type How = (&'static str, &'static str, Language);
const LIGHT: How = ("light", "clear:light", Language::English);
const DARK: How = ("dark", "clear:dark", Language::Chinese);

fn open(name: &str, (_, look, language): How, width: f32, shown: &[(&str, Size)]) -> Option<Tour> {
    let entries = vec![ows_drive::entry()];
    desk(name, look, language, width, entries, shown)
}
fn api(tour: &mut Tour) -> Api {
    tour.update(|_, cx| Workspace::of(cx).api.clone())
}
fn now() -> u128 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.expect("a time").as_millis()
}

/// Files that were made for a walk. They go with it, also when it fails.
struct Made {
    api: Api,
    ids: Vec<String>,
}
impl Made {
    fn file(&mut self, kind: &str, name: &str, words: &str) -> String {
        let input = json!({ "kind": kind, "name": name, "parentId": null, "preview": words });
        let file: Value = self.api.post(FILES, &input).expect("a file");
        let id = file["id"].as_str().expect("an id").to_owned();
        self.ids.push(id.clone());
        id
    }
    fn of(&self, id: &str) -> Value {
        let files: Vec<Value> = self.api.get(FILES).expect("the files");
        let file = files.into_iter().find(|file| file["id"] == *id);
        file.expect("the file")
    }
}
impl Drop for Made {
    fn drop(&mut self) {
        for id in &self.ids {
            let _ = (self.api).patch::<Value>(&format!("{FILES}/{id}"), &json!({ "trashedAt": 1 }));
            let _ = self.api.delete::<Value>(&format!("{FILES}/{id}"));
        }
    }
}

fn sizes(how: How) {
    let all = [
        (RECENT, Size::Small),
        (RECENT, Size::Medium),
        (RECENT, Size::Large),
    ];
    for (name, width) in [("six", 1160.), ("four", 800.), ("two", 366.)] {
        let name = format!("drive-desk-{name}-{}", how.0);
        let Some(mut tour) = open(&name, how, width, &all) else {
            return;
        };
        tour.pass(Duration::from_millis(2000));
        tour.shot("sizes");
    }
}
#[test]
#[ignore = "needs a workspace that runs"]
fn sizes_light_in_english() {
    sizes(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn sizes_dark_in_chinese() {
    sizes(DARK);
}

/// A star, a new name and what takes both back. The page stays under the hand all the while.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_page_is_starred_and_renamed_where_it_stands() {
    let Some(mut tour) = open("drive-desk-page", LIGHT, 1160., &[(RECENT, Size::Large)]) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made {
        api: api(tour),
        ids: vec![],
    };
    let name = format!("Launch plan {}", now());
    let words = format!(
        "{name}\nThe crane comes at ten on the 12th.\nWhat is left\nA permit for the street"
    );
    let first = made.file("doc", &name, &words);
    let second = made.file(
        "sheet",
        "Costs of the launch",
        "Item\tCost\nCrane\t1200\nPermit\t80",
    );
    let (star, pencil) = (format!("star {first}"), format!("rename {first}"));
    tour.wait(&format!("page {first}"));
    tour.wait(&format!("page {second}"));
    tour.pass(Duration::from_millis(900));
    // The one that was made last stands large, and stays so when the other one is changed.
    let large = |tour: &mut Tour, id: &str| f32::from(tour.wait(&format!("page {id}")).size.width);
    assert!(large(tour, &second) > large(tour, &first));

    tour.hover(&format!("page {first}"));
    tour.shot("hand");
    tour.click(&star);
    tour.wait("toast-action");
    tour.shot("starred");
    tour.until("the star", |_| {
        (made.of(&first)["starred"] == true).then_some(())
    });
    tour.pass(Duration::from_millis(900));
    assert!(large(tour, &second) > large(tour, &first));
    tour.click("toast-action");
    tour.until("no star", |_| {
        (made.of(&first)["starred"] != true).then_some(())
    });

    tour.hover(&format!("page {first}"));
    tour.click(&pencil);
    tour.wait("write");
    tour.shot("naming");
    tour.keys("cmd-a");
    tour.write("Launch in May");
    tour.keys("enter");
    tour.wait_gone("write");
    tour.wait("toast-action");
    assert_eq!(made.of(&first)["name"], "Launch in May");
    tour.shot("renamed");
    tour.click("toast-action");
    tour.until("the name of before", |_| {
        (made.of(&first)["name"] == name.as_str()).then_some(())
    });
    // Escape leaves the name as it is.
    tour.hover(&format!("page {first}"));
    tour.click(&pencil);
    tour.wait("write");
    tour.keys("escape");
    tour.wait_gone("write");
}

/// A page opens what it shows, and a new one is made and opened.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_page_opens_and_a_new_one_is_made() {
    let Some(mut tour) = open("drive-desk-open", DARK, 1160., &[(RECENT, Size::Large)]) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made {
        api: api(tour),
        ids: vec![],
    };
    let page = made.file("doc", "Minutes", "We open in May.");
    tour.click(&format!("page {page}"));
    tour.until("when it was opened", |_| {
        made.of(&page)["openedAt"].is_number().then_some(())
    });
    tour.wait("make doc");
    tour.pass(Duration::from_millis(900));
    let known: Vec<Value> = made.api.get(FILES).expect("the files");
    tour.click("make sheet");
    let fresh = tour.until("a new file", |_| {
        let files: Vec<Value> = made.api.get(FILES).ok()?;
        let mut new = files
            .into_iter()
            .filter(|file| !known.iter().any(|it| it["id"] == file["id"]));
        new.find(|file| file["kind"] == "sheet")
    });
    made.ids
        .push(fresh["id"].as_str().expect("an id").to_owned());
    tour.pass(Duration::from_millis(900));
    tour.shot("made");
}

/// The one file to go on with: its button opens it, and the workspace knows when.
#[test]
#[ignore = "needs a workspace that runs"]
fn the_last_one_goes_on() {
    let Some(mut tour) = open(
        "drive-desk-continue",
        LIGHT,
        1160.,
        &[(RECENT, Size::Small)],
    ) else {
        return;
    };
    let tour = &mut tour;
    let mut made = Made {
        api: api(tour),
        ids: vec![],
    };
    let id = made.file(
        "doc",
        "Minutes",
        "Minutes\nWe open in May.\nWhat is left\nA permit",
    );
    tour.wait("continue");
    tour.pass(Duration::from_millis(1500));
    tour.shot("last");
    tour.click("continue");
    tour.until("when it was opened", |_| {
        made.of(&id)["openedAt"].is_number().then_some(())
    });
    tour.pass(Duration::from_millis(600));
    tour.shot("open");
}
