//! What the dialog is drawn with: the measures of `interfaces/slack/skin/sharing.css` and of the page's `send.css`.

use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
};
use ows_ui::{
    MEDIUM, Named, Paints,
    fields::Offer,
    look::over,
    parts::{base_button, button, column, glyph, large, menu_choice, row, symbol},
    people::person,
    who::Card,
};
use std::rc::Rc;

/// The sign of what is no person, on the ground that a letter has.
pub fn sign(icon: &str, size: f32, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .size(px(size))
        .flex_none()
        .justify_center()
        .rounded(px(6.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .child(symbol(icon).size(px(if size > 24. { 18. } else { 14. })))
}
/// Somebody's face with the corners that everything in the dialog has.
pub fn face(card: &Card, size: f32, cx: &App) -> AnyElement {
    let (name, picture) = (card.name.clone(), card.picture.clone());
    let face = person(&card.id, name, picture, size, cx);
    face.on_card(1.).plain().into_any_element()
}
/// The first letter of a shared drive, which has no picture.
pub fn letter(name: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let first = name.trim().chars().next().unwrap_or('?');
    row()
        .size(px(32.))
        .flex_none()
        .justify_center()
        .rounded(px(6.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .child(first.to_uppercase().to_string())
}

pub fn title(text: SharedString) -> Div {
    div()
        .mt(px(16.))
        .mb(px(8.))
        .text_size(px(15.))
        .line_height(px(20.))
        .font_weight(FontWeight::BOLD)
        .child(text)
}
pub fn caption(text: SharedString) -> Div {
    div()
        .mb(px(6.))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .my(px(8.))
        .text_color(cx.paint().on_surface_variant)
        .child(text.into())
}
/// The small words under others.
pub fn under(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(cx.paint().on_surface_variant)
        .child(text.into())
}
/// What will come of it, told before it happens. A sensitive one stands on the color of a warning.
pub fn impact(text: impl Into<SharedString>, sensitive: bool, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .relative()
        .mt(px(10.))
        .mb(px(14.))
        .py(px(10.))
        .px(px(12.))
        .rounded(px(8.))
        .bg(if sensitive {
            over(paint.warning, 0.12, paint.surface)
        } else {
            paint.surface_container
        })
        .text_size(px(13.))
        .line_height(px(20.))
        .child(text.into())
        .named("impact")
}
/// What was refused, with the reason the workspace gives.
pub fn refusal(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    div()
        .relative()
        .id("problem")
        .role(gpui::Role::Alert)
        .mb(px(12.))
        .py(px(8.))
        .px(px(12.))
        .rounded(px(6.))
        .bg(paint.error_container)
        .text_color(paint.on_error_container)
        .child(text)
        .named("problem")
}

/// The one action of a part. While it waits for something it is gray, as on the page.
pub fn filled(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    off: bool,
    cx: &App,
) -> Button {
    let paint = cx.paint();
    button(id)
        .primary()
        .px(px(16.))
        .label(label)
        .disabled(off)
        .when(off, |button| {
            button
                .bg(over(paint.on_surface, 0.1, paint.surface))
                .text_color(paint.on_surface_disabled)
        })
}
pub fn lined(id: impl Into<ElementId>, icon: &str, label: impl Into<SharedString>) -> Button {
    let button = button(id).px(px(16.));
    if icon.is_empty() {
        return button.label(label);
    }
    button.icon(glyph(icon)).label(label)
}
pub fn foot() -> Div {
    row().mt(px(16.)).gap(px(8.)).justify_between().flex_wrap()
}

/// How a field that offers its values is drawn.
#[derive(Clone, Copy)]
pub struct Shape {
    pub high: f32,
    pub letters: f32,
    /// As wide as its room.
    pub wide: bool,
}
impl Shape {
    /// The role of somebody in a line.
    pub const ROLE: Self = Self {
        high: 32.,
        letters: 13.,
        wide: false,
    };
    /// The same beside the field for new people.
    pub const NEW: Self = Self {
        high: 44.,
        ..Self::ROLE
    };
    pub const GENERAL: Self = Self {
        wide: true,
        ..Self::ROLE
    };
    pub const SETTING: Self = Self {
        high: 36.,
        letters: 14.,
        wide: true,
    };
}
/// What such a field is: its name for the tour, what is read aloud, what it holds, and what it offers. `last` stands
/// apart from the others, as what takes the role away.
pub struct Choice {
    pub name: SharedString,
    pub label: SharedString,
    pub value: String,
    pub offers: Vec<Offer>,
    pub last: Option<Offer>,
    pub off: bool,
}
pub fn choose<F: Fn(String, &mut Window, &mut App) + 'static>(
    shape: Shape,
    choice: Choice,
    cx: &App,
    set: F,
) -> impl IntoElement + use<F> {
    let Choice {
        name,
        label,
        value,
        offers,
        last,
        off,
    } = choice;
    let paint = cx.paint();
    let set = Rc::new(set);
    let shown = offers.iter().find(|offer| offer.value == value);
    let shown = shown.map_or_else(|| value.clone().into(), |offer| offer.text.clone());
    let (ink, sign) = match off {
        true => (paint.on_surface_disabled, paint.on_surface_disabled),
        false => (paint.on_surface, paint.on_surface_variant),
    };
    let (ground, line) = (paint.surface_container_low, paint.outline_variant);
    let content = row()
        .w_full()
        .gap(px(10.))
        .child(
            div()
                .min_w_0()
                .when(shape.wide, |words| words.flex_1())
                .text_size(px(shape.letters))
                .font_weight(FontWeight::NORMAL)
                .text_color(ink)
                .child(ows_ui::cut::cut(shown.clone())),
        )
        .child(
            symbol("arrow_drop_down")
                .size(px(16.))
                .flex_none()
                .text_color(sign),
        );
    div()
        .relative()
        .min_w_0()
        .when(shape.wide, |field| field.w_full())
        .when(!shape.wide, |field| field.flex_none())
        .child(
            base_button(name.clone())
                .h(px(shape.high))
                .pl(px(12.))
                .pr(px(8.))
                .when(shape.wide, |button| button.w_full())
                .accessibility_label(format!("{label}: {shown}"))
                .disabled(off)
                .when(off, |button| button.bg(ground).border_color(line))
                .child(content)
                .dropdown_menu(move |menu, _, _| {
                    let entry = |offer: &Offer| {
                        let (set, chosen) = (set.clone(), offer.value.clone());
                        menu_choice(
                            format!("choose {}", offer.value),
                            offer.text.clone(),
                            offer.value == value,
                        )
                        .disabled(!offer.allowed)
                        .on_click(move |_, window, cx| set(chosen.clone(), window, cx))
                    };
                    let mut menu = menu.max_h(px(360.)).scrollable(true);
                    for offer in &offers {
                        menu = menu.item(entry(offer));
                    }
                    match &last {
                        Some(last) => menu.separator().item(entry(last)),
                        None => menu,
                    }
                }),
        )
        .named(name)
}

/// The line around what has the keyboard, which takes no room.
fn around(ring: gpui::Hsla) -> gpui::BoxShadow {
    gpui::BoxShadow::new(px(0.), px(0.), ring).spread_radius(px(2.))
}
/// The head of a part that opens: the page's `summary`, with the small triangle before it.
pub fn summary<F: Fn(&mut Window, &mut App) + 'static>(
    name: &'static str,
    text: SharedString,
    count: Option<SharedString>,
    open: bool,
    (inset, above): (f32, f32),
    cx: &App,
    toggle: F,
) -> impl IntoElement + use<F> {
    let paint = cx.paint();
    let turned = if open { 0.25 } else { 0. };
    let ring = paint.focus_ring;
    row()
        .id(name)
        .relative()
        .role(gpui::Role::Button)
        .aria_expanded(open)
        .aria_label(text.clone())
        .tab_index(0)
        .px(px(inset))
        .py(px(above))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(|head| head.bg(paint.state_hover))
        .focus_visible(move |head| head.shadow(vec![around(ring)]))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .child(
            // The browser's own triangle: 8 by 10, with 7 after it.
            row().w(px(15.)).flex_none().child(
                large("play_arrow-fill")
                    .size(px(17.5))
                    .ml(px(if open { -5. } else { -5.5 }))
                    .flex_none()
                    .rotate(gpui::percentage(turned)),
            ),
        )
        .child(text)
        .children(count.map(|count| {
            div()
                .ml(px(8.))
                .text_size(px(12.))
                .font_weight(FontWeight::NORMAL)
                .text_color(paint.primary)
                .child(count)
        }))
        .on_click(move |_, window, cx| toggle(window, cx))
        .named(name)
}
/// A part that opens, with the line over it.
pub fn part(head: impl IntoElement, body: Option<Vec<AnyElement>>, cx: &App) -> Div {
    column()
        .border_t_1()
        .border_color(cx.paint().outline_variant)
        .child(head)
        .children(body.into_iter().flatten())
}
