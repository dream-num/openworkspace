//! The menus, the toolbar and the name of an editor, which the client draws, over the document that the page draws.

use super::{
    bars::copy,
    walk::{api, at, call, file, language, make, text_of, trash, uncovered, upload},
};
use ows_client::Api;
use ows_ui::{Route, Workspace, apart, share, tour::Stands};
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
    stage.wait("acts").await;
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

    // The ways to share are the client's own, and nothing of the page opens for them.
    stage.click("share-options").await;
    stage.wait("share manage").await;
    stage.shot("words-share").await;
    stage.key("escape").await;
    if stage.update(|_, cx| Workspace::of(cx).has("chat")) {
        // This window runs Files alone. Observe what it hands to Drive at the shared dialog entry.
        struct Picked(String, share::Action);
        impl gpui::Global for Picked {}
        share::draws(|file, action, _, cx| cx.set_global(Picked(file.id, action)));
        stage.click("menu file").await;
        stage.wait("file.email").await;
        stage.hover("file.share").await;
        stage.wait("file.share.chat").await;
        stage.shot("words-chat").await;
        stage.click("file.share.chat").await;
        stage
            .until("the native sharing dialog", async || {
                stage.update(|_, cx| {
                    let picked = cx.try_global::<Picked>()?;
                    assert_eq!(picked.0, doc);
                    assert_eq!(picked.1, share::Action::Chat);
                    Some(())
                })
            })
            .await;
    }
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
    stage.resize(900., 700.).await;
    stage.click("tools-more").await;
    stage.click("tool.functions").await;
    stage.pass(Duration::from_millis(500)).await;
    stage.shot("cells-functions").await;
    stage.key("escape").await;
    stage.key("escape").await;
    stage.wait_gone("tool.functions").await;
    // What has no room.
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
        let mut copied = None;
        stage.wait(&format!("name {name}")).await;
        if kind == "pdf" {
            // It is shown first, without a frame, and edited as a copy when the person says so. The copy is a file of
            // its own.
            uncovered(&stage).await;
            let made = copy(&stage.page().await).await;
            let before = std::mem::replace(&mut stage, file(&client, &made).await);
            before.close();
            copied = Some(made);
        }
        stage.wait("acts").await;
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
        copied.iter().chain([&id]).for_each(|id| trash(&api, id));
    }
    client.close();
}

/// Fetches the editors ahead, as the client does a while after it has started.
async fn have_editors(stage: &Stage) {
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
}

/// The files of the page stay on the computer and are fetched ahead, and the session is not among them. It leaves both
/// where a client would, so it runs where `OWS_KEEP_FILES` asks for it, and it wipes them at the end.
pub(crate) async fn kept(stages: &Stages) {
    if std::env::var_os("OWS_KEEP_FILES").is_none() {
        return;
    }
    let stage = at(stages, "google:light", language()).await;
    let api = api(&stage);
    have_editors(&stage).await;
    let store = stage.update(|_, cx| Workspace::of(cx).store.clone());
    let here = || {
        let mark = store.choice::<String>("web.editors");
        mark.filter(|mark| !mark.is_empty())
    };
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

/// When the parts of a file are there after it was opened in the client's window: its name, its menus, the file itself,
/// the end of its outline, and the use of the menus. The first of a kind has no menus to begin with, the next ones have
/// those of the first. Going back to one is at once, and so is taking it into a window of its own.
pub(crate) async fn timed(stages: &Stages) {
    const PARTS: [&str; 5] = ["name", "menus", "file", "clear", "menus work"];
    let stage = at(stages, "clear:light", language()).await;
    let api = api(&stage);
    let kinds = std::env::var("OWS_KINDS").unwrap_or("sheet doc slide".to_owned());
    if std::env::var_os("OWS_KEEP_FILES").is_some() {
        have_editors(&stage).await;
    }
    // As on a computer with the memory for it.
    apart::has_memory(16 << 30);
    stage.update(ows_files::make_ready);
    stage.pass(Duration::from_secs(9)).await;
    let client = stage;
    for kind in kinds.split(' ') {
        let files = [make(&api, kind), make(&api, kind), make(&api, kind)];
        for (turn, (id, name)) in [
            ("first", &files[0]),
            ("next", &files[1]),
            ("third", &files[2]),
            ("back", &files[0]),
            ("again", &files[1]),
            ("window", &files[1]),
        ] {
            let mut took = [None; PARTS.len()];
            let mut pictures = 0;
            let place = Route::of(["file", id]);
            let asked = Instant::now();
            client.update(|window, cx| {
                Workspace::expect_file(id, name, kind, cx);
                if turn == "window" {
                    apart::opens(&place, window, cx);
                } else {
                    ows_ui::open(place.clone(), window, cx);
                }
            });
            let own = match turn {
                "window" => Some(client.turn_to(&place).await),
                _ => None,
            };
            let stage = own.as_ref().unwrap_or(&client);
            while took.iter().any(Option::is_none) {
                stage.draws_after(Duration::from_millis(4)).await;
                let there = |name: &str| Stands::place(name).is_some();
                let named = there(&format!("name {name}"));
                let now = [
                    named,
                    named && (there("menu file") || there("menu all")),
                    named && !there("outline"),
                    named && !there("outline") && !there("outline-fades"),
                    named && there("acts"),
                ];
                for (took, now) in took.iter_mut().zip(now) {
                    if now && took.is_none() {
                        *took = Some(asked.elapsed().as_millis());
                    }
                }
                // A picture takes a while: none is taken where the next thing is about to come.
                if std::env::var_os("OWS_STAGES").is_some() && pictures == 0 && named {
                    pictures = 1;
                    stage.shot(&format!("stages-{kind}-{turn}-1")).await;
                }
                if asked.elapsed() > Duration::from_secs(20) {
                    stage.shot("lost").await;
                    panic!("{kind}, {turn}: {took:?}, there are {:?}", Stands::names());
                }
            }
            let said = PARTS.iter().zip(took);
            let said: Vec<_> = said
                .map(|(part, took)| format!("{part} {}", took.unwrap()))
                .collect();
            println!("{kind}, {turn}: {} ms", said.join(", "));
            stage.shot(&format!("stages-{kind}-{turn}-2")).await;
            stage.pass(Duration::from_millis(3000)).await;
            stage.shot(&format!("stages-{kind}-{turn}-3")).await;
            if let Some(own) = own {
                own.press_close();
                client.pass(Duration::from_millis(500)).await;
            }
        }
        files.iter().for_each(|(id, _)| trash(&api, id));
    }
    client.close();
}

const MARK: &str = "window.openWorkspaceWalk";
/// The page of a document that is open already, and shows it at once.
async fn used<'a>(stage: &'a Stage, name: &str) -> OnPage<'a> {
    stage.wait(&format!("name {name}")).await;
    stage.wait("acts").await;
    assert!(Stands::place("outline").is_none(), "it loads again");
    let page = stage.page().await;
    assert_eq!(page.run(&format!("return String({MARK})")).await, "used");
    page
}

/// Documents one after the other in the client's window. The first two keep their pages, on a computer with little
/// memory. The next file has the page of the one that was left first, which has saved what was typed last. Each shows its
/// own text, name and menus. One that is taken into a window of its own is there as it stands, and so it is when that
/// window has closed and it is opened again.
pub(crate) async fn turns(stages: &Stages) {
    let stage = at(stages, "clear:light", language()).await;
    let api = api(&stage);
    let files = [make(&api, "doc"), make(&api, "doc"), make(&api, "sheet")];
    let words = ["Alpha is the first", "Beta is the second"];
    let mut turned = vec![];
    // The last two rounds look at what the first two wrote. A sheet between them has the same page too.
    for (round, at) in [0, 1, 0, 2, 1].into_iter().enumerate() {
        let (id, name) = &files[at];
        stage.update(|window, cx| {
            Workspace::expect_file(id, name, if at == 2 { "sheet" } else { "doc" }, cx);
            ows_ui::open(Route::of(["file", id]), window, cx);
        });
        stage.wait(&format!("name {name}")).await;
        // The outline goes when the document has been drawn, and not when the one before it has gone. The name is there
        // before both.
        while Stands::place("page").is_none() || Stands::place("outline").is_some() {
            stage.draws_after(Duration::from_millis(4)).await;
        }
        let page = stage.page().await;
        let drawn = "return document.querySelector('.univer-host canvas') ? 'drawn' : document.body.innerText + document.querySelector('.message, .mi-host, .editor-lost, [contenteditable=true]')?.outerHTML.slice(0, 300)";
        assert_eq!(page.run(drawn).await, "drawn", "round {round}");
        stage.wait("acts").await;
        turned.push(page.run(&format!("return String({MARK} ?? 'new')")).await);
        page.run(&format!("{MARK} = 'used'; return ''")).await;
        let at_file = page.run("return location.hash").await;
        assert_eq!(at_file, format!("#/file/{id}"), "round {round}");
        // One document is in the page, and the toolbar is that of its kind.
        let open = "return String(document.querySelectorAll('.univer-host').length)";
        assert_eq!(page.run(open).await, "1", "round {round}");
        let currency = Stands::place("tool.currency").is_some();
        stage.shot(&format!("turns-{round}")).await;
        if round < 2 {
            stage.pass(Duration::from_millis(1200)).await;
            page.click_into_text(400., 200.).await;
            stage.write(words[at]).await;
        } else if at < 2 {
            assert!(
                !currency,
                "round {round}: a document has the tools of a sheet"
            );
            stage.pass(Duration::from_millis(800)).await;
            stage.click("tool.bold").await;
        }
        stage.click("leave-place").await;
        stage.wait_gone("page").await;
        if round < 2 {
            has(&stage, &api, id, words[at]).await;
        }
        // Whoever goes on before the page has saved gets a new one.
        stage.pass(Duration::from_millis(1500)).await;
    }
    println!("the pages were {}", turned.join(", "));
    assert_eq!(turned[2..], ["used"; 3], "a page was made anew");

    let (id, name) = &files[1];
    let place = Route::of(["file", id]);
    stage.update(|window, cx| ows_ui::open(place.clone(), window, cx));
    used(&stage, name).await;
    stage.update(|window, cx| apart::opens(&place, window, cx));
    let own = stage.turn_to(&place).await;
    used(&own, name).await.click_into_text(400., 200.).await;
    own.write(" and goes on").await;
    own.shot("turns-window").await;
    own.click("tool.bold").await;
    stage.wait_gone("page").await;
    own.press_close();
    stage
        .until("the end of its window", async || {
            (stage.windows() == 0).then_some(())
        })
        .await;
    has(&stage, &api, id, "and goes on").await;
    stage.update(|window, cx| ows_ui::open(place.clone(), window, cx));
    used(&stage, name).await.click_into_text(700., 200.).await;
    stage.write(" here").await;
    stage.shot("turns-client").await;
    has(&stage, &api, id, "goes on here").await;
    for (at, words) in words.iter().enumerate() {
        let text = text_of(&api, &files[at].0);
        assert!(text.contains(words), "{text}");
        assert!(!text.contains(["Beta", "Alpha"][at]), "{text}");
    }
    files.iter().for_each(|(id, _)| trash(&api, id));
    stage.close();
}
