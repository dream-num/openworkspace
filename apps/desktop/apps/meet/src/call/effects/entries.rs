//! The way to the backgrounds from a menu about the camera.

use super::Backgrounds;
use gpui::{App, Window};
use gpui_component::menu::PopupMenu;
use ows_ui::{Words, parts::menu_item};

/// Adds what blurs the room with one press, and what opens all of them.
pub fn entries(
    menu: PopupMenu,
    open: impl Fn(&mut Window, &mut App) + 'static,
    cx: &mut App,
) -> PopupMenu {
    let backgrounds = Backgrounds::of(cx);
    let blurs = backgrounds.read(cx).mode() == "blur";
    let icon = if blurs { "check" } else { "blur_on" };
    let blur = menu_item("quick-blur", icon, cx.text("meet.effects.blur"));
    let all = menu_item(
        "all effects",
        "background_replace",
        cx.text("meet.panel.effects"),
    );
    menu.item(blur.on_click(move |_, _, cx| {
        backgrounds.update(cx, Backgrounds::turn_blur);
    }))
    .item(all.on_click(move |_, window, cx| open(window, cx)))
}
