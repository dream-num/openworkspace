//! What is new for the person, and who tells them. The system's own notifications do, wherever the person is on their
//! computer; the shell speaks to them (`ows-shell`'s `announce.rs`). In the window something comes up by itself only
//! where the system shows nothing of the client.
//!
//! The server's notice says that there is something, and seldom what: of a message it knows who wrote it. An app that
//! knows more adds it with [`tells`], once, in its `entry`.

use crate::Route;
use gpui::{App, Div, Entity, EventEmitter, Global, SharedString, Task, canvas, prelude::*};
use ows_client::CallError;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::{Mutex, PoisonError},
};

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
/// What else is read once the person says so of a notice, as the message it tells of.
pub type Marks = fn(&Route, &mut App) -> Task<Result<(), CallError>>;

/// What an app knows of its own notices, by where one leads.
#[derive(Clone, Copy)]
pub struct Tells {
    pub app: &'static str,
    /// Its words, or none where the notice says all there is.
    pub reads: Reads,
    pub replies: Replies,
    pub marks: Marks,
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

/// A request that asks its person from a place of its own, as under a message, and is answered there. While it is in
/// sight nothing else tells of it. It is over when this is dropped.
pub struct InPlace(Rc<Cell<bool>>);

type Placed = (String, Weak<Cell<bool>>);
thread_local! { static PLACED: RefCell<Vec<Placed>> = const { RefCell::new(Vec::new()) } }

impl InPlace {
    pub fn new(request: &str) -> Self {
        let seen = Rc::default();
        PLACED.with_borrow_mut(|all| {
            all.retain(|(_, seen)| seen.strong_count() > 0);
            all.push((request.to_owned(), Rc::downgrade(&seen)));
        });
        Self(seen)
    }
    /// Watches whether `question`, which holds the request, is in sight.
    pub fn watch(&self, question: Div) -> Div {
        let seen = self.0.clone();
        let look = canvas(
            move |place, window, _| seen.set(window.content_mask().bounds.intersects(&place)),
            |_, (), _, _| {},
        );
        question
            .relative()
            .child(look.absolute().inset_0().size_full())
    }
}
/// Whether a request is asked in a place that is in sight.
pub fn is_in_place(request: &str) -> bool {
    PLACED.with_borrow(|all| {
        let mut of = all.iter().filter(|(id, _)| id == request);
        of.any(|(_, seen)| seen.upgrade().is_some_and(|seen| seen.get()))
    })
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
