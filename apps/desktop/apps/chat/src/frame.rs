//! What the cards of a conversation are put together from: their frame, their head, the line of actions under them, and
//! an answer with its share. The measures are the page's (`.ch-async-card`, `.ch-todo-reminder` in
//! `modules/chat/client/chat.css`).

use crate::marks;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, column, quiet, row, small_button, symbol, tiny_button},
};

/// A card that is answered in the conversation is so wide.
const WIDE: f32 = 460.;
/// One that says a single thing is as wide as this, and one that shows files or times has their width.
const LINE: f32 = 420.;
pub const NARROW: f32 = 440.;
/// A card as wide as it wants to be, where there is room for it.
pub fn fitted(card: AnyElement) -> AnyElement {
    div().along().w_full().child(card).into_any_element()
}

/// One more thing said under a title, with a sign of its own before it.
pub fn fact(icon: &str, words: impl Into<SharedString>, cx: &App) -> Div {
    let sign = symbol(icon).size(px(14.)).flex_none();
    row()
        .gap(px(4.))
        .child(quiet("\u{b7}", cx))
        .child(sign.text_color(cx.paint().on_surface_variant))
        .child(quiet(words, cx))
}
/// The frame of a card in a conversation: what it is, what is known of it at once, a state where it has one, and what
/// stands below.
pub fn card_of(
    (icon, ink): (&str, Hsla),
    title: &str,
    about: Option<AnyElement>,
    state: Option<SharedString>,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    // Chinese letters have no weight of their own between the usual one and this.
    let name = div().font_weight(FontWeight::SEMIBOLD);
    column()
        .relative()
        .w(px(WIDE))
        .max_w_full()
        .gap(px(10.))
        .p(px(12.))
        .mt(px(4.))
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .bg(paint.surface)
        .child(
            row()
                .items_start()
                .gap(px(10.))
                .child(symbol(icon).size(px(18.)).flex_none().text_color(ink))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(name.says(title.to_owned()))
                        .children(about),
                )
                .children(state.map(|state| marks::state(state, cx))),
        )
}
/// The last line of a card: what is known of it on the left, what can be done on the right.
pub fn foot(told: impl IntoElement, actions: Div, cx: &App) -> Div {
    row()
        .flex_wrap()
        .justify_between()
        .gap(px(8.))
        .min_h(px(37.))
        .pt(px(8.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
        .child(told)
        .child(actions.gap(px(6.)))
}
/// An action of a card that is not the one it is there for.
pub fn quiet_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    small_button(id.into())
        .ghost()
        .text_color(cx.paint().primary)
        .worded(label.into())
}

/// The same among the words of a message.
pub fn inline_action(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    tiny_button(id.into())
        .ghost()
        .text_color(cx.paint().primary)
        .label(label.into())
}
/// Why the workspace did not do what was asked, beside what it was asked with.
pub fn refusal(why: SharedString, cx: &App) -> AnyElement {
    div()
        .id("refusal")
        .relative()
        .role(gpui::Role::Alert)
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(cx.paint().error)
        .says(why)
        .named("refusal")
        .into_any_element()
}

/// A card of one line: a thing, whose it is, and what can be done about it. Why something could not be done stands
/// below.
pub fn line(
    title: &str,
    about: impl IntoElement,
    end: Vec<AnyElement>,
    refused: Option<AnyElement>,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let said = column()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(div().font_weight(ows_ui::MEDIUM).says(title.to_owned()))
        .child(about);
    let end = row().flex_none().gap(px(4.)).children(end);
    column()
        .relative()
        .w(px(LINE))
        .max_w_full()
        .mt(px(6.))
        .gap(px(6.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container)
        .child(row().gap(px(12.)).child(said).child(end))
        .children(refused)
}

/// An answer with how many gave it, drawn as a bar behind its words, and who gave it.
pub fn share(
    words: AnyElement,
    (count, percent): (i64, i64),
    own: bool,
    people: Option<SharedString>,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let told = cx.text_with(
        "chat.poll.voteCount",
        &[("count", count.into()), ("pct", percent.into())],
    );
    let part = percent.clamp(0, 100) as f32 / 100.;
    let bar = div()
        .absolute()
        .top_0()
        .at_start()
        .h_full()
        .w(relative(part))
        .bg(paint.primary_container)
        .opacity(0.45);
    let told = quiet(told, cx).flex_none().font_weight(ows_ui::MEDIUM);
    let people = people.map(|people| quiet(people, cx).text_size(px(11.)).line_height(px(16.)));
    div()
        .relative()
        .w_full()
        .rounded(px(8.))
        .overflow_hidden()
        .border_1()
        .border_color(if own {
            paint.primary
        } else {
            paint.outline_variant
        })
        .bg(paint.surface_container)
        .child(bar)
        .child(
            column()
                .relative()
                .px(px(10.))
                .py(px(8.))
                .gap(px(2.))
                .text_size(px(13.))
                .child(
                    row()
                        .min_h(px(22.))
                        .gap(px(8.))
                        .child(div().flex_1().min_w_0().child(words))
                        .child(told),
                )
                .children(people),
        )
}
pub fn percent(part: i64, of: i64) -> i64 {
    if of <= 0 {
        0
    } else {
        (part as f64 * 100. / of as f64).round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn a_share_of_nothing_is_nothing() {
        assert_eq!((percent(1, 3), percent(2, 3), percent(0, 0)), (33, 67, 0));
    }
}
