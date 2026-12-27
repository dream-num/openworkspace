//! What stands before a line: an app, a sign, a person, the people of a room, or the mark of a file.

use super::line::{Face, Someone};
use gpui::{AnyElement, App, IntoElement, prelude::*, px};
use ows_ui::{
    Paints, kind,
    parts::{avatar, column, row, symbol},
    people::person,
    pieces,
};

pub fn face_of(face: &Face, size: f32, cx: &App) -> AnyElement {
    let middle = |mark: AnyElement| {
        let place = row().flex_none().size(px(size)).justify_center();
        place.child(mark).into_any_element()
    };
    match face {
        Face::App(app) => pieces::app_tile(app, size, cx).into_any_element(),
        Face::Icon(sign, app) => {
            pieces::soft_tile(sign, pieces::app_color(app), size, cx).into_any_element()
        }
        Face::Sign(sign) => {
            let ink = cx.paint().on_surface_variant;
            middle(
                symbol(sign)
                    .size(px(20.))
                    .text_color(ink)
                    .into_any_element(),
            )
        }
        Face::Person(one) => face_of_person(one, size, cx),
        Face::Room(picture, people) => cover(picture.as_ref(), people, size, cx),
        Face::File(mark) => middle(kind::mark(mark, size - 4., cx).into_any_element()),
        Face::Name(name) => avatar(name.clone(), None::<String>, size)
            .square()
            .into_any_element(),
        Face::Star => middle(pieces::star(size - 6.)),
    }
}
fn face_of_person(one: &Someone, size: f32, cx: &App) -> AnyElement {
    // A result is opened, and its card would lie over the next one.
    person(&one.id, one.name.clone(), one.picture.clone(), size, cx)
        .plain()
        .square()
        .into_any_element()
}
/// The picture of a space or a group, or the people in it side by side, as Chat has them.
fn cover(picture: Option<&String>, people: &[Someone], size: f32, cx: &App) -> AnyElement {
    if let Some(picture) = picture {
        let picture = Some(picture.clone());
        return avatar("", picture, size).square().into_any_element();
    }
    let rows: &[usize] = match people.len() {
        0 => return pieces::app_tile("chat", size, cx).into_any_element(),
        1 => &[1],
        2 => &[2],
        3 => &[1, 2],
        _ => &[2, 2],
    };
    let (edge, gap) = (2., 1.5);
    let across = if people.len() == 1 { 1. } else { 2. };
    let cell = (size - edge * 2. - gap * (across - 1.)) / across;
    let mut people = people.iter();
    column()
        .size(px(size))
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(gap))
        .rounded(px(size * 0.25))
        .bg(cx.paint().surface_container_high)
        .children(rows.iter().map(|count| {
            let faces = people.by_ref().take(*count);
            let faces: Vec<_> = faces.map(|one| face_of_person(one, cell, cx)).collect();
            row().gap(px(gap)).children(faces)
        }))
        .into_any_element()
}
