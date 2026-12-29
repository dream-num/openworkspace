//! What the workbench's pages are put together from, in the measures of `workbench.css` and `management.css`.

use gpui::{
    App, Div, ElementId, FontWeight, Hsla, Role, SharedString, Stateful, div, prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    cut::cut,
    open_link,
    parts::{column, heading, main_head, row, shade, symbol},
};

/// The bar over both pages, with the app's name.
pub fn bar(cx: &App) -> Div {
    main_head(cx)
        .bg(cx.paint().page)
        .child(heading(cx.text("workbench.title")).flex_1())
}

/// A card of the page.
pub fn card(name: &'static str, close: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let card = column().id(name).relative().w_full().min_w_0();
    let card = card.rounded(px(10.)).bg(paint.surface);
    card.shadow(vec![shade(2., 8., paint.on_surface.opacity(0.04))])
        .map(|card| {
            if close {
                card.p(px(16.))
            } else {
                card.px(px(24.)).pt(px(20.)).pb(px(24.))
            }
        })
        .named(name)
}
/// The name of a card or of a part of it, and how many things there are.
pub fn title(text: impl Into<SharedString>, count: Option<String>, cx: &App) -> Div {
    let muted = cx.paint().on_surface_variant;
    row()
        .flex_1()
        .min_w_0()
        .min_h(px(30.))
        .gap(px(7.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(16.))
                .line_height(px(23.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(cut(text.into())),
        )
        .children(count.map(|count| small(count).flex_none().text_color(muted)))
}
fn small(text: impl IntoElement) -> Div {
    div().text_size(px(12.)).line_height(px(19.)).child(text)
}

/// The colors of what stands before a thing: the ground and the sign on it.
pub fn colors(source: &str, cx: &App) -> (Hsla, Hsla) {
    let paint = cx.paint();
    match source {
        "groups" | "chat" => (paint.success_container, paint.on_success_container),
        "approvals" | "flows" | "agents" => (paint.tertiary_container, paint.on_tertiary_container),
        "admin" => (paint.surface_tonal, paint.primary),
        _ => (paint.primary_container, paint.on_primary_container),
    }
}
/// What stands before a thing.
pub fn sign(icon: &'static str, (ground, ink): (Hsla, Hsla)) -> Div {
    row()
        .flex_none()
        .justify_center()
        .size(px(36.))
        .rounded(px(8.))
        .bg(ground)
        .text_color(ink)
        .child(symbol(icon).size(px(18.)))
}

/// A row that leads to a thing. A hairline that begins under its name is between two of them.
/// `title` is what a screen reader says of it.
pub fn line(
    id: impl Into<ElementId>,
    title: SharedString,
    link: &str,
    first: bool,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    let link = link.to_owned();
    row()
        .id(id)
        .role(Role::Link)
        .aria_label(title)
        .relative()
        .flex_none()
        .tab_index(0)
        .min_h(px(66.5))
        .px(px(8.))
        .py(px(11.))
        .gap(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .hover(|line| line.bg(paint.surface_tonal).text_color(paint.primary))
        .focus_visible(|line| line.border_color(paint.focus_ring))
        .on_click(move |_, window, cx| open_link(&link, window, cx))
        .children((!first).then(|| {
            div()
                .absolute()
                .top(px(-1.))
                .starts_at(px(55.))
                .ends_at(px(7.))
                .h(px(1.))
                .bg(paint.outline_variant.opacity(0.58))
        }))
}
/// What it is called, and a quieter line under it.
pub fn copy(title: impl Into<SharedString>, under: impl Into<SharedString>, cx: &App) -> Div {
    let name = div().truncate().line_height(px(20.));
    let muted = cx.paint().on_surface_variant;
    column()
        .flex_1()
        .min_w_0()
        .gap(px(3.))
        .child(name.font_weight(ows_ui::MEDIUM).child(cut(title.into())))
        .child(small(cut(under.into())).truncate().text_color(muted))
}
/// What the person is to a thing, or what is to be done with it, in a ground of its own.
pub fn role(text: impl Into<SharedString>, (ground, ink): (Hsla, Hsla)) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(ground)
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(ink)
        .says(text.into())
}
/// The arrow at the end of what opens something larger.
pub fn arrow() -> impl IntoElement {
    symbol("chevron_right").size(px(16.)).flex_none()
}

/// Words that do something or lead somewhere, in the color for it.
pub fn words(name: &'static str, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(name)
        .relative()
        .flex_none()
        .tab_index(0)
        .h(px(30.))
        .px(px(8.))
        .gap(px(4.))
        .rounded(px(12.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(paint.primary)
        .hover(|words| words.bg(paint.surface_tonal))
        .focus_visible(|words| words.border_color(paint.focus_ring))
        .named(name)
}
/// The same for a place. `said` is what a screen reader says of it.
pub fn way(name: &'static str, said: SharedString, to: &str, cx: &App) -> Stateful<Div> {
    let to = to.to_owned();
    let way = words(name, cx).role(Role::Link).aria_label(said);
    way.on_click(move |_, window, cx| open_link(&to, window, cx))
}
/// Why a list is empty, or what else is to be said about it.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .text_size(px(13.))
        .line_height(px(21.))
        .text_color(cx.paint().on_surface_variant)
        .says(text.into())
}
