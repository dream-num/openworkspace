//! A walk with the system's notifications: they are pretended, so that nothing of it is shown on the computer it runs on.

use crate::announce::{answers, use_center};
use gpui::{App, Entity, Window};
pub use ows_computer::notify::{Allowed, Done, Note, testing::Board};
use ows_computer::notify::{Answer, Heard, testing::Pretended};
use std::sync::MutexGuard;

/// The pretended system: what it was told, and what the person does with it.
pub struct System {
    system: Pretended,
    heard: Heard,
}
impl System {
    pub fn board(&self) -> MutexGuard<'_, Board> {
        self.system.board()
    }
    /// The one that says something with these words, if it shows it.
    pub fn note(&self, words: &str) -> Option<Note> {
        let board = self.board();
        let says = |note: &&Note| note.title.contains(words) || note.body.contains(words);
        board.notes.iter().find(says).cloned()
    }
    /// What the person does with it.
    pub fn press(&self, note: &Note, done: Done) {
        (self.heard)(Answer {
            id: note.id.clone(),
            link: note.link.clone(),
            of: note.of.clone(),
            done,
        });
    }
}

/// `shell` on a computer whose system stands with the client as `allowed` says.
pub fn with_system<V: 'static>(
    allowed: Allowed,
    shell: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (impl FnOnce(&mut Window, &mut App) -> Entity<V>, System) {
    let (center, system) = Pretended::new(allowed);
    let (heard, hears) = answers();
    let build = move |window: &mut Window, cx: &mut App| {
        let id = "io.openworkspace.walk";
        use_center(Some(center), hears, id, "Open Workspace", cx);
        shell(window, cx)
    };
    (build, System { system, heard })
}
