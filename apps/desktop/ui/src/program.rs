//! What an agent program on the person's own computer does for them because they asked their assistant for it in another
//! app, as under their message in Chat. The assistant's app draws the window of it. The app where it was asked reads the
//! work, gives each its place, and reads it again when the window says so. On the page it is `AppManifest.ProgramWork`.

use gpui::{AnyView, App};
pub use ows_api::copilot::device_work_list::WorkItem as Work;
use std::{
    rc::Rc,
    sync::{Mutex, PoisonError},
};

/// What the window tells the app that it stands in.
#[derive(Clone)]
pub struct Host {
    /// The person answered or stopped it: the work is read again.
    pub changed: Rc<dyn Fn(&mut App)>,
    /// It is higher or lower than before.
    pub grew: Rc<dyn Fn(&mut App)>,
    /// How the app shows what of the place the program was given beside the words, `Work::given`.
    pub given: Option<AnyView>,
}

/// Says where the work stands now.
pub type Tell = Rc<dyn Fn(Work, &mut App)>;

/// A window that stands somewhere.
#[derive(Clone)]
pub struct Shown {
    pub view: AnyView,
    pub tell: Tell,
}

pub type Draws = fn(Work, Host, &mut App) -> Shown;
static DRAWS: Mutex<Option<Draws>> = Mutex::new(None);

/// Brings the window. Once, when the client starts.
pub fn draws(how: Draws) {
    *DRAWS.lock().unwrap_or_else(PoisonError::into_inner) = Some(how);
}
/// How the window is drawn, where the client has the assistant.
pub fn drawn() -> Option<Draws> {
    *DRAWS.lock().unwrap_or_else(PoisonError::into_inner)
}
