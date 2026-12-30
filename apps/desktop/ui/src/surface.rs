//! A project's schedule as Calendar draws it inside the project (`ScheduleSurfaceProps` in the page): what the project
//! says about it, and what happens there. Projects has the place and Calendar the days, and neither needs the other.

use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
};

use gpui::{AnyView, App, Entity, EventEmitter, Window};
use jiff::civil::Date;

use crate::workspace::Workspace;

/// What of the calendar is wanted.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Its days.
    Days,
    /// The form of something new, and nothing else.
    New { title: String, meets: bool },
    /// One event, and nothing else.
    Event {
        id: String,
        occurrence: Option<String>,
    },
}

/// What the project says. All of these are ids.
#[derive(Clone, Debug)]
pub struct Surface {
    pub want: Want,
    /// The project's own calendar.
    pub calendar: String,
    /// The day it is opened at.
    pub day: Date,
    pub writable: bool,
    /// The others of the project, by id and name, to invite them.
    pub people: Vec<(String, String)>,
    /// What the project is linked with.
    pub items: BTreeSet<String>,
    pub events: BTreeSet<String>,
    pub calendars: BTreeSet<String>,
    /// Of the events, those that have a row of their own on the timeline.
    pub featured: BTreeSet<String>,
    /// The to-dos and the events that are left while something is searched.
    pub matching: Option<(BTreeSet<String>, BTreeSet<String>)>,
    /// Until when the project goes.
    pub deadline: Option<Date>,
}

/// What happened there.
#[derive(Clone, Debug)]
pub enum Happened {
    /// Another day is looked at.
    Turned(Date),
    /// Something changed. An event that is new is named.
    Changed(Option<String>),
    /// A to-do of the project was opened.
    Item(String),
    /// An event goes to a row of its own on the timeline, or back.
    Featured(String),
    /// What alone was wanted is over.
    Closed,
}
impl EventEmitter<Happened> for Surface {}

type Draw = fn(Entity<Surface>, &mut Window, &mut App) -> AnyView;
static DRAW: Mutex<Option<Draw>> = Mutex::new(None);

/// Called where the list of apps is made.
pub fn offer(draw: Draw) {
    *DRAW.lock().unwrap_or_else(PoisonError::into_inner) = Some(draw);
}
fn known(cx: &App) -> Option<Draw> {
    let draw = *DRAW.lock().unwrap_or_else(PoisonError::into_inner);
    draw.filter(|_| Workspace::of(cx).has("calendar"))
}
/// Whether there is an app to draw it, and the person has it.
pub fn is_there(cx: &App) -> bool {
    known(cx).is_some()
}
pub fn draw(surface: Entity<Surface>, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    known(cx).map(|draw| draw(surface, window, cx))
}
