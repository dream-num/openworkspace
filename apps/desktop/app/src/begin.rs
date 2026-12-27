//! What the apps begin with the client.

use gpui::App;

/// Before a window opens. Among it are the settings that apps bring.
pub fn begin(cx: &mut App) {
    ows_sync_folder::begin(cx);
    ows_copilot::begin(cx);
    ows_notices::settings().add(cx);
    ows_chat::settings().add(cx);
}
