//! What a conversation looks like: the other person, the cover of a space or a group, or the people in it.

use crate::wire::{Person, Room};
use gpui::{AnyElement, App, IntoElement};
use ows_api::chat;
use ows_ui::{
    Workspace,
    parts::avatar,
    people::{self, Somebody, TOGETHER_MOST, person},
};

pub fn room_face(room: &Room, size: f32, cx: &App) -> AnyElement {
    let name = room.name(cx);
    if !room.is_group() {
        let me = &Workspace::of(cx).me.user.id;
        return match room.other(me).or_else(|| room.people().first()) {
            Some(other) => {
                person(&other.id, name, other.picture.clone(), size, cx).into_any_element()
            }
            None => avatar(name, None::<String>, size).into_any_element(),
        };
    }
    let shown = room.avatar_people.as_deref();
    let shown = shown.filter(|people| !people.is_empty());
    let people = shown.unwrap_or(room.people());
    cover(&name, room.avatar_url.as_deref(), people, size, cx)
}

/// The face of a conversation that was found by its name.
pub fn found_face(found: &chat::recipient_search::Result, size: f32, cx: &App) -> AnyElement {
    let people = found.avatar_people.iter().flatten().map(|one| Person {
        id: one.id.clone(),
        name: one.name.clone(),
        picture: one.picture.clone(),
        ..Default::default()
    });
    let people: Vec<_> = people.collect();
    cover(&found.name, found.picture.as_deref(), &people, size, cx)
}

/// The cover of a space or a group, or the people in it.
pub fn cover(
    name: &str,
    picture: Option<&str>,
    people: &[Person],
    size: f32,
    cx: &App,
) -> AnyElement {
    let here = people
        .iter()
        .filter(|person| person.state.as_deref() != Some("erased"));
    let people = here.take(TOGETHER_MOST).map(|person| Somebody {
        id: person.id.clone(),
        name: person.name.clone(),
        picture: person.picture.clone(),
        gone: person.state.as_deref() == Some("departed"),
    });
    people::cover(name, picture, &people.collect::<Vec<_>>(), size, cx)
}
