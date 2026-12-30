//! The shell around an app, for the app's own tour: the bar, the rail and the app, against a workspace that runs.

mod desk;
mod line;
mod says;
mod screens;
pub mod system;
pub use crate::search::compose;
pub use desk::desk;
pub use line::Line;
pub use says::Says;
pub use screens::screens;

use crate::{Appearance, Begin, Shell};
use gpui::{App, AppContext, Entity, Window};
use ows_client::{Address, Api, Client, Store};
use ows_ui::{Entry, Language, Workspace, tour::Tour};
use serde_json::json;

/// Tours the workspace of `OWS_TOUR` with the apps of `entries`, as whoever `OWS_TOUR_COOKIE` signs in.
pub fn tour(
    name: &str,
    look: &str,
    language: Language,
    size: (f32, f32),
    entries: Vec<Entry>,
) -> Option<Tour> {
    let (address, cookie) = Tour::at()?;
    Some(tour_at(
        &address, &cookie, name, look, language, size, entries,
    ))
}

/// The same at another address, such as a line to the workspace that the test cuts.
pub fn tour_at(
    address: &str,
    cookie: &str,
    name: &str,
    look: &str,
    language: Language,
    size: (f32, f32),
    entries: Vec<Entry>,
) -> Tour {
    let shell = shell_at(address, cookie, look, language, entries, Store::in_memory());
    Tour::open(name, look, language, size, shell)
}

/// The same with what the client kept before, as when it is started again on the same computer.
pub fn tour_again(
    (address, cookie, store): (&str, &str, Store),
    name: &str,
    look: &str,
    language: Language,
    size: (f32, f32),
    entries: Vec<Entry>,
) -> Tour {
    let shell = shell_at(address, cookie, look, language, entries, store);
    Tour::open(name, look, language, size, shell)
}

/// Somebody else who is a member of the workspace, by the name that the demo gave them: it has other people each time.
pub fn colleague(tour: &mut Tour) -> String {
    let api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    let members = api.call_value("organization.member.list", &json!({}));
    let members = members.expect("the members");
    let mut members = members.as_array().expect("a list").iter();
    let other = members.find(|one| one["source"] == "starter-team" && one["state"] == "active");
    let name = other.expect("the demo's people")["name"].as_str();
    name.expect("a name").to_owned()
}

/// What makes the shell for a tour, for one that brings its own window.
pub fn shell(
    look: &str,
    language: Language,
    entries: Vec<Entry>,
) -> Option<impl FnOnce(&mut Window, &mut App) -> Entity<Shell> + use<>> {
    let (address, cookie) = Tour::at()?;
    let store = Store::in_memory();
    Some(shell_at(&address, &cookie, look, language, entries, store))
}

/// The same at another address, or with what the client kept before.
pub fn shell_at(
    address: &str,
    cookie: &str,
    look: &str,
    language: Language,
    entries: Vec<Entry>,
    store: Store,
) -> impl FnOnce(&mut Window, &mut App) -> Entity<Shell> + use<> {
    crate::init();
    // The production launcher also supplies the window and document menu labels.
    ows_ui::texts::add(
        include_str!("../../app/texts/en.json"),
        include_str!("../../app/texts/zh-CN.json"),
    );
    ows_ui::texts::add(
        include_str!("../../apps/files/texts/en.json"),
        include_str!("../../apps/files/texts/zh-CN.json"),
    );
    let address = Address::parse(address)
        .expect("the workspace has an address")
        .unencrypted();
    let api = Api::with_cookie(&Client::default(), address, cookie, language.tag());
    let (palette, mode) = look.split_once(':').expect("a palette and a mode");
    let kept = Appearance {
        palette: palette.to_owned(),
        dark: Some(mode == "dark"),
    };
    kept.keep(&store);
    let mut begin = Begin::read(&api, &store, false).expect("the workspace answers");
    // The tour says which language it is in, whatever the person chose.
    begin.speak(language, &api, &store);
    move |window: &mut Window, cx: &mut App| {
        crate::keys(cx);
        cx.new(|cx| Shell::new(api, store, begin, entries, window, cx))
    }
}
