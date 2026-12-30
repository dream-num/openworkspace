//! Files in windows of their own.

use ows_client::Api;
use ows_ui::{Language, Route, Workspace, apart, tour::Stands};
use ows_web::testing::{Stage, Stages, browsed, play};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    time::{Duration, Instant},
};

pub(crate) async fn at(stages: &Stages, look: &str, language: Language) -> Stage {
    ows_files::offer();
    stages
        .shell("files", look, language, (1180., 760.), vec![])
        .await
}
pub(crate) fn api(stage: &Stage) -> Api {
    stage.update(|_, cx| Workspace::of(cx).api.clone())
}
pub(crate) fn call(api: &Api, id: &str, input: Value) -> Value {
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}
/// A file of the test's own, and its name.
pub(crate) fn make(api: &Api, kind: &str) -> (String, String) {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = format!("Files {kind} {}", now.as_millis());
    let input = json!({ "kind": kind, "name": name });
    let made = call(api, "office.document.create", input);
    (made["id"].as_str().unwrap().to_owned(), name)
}
/// Sends `page.pdf` as the workspace takes files.
pub(crate) fn upload(api: &Api) -> (String, String) {
    const PDF: &[u8] = include_bytes!("../page.pdf");
    const SUM: &str = "728124d9f6225e10b7b849df14e41c58a167ef896ede097959c87c6984241a9f";
    upload_bytes(api, "pdf", "application/pdf", PDF, SUM)
}
fn upload_bytes(api: &Api, ext: &str, media: &str, bytes: &[u8], sum: &str) -> (String, String) {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = format!("Files {ext} {}.{ext}", now.as_millis());
    let input = json!({ "name": name, "mediaType": media, "size": bytes.len(), "sha256": sum });
    let begun = call(api, "drive.upload.start", input);
    let address = api.address().to_string();
    let host = address.trim_start_matches("http://");
    let path = begun["url"].as_str().unwrap();
    let path = path.strip_prefix(&address).unwrap_or(path);
    let cookie = std::fs::read_to_string(std::env::var("OWS_TOUR_COOKIE").unwrap()).unwrap();
    let mut wire = std::net::TcpStream::connect(host).unwrap();
    let head = format!(
        "PATCH {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: {address}\r\nCookie: {}\r\nConnection: close\r\n\
         Upload-Offset: 0\r\nContent-Type: application/offset+octet-stream\r\nContent-Length: {}\r\n\r\n",
        cookie.trim(),
        bytes.len()
    );
    wire.write_all(head.as_bytes()).unwrap();
    wire.write_all(bytes).unwrap();
    let mut answer = String::new();
    wire.read_to_string(&mut answer).unwrap();
    let input = json!({ "upload": begun["id"] });
    let done = call(api, "drive.upload.get", input);
    let file = done["fileId"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"));
    (file.to_owned(), name)
}
pub(crate) fn trash(api: &Api, id: &str) {
    call(api, "drive.file.trash", json!({ "id": id }));
}
pub(crate) fn text_of(api: &Api, id: &str) -> String {
    call(api, "office.doc.read", json!({ "id": id })).to_string()
}
/// Opens a file, and goes on in its window.
pub(crate) async fn file(client: &Stage, id: &str) -> Stage {
    let stage = client.apart(Route::of(["file", id])).await;
    patient(&stage, is_uncovered).await;
    stage
}

/// Gives a busy computer the seconds of `OWS_TOUR_PATIENCE`, before the stage's own wait for the same begins.
pub(crate) async fn patient(stage: &Stage, done: impl Fn() -> bool) {
    let longest = std::env::var("OWS_TOUR_PATIENCE").ok();
    let longest = longest.and_then(|said| said.parse().ok()).unwrap_or(0);
    let begun = Instant::now();
    while !done() && begun.elapsed().as_secs() < longest {
        // The outline goes with a frame of the window, which nothing else asks for here.
        stage.draws_after(Duration::from_millis(250)).await;
    }
}

/// Whether the outline of a file has gone. Until then it takes the clicks, and what is in the page takes none.
fn is_uncovered() -> bool {
    let covered = ["outline", "outline-fades"].map(Stands::place);
    Stands::place("page").is_some() && covered.iter().all(Option::is_none)
}
pub(crate) async fn uncovered(stage: &Stage) {
    patient(stage, is_uncovered).await;
    let shown = "the file without its outline";
    stage
        .until(shown, async || is_uncovered().then_some(()))
        .await;
}

/// The language of the workspace's own person, which the pages follow: Chinese where `OWS_LANGUAGE` says so.
pub(crate) fn language() -> Language {
    match std::env::var("OWS_LANGUAGE").as_deref() {
        Ok("zh") => Language::Chinese,
        _ => Language::English,
    }
}

/// Each file has a window: typing in one, another beside it, their names, links into them, and closing right after
/// typing.
async fn windows(stages: &Stages) {
    let client = at(stages, "google:light", language()).await;
    let api = api(&client);
    let (doc, name) = make(&api, "doc");
    let place = Route::of(["file", &doc]);
    let text = file(&client, &doc).await;
    text.wait(&format!("name {name}")).await;
    let page = text.page().await;
    page.wait("document.querySelector('canvas')").await;
    text.pass(Duration::from_millis(1500)).await;
    page.click_into_text(400., 250.).await;
    text.write("Agenda for Monday").await;
    text.until("the text in the workspace", async || {
        text_of(&api, &doc)
            .contains("Agenda for Monday")
            .then_some(())
    })
    .await;

    // A comment, and the link a notification has for it, in the file that is open already.
    let said = call(
        &api,
        "office.comment.add",
        json!({ "id": doc, "quote": "Agenda", "text": "Shall we start earlier?" }),
    );
    let comment = said["commentId"].as_str().unwrap();
    let count = client.windows();
    client.apart(place.clone().with("commentId", comment)).await;
    assert_eq!(client.windows(), count, "the file has a window already");
    text.page()
        .await
        .wait("document.body.innerText.includes('Shall we start earlier?')")
        .await;
    text.shot("comment").await;

    // Another file beside it, in a window of its own. The page renames it, and its window follows.
    let (sheet, sheets_name) = make(&api, "sheet");
    let cells = file(&client, &sheet).await;
    assert_eq!(client.windows(), count + 1);
    let page = cells.page().await;
    page.wait("document.querySelector('canvas')").await;
    cells.pass(Duration::from_millis(1500)).await;
    // Written in turn, without a click in between: each window has a keyboard of its own.
    let pages = text.page().await;
    pages.click_into_text(400., 250.).await;
    text.pass(Duration::from_millis(400)).await;
    text.write(" and").await;
    page.click_at(180., 88.).await;
    cells.write("7").await;
    cells.key("enter").await;
    text.write(" Tuesday").await;
    text.until("what was written in turn", async || {
        let read = json!({ "id": sheet, "range": "A1:C4" });
        let number = call(&api, "office.sheet.read", read)
            .to_string()
            .contains('7');
        let words = text_of(&api, &doc).contains("Agenda for Monday and Tuesday");
        (number && words).then_some(())
    })
    .await;
    let renamed = format!("{sheets_name} b");
    let input = json!({ "id": sheet, "name": renamed });
    call(&api, "drive.file.update", input);
    cells.wait(&format!("name {renamed}")).await;

    // The menus of the editor have everything else.
    cells.shot("menu").await;
    assert!(
        Stands::place("more").is_none(),
        "a second menu stands there"
    );
    browsed();
    cells.click("browser").await;
    assert!(browsed()[0].ends_with(&format!("/#/file/{sheet}")));
    // With its keys it closes, and the other one stays.
    cells.key("cmd-w").await;
    let gone = Route::of(["file", &sheet]);
    client
        .until("one window less", async || {
            client.window_of(&gone).is_none().then_some(())
        })
        .await;

    // Closed while the last word is still on its way.
    text.write(" soon").await;
    text.press_close();
    client
        .until("no window", async || {
            client.window_of(&place).is_none().then_some(())
        })
        .await;
    assert!(
        text_of(&api, &doc).contains(" soon"),
        "{}",
        text_of(&api, &doc)
    );
    trash(&api, &doc);
    trash(&api, &sheet);
    client.close();
}

/// Every kind of file there is, without the client's window in between.
async fn kinds(stages: &Stages) {
    let client = at(stages, "slack.plum:dark", language()).await;
    let api = api(&client);
    for kind in ["doc", "smartdoc", "sheet", "slide", "base", "board"] {
        let (id, name) = make(&api, kind);
        let stage = file(&client, &id).await;
        stage.wait(&format!("name {name}")).await;
        stage
            .page()
            .await
            .wait("document.querySelector('canvas, [contenteditable=true]')")
            .await;
        stage.pass(Duration::from_secs(2)).await;
        stage.shot(kind).await;
        stage.close();
        trash(&api, &id);
    }
    // One that was made elsewhere and is only uploaded. Its page has no head that repeats the window's.
    let (pdf, name) = upload(&api);
    let stage = file(&client, &pdf).await;
    stage.wait(&format!("name {name}")).await;
    let page = stage.page().await;
    page.wait("document.body.innerText.includes('PDF')").await;
    page.wait(
        "document.querySelector('.dv-bar') && !document.querySelector('.dv-bar > h1')?.offsetWidth",
    )
    .await;
    stage.pass(Duration::from_secs(2)).await;
    stage.shot("pdf").await;
    stage.close();
    trash(&api, &pdf);
    client.close();
}

/// An original workbook in Drive uses the editor page, even though it opens read-only.
/// Open it twice through the door, then directly after turning off offline editing.
async fn xlsx(stages: &Stages) {
    let client = at(stages, "google:light", language()).await;
    let api = api(&client);
    let media = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    let bytes = include_bytes!("../../../../../../tests/fixtures/prices.xlsx");
    let sum = "86e51180ae45b130b89549b1d8f0e04349beab4113530289d940140bca94585d";
    let (id, _) = upload_bytes(&api, "xlsx", media, bytes, sum);
    for keeps in [true, true, false] {
        client.update(|_, cx| {
            let here = Workspace::of(cx);
            ows_client::gate::keep_documents(keeps, &here.store, &here.account());
        });
        let stage = file(&client, &id).await;
        // Reconnecting may replace the page while the conversion is in flight.
        let ready = r#"return document.querySelector(
            '[data-testid=drive-office-preview-host][data-readonly=true][data-state=ready] canvas'
        ) ? location.origin : ''"#;
        let from = stage
            .until("the original workbook", async || {
                let from = stage.page().await.run(ready).await;
                (!from.is_empty()).then_some(from)
            })
            .await;
        assert_eq!(from != api.address().to_string(), keeps);
        stage.close();
    }
    trash(&api, &id);
    client.close();
}

/// Each kind of file in the client's own window, which has one head: the client's, or that of the page where the page
/// draws one. Then into a window of its own and back.
async fn inside(stages: &Stages) {
    let kinds = std::env::var("OWS_KINDS").unwrap_or("doc sheet base site pdf".to_owned());
    let look = std::env::var("OWS_LOOK").unwrap_or("clear:light".to_owned());
    let client = at(stages, &look, language()).await;
    let api = api(&client);
    let count = client.windows();
    for kind in kinds.split(' ') {
        let (id, name) = match kind {
            "pdf" => upload(&api),
            "site" => {
                let name = "Files of a site".to_owned();
                let files = json!([{ "path": "index.html", "content": "<h1>Opening hours</h1>" }]);
                let input = json!({ "name": name, "files": files });
                let made = call(&api, "sites.project.create", input);
                (made["id"].as_str().unwrap().to_owned(), name)
            }
            _ => make(&api, kind),
        };
        let place = Route::of(["file", &id]);
        client.update(|window, cx| ows_ui::open(place.clone(), window, cx));
        uncovered(&client).await;
        let page = client.page().await;
        let outline = "document.querySelector('[data-u-comp=workbench-skeleton-content]')";
        let another = page
            .run(&format!("return String(Boolean({outline}))"))
            .await;
        assert_eq!(another, "false", "{kind}: one outline gave way to another");
        client.pass(Duration::from_millis(2500)).await;
        client.shot(&format!("inside-{kind}")).await;
        assert_eq!(client.windows(), count, "{kind} opened a window");
        // The name stands in one head.
        let page = client.page().await;
        let heads = "document.querySelector('a.editor-home, .editor-float, .ss-bar')";
        let own = page.run(&format!("return String(Boolean({heads}))")).await == "true";
        let said = Stands::place(&format!("name {name}")).is_some();
        assert!(
            own != said,
            "{kind}: the page has a head: {own}, the client: {said}"
        );
        client.wait("browser").await;
        // Into a window of its own.
        if kind == "site" {
            client.click("more").await;
            client.wait("zoom-in").await;
            client.shot("menu-site").await;
            client.click("copy-link").await;
            let copied = client.update(|_, cx| cx.read_from_clipboard()?.text());
            assert!(copied.unwrap().ends_with(&format!("/#/file/{id}")));
        }
        let taken = place.clone();
        client.update(move |window, cx| apart::opens(&taken, window, cx));
        let apart = client.turn_to(&place).await;
        apart.wait("page").await;
        client.wait_gone("page").await;
        apart.pass(Duration::from_millis(2500)).await;
        apart.shot(&format!("inside-{kind}-window")).await;
        apart.press_close();
        client
            .until("the end of its window", async || {
                (client.windows() == count).then_some(())
            })
            .await;
        trash(&api, &id);
    }
    client.close();
}

/// What a comment says goes into a project from the page itself, which has the button and the dialog for it. The way to
/// the project leaves the page, and the client opens it.
async fn evidence(stages: &Stages) {
    let client = at(stages, "clear:light", language()).await;
    let api = api(&client);
    let (doc, name) = make(&api, "doc");
    let input = json!({ "id": doc, "text": "The crane comes at ten." });
    call(&api, "office.doc.write", input);
    let made = call(&api, "projects.project.create", json!({ "title": name }));
    let project = made["id"].as_str().unwrap();
    // The project the file belongs to is chosen already when the dialog opens.
    let file = json!({ "workspace": "default", "type": "drive.file", "id": doc });
    let input =
        json!({ "projectId": project, "resource": file, "bindingRole": "primary_artifact" });
    call(&api, "projects.project.bind", input);
    let input = json!({ "id": doc, "quote": "crane", "text": "Is ten too early?" });
    let said = call(&api, "office.comment.add", input);
    let comment = said["commentId"].as_str().unwrap();
    let place = Route::of(["file", &doc]).with("commentId", comment);
    let stage = client.apart(place).await;
    let page = stage.page().await;
    page.wait("document.body.innerText.includes('Is ten too early?')")
        .await;
    stage.pass(Duration::from_millis(800)).await;
    // The editor shows what can be done with a comment while the mouse is over it: its menu is the last of them.
    let said = "document.querySelector('[id^=PANEL-] .univer-max-h-80 > :first-child')";
    page.click(said).await;
    let menu = format!("[...({said}?.querySelectorAll('button[aria-haspopup]') ?? [])].pop()");
    page.click(&menu).await;
    let offer = "document.querySelector('[data-testid=office-comment-use-as-evidence]')";
    page.wait(offer).await;
    stage.shot("comment-menu").await;
    page.click(offer).await;
    let add = "document.querySelector('.psect-primary:not(:disabled)')";
    page.wait(add).await;
    stage.shot("comment-to-project").await;
    page.click(add).await;
    let there = "document.querySelector('.psect-dialog a')";
    page.wait(there).await;
    stage.shot("comment-added").await;
    let kept = call(
        &api,
        "projects.project.get",
        json!({ "projectId": project }),
    );
    let mut kept = kept["bindings"].as_array().unwrap().iter();
    assert!(
        kept.any(|one| one["communication"]["anchor"]["quote"]["exact"] == "Is ten too early?")
    );
    browsed();
    page.click(there).await;
    let address = format!("/#/projects/p/{project}?section=communication");
    let left = stage
        .until("the way to the project", async || browsed().pop())
        .await;
    assert!(left.ends_with(&address), "{left}");

    let input = json!({ "projectId": project });
    let version = call(&api, "projects.project.archive", input)["version"].take();
    let input = json!({ "projectId": project, "expectedVersion": version });
    call(&api, "projects.project.remove", input);
    trash(&api, &doc);
    stage.close();
    client.close();
}

/// A recording of a meeting, which a walk cannot make by itself: `OWS_TOUR_RECORDING` names one that is there to be read.
async fn recording(stages: &Stages) {
    let Ok(id) = std::env::var("OWS_TOUR_RECORDING") else {
        return;
    };
    let client = at(stages, "clear:light", language()).await;
    let stage = file(&client, &id).await;
    let page = stage.page().await;
    let media = "document.querySelector('video, audio')";
    page.wait(media).await;
    stage.pass(Duration::from_millis(1500)).await;
    stage.shot("recording").await;
    page.wait(&format!("(() => {{ const it = {media}; it.muted = true; it.play().catch(() => 0); return it.currentTime > 0.2 }})()"))
        .await;
    stage.shot("recording-plays").await;
    stage.close();
    client.close();
}

pub fn main() {
    let part = std::env::args().nth(1);
    play(async move |stages| {
        macro_rules! run {
            ($($name:ident)*) => {$(
                if part.as_deref().is_none_or(|part| part == stringify!($name)) {
                    $name(stages).await;
                    println!("{} ... ok", stringify!($name));
                }
            )*};
        }
        run!(windows kinds xlsx inside evidence recording);
        use super::frame::{cells, kept, others, timed, turns, words};
        run!(words cells others turns timed kept);
        use super::bars::bars;
        run!(bars);
        use super::chosen::{
            boards, boxes, elsewhere, grid, pictures, shapes, slides, tables, texts,
        };
        run!(shapes texts tables grid slides pictures boxes boards elsewhere);
        use super::linked::linked;
        run!(linked);
        use super::offline::offline;
        run!(offline);
    });
}
