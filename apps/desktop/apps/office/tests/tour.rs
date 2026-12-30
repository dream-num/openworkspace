//! The homes of Office, walked through as a person:
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-office --test tour -- --ignored`. The files themselves open in the
//! editor of the page, which has walks of its own.

use ows_client::Api;
use ows_shell::testing::tour;
use ows_ui::{Language, Route, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const HOMES: [&str; 7] = ["doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"];

fn api(tour: &mut Tour) -> Api {
    tour.update(|_, cx| Workspace::of(cx).api.clone())
}
fn call(tour: &mut Tour, id: &str, input: Value) -> Value {
    let answer = api(tour).call_value(id, &input);
    answer.unwrap_or_else(|error| panic!("{id}: {error}"))
}
/// Waits for a dialog, which slides to its place first.
fn dialog(tour: &mut Tour, holds: &str) {
    tour.wait(holds);
    tour.pass(Duration::from_millis(400));
}
fn go(tour: &mut Tour, kind: &'static str) {
    tour.update(|window, cx| ows_ui::open(Route::of([kind]), window, cx));
    tour.wait("owner");
}
/// The files of a kind that are not in the trash.
fn files(api: &Api, kind: &str) -> Vec<Value> {
    let files: Value = api.get("/workspace-api/files").unwrap_or_default();
    let files = files.as_array().cloned().unwrap_or_default().into_iter();
    let own = files.filter(|file| file["kind"] == kind && file["trashedAt"].is_null());
    own.collect()
}
/// What there is after `act` and was not there before. Making it leads into the file, and back again.
fn made(tour: &mut Tour, kind: &'static str, act: impl FnOnce(&mut Tour)) -> Value {
    let known = files(&api(tour), kind);
    act(tour);
    let made = tour.until("a new file", |cx| {
        let files = files(&Workspace::of(cx).api, kind);
        let mut new = files.into_iter();
        new.find(|file| !known.iter().any(|one| one["id"] == file["id"]))
    });
    go(tour, kind);
    tour.wait(&format!("file {}", made["name"].as_str().unwrap()));
    made
}
fn name(file: &Value) -> String {
    file["name"].as_str().unwrap().to_owned()
}
/// Gives a file a name of the tour's own by its menu. Others may have made one of the same template, so that it is told
/// apart from theirs first.
fn rename(tour: &mut Tour, file: &Value, to: &str) {
    let from = format!("{to} at first");
    let named = json!({ "id": file["id"], "name": from });
    call(tour, "drive.file.update", named);
    tour.wait(&format!("file {from}"));
    tour.click(&format!("more {from}"));
    tour.wait("rename");
    for (module, action) in [("chat", "share chat"), ("mail", "share mail")] {
        let enabled = tour.update(|_, cx| Workspace::of(cx).has(module));
        assert_eq!(tour.sees(action), enabled);
    }
    tour.shot("menu");
    tour.click("rename");
    dialog(tour, "confirm");
    tour.shot("rename");
    tour.keys("cmd-a");
    tour.write(to);
    tour.keys("enter");
    tour.wait(&format!("file {to}"));
    let sheets = files(&api(tour), "sheet");
    assert!(
        sheets
            .iter()
            .any(|one| one["id"] == file["id"] && name(one) == to)
    );
}
fn remove(tour: &mut Tour, name: &str) {
    tour.right_click(&format!("file {name}"));
    tour.click("remove");
    tour.wait_gone(&format!("file {name}"));
}

fn walk(look: &str, language: Language, mark: &str) {
    let size = (1440., 900.);
    let Some(mut tour) = tour("office", look, language, size, ows_office::entries()) else {
        return;
    };
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let own = |what: &str| format!("Homes {mark} {what} {}", now.as_secs());

    // Each kind has a home of its own, with a blank file, its templates and the last files.
    for kind in HOMES {
        go(&mut tour, kind);
        tour.wait("template blank");
        tour.wait("gallery");
        assert!(count(&tour) > 3, "{kind}");
        tour.shot(kind);
        assert_eq!(tour.sees("import"), kind != "board");
    }
    menu(&mut tour);
    gallery(&mut tour);

    // A file of a template and a blank one. Each opens in its editor, which is the files' place.
    let starter = "template target";
    let first = made(&mut tour, "sheet", |tour| tour.click(starter));
    assert_eq!(first["templateId"], "target");
    rename(&mut tour, &first, &own("targets"));
    let blank = made(&mut tour, "sheet", |tour| tour.click("template blank"));
    assert!(blank["templateId"].is_null());
    rename(&mut tour, &blank, &own("blank"));
    let looked = made(&mut tour, "sheet", |tour| {
        tour.click("gallery");
        tour.click("look target");
        dialog(tour, "template-look");
        tour.click("confirm");
    });
    assert!(!tour.sees("seek"), "the gallery is closed again");
    assert_eq!(looked["templateId"], "target");
    rename(&mut tour, &looked, &own("looked at"));

    stands(&mut tour, &own("targets"), &own("blank"));
    let brought = bring(&mut tour, &own("brought"));
    published(&mut tour, &blank, &own("template"));

    // What was removed comes back for whoever says so at once.
    remove(&mut tour, &own("blank"));
    tour.wait("toast-action");
    tour.shot("removed");
    tour.click("toast-action");
    tour.wait(&format!("file {}", own("blank")));
    for file in [own("blank"), own("targets"), own("looked at"), brought] {
        remove(&mut tour, &file);
    }
    let left = files(&api(&mut tour), "sheet");
    let is_own = |file: &Value| {
        let made = [&first, &blank, &looked];
        made.iter().any(|one| one["id"] == file["id"])
            || name(file).ends_with(&now.as_secs().to_string())
    };
    assert!(!left.iter().any(is_own), "the tour leaves nothing behind");

    // Those who like one of them put it on the rail, as any app.
    tour.click("app all");
    for kind in HOMES {
        tour.wait(&format!("card {kind}"));
    }
    tour.shot("all");
}
/// How many templates stand on the home, with the blank one.
fn count(tour: &Tour) -> usize {
    let names = tour.names();
    names
        .iter()
        .filter(|name| name.starts_with("template "))
        .count()
}

/// The way from one home to the next.
fn menu(tour: &mut Tour) {
    go(tour, "doc");
    tour.click("menu");
    for kind in HOMES {
        tour.wait(&format!("to {kind}"));
    }
    tour.shot("homes");
    tour.click("to sheet");
    tour.wait("template target");
}

/// The templates are looked through by words and by kinds, looked at and put away.
fn gallery(tour: &mut Tour) {
    tour.click("gallery");
    tour.wait("seek");
    tour.shot("gallery");
    let mut kinds = tour.names().into_iter();
    let kind = kinds.find(|name| name.starts_with("kind ") && name != "kind all");
    let kind = kind.expect("a kind of templates");
    let all = count(tour);
    tour.click(&kind);
    tour.wait_gone("template blank");
    assert!(count(tour) < all);
    tour.shot("gallery-kind");
    tour.click("seek");
    tour.write("zebra");
    tour.wait("no-templates");
    tour.shot("gallery-none");
    tour.keys("cmd-a backspace");
    tour.click("kind all");
    tour.wait("template blank");
    tour.hover("template target");
    tour.click("look target");
    dialog(tour, "template-look");
    tour.shot("template");
    tour.click("cancel");
    tour.wait_gone("template-look");
    tour.click("gallery");
    tour.wait_gone("seek");

    tour.click("templates");
    tour.click("hide-templates");
    tour.wait_gone("template blank");
    // Then a button in the head makes a blank one, and every home is without them.
    tour.wait("make");
    tour.shot("no-templates");
    go(tour, "doc");
    assert!(tour.sees("make") && !tour.sees("template blank"));
    go(tour, "sheet");
    tour.click("templates");
    tour.click("show-templates");
    tour.wait("template blank");
}

/// Whose files are shown, how they stand and in which order.
fn stands(tour: &mut Tour, first: &str, second: &str) {
    let (first, second) = (format!("file {first}"), format!("file {second}"));
    tour.click("owner");
    tour.shot("owner");
    tour.click("owner others");
    tour.wait_gone(&first);
    tour.click("owner");
    tour.click("owner me");
    tour.wait(&first);
    tour.click("owner");
    tour.click("owner anyone");
    tour.click("layout lines");
    tour.wait("layout cards");
    let (above, under) = (tour.wait(&second), tour.wait(&first));
    assert!(above.top() < under.top(), "the last one stands first");
    tour.shot("lines");
    tour.click("sort");
    tour.wait("sort title");
    tour.shot("sort");
    tour.click("sort title");
    tour.click("search");
    tour.write("homes ");
    // The words of a search stand in the place of the templates.
    tour.wait_gone("template blank");
    let (above, under) = (tour.wait(&second), tour.wait(&first));
    assert!(above.top() < under.top(), "a blank one is before targets");
    tour.shot("sought");
    tour.write("zebra");
    tour.wait("empty");
    tour.shot("none-found");
    tour.click("clear-search");
    tour.wait("template blank");
    tour.click("sort");
    tour.click("sort opened");
    tour.click("layout cards");
    tour.wait("layout lines");
}

/// A table of another program becomes a sheet, from the computer and out of Drive. Answers how both are called.
fn bring(tour: &mut Tour, title: &str) -> String {
    let here = std::env::temp_dir().join(format!("ows-office-{}", std::process::id()));
    std::fs::create_dir_all(&here).unwrap();
    let file = here.join(format!("{title}.csv"));
    std::fs::write(&file, "Name,Seats\nHarbor,12\n").unwrap();
    tour.click("import");
    tour.wait("import-computer");
    tour.shot("import");
    tour.answer([file]);
    tour.click("import-computer");
    tour.wait(&format!("file {title}"));
    tour.wait("toast-action");
    tour.shot("imported");
    let sheets = files(&api(tour), "sheet");
    assert_eq!(sheets.iter().filter(|file| name(file) == title).count(), 1);
    std::fs::remove_dir_all(&here).unwrap();
    title.to_owned()
}

/// What the organization published stands beside the product's, and a file is made of it.
fn published(tour: &mut Tour, source: &Value, title: &str) {
    let input = json!({
        "title": title, "category": "Tour", "kind": "sheet", "sourceFileId": source["id"],
    });
    let template = call(tour, "office.template.org.publish", input);
    go(tour, "doc");
    go(tour, "sheet");
    tour.click("templates organization");
    let card = format!("template {title}");
    tour.wait(&card);
    assert!(!tour.sees("template blank"));
    tour.shot("organization");
    let file = made(tour, "sheet", |tour| tour.click(&card));
    remove(tour, &name(&file));
    call(
        tour,
        "office.template.org.delete",
        json!({ "id": template["id"] }),
    );
    go(tour, "doc");
    go(tour, "sheet");
    tour.wait("template blank");
}

#[test]
#[ignore = "walks through a running workspace"]
fn in_english() {
    walk("slack:light", Language::English, "En");
}
#[test]
#[ignore = "walks through a running workspace"]
fn in_chinese() {
    walk("clear:dark", Language::Chinese, "Zh");
}
