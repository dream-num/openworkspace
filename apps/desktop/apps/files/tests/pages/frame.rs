//! The menus, the toolbar and the name of an editor, which the client draws, over the document that the page draws.

use super::walk::{api, at, call, file, language, make, text_of, trash, upload};
use ows_client::Api;
use ows_ui::Workspace;
use ows_web::testing::{OnPage, Stage, Stages};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Opens a file and waits until the page has said what its frame holds.
async fn open(client: &Stage, id: &str, name: &str) -> Stage {
    let stage = file(client, id).await;
    stage.wait(&format!("name {name}")).await;
    stage.wait("share").await;
    stage
}
/// The document has the keyboard still, after something was pressed over it.
fn writes(page: &OnPage) {
    assert!(page.has_keyboard(), "the document has lost the keyboard");
}
async fn has(stage: &Stage, api: &Api, id: &str, text: &str) {
    stage
        .until(&format!("{text} in the workspace"), async || {
            text_of(api, id).contains(text).then_some(())
        })
        .await;
}
fn starred(api: &Api, id: &str) -> bool {
    call(api, "drive.file.search", json!({ "starred": true }))["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|file| file["id"] == id))
}

/// A text: its menus and their levels, the look of what is chosen, a table, what the menus are searched for, and the
/// name in the bar. What is typed in between goes into the document without another click.
pub(crate) async fn words(stages: &Stages) {
    let client = at(stages, "google:light", language()).await;
    let api = api(&client);
    let (doc, name) = make(&api, "doc");
    let stage = open(&client, &doc, &name).await;
    let page = stage.page().await;
    // The page has left its own rows out, and the document begins where the client's end.
    page.wait("document.querySelector('.univer-host canvas')")
        .await;
    assert_eq!(
        page.run("return String(document.querySelectorAll('.ow-menubar, .ow-toolbar-bar').length)")
            .await,
        "0"
    );
    stage.pass(Duration::from_millis(1500)).await;
    page.click_into_text(400., 200.).await;
    stage.write("The crane comes at ten").await;
    has(&stage, &api, &doc, "The crane comes at ten").await;
    stage.shot("words").await;

    // Bold for what is chosen, from the toolbar, and the button shows it.
    stage.key("cmd-a").await;
    stage.click("tool.bold").await;
    writes(&page);
    stage.shot("words-bold").await;
    // A color, and one that is typed.
    stage.click("tool.color").await;
    stage.wait("color-typed").await;
    stage.shot("words-colors").await;
    stage.click("color-typed").await;
    stage.write("#1a73e8").await;
    stage.key("enter").await;
    stage.wait_gone("color-typed").await;
    writes(&page);
    // Its size: a step, and a number that is typed.
    stage.click("tool.size more").await;
    stage.pass(Duration::from_millis(300)).await;
    stage.click("tool.size").await;
    stage.key("cmd-a").await;
    stage.write("20").await;
    stage.key("enter").await;
    stage.pass(Duration::from_millis(500)).await;
    writes(&page);
    stage.shot("words-look").await;

    // The menus: one after the other under the pointer, and a level beside its entry.
    stage.click("menu file").await;
    stage.wait("file.download").await;
    stage.shot("words-file").await;
    stage.hover("menu format").await;
    stage.wait("format.text").await;
    stage.wait_gone("file.download").await;
    stage.hover("format.text").await;
    stage.wait("format.text.italic").await;
    stage.shot("words-format").await;
    stage.click("format.text.italic").await;
    stage.wait_gone("format.text").await;
    writes(&page);
    // By keyboard: in, along, and out again.
    stage.click("menu insert").await;
    stage.wait("insert.table").await;
    stage.key("down").await;
    stage.key("down").await;
    stage.key("right").await;
    stage.pass(Duration::from_millis(300)).await;
    stage.shot("words-keys").await;
    stage.key("escape").await;
    stage.key("escape").await;
    stage.wait_gone("insert.table").await;
    writes(&page);

    // Another line, straight on, and a table under it.
    stage.key("down").await;
    stage.key("enter").await;
    stage.write("Bring the plan").await;
    has(&stage, &api, &doc, "Bring the plan").await;
    stage.key("enter").await;
    stage.click("menu insert").await;
    stage.hover("insert.table").await;
    stage.hover("cell 3 4").await;
    stage.shot("words-table").await;
    stage.click("cell 3 4").await;
    stage.wait_gone("insert.table").await;
    stage.pass(Duration::from_millis(1200)).await;
    stage.shot("words-with-table").await;

    // The search of the menus.
    stage.click("menus-find").await;
    stage.wait("menus-field").await;
    stage
        .write(if language() == ows_ui::Language::Chinese {
            "字数"
        } else {
            "word count"
        })
        .await;
    stage.wait("tools.word-count").await;
    stage.shot("words-find").await;
    stage.key("escape").await;
    stage.wait_gone("menus-field").await;

    // Chinese through an input method, right after a press in the bar.
    page.click_into_text(400., 200.).await;
    stage.click("tool.italic").await;
    page.compose(&["zhong", "zhong w"], "\u{4e2d}\u{6587}")
        .await;
    has(&stage, &api, &doc, "\u{4e2d}\u{6587}").await;

    // The star and the name, in the bar.
    stage.click("star").await;
    stage
        .until("a star", async || starred(&api, &doc).then_some(()))
        .await;
    stage.click("menu file").await;
    stage.click("file.rename").await;
    stage.wait("rename-field").await;
    stage.shot("words-rename").await;
    stage.key("cmd-a").await;
    let renamed = format!("{name} b");
    stage.write(&renamed).await;
    stage.key("enter").await;
    stage.wait(&format!("name {renamed}")).await;

    // What the page has a window of its own for.
    stage.click("share").await;
    page.wait("document.querySelector('[role=dialog]')").await;
    stage.shot("words-share").await;
    stage.key("escape").await;
    page.wait("!document.querySelector('[role=dialog]')").await;
    stage.click("comments").await;
    stage.pass(Duration::from_millis(900)).await;
    stage.shot("words-comments").await;
    trash(&api, &doc);
    stage.close();
    client.close();
}

/// A spreadsheet in the dark: what stands at another cell, a list of formats, what cannot be done and why, and a narrow
/// window, where what has no room is under a button.
pub(crate) async fn cells(stages: &Stages) {
    let client = at(stages, "slack.plum:dark", language()).await;
    let api = api(&client);
    let (sheet, name) = make(&api, "sheet");
    let input = json!({ "id": sheet, "cell": "A1", "rows": [["Item", "Cost", "Share"], ["Crane", 1200, 0.5], ["Plan", 80, 0.25]] });
    call(&api, "office.sheet.write", input);
    let stage = open(&client, &sheet, &name).await;
    let page = stage.page().await;
    page.wait("document.querySelector('.univer-host canvas')")
        .await;
    stage.pass(Duration::from_millis(1800)).await;
    page.click_at(180., 88.).await;
    stage.click("tool.bold").await;
    stage.click("tool.currency").await;
    stage.pass(Duration::from_millis(500)).await;
    stage.shot("cells").await;
    // Straight on: the cell is written in without another click.
    stage.write("90").await;
    stage.key("enter").await;
    stage
        .until("the number", async || {
            let read = json!({ "id": sheet, "range": "A1:C4" });
            call(&api, "office.sheet.read", read)
                .to_string()
                .contains("90")
                .then_some(())
        })
        .await;
    stage.click("menu format").await;
    stage.hover("format.number").await;
    stage.pass(Duration::from_millis(400)).await;
    stage.shot("cells-format").await;
    stage.key("escape").await;
    stage.key("escape").await;
    stage.wait_gone("format.number").await;
    stage.click("tool.borders").await;
    stage.pass(Duration::from_millis(500)).await;
    stage.shot("cells-borders").await;
    stage.key("escape").await;
    // Under the button for what has no room: a list within the list.
    stage.click("tools-more").await;
    stage.click("tool.functions").await;
    stage.pass(Duration::from_millis(500)).await;
    stage.shot("cells-functions").await;
    stage.key("escape").await;
    stage.key("escape").await;
    stage.wait_gone("tool.functions").await;
    // What has no room.
    stage.resize(900., 700.).await;
    stage.wait("tools-more").await;
    stage.click("tools-more").await;
    stage.pass(Duration::from_millis(500)).await;
    stage.shot("cells-narrow").await;
    stage.key("escape").await;
    trash(&api, &sheet);
    stage.close();
    client.close();
}

/// The other editors have the same frame.
pub(crate) async fn others(stages: &Stages) {
    let client = at(stages, "google:light", language()).await;
    let api = api(&client);
    for kind in ["pdf", "base", "board", "slide", "smartdoc"] {
        let (id, name) = match kind {
            "pdf" => upload(&api),
            _ => make(&api, kind),
        };
        let mut stage = file(&client, &id).await;
        stage.wait(&format!("name {name}")).await;
        if kind == "pdf" {
            // It is shown first, without a frame, and edited as a copy when the person says so. The copy is a file of
            // its own, and has a window of its own.
            let page = stage.page().await;
            for button in [
                "[data-testid=drive-preview-edit-btn]:not(:disabled)",
                "[data-testid=drive-edit-copy-dialog] button.primary:not(:disabled)",
            ] {
                page.click(&format!("document.querySelector('{button}')"))
                    .await;
            }
            let there = || {
                let places = client.places();
                places.into_iter().find(|place| place.part(1) != Some(&id))
            };
            let copy = client.until("the copy", async || there()).await;
            let before = std::mem::replace(&mut stage, client.turn_to(&copy).await);
            before.close();
        }
        stage.wait("share").await;
        let page = stage.page().await;
        page.wait(
            "document.querySelector('.univer-host canvas, .univer-host [contenteditable=true]')",
        )
        .await;
        stage.pass(Duration::from_secs(2)).await;
        stage.shot(&format!("frame-{kind}")).await;
        // A base and a board have one button for all menus.
        let one = matches!(kind, "base" | "board");
        let menu = if one { "menu all" } else { "menu insert" };
        stage.click(menu).await;
        stage.pass(Duration::from_millis(500)).await;
        stage.shot(&format!("frame-{kind}-menu")).await;
        stage.key("escape").await;
        stage.close();
        trash(&api, &id);
    }
    client.close();
}

/// The files of the page stay on the computer and are fetched ahead, and the session is not among them. It leaves both
/// where a client would, so it runs where `OWS_KEEP_FILES` asks for it, and it wipes them at the end.
pub(crate) async fn kept(stages: &Stages) {
    if std::env::var_os("OWS_KEEP_FILES").is_none() {
        return;
    }
    let stage = at(stages, "google:light", language()).await;
    let api = api(&stage);
    let store = stage.update(|_, cx| Workspace::of(cx).store.clone());
    let began = Instant::now();
    stage.update(ows_web::get_editors);
    let here = || {
        store
            .choice::<String>("web.editors")
            .filter(|mark| !mark.is_empty())
    };
    while here().is_none() {
        assert!(
            began.elapsed() < Duration::from_secs(200),
            "the editors did not come"
        );
        stage.pass(Duration::from_millis(500)).await;
    }
    println!("the editors were here after {:.1?}", began.elapsed());
    for kind in ["sheet", "doc", "slide", "sheet"] {
        let (id, name) = make(&api, kind);
        let asked = Instant::now();
        let window = open(&stage, &id, &name).await;
        window
            .page()
            .await
            .wait("document.querySelector('.univer-host canvas')")
            .await;
        println!("{kind} after {:.1?}", asked.elapsed());
        window.close();
        trash(&api, &id);
    }
    // The person's session is in the keychain alone.
    let cookie = std::fs::read_to_string(std::env::var("OWS_TOUR_COOKIE").unwrap()).unwrap();
    let secret = cookie.trim().split_once('=').unwrap().1.to_owned();
    let home = PathBuf::from(std::env::var("HOME").unwrap()).join("Library/WebKit");
    let own = std::env::current_exe().unwrap();
    let own = own.file_name().unwrap().to_string_lossy().into_owned();
    let mut files = vec![];
    below(&home.join(&own), &mut files);
    assert!(!files.is_empty(), "nothing is kept in {own}");
    for file in &files {
        let bytes = std::fs::read(file).unwrap_or_default();
        let held = bytes
            .windows(secret.len())
            .any(|part| part == secret.as_bytes());
        assert!(!held, "{} holds the session", file.display());
    }
    println!("{} files are kept, none holds the session", files.len());
    // Whoever leaves the workspace takes them along.
    stage.sign_out().await;
    assert!(here().is_none());
    let mut left = vec![];
    below(&home.join(&own), &mut left);
    println!("{} files are left after signing out", left.len());
    assert!(left.len() < files.len() / 10, "{left:?}");
}
fn below(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.path() {
            path if path.is_dir() => below(&path, files),
            path => files.push(path),
        }
    }
}
