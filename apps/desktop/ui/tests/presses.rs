//! What a screen reader can press. A menu hears the press of its button itself, and a button that hears nothing has no
//! press for a screen reader, so that nothing but the mouse and the keyboard opened it.

use gpui::{
    Context, IntoElement, ParentElement, Render, TestAppContext, VisualTestContext, Window, div,
};
use gpui_component::menu::DropdownMenu;
use ows_ui::parts::{button, icon_button, small_button};
use serde_json::Value;

struct Bar;
impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let opens = |button: gpui_component::button::Button| {
            button.dropdown_menu(|menu, _, _| menu.label("Nothing"))
        };
        div()
            .child(opens(icon_button("more", "more_vert", "More")))
            .child(opens(small_button("sort").label("Sort")))
            .child(opens(button("new").label("New")))
    }
}

#[gpui::test]
fn a_button_that_opens_a_menu_can_be_pressed(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, _| Bar);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let nodes = read(cx);
    for name in ["More", "Sort", "New"] {
        let button = nodes.iter().find(|node| node["aria"]["label"] == name);
        let actions = button.unwrap()["aria"]["on_action"].as_array().unwrap();
        assert!(actions.iter().any(|action| action == "Click"), "{name}");
    }
}

/// The key goes to the menu, and not to the button as well, which would close it again.
#[gpui::test]
fn enter_opens_the_menu_once(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|_, _| Bar);
    cx.simulate_accessibility_activation();
    read(cx);
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter");
    let menu = |nodes: &[Value]| nodes.iter().any(|node| node["aria"]["role"] == "Menu");
    assert!(menu(&read(cx)));
}

/// What a screen reader finds in the window as it is drawn now.
fn read(cx: &mut VisualTestContext) -> Vec<Value> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree: Value = serde_json::from_str(&tree.expect("a tree")).unwrap();
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .cloned()
        .collect()
}
