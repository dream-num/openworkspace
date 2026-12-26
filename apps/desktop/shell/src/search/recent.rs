//! What the person searched for and where they were: on this computer alone, and gone with the account when they sign
//! out.

use super::{
    known::Known,
    line::{Act, Face, Line},
};
use gpui::{App, SharedString};
use ows_ui::{Route, Workspace, when::Clock};

/// How many are remembered, and how many are shown.
const WORDS: usize = 20;
const PLACES: usize = 20;
pub const SHOWN_WORDS: usize = 4;
pub const SHOWN_PLACES: usize = 5;
/// Their names in what the client keeps for the account.
const SEARCHES: &str = "searches";
const VISITS: &str = "visits";

#[derive(Debug, Default)]
pub struct Recent {
    pub words: Vec<String>,
    /// The places by their addresses, the last one first.
    pub places: Vec<String>,
}

/// Puts `one` before the others, once.
fn first(all: &mut Vec<String>, one: String, most: usize) {
    all.retain(|known| *known != one);
    all.insert(0, one);
    all.truncate(most);
}

impl Recent {
    pub fn read(cx: &App) -> Self {
        let workspace = Workspace::of(cx);
        let (store, account) = (&workspace.store, workspace.account());
        Self {
            words: store.answer(&account, SEARCHES).unwrap_or_default(),
            places: store.answer(&account, VISITS).unwrap_or_default(),
        }
    }
    fn keep(&self, name: &str, all: &[String], cx: &App) {
        let workspace = Workspace::of(cx);
        let all = all.to_vec();
        workspace.store.keep(&workspace.account(), name, &all);
    }

    pub fn searched(&mut self, words: &str, cx: &App) {
        let words = words.trim();
        if !words.is_empty() {
            first(&mut self.words, words.to_owned(), WORDS);
            self.keep(SEARCHES, &self.words, cx);
        }
    }
    pub fn forget(&mut self, words: &str, cx: &App) {
        self.words.retain(|known| known != words);
        self.keep(SEARCHES, &self.words, cx);
    }
    pub fn forget_all(&mut self, cx: &App) {
        self.words.clear();
        self.keep(SEARCHES, &self.words, cx);
    }
    pub fn visited(&mut self, route: &Route, cx: &App) {
        if let Some(place) = place_of(route) {
            let place = place.to_string();
            if self.places.first() != Some(&place) {
                first(&mut self.places, place, PLACES);
                self.keep(VISITS, &self.places, cx);
            }
        }
    }

    pub fn lines(&self) -> Vec<Line> {
        let words = self.words.iter().take(SHOWN_WORDS);
        let line = |words: &String| {
            let act = Act::Words(words.clone());
            Line::new(
                format!("words {words}"),
                Face::Sign("history"),
                words.clone(),
                act,
            )
        };
        words.map(line).collect()
    }
}

/// The conversation or the file an address is in, which is what one comes back to. A file is told by its id, whatever
/// app shows it.
fn place_of(route: &Route) -> Option<Route> {
    match (route.part(0)?, route.part(1), route.part(2)) {
        ("chat", Some("c"), Some(room)) => Some(Route::of(["chat", "c", room])),
        ("file", Some(file), _) => Some(Route::of(["file", file])),
        ("folder", Some(folder), _) => Some(Route::of(["folder", folder])),
        // These are files as well. What is no id is no file either, and is left out where they are named.
        ("forms" | "sites", Some(file), _) | ("flows", Some("f"), Some(file)) => {
            Some(Route::of(["file", file]))
        }
        _ => None,
    }
}

/// Where the person was: what this client saw, and after that what the workspace knows of files they opened and of
/// conversations that go on. Not where they are now, and nothing they can no longer read.
pub fn places(recent: &Recent, known: &Known, at: Option<&Route>, clock: &Clock) -> Vec<Line> {
    let here = at.and_then(place_of);
    let place = here.as_ref().map(|route| route.to_string());
    let seen = recent
        .places
        .iter()
        .filter(|seen| Some(*seen) != place.as_ref());
    let seen = seen.filter_map(|place| {
        let route = Route::parse(place, "")?;
        let id = route.part(route.path.len() - 1)?;
        match route.part(0)? {
            "chat" => known.room(id).map(|room| room.line(clock)),
            _ => known.files.get(id).map(|doc| doc.line(known)),
        }
    });
    let mut lines: Vec<Line> = seen.collect();
    let files = known.opened().into_iter().take(SHOWN_PLACES);
    let files = files.map(|(doc, at)| (at, &doc.id, doc.line(known).when(clock.short(at))));
    let rooms = known.rooms.iter().filter(|room| room.active_at > 0);
    let rooms = rooms.take(SHOWN_PLACES);
    let rooms = rooms.map(|room| (room.active_at, &room.id, room.line(clock)));
    let mut rest: Vec<_> = files.chain(rooms).collect();
    rest.sort_by_key(|(at, _, _)| -at);
    let here = here
        .as_ref()
        .and_then(|here| here.part(here.path.len() - 1));
    for (_, id, line) in rest {
        if here != Some(id.as_str()) && !lines.iter().any(|known| known.key == line.key) {
            lines.push(line);
        }
    }
    lines.truncate(SHOWN_PLACES);
    for line in &mut lines {
        // What it is about is of no use where one looks for the place one just left.
        line.when = SharedString::default();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::known::{Doc, Room};
    use ows_ui::Language;

    #[test]
    fn a_search_is_remembered_once_and_the_last_one_first() {
        let mut all: Vec<String> = vec!["b".into(), "a".into()];
        first(&mut all, "a".into(), 2);
        assert_eq!(all, ["a", "b"]);
        first(&mut all, "c".into(), 2);
        assert_eq!(all, ["c", "a"]);
    }

    #[test]
    fn one_comes_back_to_a_conversation_and_not_to_a_message() {
        let message = Route::of(["chat", "c", "r", "m", "1"]);
        assert_eq!(place_of(&message), Some(Route::of(["chat", "c", "r"])));
        let page = Route::of(["file", "f"]).with("passage", "p");
        assert_eq!(place_of(&page), Some(Route::of(["file", "f"])));
        let flow = Route::of(["flows", "f", "one"]);
        assert_eq!(place_of(&flow), Some(Route::of(["file", "one"])));
        assert_eq!(place_of(&Route::of(["settings", "look"])), None);
    }

    #[test]
    fn where_the_person_was_comes_before_what_goes_on() {
        let room = |id: &str, active_at| Room {
            id: id.into(),
            name: id.into(),
            kind: "space".into(),
            active_at,
            ..Default::default()
        };
        let doc = Doc {
            id: "f".into(),
            name: "f".into(),
            kind: "doc".into(),
            opened_at: Some(5.),
            ..Default::default()
        };
        let known = Known {
            rooms: vec![room("busy", 9), room("quiet", 1)],
            files: [("f".to_owned(), doc)].into(),
            ..Default::default()
        };
        let recent = Recent {
            places: vec!["#/chat/c/quiet".into(), "#/file/gone".into()],
            ..Default::default()
        };
        let clock = Clock::new(Language::English);
        let keys = |at: Option<&Route>| -> Vec<String> {
            let lines = places(&recent, &known, at, &clock);
            lines.into_iter().map(|line| line.key).collect()
        };
        assert_eq!(keys(None), ["room quiet", "room busy", "file f"]);
        // Where one is, one need not go.
        let at = Route::of(["chat", "c", "quiet"]);
        assert_eq!(keys(Some(&at)), ["room busy", "file f"]);
    }
}
