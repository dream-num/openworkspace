//! The computer's microphones, cameras and speakers, as entries of a menu.

use super::Desk;
use gpui::{App, SharedString};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use ows_calls::engine::DeviceKind;
use ows_ui::{
    Words,
    parts::{menu_choice, menu_words},
};

/// Adds the devices of a kind to a menu, the system's choice first, with the one in use ticked. `chosen` is told the
/// engine's name of a device, or nothing for the system's choice.
pub fn list(
    menu: PopupMenu,
    kind: DeviceKind,
    now: Option<&str>,
    chosen: impl Fn(Option<String>, &mut App) + Clone + 'static,
    cx: &mut App,
) -> PopupMenu {
    let title = match kind {
        DeviceKind::Microphone => "meet.devices.microphone",
        DeviceKind::Speaker => "meet.devices.speaker",
        DeviceKind::Camera => "meet.devices.camera",
    };
    let menu = menu.item(PopupMenuItem::label(cx.text(title)));
    let desk = Desk::of(cx);
    let devices: Vec<_> = desk.read(cx).devices(kind).cloned().collect();
    if devices.is_empty() {
        let none = menu_words("device none", cx.text("meet.device.missing"));
        return menu.item(none.disabled(true));
    }
    let system = (None, cx.text("meet.devices.system"));
    let named = devices.into_iter().map(|it| (Some(it.id), it.name.into()));
    [system]
        .into_iter()
        .chain(named)
        .fold(menu, |menu, (id, name)| {
            let chosen = chosen.clone();
            let is_used = id.as_deref() == now;
            menu.item(
                menu_choice(format!("device {name}"), name, is_used)
                    .on_click(move |_, _, cx| chosen(id.clone(), cx)),
            )
        })
}

/// A missing speaker is still selected while playback waits for it to return.
pub fn name(kind: DeviceKind, now: Option<&str>, cx: &mut App) -> SharedString {
    let desk = Desk::of(cx);
    let found = desk
        .read(cx)
        .devices(kind)
        .find(|it| Some(it.id.as_str()) == now);
    let found = found.map(|it| it.name.clone().into());
    found.unwrap_or_else(|| {
        if kind == DeviceKind::Speaker && now.is_some() {
            cx.text("meet.device.missing")
        } else {
            cx.text("meet.devices.system")
        }
    })
}
