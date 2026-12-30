//! What is made of web content, in the client: a place of the workspace's own page for the editors, Sites and forms
//! ([`WebPage`]), and given text with a layout of its own ([`WebText`]). Both are the system's web view, locked: it
//! goes nowhere but where it is told, and the page cannot reach the client (decision 0139, items 3 and 7).
//!
//! macOS is in `mac/`, and Windows and Linux are in `other.rs`, with what each needs besides in `windows.rs` and
//! `linux.rs`. Nothing outside them knows which system it is.

mod ahead;
mod bar;
pub mod frame;
mod frames;
mod gate;
#[cfg(windows)]
mod hold;
mod leave;
#[cfg(target_os = "linux")]
mod linux;
mod lock;
pub mod loose;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod native;
#[cfg(not(target_os = "macos"))]
#[path = "other.rs"]
mod native;
mod page;
#[cfg_attr(not(windows), allow(dead_code))]
mod room;
mod send;
mod stand;
#[cfg(feature = "testing")]
pub mod testing;
mod text;
mod told;
#[cfg(windows)]
mod windows;

pub use ahead::{get_editors, place as editors};
pub use frames::origins_of_sites;
pub use leave::{leave_all, may_close};
#[cfg(target_os = "linux")]
pub use linux::windowing;
pub use page::{Happened, Part, WebPage, Zoom};
pub use stand::{Stand, Stands};
pub use text::{Pictures, WebText};

use gpui::{App, Global};
use ows_ui::Workspace;

/// Use the same account, cache setting and reachability as the upload's web view.
pub fn file_gate(route: &ows_ui::Route, cx: &mut App) -> Option<ows_client::gate::Gate> {
    get_ready(cx);
    gate::open(route, &[], cx)
}

fn edit_keys(cx: &mut App) {
    use gpui::KeyBinding;
    use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    use ows_ui::shortcuts::Key;

    cx.bind_keys([
        KeyBinding::new(Key::Cut.binding(), Cut, Some("WebView")),
        KeyBinding::new(Key::Copy.binding(), Copy, Some("WebView")),
        KeyBinding::new(Key::Paste.binding(), Paste, Some("WebView")),
        KeyBinding::new(Key::SelectAll.binding(), SelectAll, Some("WebView")),
        KeyBinding::new(Key::Undo.binding(), Undo, Some("WebView")),
        KeyBinding::new(Key::Redo.binding(), Redo, Some("WebView")),
    ]);
}

struct Ready;
impl Global for Ready {}

/// What the first view needs of the client: the texts, the keys, and an end to the session's cookie when the person
/// leaves the workspace.
pub fn get_ready(cx: &mut App) {
    if cx.has_global::<Ready>() {
        return;
    }
    cx.set_global(Ready);
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    page::keys(cx);
    edit_keys(cx);
    cx.observe_global::<Workspace>(|cx| {
        if Workspace::try_of(cx).is_none() {
            gate::close(cx);
            forget();
        }
    })
    .detach();
}

/// The session is over: what its pages kept goes with it.
fn forget() {
    native::Native::forget();
    ahead::forget();
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_languages_have_every_text() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("bar.rs"),
                include_str!("leave.rs"),
                include_str!("page.rs"),
                include_str!("text.rs"),
            ],
            &["web."],
        );
    }
}
