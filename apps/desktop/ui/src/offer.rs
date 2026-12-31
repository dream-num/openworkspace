//! Apps that the workspace has only for some, and what has to end well before the client goes.

use gpui::{App, Global, Task, Window};
use ows_api::{Capability, Value};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, PoisonError};

/// Whether an app is there for the person, and whether they start on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Offer {
    pub there: bool,
    pub first: bool,
}

/// An app that asks for whom it is, and the capability that answers.
#[derive(Clone, Copy)]
pub struct Asks {
    pub app: &'static str,
    pub capability: &'static str,
    pub read: fn(Value) -> Offer,
}
static ASKS: Mutex<Vec<Asks>> = Mutex::new(Vec::new());

/// Has the shell ask `C` before it offers the app. `read` says what the answer means.
pub fn asks<C: Capability>(app: &'static str, read: fn(Value) -> Offer) {
    let mut asks = ASKS.lock().unwrap_or_else(PoisonError::into_inner);
    if asks.iter().all(|one| one.app != app) {
        asks.push(Asks {
            app,
            capability: C::ID,
            read,
        });
    }
}
pub fn asking() -> Vec<Asks> {
    ASKS.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Build the selected page with data read on the workspace worker. The factory belongs
/// to that opening alone. No account data lives in the registry.
pub type PreparedPage =
    Box<dyn FnOnce(&mut Window, &mut App) -> Box<dyn crate::workspace::Opened> + Send>;
type Prepare = fn(&ows_client::Api, &ows_client::Store) -> Option<PreparedPage>;
static PREPARE: Mutex<Vec<(&str, Prepare)>> = Mutex::new(Vec::new());

pub fn prepare(app: &'static str, read: Prepare) {
    let mut all = PREPARE.lock().unwrap_or_else(PoisonError::into_inner);
    if !all.iter().any(|(id, _)| *id == app) {
        all.push((app, read));
    }
}

pub fn prepared(
    app: &str,
    api: &ows_client::Api,
    store: &ows_client::Store,
    me: &crate::workspace::Me,
) -> Option<PreparedPage> {
    let read = PREPARE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(id, _)| *id == app)?
        .1;
    let account = crate::workspace::account(api, me);
    let local = api.keeping(ows_client::Kept::new(store.clone(), account, || {}));
    read(&local, store)
}

type Leaves = fn(&mut Window, &mut App) -> Task<bool>;
struct Leaving(Leaves);
impl Global for Leaving {}

/// `leaves` is asked before the client closes, starts anew or signs out: whether everything on it may go.
pub fn before_leaving(leaves: Leaves, cx: &mut App) {
    cx.set_global(Leaving(leaves));
}

/// Goes on with `then` once everything may go, and not at all where the person stays. Never at once: whoever asks may
/// be what `then` changes.
pub fn leave(
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let Some(leaves) = cx.try_global::<Leaving>().map(|leaving| leaving.0) else {
        return window.defer(cx, then);
    };
    let may = leaves(window, cx);
    window
        .spawn(cx, async move |cx| {
            if may.await {
                let _ = cx.update(then);
            }
        })
        .detach();
}
