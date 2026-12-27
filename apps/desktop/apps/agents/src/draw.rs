//! What the pages about agents are drawn with: a heading on the ground with its card under it, and a place where there
//! is nothing yet.

use gpui::{App, Div, IntoElement, SharedString, div, prelude::*, px};
use ows_ui::{
    Paints,
    parts::{Parts, card, column, empty, heading, quiet, row, symbol},
};

/// What some decisions are about, over the card that holds them. The icon stands where the page draws one.
pub fn section(
    icon: Option<&str>,
    title: impl Into<SharedString>,
    lead: Option<SharedString>,
    actions: Parts,
    content: impl IntoElement,
    cx: &App,
) -> Div {
    let words = column()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            row()
                .gap(px(8.))
                .children(icon.map(|icon| symbol(icon).size(px(20.))))
                .child(heading(title)),
        )
        .children(lead.map(|lead| quiet(lead, cx)));
    let head = row()
        .w_full()
        .items_end()
        .gap(px(16.))
        .child(words)
        .children(actions);
    // More room over a heading than under it: it belongs to what follows.
    column()
        .w_full()
        .pt(px(12.))
        .gap(px(10.))
        .child(head)
        .child(content)
}

/// A card of the page's for one subject: its icon, title and lead, and under a line each what belongs to it.
pub fn subject(
    icon: &str,
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    rows: Parts,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let words = column()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(heading(title))
        .child(quiet(lead, cx));
    let icon = symbol(icon).size(px(20.)).flex_none().mt(px(2.));
    let head = row()
        .w_full()
        .items_start()
        .gap(px(12.))
        .px(px(24.))
        .pt(px(18.))
        .pb(px(14.))
        .child(icon.text_color(paint.primary))
        .child(words);
    let rows = rows.into_iter().map(|part| {
        div()
            .w_full()
            .px(px(24.))
            .py(px(16.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(part)
    });
    card(cx).w_full().child(head).children(rows)
}

/// Nothing yet, on a card of its own.
pub fn nothing(icon: &str, title: SharedString, cx: &App) -> Div {
    card(cx)
        .w_full()
        .py(px(24.))
        .child(empty(icon, title, None, cx))
}
