//! The colors of the categories, and the controls that are the same on every page here.

use gpui::{
    App, Div, ElementId, FontWeight, Hsla, Role, SharedString, Stateful, Window, div, prelude::*,
    px,
};
use gpui_component::scroll::ScrollableElement;
use ows_ui::{
    Language, Named, Paints, When, Words,
    parts::{Pressed, column, row, sized, symbol},
    pieces::ground,
};
/// A day with its year, as the page writes them here: a decision is looked up years later.
pub fn whole_day(day: jiff::civil::Date, cx: &App) -> String {
    let format = match cx.language() {
        Language::Chinese => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
        Language::English => "%b %-d, %Y",
    };
    day.strftime(format).to_string()
}
pub fn day_of(at: i64, cx: &App) -> String {
    whole_day(cx.clock().at(at).date(), cx)
}
/// The same with the time.
pub fn dated(at: i64, cx: &App) -> String {
    let between = if cx.language() == Language::Chinese {
        " "
    } else {
        ", "
    };
    format!("{}{between}{}", day_of(at, cx), cx.clock().time(at))
}

/// What a button says in an ink of its own, which it keeps under the pointer.
pub fn inked(icon: Option<&str>, words: impl Into<SharedString>, ink: Hsla, disabled: bool) -> Div {
    row()
        .gap(px(6.))
        .text_color(ink)
        .when(disabled, |line| line.opacity(0.4))
        .children(icon.map(|icon| symbol(icon).size(px(18.)).flex_none()))
        .child(words.into())
}

/// A part of a request: what it says, its way, its discussion.
pub fn boxed(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .gap(px(12.))
        .px(px(18.))
        .py(px(16.))
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
}
pub fn box_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(ows_ui::MEDIUM)
        .child(text.into())
}
/// A line that shows what stands under it, and puts it away again. `icon` stands before its words.
pub fn unfolds(
    id: impl Into<ElementId>,
    icon: Option<&str>,
    words: impl Into<SharedString>,
    open: bool,
    ink: Hsla,
    cx: &App,
) -> Stateful<Div> {
    let sign = if open {
        "arrow_drop_down"
    } else {
        "arrow_right"
    };
    let words = words.into();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(words.clone())
        .aria_expanded(open)
        .relative()
        .min_h(px(28.))
        .gap(px(2.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_color(ink)
        .pressed(cx.paint().focus_ring)
        .hover(|line| line.underline())
        .child(sized(sign, 22.).ml(px(-6.)))
        .children(icon.map(|icon| symbol(icon).size(px(16.)).mr(px(4.))))
        .child(words)
}

/// A page of cards that scrolls on its ground, with its content in the middle.
pub fn cards(name: &'static str, content: Div, cx: &App) -> Div {
    // Under the last line stays room, so that a message in the corner never lies over its buttons.
    let content = content.pb(px(72.));
    ground(cx).child(
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(div().size_full().overflow_y_scrollbar().child(content))
            .named(name),
    )
}
/// What a group of cards is.
pub fn group_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}
/// How many cards stand beside each other in a window of this width.
pub fn beside(window: &Window) -> u16 {
    let width = f32::from(ows_ui::frame::inner(window).size.width);
    ((width - 380.) / 320.).clamp(1., 3.) as u16
}
