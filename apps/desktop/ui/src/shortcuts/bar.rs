//! The menu bar for a client-drawn title bar. The shell supplies the commands
//! when a heading opens, so a file window edits its own selection.

use super::{Key, current};
use crate::{
    Named, Sides, Words,
    parts::{base_button, column, on_ground, row, symbol},
    tip::Tip,
};
use gpui::{
    Anchor, App, ClickEvent, Hsla, MouseButton, Pixels, Role, SharedString, Window, anchored,
    deferred, div, prelude::*, px,
};
use gpui_base::actions::{SelectLeft, SelectRight};
use gpui_component::Selectable;

/// macOS also has a system application menu before File.
pub const HEADINGS: [&str; 6] = [
    "shell.menu.file",
    "shell.menu.edit",
    "shell.menu.view",
    "shell.menu.go",
    "shell.menu.window",
    "shell.menu.help",
];

#[derive(Clone, Copy, Debug, PartialEq, gpui::Action)]
#[action(namespace = workspace, no_json)]
pub enum Heading {
    Menu(usize),
    More,
}

impl Heading {
    fn next(self, right: bool) -> Self {
        let Self::Menu(index) = self else { return self };
        let step = if right { 1 } else { HEADINGS.len() - 1 };
        Self::Menu((index + step) % HEADINGS.len())
    }

    pub(super) fn open(self, window: &mut Window, cx: &mut App) {
        window.dispatch_action(Box::new(self), cx);
    }
}

const ICON: f32 = 32.;
const SIZE: f32 = 13.;
// Each button supplies half the gap. The bar supplies the other half at both ends.
const PAD: f32 = 8.;

/// Measure the translated words in the window's face. A fixed breakpoint loses
/// either menu titles in a long language or search space in a short one.
pub fn menu_bar(
    room: Pixels,
    ink: Hsla,
    window: &Window,
    cx: &App,
) -> (Pixels, Heading, impl IntoElement + use<>) {
    let style = window.text_style();
    let labels = HEADINGS.map(|id| cx.text(id));
    let widths = labels.each_ref().map(|label| {
        let run = style.to_run(label.len());
        let line = window
            .text_system()
            .shape_line(label.clone(), px(SIZE), &[run], None);
        line.width.ceil() + px(2. * PAD)
    });
    let edges = px(2. * PAD);
    let full = edges + widths.iter().copied().sum::<Pixels>();
    let bar = div().h_full().flex_none().px(px(PAD));
    let buttons = row()
        .flex_row()
        .id("menu-bar")
        .role(Role::MenuBar)
        .h_full()
        .flex_none()
        .occlude()
        .named("menu-bar");
    // Keep an open overflow menu under its button while the window grows.
    let open = current(window, cx).and_then(|open| open.heading);
    if full > room || open == Some(Heading::More) {
        let label = cx.text(Key::Menu.label());
        let button = trigger(Heading::More, label, px(ICON), ink, window, cx);
        return (
            edges + px(ICON),
            Heading::More,
            bar.child(buttons.child(button)),
        );
    }
    let headings = labels
        .into_iter()
        .zip(widths)
        .enumerate()
        .map(|(i, (label, width))| trigger(Heading::Menu(i), label, width, ink, window, cx));
    (
        full,
        Heading::Menu(0),
        bar.child(buttons.children(headings)),
    )
}

fn trigger(
    heading: Heading,
    label: SharedString,
    width: Pixels,
    ink: Hsla,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let name = match heading {
        Heading::Menu(i) => HEADINGS[i],
        Heading::More => "main-menu",
    };
    let menu = current(window, cx).filter(|open| open.heading.is_some());
    let active = menu.and_then(|open| open.heading);
    let selected = active == Some(heading) || (heading == Heading::More && active.is_some());
    let button = base_button(name)
        .w(width)
        .h(px(28.))
        .p_0()
        .accessibility_label(label.clone())
        .open(selected);
    let button = match heading {
        Heading::More => button.icon(symbol("menu")).tip(Key::Menu.tip(&label)),
        _ => button.child(div().text_size(px(SIZE)).says(label)),
    };
    column()
        .id(name)
        .relative()
        .h_full()
        .justify_center()
        .flex_none()
        .child(
            on_ground(button, ink, cx)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    if !selected {
                        heading.open(window, cx);
                    }
                })
                .on_click(move |event, window, cx| {
                    if !matches!(event, ClickEvent::Mouse(_)) {
                        heading.open(window, cx);
                    }
                }),
        )
        .on_hover(move |over, window, cx| {
            if *over && !selected && active.is_some() {
                heading.open(window, cx);
            }
        })
        .named(name)
        .when_some(menu.filter(|_| selected), |item, open| {
            let anchor = if crate::sides::from_the_right() {
                Anchor::TopRight
            } else {
                Anchor::TopLeft
            };
            item.when(heading != Heading::More, |item| {
                item.on_action(move |_: &SelectLeft, window, cx| {
                    heading.next(false).open(window, cx);
                })
                .on_action(move |_: &SelectRight, window, cx| {
                    heading.next(true).open(window, cx);
                })
            })
            // The bar is taller in a separate window. Anchor to its bottom edge,
            // not to the button, which is centered vertically in either bar.
            .child(
                div().absolute().at_start().top_full().mt(px(2.)).child(
                    deferred(
                        anchored()
                            .anchor(anchor)
                            .snap_to_window_with_margin(px(0.))
                            .child(
                                div()
                                    .relative()
                                    .text_start()
                                    .child(open.menu.clone())
                                    .named("menu-popup"),
                            ),
                    )
                    .with_priority(2),
                ),
            )
        })
}
