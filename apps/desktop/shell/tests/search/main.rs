//! The search, looked at: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-shell --test search -- --ignored`. The apps
//! are places here that say where the search led.

mod gate;

use gate::Gate;
use gpui::{AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use gpui_component::WindowExt;
use ows_shell::testing::{compose, tour_at};
use ows_ui::{Entry, Language, Named, Page, Route, open, tour::Tour};
use std::time::Duration;

struct Place(String);
impl Page for Place {
    fn go(&mut self, route: &Route, _: &mut Window, cx: &mut Context<Self>) {
        self.0 = route.to_string();
        cx.notify();
    }
}
impl Render for Place {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = format!("place {}", self.0);
        let page = div().relative().size_full().p(px(16.));
        page.child(self.0.clone()).named(name)
    }
}
macro_rules! places {
    ($($id:literal $name:literal $module:literal $first:literal $($route:literal)*,)*) => {
        vec![$(Entry {
            id: $id,
            name: $name,
            module: $module,
            routes: &[$first, $($route),*],
            pinned: true,
            page: |_, cx| Box::new(cx.new(|_| Place(String::new()))),
        }),*]
    };
}
fn places() -> Vec<Entry> {
    places![
        "chat" "ui.source.chat" "chat" "chat",
        "drive" "ui.source.drive" "drive" "files" "file" "folder" "search",
        "mail" "ui.source.mail" "mail" "mail",
        "calendar" "ui.source.calendar" "calendar" "calendar",
        "tasks" "shell.find.scope.tasks" "todos" "tasks",
        "meet" "shell.find.scope.meetings" "meet" "meet",
        "flows" "shell.find.scope.flows" "automation" "flows",
        "forms" "shell.find.scope.forms" "forms" "forms",
        "sites" "ui.source.sites" "sites" "sites",
        "contacts" "ui.source.contacts" "contacts" "contacts",
        "projects" "ui.source.projects" "projects" "projects",
        "approvals" "shell.find.scope.approvals" "approvals" "approvals",
        "copilot" "shell.told.copilot" "copilot" "copilot",
    ]
}

fn begin(name: &str, look: &str, language: Language) -> Option<(Tour, Gate)> {
    let (address, cookie) = Tour::at()?;
    let gate = Gate::to(&address);
    let size = (1180., 760.);
    let mut tour = tour_at(&gate.address, &cookie, name, look, language, size, places());
    tour.wait("online");
    Some((tour, gate))
}
fn find(tour: &mut Tour) {
    tour.keys("secondary-k");
    tour.wait("search-all");
}
/// Types other words in the place of those that are there.
fn write(tour: &mut Tour, words: &str) {
    tour.keys("secondary-a");
    tour.write(words);
}
/// Waits until everything that was asked for is there.
fn settled(tour: &mut Tour) {
    // The workspace is asked after a pause.
    tour.pass(Duration::from_millis(250));
    tour.wait_gone("waiting");
    // Others work in the same workspace, and what they do is told over the search.
    tour.update(|window, cx| window.clear_notifications(cx));
    tour.pass(Duration::from_millis(250));
}
/// What the search opened, by its address.
fn place(tour: &mut Tour) -> String {
    tour.wait_gone("search-all");
    tour.pass(Duration::from_millis(100));
    tour.first("place ").unwrap_or_default()
}
fn found(tour: &Tour) -> Vec<String> {
    let names = tour.names().into_iter();
    names.filter(|name| name.starts_with("found ")).collect()
}

/// Waits until this stands before everything else that was found. The kinds are asked for one by one, and on a busy
/// computer the last of them comes when nothing seems to wait any more.
fn leads(tour: &mut Tour, name: &str) {
    for _ in 0..60 {
        if tour.first("found ").as_deref() == Some(name) {
            return;
        }
        tour.pass(Duration::from_millis(100));
    }
    assert_eq!(tour.first("found ").as_deref(), Some(name));
}

/// Waits until the conversations are known: where the person was last stands over the ten apps then.
fn places_known(tour: &mut Tour) {
    for _ in 0..100 {
        if found(tour).len() > 10 {
            return;
        }
        tour.pass(Duration::from_millis(60));
    }
    panic!("no place came; there are {:?}", tour.names());
}

const ROOM: &str = "found Globex renewal \u{b7} Demo";

/// From nothing typed to a message in its room.
fn everything(look: &str, language: Language) {
    let Some((mut tour, gate)) = begin("search", look, language) else {
        return;
    };
    // Nothing was searched for on this computer yet: where the person was, and the apps.
    find(&mut tour);
    places_known(&mut tour);
    tour.shot("first");
    assert!(!tour.sees("clear searches"));

    // Everything about a word. A name that begins with it is the first line.
    tour.write("globex");
    tour.wait("all messages");
    settled(&mut tour);
    leads(&mut tour, ROOM);
    tour.shot("all");
    // The same words again are not asked for again.
    gate.asked("chat.message.search");
    write(&mut tour, "glob");
    settled(&mut tour);
    assert_eq!(gate.asked("chat.message.search"), 1);
    write(&mut tour, "globex");
    settled(&mut tour);
    assert_eq!(gate.asked("chat.message.search"), 0);

    // One kind alone, with what narrows it.
    tour.click("all messages");
    tour.wait("filter person");
    settled(&mut tour);
    tour.shot("messages");
    tour.click("filter person");
    tour.wait("filling");
    tour.write("ada");
    tour.wait("found Ada Lovelace");
    tour.shot("from-whom");
    tour.keys("enter");
    tour.wait("without person");
    settled(&mut tour);
    tour.shot("from-ada");
    tour.click("filter room");
    tour.wait("filling");
    tour.write("globex");
    let room = "room Globex renewal \u{b7} Demo";
    tour.wait(room);
    tour.shot("in-which-room");
    tour.click(room);
    tour.wait("without room");
    tour.click("without person");
    tour.wait_gone("without person");
    settled(&mut tour);
    tour.click("filter kind");
    tour.wait("kind file");
    tour.shot("what-it-brings");
    tour.click("kind file");
    settled(&mut tour);
    tour.shot("files-of-a-room");
    tour.click("clear filters");
    tour.wait_gone("clear filters");
    settled(&mut tour);

    // A message opens where it was written.
    let message = found(&tour)[0].clone();
    tour.click(&message);
    let at = place(&mut tour);
    assert!(at.contains("#/chat/c/") && at.contains("/m/"), "{at}");

    // What was searched for is offered again, and where the person was.
    find(&mut tour);
    tour.wait("found globex");
    tour.hover("found globex");
    tour.shot("again");
    tour.keys("enter");
    tour.wait("all messages");
    tour.keys("escape");
    tour.wait("found globex");
    tour.click("forget globex");
    tour.wait_gone("found globex");
    tour.keys("escape");
    tour.wait_gone("search-all");
}

/// Files, people and the other kinds, and what the client does itself.
fn kinds(look: &str, language: Language) {
    let Some((mut tour, gate)) = begin("search-kinds", look, language) else {
        return;
    };
    find(&mut tour);
    // The keys go from scope to scope: people, conversations, messages, files.
    tour.keys("tab");
    tour.pass(Duration::from_millis(400));
    settled(&mut tour);
    tour.shot("people");
    tour.keys("tab");
    settled(&mut tour);
    tour.shot("rooms");
    tour.keys("tab");
    tour.wait("hint");
    tour.shot("messages-hint");
    tour.keys("tab");
    tour.wait("filter kind");
    settled(&mut tour);
    tour.shot("files");
    // The list reads on while one scrolls.
    gate.asked("drive.file.search");
    for _ in 0..8 {
        tour.scroll("search-all", 1600.);
        tour.pass(Duration::from_millis(120));
    }
    assert!(gate.asked("drive.file.search") > 0);
    tour.click("filter kind");
    tour.wait("kind sheet");
    tour.shot("file-types");
    tour.click("kind sheet");
    settled(&mut tour);
    tour.click("filter date");
    tour.wait("date custom");
    tour.click("date custom");
    tour.wait("from");
    tour.shot("own-days");
    tour.keys("escape");
    tour.wait_gone("filling");
    tour.click("clear filters");
    write(&mut tour, "renewal");
    settled(&mut tour);
    tour.shot("inside-files");
    tour.click("filter only");
    settled(&mut tour);
    tour.shot("titles-only");

    for scope in ["events", "tasks"] {
        tour.click(&format!("scope {scope}"));
        settled(&mut tour);
        tour.shot(scope);
    }
    tour.click("scope more");
    tour.wait("scope projects");
    tour.shot("more-scopes");
    tour.click("scope projects");
    settled(&mut tour);
    tour.shot("projects");
    for (scope, words) in [("contents", "renewal"), ("approvals", "globex")] {
        write(&mut tour, words);
        tour.click("scope more");
        tour.wait(&format!("scope {scope}"));
        tour.click(&format!("scope {scope}"));
        tour.wait_gone("scope flows");
        settled(&mut tour);
        tour.shot(scope);
    }

    // Someone, and the ways to them by the keys.
    tour.click("scope all");
    write(&mut tour, "grace hopper");
    tour.wait("found Grace Hopper");
    settled(&mut tour);
    leads(&mut tour, "found Grace Hopper");
    tour.keys("right");
    tour.shot("someone");
    if tour.sees("way mail") {
        tour.click("way mail");
        let at = place(&mut tour);
        assert!(at.contains("composeTo=grace"), "{at}");
        find(&mut tour);
        write(&mut tour, "grace hopper");
        tour.wait("found Grace Hopper");
        settled(&mut tour);
    }
    tour.keys("enter");
    let at = place(&mut tour);
    assert!(at.contains("#/contacts/person/"), "{at}");

    // What the client does: another look at once, and Admin in the browser.
    find(&mut tour);
    let (look, admin) = match language {
        Language::Chinese => (
            "\u{5916}\u{89c2}",
            "\u{7ba1}\u{7406}\u{63a7}\u{5236}\u{53f0}",
        ),
        _ => ("appearance", "admin"),
    };
    tour.write(look);
    settled(&mut tour);
    tour.shot("commands");
    write(&mut tour, admin);
    settled(&mut tour);
    tour.shot("admin");
    tour.keys("enter");
    tour.wait_gone("search-all");
    let opened = tour.opened();
    assert!(
        opened.iter().any(|at| at.ends_with("#/admin")),
        "{opened:?}"
    );

    // The assistant gets the words, and the whole page the words with what narrows them.
    find(&mut tour);
    tour.write("renewal terms");
    tour.wait("found ask");
    tour.click("found ask");
    let at = place(&mut tour);
    assert!(
        at.contains("#/copilot?") && at.contains("prompt=renewal"),
        "{at}"
    );
    find(&mut tour);
    tour.write("renewal");
    tour.click("scope files");
    tour.wait("find everything");
    tour.click("find everything");
    let at = place(&mut tour);
    assert!(
        at.contains("copilot/search") && at.contains("type=drive.file"),
        "{at}"
    );
}

/// Mail, where the person has a mailbox. The sample workspace has none, and says so.
fn mails(look: &str, language: Language) {
    let Some((mut tour, _gate)) = begin("search-mail", look, language) else {
        return;
    };
    find(&mut tour);
    tour.click("scope mail");
    tour.wait("filter only");
    tour.write("rollout");
    settled(&mut tour);
    if tour.sees("hint") {
        return tour.shot("no-mailbox");
    }
    // A mail and its answers are one line.
    tour.wait("found Re: Rollout in January");
    tour.shot("found");
    write(&mut tour, "draft");
    settled(&mut tour);
    tour.click("filter only");
    settled(&mut tour);
    tour.wait("found Budget, draft 3");
    tour.shot("with-files");
    tour.click("clear filters");
    write(&mut tour, "rollout");
    settled(&mut tour);
    let mail = tour.first("found ").unwrap_or_default();
    tour.click(&mail);
    let at = place(&mut tour);
    assert!(at.contains("#/mail/m/") && at.contains("mailbox="), "{at}");
    find(&mut tour);
    tour.write("budget");
    settled(&mut tour);
    tour.shot("all");
}

/// Waiting, nothing, one part that fails, and no line at all.
fn states(look: &str, language: Language) {
    let Some((mut tour, gate)) = begin("search-states", look, language) else {
        return;
    };
    find(&mut tour);
    places_known(&mut tour);
    // What takes long: the client says what it knows, and that more is coming.
    let slow = [
        "chat.message.search",
        "drive.file.search",
        "todos.item.list",
    ];
    gate.hold(&slow);
    tour.write("globex");
    tour.wait("waiting");
    tour.shot("waiting");
    tour.click("scope messages");
    tour.wait("waiting");
    tour.shot("waiting-for-one-kind");
    tour.click("scope all");
    // Older answers are never shown for other words.
    gate.asked("chat.message.search");
    write(&mut tour, "zzxxqq");
    tour.pass(Duration::from_millis(600));
    gate.open();
    settled(&mut tour);
    tour.wait("nothing found");
    assert!(!tour.sees(ROOM));
    tour.shot("nothing");
    tour.click("scope files");
    tour.wait("filter only");
    tour.click("filter only");
    settled(&mut tour);
    tour.wait("without filters");
    tour.shot("nothing-narrowed");
    tour.click("everywhere");

    // One part does not answer. The others stand, and it is asked again by itself.
    gate.refuse(&["chat.message.search"]);
    write(&mut tour, "globe");
    tour.wait("problem messages");
    settled(&mut tour);
    assert!(tour.sees(ROOM));
    tour.shot("one-part-failed");
    gate.open();
    tour.click("retry messages");
    tour.wait_gone("problem messages");
    tour.wait("all messages");

    // Without the workspace the client says what it knows. Asking again changes nothing as long as it is away, and
    // nobody has to ask once it is back.
    gate.close();
    write(&mut tour, "glob");
    tour.wait("search offline");
    assert!(tour.sees(ROOM));
    tour.wait_gone("find everything");
    tour.shot("offline");
    tour.click("again");
    settled(&mut tour);
    tour.wait("search offline");
    gate.open();
    tour.wait_gone("search offline");
    tour.wait("all messages");

    // Letters that are still being composed are no words yet, and their Enter and arrows open nothing.
    write(&mut tour, "globex");
    settled(&mut tour);
    tour.update(|window, cx| compose("ni", window, cx));
    tour.keys("enter");
    tour.pass(Duration::from_millis(200));
    assert!(tour.sees("search-all"));
    tour.update(|window, cx| compose("", window, cx));

    // Escape takes the words first, and then the search.
    tour.keys("escape");
    tour.wait_gone("all messages");
    assert!(tour.sees("search-all"));
    tour.keys("escape");
    tour.wait_gone("search-all");

    // An app that finds its own first page leaves the search open. Whoever goes elsewhere has left it.
    let lead = |route: Route, tour: &mut Tour| {
        tour.update(|window, cx| open(route, window, cx));
        tour.pass(Duration::from_millis(400));
    };
    lead(Route::of(["chat"]), &mut tour);
    find(&mut tour);
    lead(Route::of(["chat", "c", "one"]), &mut tour);
    assert!(tour.sees("search-all"));
    lead(Route::of(["chat", "c", "other"]), &mut tour);
    tour.wait_gone("search-all");

    // Enter right after the last letter opens what is found then, and nothing that stood there before. The flow is found
    // as a file too: it is one line and leads to its app.
    find(&mut tour);
    gate.hold(&["chat.message.search"]);
    tour.write("assemble the canary");
    tour.keys("enter");
    gate.open();
    let at = place(&mut tour);
    assert!(at.contains("#/flows/f/"), "{at}");
}

macro_rules! walks {
    ($($walk:ident $light:ident $dark:ident)*) => {$(
        #[test]
        #[ignore = "needs a workspace that runs"]
        fn $light() {
            $walk("clear:light", Language::Chinese);
        }
        #[test]
        #[ignore = "needs a workspace that runs"]
        fn $dark() {
            $walk("slack.emerald:dark", Language::English);
        }
    )*};
}
walks! {
    everything everything_light_in_chinese everything_dark_in_english
    kinds kinds_light_in_chinese kinds_dark_in_english
    mails mails_light_in_chinese mails_dark_in_english
    states states_light_in_chinese states_dark_in_english
}
