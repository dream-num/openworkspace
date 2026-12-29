//! What the answers and the settings of a form are laid out with: the page's canvas in the form's colors, its cards,
//! badges and buttons. The measures are those of `forms.css`.

use crate::said::ink_on;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div,
    px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};
use ows_ui::{
    Paints, Sides,
    look::over,
    parts::{column, resting, row, symbol},
};

/// How wide the cards grow.
pub const WIDE: f32 = 770.;
/// From here down there is no room beside anything.
pub const SMALL: f32 = 600.;

/// One of the cards, in the middle and with room under it. `small` is for a narrow place.
pub fn card(small: bool, cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .relative()
        .w_full()
        .min_w_0()
        .gap(px(10.))
        .px(px(if small { 16. } else { 24. }))
        .py(px(if small { 16. } else { 22. }))
        .bg(paint.surface)
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .shadow(resting())
}
/// What stands on the ground, one under the other.
pub fn laid(content: impl IntoElement, first: bool, last: bool) -> AnyElement {
    div()
        .w_full()
        .px(px(16.))
        .pt(px(if first { 20. } else { 0. }))
        .pb(px(if last { 64. } else { 14. }))
        .child(
            div()
                .w_full()
                .max_w(px(WIDE - 32.))
                .mx_auto()
                .child(content),
        )
        .into_any_element()
}
/// Things beside each other, on as many lines as they need.
pub fn beside() -> Div {
    row().flex_wrap().gap(px(10.)).min_w_0()
}
/// The same with the first at the left and the last at the right.
pub fn apart() -> Div {
    beside().justify_between()
}

/// The title of a question.
pub fn title(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .says(text.into())
}
/// A small word on a ground of its own, with a sign before it where it has one.
pub fn badge(icon: Option<&str>, text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .flex_none()
        .gap(px(4.))
        .px(px(9.))
        .py(px(3.))
        .rounded_full()
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .text_size(px(11.))
        .font_weight(ows_ui::MEDIUM)
        .children(icon.map(|icon| symbol(icon).size(px(14.)).flex_none()))
        .says(text.into())
}
/// Something that was chosen, in a little of the form's color.
pub fn chip(text: impl Into<SharedString>, accent: Hsla, cx: &App) -> Div {
    let paint = cx.paint();
    let ground = over(accent, 0.12, paint.surface_container_low);
    row()
        .min_w_0()
        .max_w_full()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(14.))
        .border_1()
        .border_color(over(accent, 0.22, ground))
        .bg(ground)
        .text_size(px(13.))
        .child(div().min_w_0().says(text.into()))
}
/// A quiet strip that explains something.
pub fn note(icon: &str, text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .w_full()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface_variant)
        .text_size(px(12.))
        .child(symbol(icon).size(px(16.)).flex_none())
        .child(div().flex_1().min_w_0().says(text.into()))
}

/// The one button that matters, in the form's color.
pub fn accented(button: Button, accent: Hsla, cx: &App) -> Button {
    let ink = ink_on(accent);
    let own = ButtonCustomVariant::new(cx)
        .color(accent)
        .foreground(ink)
        .hover(over(ink, 0.08, accent))
        .active(over(ink, 0.14, accent));
    // The component draws a fifth of a variant's color while the pointer is elsewhere: it is named again.
    button.custom(own).bg(accent)
}
/// The same while it waits for something: it keeps its color and is paler, as on the page.
pub fn paler(button: Button, waits: bool, accent: Hsla) -> Button {
    let button = button.disabled(waits);
    match waits {
        true => button
            .bg(accent.opacity(0.46))
            .text_color(ink_on(accent).opacity(0.8)),
        false => button,
    }
}
