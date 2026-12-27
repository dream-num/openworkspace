//! The fields and buttons of Forms, whose line is lighter than elsewhere, as in `forms.css` of the page.

use gpui::{
    App, DefiniteLength, Div, FontWeight, Role, SharedString, Styled, Window, div, prelude::*, px,
    relative,
};
use gpui_component::{button::Button, menu::DropdownMenu};
use ows_ui::{
    Language, MEDIUM, Named, Paints, Words,
    cut::cut,
    parts::{button, column, menu_choice, row, symbol},
};

/// How high a line is where the page leaves it to its letters. Chinese ones are higher.
pub fn lines(cx: &App) -> DefiniteLength {
    relative(match cx.language() {
        Language::English => 1.21,
        Language::Chinese => 1.4,
    })
}
/// The heading of a part, in the size of its words.
pub fn heading(text: SharedString, size: f32) -> Div {
    let part = div()
        .text_size(px(size))
        .line_height(px((size * 1.21).round()));
    part.font_weight(FontWeight::BOLD).child(text)
}
/// A line of a form: what it is, and what it holds.
pub fn field(label: impl Into<SharedString>, value: impl IntoElement, cx: &App) -> Div {
    let label = div()
        .text_size(px(12.))
        .line_height(px(15.))
        .font_weight(MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .child(label.into());
    column().gap(px(4.)).child(label).child(value)
}
/// Makes a button round at its ends, as those are that finish something.
pub fn pill(button: Button) -> Button {
    button.rounded_full().px(px(16.))
}
/// Gives a field or a button the line it has on the page.
pub fn soft<E: Styled>(part: E, cx: &App) -> E {
    part.border_color(cx.paint().outline_variant)
}
/// A field as wide as its room, which offers a few values. A value is found as `choose <its words>`.
pub fn choice<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    choices: Vec<(T, SharedString)>,
    cx: &App,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    choice_of(id, value, choices, |_| true, cx, chosen)
}
/// The same, where not every value can be taken at the moment.
pub fn choice_of<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    choices: Vec<(T, SharedString)>,
    can: impl Fn(&T) -> bool + 'static,
    cx: &App,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let id = id.into();
    let own = choices.iter().find(|(one, _)| one == value);
    let label = own.map(|(_, name)| name.clone()).unwrap_or_default();
    let value = value.clone();
    let shown = row()
        .w_full()
        .gap(px(8.))
        .child(div().flex_1().min_w_0().child(cut(&label)))
        .child(
            symbol("arrow_drop_down")
                .size(px(16.))
                .flex_none()
                .text_color(cx.paint().on_surface_variant),
        );
    let field = soft(button(id.clone()), cx)
        .w_full()
        .font_weight(FontWeight::NORMAL)
        .pl(px(12.))
        .pr(px(10.))
        .accessibility_label(label)
        .child(shown)
        .dropdown_menu(move |menu, _, _| {
            let menu = menu.scrollable(true).max_h(px(320.));
            choices.iter().fold(menu, |menu, (one, label)| {
                let (chosen, one, is_own) = (chosen.clone(), one.clone(), *one == value);
                menu.item(
                    menu_choice(format!("choose {label}"), label.clone(), is_own)
                        .disabled(!can(&one))
                        .on_click(move |_, window, cx| chosen(one.clone(), window, cx)),
                )
            })
        });
    div().relative().w_full().named(id).child(field)
}

/// A strip across a dialog or a page that says something, on the ground of what it is about.
#[derive(Clone, Copy)]
pub enum Strip {
    Quiet,
    Good,
    Bad,
}
pub fn strip(kind: Strip, icon: Option<&str>, text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink, line) = match kind {
        Strip::Quiet => (
            paint.surface_container_low,
            paint.on_surface_variant,
            paint.outline_variant,
        ),
        Strip::Good => (
            paint.success_container,
            paint.on_success_container,
            paint.success.opacity(0.35),
        ),
        Strip::Bad => (
            paint.error_container,
            paint.on_error_container,
            paint.error.opacity(0.35),
        ),
    };
    row()
        .w_full()
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(line)
        .bg(ground)
        .text_color(ink)
        .text_size(px(13.))
        .children(icon.map(|icon| symbol(icon).size(px(16.)).flex_none()))
        .child(div().flex_1().min_w_0().child(text.into()))
}
/// A part of a dialog on a ground of its own.
pub fn panel(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .px(px(14.))
        .py(px(12.))
        .gap(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(paint.divider_soft)
        .bg(paint.surface_container_low)
}
/// What went wrong, where it was asked for.
pub fn problem(text: impl Into<SharedString>, cx: &App) -> Div {
    let strip = strip(Strip::Bad, None, text, cx);
    div()
        .relative()
        .w_full()
        .child(strip.id("problem").role(Role::Alert))
        .named("problem")
}
