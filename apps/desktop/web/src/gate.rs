//! Where the editors' pages come from: the client's own door on this computer, which gives what it kept where there is
//! no network (`ows_client::gate`), or the workspace itself. It is the workspace where a person wants nothing kept, and
//! where something on the computer keeps a page away from the door.
//!
//! Pages with frames of another origin always come from the workspace: those let only its address show them.

use gpui::{App, Global};
use ows_client::{
    Address,
    api::ViewCookie,
    gate::{self, Gate, Guest},
};
use ows_ui::{Route, Workspace};

/// Where the door was at the last start.
const PORT: &str = "web.port";

struct Door {
    account: String,
    gate: Option<Gate>,
    /// A page did not get there.
    fails: bool,
}
impl Global for Door {}

/// The door for a place of the page, or none where that comes from the workspace.
pub(crate) fn open(route: &Route, frames: &[String], cx: &mut App) -> Option<Gate> {
    if !gate::OFFERED || !frames.is_empty() || !matches!(route.part(0), Some("file" | "prepare")) {
        return None;
    }
    let here = Workspace::of(cx);
    let (api, store, account) = (here.api.clone(), here.store.clone(), here.account());
    if !gate::keeps_documents(&store) && !gate::is_waiting(&store, &account) {
        return None;
    }
    let is_of_now = |door: &Door| door.account == account;
    if !cx.try_global().is_some_and(is_of_now) {
        close(cx);
        let gate = Gate::open(&api, store.choice(PORT));
        if let Some(gate) = &gate {
            store.choose(PORT, &gate.port());
        }
        let fails = false;
        cx.set_global(Door {
            account,
            gate,
            fails,
        });
    }
    let door = cx.global::<Door>();
    door.gate.clone().filter(|_| !door.fails)
}
/// A page did not get to the door: from now on they come from the workspace, as far as it can be reached.
pub(crate) fn fails(cx: &mut App) {
    cx.global_mut::<Door>().fails = true;
}
/// As if something on the computer had ended it.
#[cfg(feature = "testing")]
pub(crate) fn falls(cx: &App) {
    let door = cx.try_global::<Door>().and_then(|door| door.gate.as_ref());
    door.expect("the door is open").close();
}
/// The workspace is left. Every line of a page ends.
pub(crate) fn close(cx: &mut App) {
    if cx.has_global::<Door>()
        && let Some(gate) = cx.remove_global::<Door>().gate
    {
        gate.close();
    }
}

/// Where one page comes from.
pub(crate) enum Origin {
    Workspace,
    Local(Box<gate::local::Preview>),
    Door(Gate, Guest),
}
impl Origin {
    pub fn of(gate: Option<Gate>) -> Self {
        match gate {
            Some(gate) => {
                let guest = gate.guest();
                Self::Door(gate, guest)
            }
            None => Self::Workspace,
        }
    }
    pub fn home(&self, cx: &App) -> Address {
        match self {
            Self::Local(local) => local.address.clone(),
            Self::Workspace => Workspace::of(cx).api.address().clone(),
            Self::Door(gate, _) => gate.address(),
        }
    }
    pub fn cookie(&self, cx: &App) -> Option<ViewCookie> {
        match self {
            Self::Local(_) => None,
            Self::Workspace => Workspace::of(cx).api.view_cookie(),
            Self::Door(gate, _) => Some(gate.cookie()),
        }
    }
    /// What the page has in its address beside its place, for the client.
    pub fn names(&self) -> String {
        match self {
            Self::Local(_) | Self::Workspace => String::new(),
            Self::Door(_, guest) => format!("&{}={}", gate::NAME, guest.name()),
        }
    }
    /// The workspace's own address for one that the page made from where it came from.
    pub fn outward(&self, address: String) -> String {
        match self {
            Self::Local(_) | Self::Workspace => address,
            Self::Door(gate, _) => gate.outward(&address),
        }
    }
}
