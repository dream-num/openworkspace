//! The command `ows`, which an installed client brings with it. Only the program knows what is installed beside it, and
//! an app that says how a terminal works in the workspace asks here.

use gpui::{App, Global};

struct Brought;
impl Global for Brought {}

/// This client has the command beside it. Said once, before a window opens.
pub fn brings(cx: &mut App) {
    cx.set_global(Brought);
}
/// Whether a terminal can have the command from this client.
pub fn is_brought(cx: &App) -> bool {
    cx.has_global::<Brought>()
}
