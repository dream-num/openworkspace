//! How a setting of the agent is drawn: its sign and its name, what it does under them, and what is set. Several stand
//! in one card with a line between them, as `ag-setting` of the page.

use gpui::{
    AnyElement, App, Div, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Sides, Words,
    cards::lines,
    checkbox::Checkbox,
    parts::{column, heading, row, symbol},
};

/// How wide the page draws the agent's work and its settings.
pub const WIDE: f32 = 792.;

/// The card that settings stand in.
pub fn card(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .w_full()
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(8.))
}
/// Settings under each other in one card.
pub fn settings(parts: Vec<AnyElement>, cx: &App) -> AnyElement {
    let parts = parts.into_iter();
    let parts = parts.map(|part| div().py(px(18.)).child(part).into_any_element());
    let parts = lines(parts.collect(), cx);
    card(cx).px(px(24.)).child(parts).into_any_element()
}

/// The sign and the name.
pub fn title(icon: &str, words: impl Into<SharedString>, cx: &App) -> Div {
    let icon = symbol(icon).size(px(20.)).flex_none();
    row()
        .flex_wrap()
        .gap(px(12.))
        .child(icon.text_color(cx.paint().primary))
        .child(heading(words).min_w_0())
}
/// What a setting does or stands at, in the ink of what explains.
pub fn says(words: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .line_height(px(20.))
        .text_color(cx.paint().on_surface_variant)
        .says(words.into())
}

/// One setting. What `beside` holds stands at its right where there is room; what is added to it stands under its name.
pub fn setting(
    icon: &str,
    name: SharedString,
    lead: Option<SharedString>,
    beside: Vec<AnyElement>,
    cx: &App,
) -> Div {
    let said = column()
        .flex_1()
        .min_w(px(240.))
        .gap(px(4.))
        .child(title(icon, name, cx))
        .children(lead.map(|lead| says(lead, cx).ps(px(32.))));
    let head = row()
        .flex_wrap()
        .gap_x(px(20.))
        .gap_y(px(8.))
        .justify_between()
        .child(said);
    let head = match beside.is_empty() {
        true => head,
        false => head.child(row().flex_none().gap(px(8.)).children(beside)),
    };
    column().w_full().gap(px(4.)).child(head)
}
/// What stands under the name of a setting.
pub fn under(part: impl IntoElement) -> Div {
    div().w_full().ps(px(32.)).child(part)
}

/// A setting that is on or off.
pub fn tick(
    name: &'static str,
    text: &str,
    on: bool,
    off: bool,
    set: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let tick = Checkbox::new(name)
        .label(cx.text(text))
        .checked(on)
        .disabled(off)
        .on_click(set);
    // As wide as its words: what stands beside them is no part of it.
    let line = row().relative().min_h(px(36.)).child(tick).named(name);
    row().child(line).into_any_element()
}
