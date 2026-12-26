//! What is new for the person, and who tells them. The system's own notifications do, wherever the person is on their
//! computer; the shell speaks to them (`ows-shell`'s `announce.rs`). In the window something comes up by itself only
//! where the system shows nothing of the client.
//!
//! The server's notice says that there is something, and seldom what: of a message it knows who wrote it. An app that
//! knows more adds it with [`tells`], once, in its `entry`.

use crate::Route;
use gpui::{App, Entity, EventEmitter, Global, SharedString, Task, prelude::*};
use ows_client::CallError;
use std::sync::{Mutex, PoisonError};

/// How a notice reads in the system's notification.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub title: SharedString,
    pub body: SharedString,
    /// Whether the person may answer it there.
    pub answers: bool,
}
pub type Reads = fn(&Route, &mut App) -> Task<Option<Told>>;
pub type Replies = fn(&Route, String, &mut App) -> Task<Result<(), CallError>>;

/// What an app knows of its own notices, by where one leads.
#[derive(Clone, Copy)]
pub struct Tells {
    pub app: &'static str,
    /// Its words, or none where the notice says all there is.
    pub reads: Reads,
    pub replies: Replies,
}
static TELLS: Mutex<Vec<Tells>> = Mutex::new(Vec::new());

pub fn tells(app: Tells) {
    let mut all = TELLS.lock().unwrap_or_else(PoisonError::into_inner);
    if all.iter().all(|known| known.app != app.app) {
        all.push(app);
    }
}
pub fn telling(app: &str) -> Option<Tells> {
    let all = TELLS.lock().unwrap_or_else(PoisonError::into_inner);
    all.iter().find(|known| known.app == app).copied()
}

/// An item of the person's list that waited, until a pause was over or for the time they chose, and comes now.
pub struct Comes(pub String);

/// Whether the system tells the person. The shell says so, and what brings something up in the window asks.
#[derive(Default)]
pub struct Teller {
    pub by_system: bool,
    /// The person is in a meeting, or it is outside of their hours: what is not urgent waits until that is over, and
    /// [`Comes`] then. What people write to each other does not.
    pub busy: bool,
}
impl EventEmitter<Comes> for Teller {}

struct Kept(Entity<Teller>);
impl Global for Kept {}

impl Teller {
    pub fn of(cx: &mut App) -> Entity<Self> {
        if let Some(kept) = cx.try_global::<Kept>() {
            return kept.0.clone();
        }
        let teller = cx.new(|_| Self::default());
        cx.set_global(Kept(teller.clone()));
        teller
    }
}
