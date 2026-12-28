//! Drawing on a picture that is there already: one of a message that is written, or a copy of one that was sent.

use crate::composer::Composer;
use gpui::{App, Entity, SharedString, Window};
use ows_client::transfer::{self, media_type};
use ows_ui::{Words, Workspace, annotator::annotate, capture::Picture, parts::toast_note, work};
use std::{io::Read, path::PathBuf};

/// The largest picture one can draw on.
pub const MOST_READ: u64 = 64 * 1024 * 1024;

/// Where a file is that somebody wants to look at or to draw on.
#[derive(Clone)]
pub enum From {
    Computer(PathBuf),
    Workspace(String),
}
/// Draws on a picture that is there already. `done` is given the new one.
pub fn edit(
    from: From,
    action: SharedString,
    done: impl FnOnce(Picture, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let api = Workspace::of(cx).api.clone();
    let read = work::apart(move || {
        let bytes = match from {
            From::Computer(path) => std::fs::read(path).ok()?,
            From::Workspace(id) => {
                let (_, content) = api.open(&transfer::content_of(&id)).ok()?;
                let mut bytes = vec![];
                content.take(MOST_READ).read_to_end(&mut bytes).ok()?;
                bytes
            }
        };
        Picture::read(&bytes)
    });
    window
        .spawn(cx, async move |cx| {
            let picture = read.await.ok().flatten();
            let _ = cx.update(|window, cx| match picture {
                Some(picture) => annotate(picture, action, done, window, cx),
                None => toast_note(cx.text("chat.capture.cannotEdit"), window, cx),
            });
        })
        .detach();
}
/// Draws on a copy of a picture of the workspace, for the message that is written now.
pub fn draw_on_copy(
    id: &str,
    name: &str,
    to: &Entity<Composer>,
    window: &mut Window,
    cx: &mut App,
) {
    let (to, name) = (to.downgrade(), drawn_name(name));
    let done = move |picture: Picture, window: &mut Window, cx: &mut App| {
        let _ = to.update(cx, |to, cx| to.add_named(name, picture, window, cx));
    };
    let action = cx.text("chat.capture.addToMessage");
    // The viewer closes first, and gives the focus back.
    let from = From::Workspace(id.to_owned());
    window.defer(cx, move |window, cx| edit(from, action, done, window, cx));
}
/// Whether something can be drawn on, by its name.
pub fn is_picture(name: &str) -> bool {
    let kind = media_type(name);
    matches!(kind, Some("image/png" | "image/jpeg" | "image/webp"))
}
/// What was drawn on is a PNG file, whatever it was before.
pub fn drawn_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    format!("{stem}.png")
}
