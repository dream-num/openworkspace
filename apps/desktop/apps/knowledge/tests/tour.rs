//! The workspace's search and what suggests people, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-knowledge --test tour --
//! --ignored`. `OWS_TOUR_OTHER` is a file with the session of Grace Hopper, who shares a file with the first.
//! `OWS_TOUR_MODEL` is the address of `tests/support/model-stub.mjs`, where the workspace asks it.

use ows_client::{
    Address, Api, Client,
    transfer::{self, Destination},
};
use ows_shell::testing::tour;
use ows_ui::{Entry, Language, Route, inside, open, tour::Tour};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

const SETTLE: Duration = Duration::from_millis(600);

/// The part of another app as an app of its own: the tour walks through it without the app it stands in.
fn part(app: &'static str, id: &'static str, routes: &'static [&'static str]) -> Entry {
    ows_knowledge::offer();
    Entry {
        id: app,
        name: "knowledge.search.title",
        module: "knowledge",
        routes,
        pinned: true,
        page: inside::page(app, id).expect("the part is offered"),
    }
}

fn begin(
    name: &str,
    look: &str,
    language: Language,
    (app, id): (&'static str, &'static str),
) -> Option<Tour> {
    // The card about people stands in a page that scrolls. Alone it needs the room for all that somebody made.
    let (routes, height): (&[&str], f32) = if app == "agent" {
        (&["agent"], 3200.)
    } else {
        (&["copilot"], 800.)
    };
    let mut tour = tour(
        name,
        look,
        language,
        (1280., height),
        vec![part(app, id, routes)],
    )?;
    tour.update(|window, cx| open(Route::of([app, id]), window, cx));
    Some(tour)
}

/// Someone's own way to the workspace, by the variable that names the file with their session.
fn someone(cookie: &str) -> Api {
    let variable = |name| std::env::var(name).unwrap();
    let cookie = std::fs::read_to_string(variable(cookie)).unwrap();
    let address = Address::parse(&variable("OWS_TOUR")).unwrap().unencrypted();
    Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
}
fn me() -> Api {
    someone("OWS_TOUR_COOKIE")
}
fn call(api: &Api, id: &str, input: Value) -> Value {
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error:?}"))
}

/// What the stand-in for a model says to the next question.
fn next_answer(answer: Value) -> bool {
    let Ok(address) = std::env::var("OWS_TOUR_MODEL") else {
        return false;
    };
    let post = |path: &str, body: String| {
        let mut to = TcpStream::connect(address.trim_start_matches("http://")).unwrap();
        let length = body.len();
        write!(
            to,
            "POST /stub/{path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
             Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        )
        .unwrap();
        let mut said = String::new();
        to.read_to_string(&mut said).unwrap();
        assert!(said.starts_with("HTTP/1.1 2"), "{said}");
    };
    post("reset", String::new());
    let answers = json!([{ "text": answer.to_string() }]);
    post(
        "script",
        json!({ "model": "gpt-4.1", "responses": answers }).to_string(),
    );
    true
}

/// The smallest picture there is.
const PICTURE: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\
    \0\0\0\rIDATx\x9cc\xf8\xcf\xc0\xf0\x1f\0\x05\0\x01\xff\x89\x99=\x1d\0\0\0\0IEND\xaeB`\x82";

/// What a search by a word nobody else has can find: a note with the word in it, a picture with a star, a folder, a
/// note of somebody else that is shared, and a to-do that has to do with them. They are gone with this.
struct Made {
    me: Api,
    other: Api,
    word: String,
    note: String,
    picture: String,
    folder: String,
    shared: String,
    todo: String,
}
impl Made {
    fn new() -> Self {
        let (me, other) = (me(), someone("OWS_TOUR_OTHER"));
        let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
        let word = format!("quartz{}", now.as_millis() % 100_000_000);
        let send = |api: &Api, name: String, bytes: &[u8]| {
            let path = std::env::temp_dir().join(&name);
            std::fs::write(&path, bytes).unwrap();
            let to = Destination {
                name: Some(name),
                ..Default::default()
            };
            let file = transfer::upload(api, &path, &to, |_, _| true);
            std::fs::remove_file(path).unwrap();
            file.unwrap().unwrap()
        };
        let text = format!("The budget of {word} is 4200 for the spring.\n\nLeave at nine.");
        let note = send(&me, format!("Knowledge tour {word}.md"), text.as_bytes());
        let picture = send(&me, format!("{word} picture.png"), PICTURE);
        let star = json!({ "starred": true });
        let _: Value = me
            .patch(&format!("/workspace-api/files/{picture}"), &star)
            .unwrap();
        let shared = send(&other, format!("{word} shared.md"), b"Bring boots.");
        let id = |api: &Api| {
            let session: Value = api.get("/workspace-api/session").unwrap();
            session["principal"]["user"]["id"].clone()
        };
        let reader = json!({ "kind": "user", "id": id(&me) });
        let reader = json!({ "id": shared, "subject": reader, "role": "viewer", "notify": false });
        call(&other, "drive.access.grant", reader);
        let folder = json!({ "name": format!("{word} folder") });
        let folder = call(&me, "drive.folder.create", folder);
        let title = format!("Knowledge tour: order the {word} tiles");
        let todo = json!({ "title": title, "related": [id(&other)] });
        let todo = call(&me, "todos.item.create", todo);
        let id = |made: &Value| made["id"].as_str().unwrap().to_owned();
        let made = Self {
            note,
            picture,
            shared,
            folder: id(&folder),
            todo: id(&todo),
            word,
            me,
            other,
        };
        // The workspace reads what is in a file a moment after it arrived.
        let query = json!({ "query": made.word });
        let found = (0..60).any(|_| {
            std::thread::sleep(Duration::from_secs(1));
            let found = call(&made.me, "knowledge.search", query.clone()).to_string();
            let all = ["4200", "tiles", "picture.png", "shared.md"];
            all.iter().all(|one| found.contains(one))
        });
        assert!(found, "the workspace never found {}", made.word);
        made
    }
}
impl Drop for Made {
    /// Also after something failed, so that nothing stays behind.
    fn drop(&mut self) {
        let _ = self
            .me
            .call_value("todos.item.delete", &json!({ "item": self.todo }));
        for (api, file) in [
            (&self.me, &self.note),
            (&self.me, &self.picture),
            (&self.me, &self.folder),
            (&self.other, &self.shared),
        ] {
            let path = format!("/workspace-api/files/{file}");
            let _: Result<Value, _> = api.patch(&path, &json!({ "trashedAt": 1 }));
            let _: Result<Value, _> = api.delete(&path);
        }
    }
}

fn until(tour: &mut Tour, what: &str, done: impl Fn(&mut Tour) -> bool) {
    for _ in 0..200 {
        if done(tour) {
            return;
        }
        tour.pass(Duration::from_millis(60));
    }
    tour.shot("lost");
    panic!("{what}: never; there are {:?}", tour.names());
}

/// Takes an entry of the menu that a button opens.
fn pick(tour: &mut Tour, menu: &str, entry: &str) {
    tour.click(menu);
    tour.pass(SETTLE);
    // A long menu begins at what is chosen.
    for down in [-600., 600.] {
        let near = entry.split(' ').next().unwrap_or_default();
        if let Some(near) = tour.first(near).filter(|_| !tour.sees(entry)) {
            tour.scroll(&near, down);
            tour.pass(SETTLE);
        }
    }
    tour.wait(entry);
    tour.click(entry);
    tour.pass(SETTLE);
}

/// How many lines of files found by name, and of sources, there are.
fn lines(tour: &Tour) -> (usize, usize) {
    let names = tour.names();
    let count = |begins: &str| names.iter().filter(|name| name.starts_with(begins)).count();
    (count("file "), count("result "))
}
fn finds(tour: &mut Tour, files: usize, sources: usize, what: &str) {
    until(tour, what, |tour| lines(tour) == (files, sources));
}

fn search(look: &str, language: Language) {
    let Some(mut tour) = begin("knowledge-search", look, language, ("copilot", "search")) else {
        return;
    };
    let tour = &mut tour;
    tour.wait("hint");
    let made = Made::new();
    let word = &made.word;
    let picture = format!("file {word} picture.png");
    tour.shot("nothing-searched");

    // Without a word a type of file looks through Drive.
    tour.click("type");
    tour.wait("type image");
    tour.shot("types");
    tour.click("type image");
    tour.wait(&picture);
    tour.wait_gone("hint");
    assert_eq!(lines(tour).1, 0, "nothing is searched for");
    tour.shot("browsed");
    pick(tour, "type", "type folder");
    tour.wait(&format!("file {word} folder"));
    assert!(!tour.sees(&picture), "a picture is no folder");
    pick(tour, "type", "type any");
    // Drive stays chosen, and all of it is no search.
    tour.wait("more-names");
    let before = lines(tour).0;
    tour.click("more-names");
    until(tour, "more names", |tour| lines(tour).0 > before);
    tour.click("clear-filters");
    tour.wait("hint");

    tour.click("find");
    tour.write(word);
    finds(tour, 0, 5, "all of it");
    tour.shot("found");
    drop(tour.opened());
    // The arrows lead from the field along what was found and back, and Enter opens it.
    tour.keys("down down enter");
    let second = tour.opened();
    assert_eq!(second.len(), 1, "one was opened: {second:?}");
    tour.keys("up enter");
    let first = tour.opened();
    assert!(first.len() == 1 && first != second, "{first:?}");
    // They stand among all else that Tab leads to as well.
    tour.keys("tab enter");
    assert_eq!(tour.opened(), second);
    tour.keys("up up");
    tour.keys("end");
    tour.write("0");
    tour.wait("empty");
    tour.keys("backspace");
    finds(tour, 0, 5, "the arrow led back into the field");

    // Each filter of the chips, by itself.
    tour.click("source todos.item");
    finds(tour, 0, 1, "the to-do alone");
    assert!(!tour.sees("names-only"), "only files have a name alone");
    tour.shot("todos-alone");
    tour.click("source todos.item");
    finds(tour, 0, 5, "the tab again takes it back");
    pick(tour, "type", "type image");
    finds(tour, 0, 1, "the picture alone");
    pick(tour, "date", "choose today");
    finds(tour, 0, 1, "it is from today");
    tour.click("names-only");
    until(tour, "it is found by its name", |tour| {
        tour.sees(&picture) && lines(tour) == (1, 0)
    });
    pick(tour, "type", "type any");
    finds(tour, 4, 0, "each file by its name");
    tour.shot("names-alone");
    // Another app has no files, and so none of the filters of files.
    pick(tour, "more-apps", "source projects.project");
    tour.wait("empty");
    assert!(!tour.sees("type") && !tour.sees("names-only"));
    tour.shot("another-app");
    tour.click("clear-filters");
    finds(tour, 0, 5, "nothing narrows it");

    // The client's own search leads here with what it was narrowed by, and with nothing where it was not.
    let lead = |name: &str, value: &str, tour: &mut Tour| {
        let route = Route::of(["copilot", "search"]).with("q", word);
        let route = route.with(name, value);
        tour.update(|window, cx| open(route, window, cx));
    };
    lead("type", "todos.item", tour);
    finds(tour, 0, 1, "one by an address");
    lead("type", "", tour);
    finds(tour, 0, 5, "all by an address");
    lead("date", "today", tour);
    finds(tour, 0, 5, "today, by an address");
    tour.click("clear-filters");

    panel(tour, language);

    // The model names the first of what it was given, which is the only source of its answer.
    let answer = "The budget is **4200** for the spring [1].";
    let answer = json!({ "found": true, "answer": answer, "used": [1] });
    if next_answer(answer) {
        answers(tour, &made);
    }
    tour.click("find");
    tour.keys("secondary-a");
    tour.write("zzxxqqnothing");
    tour.wait("empty");
    tour.shot("nothing-found");
}

/// All the filters in their panel, and those that are left as chips when it is closed.
fn panel(tour: &mut Tour, language: Language) {
    let part = |id: &str| format!("choose {}", language.text(id));
    let chosen = |tour: &mut Tour, field: &str, id: &str| pick(tour, field, &part(id));
    tour.click("more-filters");
    tour.wait("filters");
    tour.shot("filters");
    // Files are narrowed by what they are, whose, where, and by their star.
    chosen(tour, "owner", "knowledge.search.owner.others");
    finds(tour, 0, 1, "what somebody else shared");
    chosen(tour, "location", "knowledge.search.sharedWithMe");
    finds(tour, 0, 1, "it is shared with me");
    chosen(tour, "file-type", "knowledge.types.image");
    tour.wait("empty");
    chosen(tour, "owner", "knowledge.search.owner.me");
    tour.wait("empty");
    chosen(tour, "location", "knowledge.search.myFiles");
    finds(tour, 0, 1, "the picture");
    tour.click("starred");
    tour.pass(SETTLE);
    finds(tour, 0, 1, "it has a star");
    tour.shot("filters-of-files");
    tour.click("run-filters");
    tour.wait_gone("filters");
    finds(tour, 0, 1, "the picture is still there");
    tour.shot("chips");
    tour.click("without owner");
    tour.click("without location");
    tour.wait_gone("without owner");
    tour.click("without starred");
    tour.wait_gone("without starred");
    pick(tour, "type", "type any");
    finds(tour, 0, 4, "every file");

    // The content and the person belong together, and a name alone leaves no room for them.
    tour.click("more-filters");
    chosen(tour, "source-type", "knowledge.search.allSources");
    finds(tour, 0, 5, "all sources");
    chosen(tour, "field", "knowledge.search.fields.comment");
    tour.wait("empty");
    tour.click("person");
    tour.write("grace");
    tour.wait("found Grace Hopper");
    tour.click("found Grace Hopper");
    tour.pass(SETTLE);
    tour.click("more-filters");
    tour.wait("without person");
    tour.wait("without field");
    tour.shot("person");
    tour.click("without field");
    tour.wait_gone("without field");
    finds(tour, 0, 1, "what has to do with Grace");
    tour.click("names-only");
    tour.wait_gone("without person");
    finds(tour, 4, 0, "names are nobody's");
    tour.click("more-filters");
    tour.wait("filters");
    tour.shot("names-in-the-panel");
    tour.click("reset");
    finds(tour, 0, 5, "nothing is set");

    // Days of one's own, of which one alone counts as well.
    chosen(tour, "dates", "knowledge.date.custom");
    tour.wait("from");
    tour.some_day("from");
    tour.some_day("through");
    tour.shot("days");
    tour.click("more-filters");
    tour.wait("without from");
    tour.click("without from");
    tour.wait_gone("without from");
    tour.click("without through");
    tour.wait_gone("without through");
    finds(tour, 0, 5, "any time");

    // Without a mouse: Escape closes the panel and leads back to its chip, Enter there opens it, and the fields follow.
    tour.click("more-filters");
    tour.click("person");
    tour.keys("escape");
    tour.wait_gone("filters");
    tour.keys("enter");
    tour.wait("filters");
    tour.keys("tab enter");
    tour.wait(&part("knowledge.search.allSources"));
    tour.keys("down down enter");
    tour.wait("clear-filters");
    tour.keys("escape");
    tour.wait_gone("filters");
    tour.click("clear-filters");
    finds(tour, 0, 5, "nothing is set again");
}

fn answers(tour: &mut Tour, made: &Made) {
    // What was found before stays in sight until the search without filters has come back.
    tour.wait("ask");
    tour.pass(Duration::from_millis(1500));
    tour.click("ask");
    tour.wait("answer");
    tour.pass(Duration::from_millis(1500));
    tour.shot("answer");
    // Both the answer and what was found can be reported; the first of them is told here.
    tour.click("report");
    tour.wait("wrong inaccurate");
    tour.pass(Duration::from_millis(500));
    tour.click("wrong inaccurate");
    tour.click("note");
    tour.write("It was 4300.");
    tour.shot("report");
    tour.click("confirm");
    let told = tour.until("the problem is told", |_| {
        let told = call(&made.me, "copilot.feedback.list", json!({ "limit": 10 }));
        let told = told["items"].as_array().unwrap().clone();
        told.into_iter()
            .find(|one| one["outputId"].as_str().unwrap().contains(&made.word))
    });
    assert_eq!(told["note"], "It was 4300.");
    let id = json!({ "id": told["id"] });
    call(&made.me, "copilot.feedback.delete", id);
    tour.pass(Duration::from_millis(500));
}

#[test]
#[ignore = "walks through a running workspace"]
fn search_in_english() {
    search("google:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn search_in_chinese() {
    search("clear:dark", Language::Chinese);
}

fn people(look: &str, language: Language) {
    let api = std::env::var("OWS_TOUR_MODEL").map(|_| me());
    // Only my own workspace suggests people. There, a to-do says what Ada works on.
    let todo = api.as_ref().map(|api| {
        let title = json!({ "title": "Knowledge tour: plan the harbour budget" });
        let todo = call(api, "todos.item.create", title);
        std::thread::sleep(Duration::from_secs(5));
        todo["id"].clone()
    });
    let Some(mut tour) = begin(
        "knowledge-people",
        look,
        language,
        ("agent", "contributions"),
    ) else {
        return;
    };
    tour.wait("about");
    tour.pass(SETTLE);
    tour.shot("mine");
    let hide = "hide Knowledge tour: plan the harbour budget";
    if todo.is_ok() {
        tour.click(hide);
        tour.pass(Duration::from_millis(1200));
        tour.shot("hidden");
    }
    // A workspace that is not mine finds its own people by a word of theirs.
    let about = std::env::var("OWS_TOUR_ABOUT");
    tour.click("about");
    tour.write(about.as_deref().unwrap_or("harbour"));
    tour.keys("enter");
    if todo.is_ok() {
        tour.wait("nobody");
        tour.shot("nobody");
        tour.click(hide);
        tour.pass(Duration::from_millis(1200));
        tour.click("find-people");
        tour.wait("colleague Ada Lovelace");
    }
    tour.pass(SETTLE);
    let mut waits = 0;
    while about.is_ok() && tour.first("who ").is_none() {
        assert!(waits < 20, "nobody is suggested");
        waits += 1;
        tour.pass(SETTLE);
    }
    tour.shot("found");
    // The face of a colleague who is found opens their card.
    if let Some(who) = tour.first("who ") {
        let card = who.replacen("who", "card", 1);
        tour.hover(&who);
        tour.wait(&card);
        tour.pass(SETTLE);
        tour.shot("card");
        tour.hover("about");
        tour.wait_gone(&card);
    }
    if let (Ok(api), Ok(todo)) = (&api, &todo) {
        call(api, "todos.item.delete", json!({ "item": todo }));
    }
}

#[test]
#[ignore = "walks through a running workspace"]
fn people_in_english() {
    people("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn people_in_chinese() {
    people("google:dark", Language::Chinese);
}
