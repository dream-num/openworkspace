//! The client without a network: what was opened once is there again after a start, in every app.
//! `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-desktop --test offline -- --ignored`.

#[path = "../src/apps.rs"]
mod apps;

use ows_client::{Api, Store, transfer};
use ows_shell::testing::{Line, tour_again};
use ows_ui::{Language, Route, Workspace, open, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const SIZE: (f32, f32) = (1320., 860.);

/// What an app reads when it opens is there.
fn read(tour: &mut Tour) {
    tour.pass(Duration::from_millis(400));
    tour.wait_gone("waiting");
    tour.pass(Duration::from_millis(200));
}

/// A text in Drive that only this walk knows, by its name.
fn text_of(api: &Api, name: &str) {
    let folder = std::env::temp_dir().join("ows-offline");
    std::fs::create_dir_all(&folder).unwrap();
    let text = folder.join(name);
    std::fs::write(&text, "This is read without a network.\n").unwrap();
    let to = transfer::Destination {
        name: Some(name.to_owned()),
        media_type: transfer::media_type(name).map(str::to_owned),
        ..Default::default()
    };
    let sent = transfer::upload(api, &text, &to, |_, _| true);
    sent.unwrap().expect("the whole file was sent");
}

/// Single things to open beyond the first page of their app: conversations, a request, a project and a person.
fn single_things(api: &Api) -> Vec<Route> {
    let ask = |id: &str| api.call_value(id, &json!({})).expect(id);
    let id_of = |thing: &Value| thing["id"].as_str().expect("an id").to_owned();
    let rooms = ask("chat.conversation.list");
    let request = id_of(&ask("approvals.request.list")["items"][0]);
    let project = id_of(&ask("projects.project.list")["goals"][0]);
    let person = id_of(&ask("contacts.directory.list")["entries"][1]);
    let mut routes: Vec<_> = rooms
        .as_array()
        .unwrap()
        .iter()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .map(|room| Route::of(["chat", "c", &id_of(room)]))
        .collect();
    routes.push(Route::of(["approvals", &request]));
    routes.push(Route::of(["projects", "p", &project]));
    routes.push(Route::of(["contacts", "person", &person]));
    routes
}

/// Opens these, and says which of them could not be shown.
fn each(tour: &mut Tour, at: &str, routes: &[Route]) -> Vec<String> {
    let mut missing = vec![];
    for (number, route) in routes.iter().enumerate() {
        let app = route.part(0).unwrap();
        eprintln!("== {at} {number} {app}");
        let route = route.clone();
        tour.update(|window, cx| open(route, window, cx));
        read(tour);
        if tour.sees("retry") {
            missing.push(format!("{number} {app}"));
        }
        tour.shot(&format!("{at}-{number}-{app}"));
    }
    missing
}

/// Opens every app of "All apps" that is `part` of the way through them, and says which could not show something.
fn every_app(tour: &mut Tour, at: &str, (part, of): (usize, usize)) -> Vec<String> {
    tour.click("app all");
    let names = tour.names();
    let ids = names.iter().filter_map(|name| name.strip_prefix("card "));
    let ids: Vec<String> = ids.filter(|id| *id != "admin").map(str::to_owned).collect();
    assert!(ids.len() > 8, "{names:?}");
    let mut missing = vec![];
    for id in ids.into_iter().skip(part).step_by(of) {
        eprintln!("== {at} {id}");
        tour.click("app all");
        tour.click(&format!("card {id}"));
        read(tour);
        if tour.sees("retry") {
            missing.push(id.clone());
        }
        tour.shot(&format!("{at}-{id}"));
    }
    missing
}

/// What a walk does with a client that has a network, and once more with one that was started without.
type Walk = fn(&mut Tour, &str, &mut Vec<Route>) -> Vec<String>;

fn offline(name: &str, look: &str, language: Language, walk: Walk) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let (line, store, mut things) = (Line::to(&address), Store::in_memory(), vec![]);
    let start = || {
        let at = (line.address.as_str(), cookie.as_str(), store.clone());
        tour_again(at, name, look, language, SIZE, apps::all())
    };
    let mut tour = start();
    tour.wait("online");
    assert_eq!(walk(&mut tour, "there", &mut things), Vec::<String>::new());
    drop(tour);

    line.cut();
    let mut tour = start();
    tour.wait("offline");
    assert_eq!(walk(&mut tour, "gone", &mut things), Vec::<String>::new());

    line.mend();
    tour.wait("online");
}

/// Every app, where `part` is one of three.
fn apps_of<const PART: usize>(tour: &mut Tour, at: &str, _: &mut Vec<Route>) -> Vec<String> {
    let mut missing = every_app(tour, at, (PART, 3));
    // Which folders of Drive there are is asked where one chooses what to sync, and what is chosen has to be there.
    missing.retain(|app| at == "there" || app != "sync");
    missing
}
fn things(tour: &mut Tour, at: &str, things: &mut Vec<Route>) -> Vec<String> {
    // The walks run side by side in one Drive.
    let walk = std::thread::current();
    let walk = walk.name().unwrap_or_default();
    let text = format!("{walk}-{}.txt", std::process::id());
    if things.is_empty() {
        let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
        *things = single_things(&api);
        text_of(&api, &text);
    }
    let missing = each(tour, at, things);
    tour.click("app drive");
    tour.click(&format!("file {text}"));
    tour.wait("text");
    tour.shot(&format!("{at}-text"));
    missing
}

const LIGHT: (&str, Language) = ("clear:light", Language::English);
const DARK: (&str, Language) = ("slack.emerald:dark", Language::Chinese);

macro_rules! walks {
    ($($name:ident: $look:expr, $walk:expr;)*) => {$(
        #[test]
        #[ignore = "needs a workspace"]
        fn $name() {
            offline("offline", $look.0, $look.1, $walk);
        }
    )*};
}
walks! {
    offline_apps_1: LIGHT, apps_of::<0>;
    offline_apps_2: LIGHT, apps_of::<1>;
    offline_apps_3: LIGHT, apps_of::<2>;
    offline_things_light: LIGHT, things;
    offline_things_dark: DARK, things;
}
