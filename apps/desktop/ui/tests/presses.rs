//! What a screen reader can press. A menu hears the press of its button itself, and a button that hears nothing has no
//! press for a screen reader, so that nothing but the mouse and the keyboard opened it.

use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use gpui_component::{input::InputState, menu::DropdownMenu};
use ows_ui::{
    Language, Named, Sides, kind,
    parts::{Ask, Worded, button, column, icon_button, input, row, small_button},
    tour::Tour,
    written::seeks,
};
use serde_json::Value;
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Names;
impl Render for Names {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let long = "Open Workspace 团队迁入与上手指南".repeat(3);
        let file = |id: &'static str, name: String| {
            small_button(id)
                .child(kind::mark("doc", 16., cx))
                .shows_name(name)
                .named(id)
        };
        column()
            .relative()
            .w_full()
            .px(px(28.))
            .child(
                column()
                    .items_to_start()
                    .child(file("mention", long.clone())),
            )
            .child(row().child(file("activity", long)))
            .child(row().child(file("short", "Plan".into())))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(small_button("state").worded("Open"))
                    .child(
                        small_button("assignee")
                            .shows_name("Alexandra".repeat(10))
                            .named("assignee"),
                    )
                    .child(small_button("note").worded("Add note").named("note")),
            )
    }
}

#[test]
fn long_names_fit_their_cards_and_short_names_keep_their_width() {
    let mut tour = Tour::open(
        "names",
        "clear:light",
        Language::Chinese,
        (280., 200.),
        |_, cx| cx.new(|_| Names),
    );
    let short = tour.wait("short").size.width;
    for width in [280., 520., 340.] {
        tour.resize(width, 200.);
        for id in ["mention", "activity", "assignee"] {
            let file = tour.wait(id);
            assert!(
                file.left() >= px(28.) && file.right() <= px(width - 28.),
                "{id} {file:?}"
            );
            assert!(file.size.width > short);
        }
        assert!(tour.wait("note").right() <= px(width - 28.));
        assert_eq!(tour.wait("short").size.width, short);
    }
}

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

/// A button that opens a small form of one field, and what was written in it.
struct Form {
    field: Entity<InputState>,
    /// Whether the field only looks for something.
    seeks: bool,
    said: Rc<RefCell<Option<String>>>,
}
impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (field, said, looks) = (self.field.clone(), self.said.clone(), self.seeks);
        div().child(
            button("ask")
                .label("Ask")
                .named("ask")
                .on_click(move |_, window, cx| {
                    let (shown, written, said) = (field.clone(), field.clone(), said.clone());
                    Ask::new("A new list", "Create").open(
                        move |_, cx| {
                            let field = if looks { seeks(&shown, cx) } else { &shown };
                            input(field, cx).into_any_element()
                        },
                        move |_, cx| {
                            *said.borrow_mut() = Some(written.read(cx).value().to_string());
                            true
                        },
                        window,
                        cx,
                    );
                }),
        )
    }
}

/// The cross in the head stands before the field and is not what the form begins at.
#[test]
fn a_form_is_written_and_entered_without_a_click() {
    let said = Rc::new(RefCell::new(None));
    let given = said.clone();
    let mut tour = Tour::open(
        "form",
        "clear:light",
        Language::English,
        (700., 400.),
        |window, cx| {
            let field = cx.new(|cx| InputState::new(window, cx));
            cx.new(|_| Form {
                field,
                seeks: false,
                said: given,
            })
        },
    );
    tour.click("ask");
    tour.wait("confirm");
    tour.write("Groceries");
    tour.keys("enter");
    tour.wait_gone("confirm");
    assert_eq!(said.borrow().as_deref(), Some("Groceries"));
}

/// What a dialog does when somebody presses beside it: it goes as it came, and stays once something was written in it.
/// Escape and the cross close it either way.
#[test]
fn a_press_beside_keeps_what_was_written() {
    let mut tour = Tour::open(
        "beside",
        "clear:light",
        Language::English,
        (700., 400.),
        |window, cx| {
            let field = cx.new(|cx| InputState::new(window, cx));
            let said = Rc::default();
            cx.new(|_| Form {
                field,
                seeks: false,
                said,
            })
        },
    );
    let beside = point(px(30.), px(380.));
    for (written, leaves) in [("", ""), ("Groceries", "escape"), ("Fruit", "cross")] {
        tour.click("ask");
        tour.wait("confirm");
        if !written.is_empty() {
            tour.write(written);
        }
        tour.click_at(beside);
        if leaves.is_empty() {
            tour.wait_gone("confirm");
            continue;
        }
        tour.pass(Duration::from_millis(500));
        assert!(tour.sees("confirm"), "{written} is still there");
        match leaves {
            "escape" => tour.keys("escape"),
            _ => tour.click("dialog-close"),
        }
        tour.wait_gone("confirm");
    }
    // It is another dialog the next time, in which nothing was written yet.
    tour.click("ask");
    tour.wait("confirm");
    tour.click_at(beside);
    tour.wait_gone("confirm");
}

/// What is typed on stands after the text that a field begins with.
#[test]
fn a_field_goes_on_after_its_text() {
    let said = Rc::new(RefCell::new(None));
    let given = said.clone();
    let mut tour = Tour::open(
        "goes-on",
        "clear:light",
        Language::English,
        (700., 400.),
        |window, cx| {
            let field = cx.new(|cx| InputState::new(window, cx).default_value("Ada"));
            cx.new(|_| Form {
                field,
                seeks: false,
                said: given,
            })
        },
    );
    tour.click("ask");
    tour.wait("confirm");
    tour.write(" Lovelace");
    tour.keys("enter");
    tour.wait_gone("confirm");
    assert_eq!(said.borrow().as_deref(), Some("Ada Lovelace"));
}

/// What somebody looks for in a dialog is no change of it.
#[test]
fn a_search_lets_the_dialog_go() {
    let mut tour = Tour::open(
        "looks",
        "clear:light",
        Language::English,
        (700., 400.),
        |window, cx| {
            let field = cx.new(|cx| InputState::new(window, cx));
            let said = Rc::default();
            cx.new(|_| Form {
                field,
                seeks: true,
                said,
            })
        },
    );
    tour.click("ask");
    tour.wait("confirm");
    tour.write("Ada");
    tour.click_at(point(px(30.), px(380.)));
    tour.wait_gone("confirm");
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
