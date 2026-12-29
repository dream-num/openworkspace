//! What several places of a project fold away or say in one line: a line that unfolds what stands under it, words that
//! lead somewhere or do something, and what did not work.

use gpui::{
    AnyElement, App, Div, IntoElement, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_component::button::{Button, ButtonVariants};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides,
    cut::cut,
    open,
    parts::{Pressed, Worded, bare, column, row, small_button, symbol},
};

/// The line that unfolds something, as the page's `summary`. The tour finds it by `name`.
pub fn fold(
    name: impl Into<SharedString>,
    words: impl Into<SharedString>,
    is_open: bool,
    turn: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let (paint, words) = (cx.paint(), words.into());
    let sign = if is_open {
        "keyboard_arrow_down"
    } else {
        "chevron_right"
    };
    row()
        .id(name.into())
        .role(Role::Button)
        .aria_label(words.clone())
        .aria_expanded(is_open)
        .relative()
        .min_h(px(28.))
        .gap(px(6.))
        .rounded(px(6.))
        .text_size(px(13.))
        .font_weight(MEDIUM)
        .pressed(paint.focus_ring)
        .child(
            symbol(sign)
                .size(px(16.))
                .flex_none()
                .text_color(paint.on_surface_variant),
        )
        .child(div().min_w_0().truncate().child(cut(words)))
        .on_click(move |_, window, cx| turn(window, cx))
}
/// What unfolds something at the foot of a view, where several of them stand beside each other.
pub fn unfolds(name: &'static str, words: SharedString, is_open: bool, cx: &App) -> Button {
    let sign = if is_open {
        "keyboard_arrow_up"
    } else {
        "keyboard_arrow_down"
    };
    small_button(name)
        .ghost()
        .text_color(cx.paint().on_surface_variant)
        .worded(words)
        .child(symbol(sign).size(px(16.)))
}
/// Words that do something, in the palette's color and without a line around them.
pub fn act(name: impl Into<SharedString>, words: impl Into<SharedString>, cx: &App) -> Button {
    bare(small_button(name.into()), cx).worded(words)
}
/// Something that has a page of its own, under its name. A dialog it stands in goes first.
pub fn way(
    name: impl Into<SharedString>,
    words: impl Into<SharedString>,
    to: Route,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let (name, words) = (name.into(), words.into());
    row()
        .id(name.clone())
        .role(Role::Link)
        .aria_label(words.clone())
        .relative()
        .min_w_0()
        .max_w_full()
        .rounded(px(4.))
        .text_size(px(13.))
        .text_color(paint.primary)
        .pressed(paint.focus_ring)
        .hover(|line| line.underline())
        .on_click(move |_, window, cx| leave(&to, window, cx))
        .child(div().min_w_0().truncate().child(cut(words)))
        .named(name)
        .into_any_element()
}
/// Goes somewhere out of a dialog, or out of a page.
pub fn leave(to: &Route, window: &mut Window, cx: &mut App) {
    use gpui_component::WindowExt;
    if window.has_active_dialog(cx) {
        window.close_dialog(cx);
    }
    open(to.clone(), window, cx);
}
/// What did not work, where it was tried.
pub fn wrong(words: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .relative()
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(cx.paint().error)
        .says(words.into())
        .named("wrong")
}
/// A part of the details with the line that parts it from the one before.
pub fn part(cx: &App) -> Div {
    column()
        .pt(px(12.))
        .gap(px(8.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
}
