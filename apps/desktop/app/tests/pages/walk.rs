//! The way through the client and its pages.

#[path = "../../src/apps.rs"]
mod apps;

use ows_client::transfer::{Destination, upload};
use ows_ui::{Language, Route, Workspace, offer, open};
use ows_web::testing::{Stages, play};
use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc, time::Duration};

/// A person starts on the company home where the organization has one, and has a file in a window of its own.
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

/// A file opens at the right of the list it was opened from, which leads on to the next one, or of the conversation it
/// was sent in. It has a window of its own when the person asks for one: by the menu of its line, or by the second press
/// of a double click.
async fn opening(stages: &Stages) {
    let size = (1280., 800.);
    let look = std::env::var("OWS_LOOK").unwrap_or_else(|_| "clear:light".into());
    let language = match std::env::var("OWS_LANGUAGE").as_deref() {
        Ok("zh") => Language::Chinese,
        _ => Language::English,
    };
    let client = stages
        .shell("client", &look, language, size, apps::all())
        .await;
    let api = client.update(|_, cx| Workspace::of(cx).api.clone());
    let call = |id: &str, input: Value| {
        api.call_value(id, &input)
            .unwrap_or_else(|error| panic!("{id}: {error}"))
    };
    let now = std::time::SystemTime::now();
    let now = now.duration_since(std::time::UNIX_EPOCH).unwrap();
    let name = format!("Opening {}", now.as_millis());
    let next = format!("{name} b");
    let make = |kind: &str, name: &str| {
        let made = json!({ "kind": kind, "name": name });
        let made = call("office.document.create", made);
        let id = made["id"].as_str().unwrap().to_owned();
        // Among those with a star it is seen without scrolling.
        call("drive.file.update", json!({ "id": id, "starred": true }));
        id
    };
    let (id, other) = (make("sheet", &name), make("doc", &next));
    let text = format!("{name}.md");
    let letter = {
        let path = std::env::temp_dir().join(&text);
        std::fs::write(&path, "# Opening\n\nAt **nine**, with a map.\n").unwrap();
        let to = Destination {
            name: Some(text.clone()),
            ..Destination::default()
        };
        let sent = upload(&api, &path, &to, |_, _| true).unwrap().unwrap();
        std::fs::remove_file(path).unwrap();
        call("drive.file.update", json!({ "id": sent, "starred": true }));
        sent
    };
    let place = Route::of(["file", &id]);
    let (line, head) = (format!("file {name}"), format!("name {name}"));
    let alone = async || {
        let one = async || (client.windows() == 0).then_some(());
        client.until("the client's window alone", one).await;
    };
    let is_there = |name: &str| {
        let name = name.to_owned();
        client.update(move |_, _| ows_ui::tour::Stands::place(&name).is_some())
    };

    client.click("app all").await;
    client.click("card drive").await;
    client.click("place starred").await;
    client.click(&line).await;
    client.wait(&head).await;
    assert_eq!(client.windows(), 0, "a file opened a window unasked");
    // The list stays, with names alone. A click in it goes on to the next one.
    client.wait_gone("column name").await;
    client
        .page()
        .await
        .wait("document.querySelector('canvas')")
        .await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening").await;
    client.click(&format!("file {next}")).await;
    client.wait(&format!("name {next}")).await;
    client.wait(&line).await;
    client
        .page()
        .await
        .wait("document.querySelector('canvas')")
        .await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening-next").await;
    // Another place of Drive leaves the document open.
    client.click("beside-place").await;
    client.click("to files").await;
    client.wait(&format!("name {next}")).await;
    // In the order of opening too the lines stay where they are, until the document is left.
    client.click("beside-place").await;
    client.click("to recent").await;
    let tops = || {
        let names = [format!("file {next}"), line.clone()];
        client.update(move |_, _| {
            names.map(|name| ows_ui::tour::Stands::place(&name).map(|place| place.top()))
        })
    };
    client.wait(&line).await;
    client.pass(Duration::from_millis(600)).await;
    let stood = tops();
    assert!(stood[0] < stood[1], "the last one opened comes first");
    client.click(&line).await;
    client.wait(&head).await;
    client.pass(Duration::from_millis(2000)).await;
    assert_eq!(tops(), stood, "the lines moved under the pointer");
    client.click("leave-place").await;
    client.wait("column name").await;
    client.pass(Duration::from_millis(600)).await;
    let [below, above] = tops();
    assert!(above < below, "the whole list has its order again");
    client.click(&format!("file {next}")).await;
    client.wait(&format!("name {next}")).await;
    client.click("beside-place").await;
    client.click("to starred").await;
    client.wait(&line).await;
    // A text is drawn by the client itself, in the same place. A click with the box chooses, and opens nothing.
    client.click(&format!("file {text}")).await;
    client.wait("preview").await;
    client.wait_gone("page").await;
    client.wait(&line).await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening-text").await;
    client.double_click(&format!("file {text}")).await;
    let shown = Route::of(["drive", "preview", &letter]);
    let own = client.turn_to(&shown).await;
    own.wait("preview").await;
    client.wait_gone("preview").await;
    own.pass(Duration::from_millis(600)).await;
    own.shot("opening-text-window").await;
    own.press_close();
    alone().await;
    // Where it stood has closed, and what was open before it does not come back.
    client.wait("column name").await;
    assert!(!is_there(&format!("name {next}")) && !is_there("leave-place"));
    client.click(&format!("choose {text}")).await;
    client.wait("do share").await;
    client.shot("opening-chosen").await;
    client.click("clear-chosen").await;
    client.wait_gone("do share").await;
    client.click(&format!("file {next}")).await;
    client.wait(&format!("name {next}")).await;

    // In a wide window the places stand there as well.
    client.resize(1600., 900.).await;
    client.wait("place starred").await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening-wide").await;
    client.resize(1280., 800.).await;
    client.wait_gone("place starred").await;
    // Drawn wide enough they stand there in any window, and the list keeps its least. Two clicks take it back.
    let wide = async || f32::from(client.page().await.place().size.width);
    let usual = wide().await;
    client.drag("alone-grip", 300.).await;
    client.wait("place starred").await;
    let less = wide().await;
    assert!((less - (usual - 300.)).abs() < 3., "{usual} {less}");
    client.shot("opening-drawn").await;
    client.drag("alone-grip", 900.).await;
    let least = wide().await;
    assert!((439. ..less).contains(&least), "{least}");
    client.drag("alone-grip", -1100.).await;
    client.wait_gone("place starred").await;
    let most = wide().await;
    assert!((most - (usual + 40.)).abs() < 3., "{usual} {most}");
    client.shot("opening-narrow").await;
    client.double_click("alone-grip").await;
    client.pass(Duration::from_millis(300)).await;
    assert_eq!(wide().await, usual);
    client.click("leave-place").await;
    client.wait("column name").await;
    client.wait_gone("page").await;
    assert!(is_there(&line), "the list is where it was left");

    // The menu of its line.
    client.click(&format!("more {name}")).await;
    client.click("window").await;
    let own = client.turn_to(&place).await;
    own.wait(&head).await;
    client.wait("column name").await;
    own.wait("page").await;
    own.press_close();
    alone().await;

    // The first press on what the search found opens it here. The second takes it out, and the list is there again.
    client.click("find").await;
    client.wait("search-all").await;
    client.write(&name).await;
    client.double_click(&format!("found {name}")).await;
    let own = client.turn_to(&place).await;
    own.wait(&head).await;
    client.wait_gone("search-all").await;
    client.wait("column name").await;
    client.shot("opening-apart").await;
    // Whoever asks for it now comes to that window.
    client.click(&line).await;
    client.pass(Duration::from_millis(600)).await;
    assert_eq!(client.windows(), 1);
    assert!(is_there("column name"));
    own.press_close();
    alone().await;
    // So does a double click in the list, which stays as it was.
    client.double_click(&line).await;
    let own = client.turn_to(&place).await;
    own.wait(&head).await;
    client.wait("column name").await;
    own.press_close();
    alone().await;

    // One that was sent in a conversation stands beside what is said about it.
    let made = json!({ "kind": "space", "name": name, "people": [] });
    let room = call("chat.conversation.create", made)["id"].clone();
    let text = format!("{}/#/file/{id}", api.address());
    let said = json!({ "conversation": room, "text": text });
    call("chat.message.send", said);
    let there = Route::of(["chat", "c", room.as_str().unwrap()]);
    client.update(move |window, cx| open(there, window, cx));
    let card = format!("link {name}");
    client.click(&card).await;
    client.wait(&head).await;
    client.wait(&card).await;
    client.wait("composer").await;
    client
        .page()
        .await
        .wait("document.querySelector('canvas')")
        .await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening-chat").await;
    // The conversation is drawn wider there too, and has room for what stands beside it then.
    client.resize(1600., 900.).await;
    client.pass(Duration::from_millis(600)).await;
    let usual = wide().await;
    client.drag("alone-grip", 300.).await;
    client.pass(Duration::from_millis(600)).await;
    let less = wide().await;
    assert!((less - (usual - 300.)).abs() < 3., "{usual} {less}");
    client.click("tool-members").await;
    client.wait("panel").await;
    client.wait("composer").await;
    client.shot("opening-chat-drawn").await;
    client.click("close-panel").await;
    client.drag("alone-grip", -900.).await;
    client.pass(Duration::from_millis(600)).await;
    client.shot("opening-chat-narrow").await;
    client.double_click("alone-grip").await;
    client.pass(Duration::from_millis(300)).await;
    assert_eq!(wide().await, usual);
    client.resize(1280., 800.).await;
    client.click("leave-place").await;
    client.wait_gone("page").await;
    client.wait("composer").await;

    call("chat.conversation.delete", json!({ "conversation": room }));
    for id in [id, other, letter] {
        call("drive.file.trash", json!({ "id": id }));
    }
    client.close();
}

/// The viewer must not inherit the workspace session or load anything from outside.
async fn local_canvas(file: &ows_web::testing::Stage) {
    // The old web view can still be on screen while Drive hands off to the local viewer.
    let page = file
        .until("local Office canvas", async || {
            let page = file.page().await;
            let ready = page
                .run("return document.querySelector('main[data-state=ready] canvas') ? 'yes' : ''")
                .await;
            (ready == "yes").then_some(page)
        })
        .await;
    assert_eq!(page.run("return location.hostname").await, "127.0.0.1");
    assert_eq!(page.run("return document.cookie").await, "");
    let external = page
        .run(
            "return performance.getEntriesByType('resource')\
        .filter(r => r.name.startsWith('http') && new URL(r.name).origin !== location.origin)\
        .map(r => r.name).join(',')",
        )
        .await;
    assert_eq!(external, "");
}

/// The workspace need not serve preview components. Retry against a signed release,
/// then open the same document with the publisher unavailable.
async fn local_preview(stages: &Stages, sample: std::path::PathBuf) {
    use ows_computer::preview::Library;
    use ows_ui::files::{LocalFiles, preview};
    let language = match std::env::var("OWS_LANGUAGE").as_deref() {
        Ok("en") => Language::English,
        _ => Language::Chinese,
    };
    let client = stages
        .shell("local", "clear:light", language, (1152., 760.), apps::all())
        .await;
    let folder = std::env::temp_dir().join(ows_client::new_id());
    let store = ows_client::Store::open(&folder).unwrap();
    let publisher = std::env::var("OWS_PREVIEW_PUBLISHER").expect("signed preview publisher");
    for (step, downloads) in [("first", publisher), ("cached", String::new())] {
        let provide = |locations| {
            let library =
                Library::for_account(store.clone(), "test reader".into()).with_downloads(locations);
            client.update(|_, cx| {
                cx.set_global(LocalFiles {
                    importer: std::sync::Arc::new(library),
                    show: ows_files::open_local,
                });
            });
        };
        let missing = if step == "first" {
            use ows_client::testing::{answer, workspace};
            let (address, requests) = workspace(vec![answer("404 Not Found", "", "")]);
            provide(address.to_string());
            Some(requests)
        } else {
            provide(downloads.clone());
            None
        };
        client.update(|window, cx| {
            preview(sample.clone(), window, cx);
            preview(sample.clone(), window, cx);
        });
        let route = client
            .until("local viewer", async || {
                client
                    .places()
                    .into_iter()
                    .find(|place| place.part(0) == Some("local-file"))
            })
            .await;
        let file = client.turn_to(&route).await;
        file.wait("local-preview").await;
        assert_eq!(client.windows(), 1, "the same file reuses its window");
        if let Some(requests) = missing {
            file.wait("local-retry").await;
            assert_eq!(requests.iter().count(), 1);
            file.shot("missing").await;
            provide(downloads);
            file.click("local-retry").await;
        }
        local_canvas(&file).await;
        let page = file.page().await;
        file.pass(Duration::from_millis(350)).await;
        file.shot(step).await;
        let pages = page
            .run("return document.querySelector('#root > main > footer span')?.textContent || ''")
            .await;
        if !pages.is_empty() {
            page.run("document.querySelector('#root > main > footer button:last-child').click(); return 'next'")
                .await;
            page.wait(
                "document.querySelector('#root > main > footer button:first-child:not(:disabled)')",
            )
            .await;
            assert_ne!(
                page.run("return document.querySelector('#root > main > footer span').textContent")
                    .await,
                pages
            );
        }
        if step == "cached" {
            page.run("document.querySelector('main').dataset.state = 'error'; return 'failed'")
                .await;
            file.wait("local-retry").await;
            file.shot("viewer-error").await;
            file.click("local-retry").await;
            file.page()
                .await
                .wait("document.querySelector('main[data-state=ready] canvas')")
                .await;
        }
        file.press_close();
        client
            .until("the preview closed", async || {
                (client.windows() == 0).then_some(())
            })
            .await;
    }
    client.close();
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The first online view keeps both the original and the signed components. Cutting
/// the workspace during the next open must not leave the remote conversion error up.
async fn cached_preview(stages: &Stages, publisher: String) {
    use ows_computer::preview::Library;
    use ows_shell::testing::{Line, shell_at};
    use ows_ui::{files::LocalFiles, tour::Tour};

    let (address, cookie) = Tour::at().unwrap();
    let line = Line::to(&address);
    let folder = std::env::temp_dir().join(ows_client::new_id());
    let store = ows_client::Store::open(&folder).unwrap();
    let look = "google:light";
    let language = Language::English;
    ows_files::offer();
    let shell = shell_at(
        &line.address,
        &cookie,
        look,
        language,
        vec![],
        store.clone(),
    );
    let client = stages
        .open("cached-drive", look, language, (1180., 760.), shell)
        .await;
    let api = client.update(|_, cx| {
        let here = Workspace::of(cx);
        let api = here.api.clone();
        let library = Library::for_account(store.clone(), here.account()).with_downloads(publisher);
        cx.set_global(LocalFiles {
            importer: std::sync::Arc::new(library),
            show: ows_files::open_local,
        });
        api
    });
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/prices.xlsx");
    let to = Destination {
        name: Some(format!("{}.xlsx", ows_client::new_id())),
        media_type: Some(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".into(),
        ),
        ..Destination::default()
    };
    let id = upload(&api, &sample, &to, |_, _| true).unwrap().unwrap();
    let route = Route::of(["file", &id]);
    let ready = r#"return document.querySelector(
        '[data-testid=drive-office-preview-host][data-readonly=true][data-state=ready] canvas'
    ) ? 'yes' : ''"#;
    let online = client.apart(route.clone()).await;
    online
        .until("Drive preview", async || {
            (online.page().await.run(ready).await == "yes").then_some(())
        })
        .await;
    client
        .until("preview components saved", async || {
            (!store.preview_releases().is_empty()).then_some(())
        })
        .await;
    online.close();
    line.cut();
    for step in ["cut", "offline"] {
        // The original and the signed viewer suffice even after eviction of the web app.
        if step == "offline" {
            store.drop_answers(&api.address().to_string(), "page /");
        }
        let file = client.apart(route.clone()).await;
        file.wait("local-preview").await;
        local_canvas(&file).await;
        file.shot(step).await;
        if step == "offline" {
            line.mend();
            file.until("Drive after reconnect", async || {
                (file.page().await.run(ready).await == "yes").then_some(())
            })
            .await;
        }
        file.close();
    }
    api.call_value("drive.file.trash", &json!({ "id": id }))
        .unwrap();
    client.close();
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}

pub fn main() {
    let asked: Vec<_> = std::env::args().skip(1).collect();
    let asked = move |name: &str| asked.is_empty() || asked.iter().any(|one| one == name);
    play(async move |stages| {
        if asked("cached-preview")
            && let Ok(publisher) = std::env::var("OWS_PREVIEW_PUBLISHER")
        {
            cached_preview(stages, publisher).await;
            println!("cached-preview ... ok");
        }
        if asked("local-preview")
            && let Some(sample) = std::env::var_os("OWS_PREVIEW_SAMPLE")
        {
            local_preview(stages, sample.into()).await;
            println!("local-preview ... ok");
        }
        if asked("leaving") {
            leaving(stages).await;
            println!("leaving ... ok");
        }
        if asked("opening") {
            opening(stages).await;
            println!("opening ... ok");
        }
    });
}
