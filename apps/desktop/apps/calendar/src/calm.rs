//! The fields of the event's form: filled, without a line, and white with the line of the focus while they are written in.
//! In the card beside the week some lie bare on it until then.

use crate::model::{COLORS, color};
use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, Focusable, FontWeight, Hsla, MouseButton,
    Pixels, ScrollEvent, ScrollHandle, SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable, StyledExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    color_picker::{ColorPicker, ColorPickerState},
    date_picker::{DatePicker, DatePickerState},
    input::InputState,
    time_field::{TimeField, TimeFieldState},
};
use ows_ui::{
    Named, Paints, Sides,
    look::over,
    parts::{bare, bare_input, button, holds, row, symbol},
    pick::People,
};

/// How high a field of a list on the left is, and one of the event's form.
pub const LOW: f32 = 28.;
pub const HIGH: f32 = 36.;
/// The room beside the words of a field.
pub const IN: f32 = 10.;
/// What the field of a choice has more behind its triangle, which stands beside the words.
pub const BEHIND: f32 = 32.;

/// Whether a field is seen before it is written in.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Filled,
    Bare,
    /// With a line around it: a choice on the small card.
    Lined,
}

/// The ground of a field that can be pressed, under the pointer.
fn hovered(cx: &App) -> Hsla {
    let paint = cx.paint();
    over(paint.on_surface, 0.06, paint.surface_container)
}

/// How wide a word is in a field, for one that is no wider than what it shows.
pub fn wide(text: &SharedString, window: &Window) -> Pixels {
    let run = window.text_style().to_run(text.len());
    let line = window
        .text_system()
        .shape_line(text.clone(), px(14.), &[run], None);
    line.width
}

/// The place of a field. The line lies inside of it, so that nothing moves when it comes.
pub fn place(id: &'static str, writes: bool, look: Look, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .relative()
        .h(px(HIGH))
        .rounded(px(4.))
        .border_2()
        .when(look == Look::Lined, |field| {
            field.rounded(px(6.)).border_1()
        })
        .border_color(match look {
            _ if writes => paint.primary,
            Look::Lined => paint.outline,
            _ => gpui::transparent_black(),
        })
        .map(|field| match look {
            _ if writes || look == Look::Lined => field.bg(paint.surface),
            Look::Filled => field.bg(paint.surface_container),
            _ => field.hover(|field| field.bg(paint.state_hover)),
        })
}

/// A line of text.
pub fn text(
    id: &'static str,
    state: &Entity<InputState>,
    look: Look,
    window: &Window,
    cx: &App,
) -> Div {
    let writes = state.focus_handle(cx).is_focused(window);
    let field = bare_input(state, cx)
        .appearance(false)
        .h(px(HIGH - 4.))
        .px(px(IN - 2.))
        .py_0()
        .text_size(px(14.));
    div()
        .relative()
        .child(place(id, writes, look, cx).child(field))
        .named(id)
}

/// The title of an event, over a line of its own.
pub fn headline(id: &'static str, state: &Entity<InputState>, window: &Window, cx: &App) -> Div {
    let paint = cx.paint();
    let writes = state.focus_handle(cx).is_focused(window);
    let field = bare_input(state, cx)
        .appearance(false)
        .h(px(32.))
        .p_0()
        .text_size(px(22.))
        .line_height(px(28.))
        .font_weight(FontWeight::NORMAL);
    // The line is one point, and two while it is written in: it grows upwards.
    let line = div()
        .absolute()
        .bottom_0()
        .at_start()
        .at_end()
        .h(px(if writes { 2. } else { 1. }))
        .bg(if writes { paint.primary } else { paint.outline });
    div()
        .relative()
        .pb(px(5.))
        .child(field)
        .child(line)
        .named(id)
}

/// The title of a booking page: the largest words of its form, over a line of their own that is as wide as the fields
/// under it.
pub fn title(id: &'static str, state: &Entity<InputState>, window: &Window, cx: &App) -> Div {
    let paint = cx.paint();
    let writes = state.focus_handle(cx).is_focused(window);
    let field = bare_input(state, cx)
        .appearance(false)
        .h(px(32.))
        .px(px(8.))
        .py_0()
        .text_size(px(20.))
        .line_height(px(28.))
        // What it asks for is no title yet.
        .when(!state.read(cx).value().is_empty(), |field| {
            field.font_bold()
        });
    div()
        .relative()
        .ms(px(-8.))
        .pb(px(4.))
        .border_b_1()
        .border_color(if writes {
            paint.primary
        } else {
            paint.outline_variant
        })
        .child(field)
        .named(id)
}

/// A sign at the right of a field, over whatever the component draws there.
fn sign(icon: &str, writes: bool, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .absolute()
        .ends_at(px(6.))
        .top(px(6.))
        .size(px(20.))
        .justify_center()
        .bg(if writes {
            paint.surface
        } else {
            paint.surface_container
        })
        .text_color(paint.on_surface_variant)
        .child(symbol(icon).size(px(16.)))
}

/// A date, with the days to choose from under it.
pub fn date(
    id: &'static str,
    state: &Entity<DatePickerState>,
    label: SharedString,
    window: &Window,
    cx: &App,
) -> Div {
    let writes = state.focus_handle(cx).contains_focused(window, cx);
    let picker = DatePicker::new(state)
        .appearance(false)
        .small()
        .cleanable(false)
        .accessibility_label(label)
        .text_size(px(14.));
    let field = place(id, writes, Look::Filled, cx)
        .w(px(158.))
        .child(picker)
        .child(sign("calendar_month", writes, cx));
    div().relative().flex_none().child(field).named(id)
}

/// A time of the day.
pub fn time(id: &'static str, state: &Entity<TimeFieldState>, window: &Window, cx: &App) -> Div {
    let writes = state.focus_handle(cx).is_focused(window);
    let field = TimeField::new(state)
        .small()
        .h(px(HIGH - 4.))
        .px_0()
        .text_size(px(14.))
        .border_0()
        .bg(gpui::transparent_black());
    let field = place(id, writes, Look::Filled, cx)
        .w(px(120.))
        .child(field)
        .child(sign("schedule", writes, cx));
    div().relative().flex_none().child(field).named(id)
}

/// The colors of the ground that a field for people lies on.
#[derive(Clone, Copy)]
pub struct Ground {
    pub ground: Hsla,
    /// The field's own, while nobody writes in it.
    pub rest: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub hover: Hsla,
}
/// The field that finds people says what it is for, and is a field once it is chosen.
pub fn people(
    field: &Entity<People>,
    says: SharedString,
    icon: Option<&str>,
    on: Ground,
    high: f32,
    window: &Window,
    cx: &App,
) -> Div {
    let handle: FocusHandle = field.focus_handle(cx);
    let writes = handle.is_focused(window) || !field.read(cx).typed(cx).is_empty();
    div()
        .relative()
        .child(field.clone())
        .children((!writes).then(|| {
            row()
                .id("says")
                .absolute()
                .bottom_0()
                .at_start()
                .w_full()
                .h(px(36.))
                .bg(on.ground)
                .child(
                    row()
                        .w_full()
                        .h(px(high))
                        .px(px(if high > LOW { IN } else { 8. }))
                        .gap(px(8.))
                        .rounded(px(if high > LOW { 4. } else { 6. }))
                        .border_1()
                        .border_color(on.line)
                        .cursor_text()
                        .bg(on.rest)
                        .text_color(on.ink)
                        .hover(|line| line.bg(on.hover))
                        .children(icon.map(|icon| symbol(icon).size(px(16.)).flex_none()))
                        .child(div().truncate().child(ows_ui::cut::cut(says))),
                )
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    handle.focus(window, cx);
                })
        }))
}

/// A choice, with the others in a menu.
pub fn choice<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    options: Vec<(T, SharedString)>,
    chosen: &T,
    enabled: bool,
    choose: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    choice_as(
        Look::Filled,
        id,
        label,
        options,
        chosen,
        enabled,
        choose,
        cx,
    )
}
/// The same in the look of its place.
#[allow(clippy::too_many_arguments)]
pub fn choice_as<T: Clone + PartialEq + 'static>(
    look: Look,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    options: Vec<(T, SharedString)>,
    chosen: &T,
    enabled: bool,
    choose: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let (ground, hover) = (cx.paint().surface_container, hovered(cx));
    let filled = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(cx.paint().on_surface)
        .hover(hover)
        .active(hover);
    let surface = cx.paint().surface;
    crate::choice::offered(
        id.into(),
        label.into(),
        options,
        chosen,
        enabled,
        choose,
        move |button, value| {
            let button = holds(button.h(px(HIGH)).text_size(px(14.)), value);
            if look == Look::Lined {
                // A button of no variant has the line.
                return button.bg(surface).rounded(px(6.)).px(px(15.));
            }
            // The component draws a fifth of the look's color while the pointer is elsewhere: it is named again.
            let button = button.custom(filled).bg(ground).rounded(px(4.));
            button.ps(px(IN)).pe(px(IN + BEHIND))
        },
    )
}

/// A color, with the others behind it.
pub fn hue(
    id: &'static str,
    state: &Entity<ColorPickerState>,
    now: Hsla,
    label: SharedString,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let hover = hovered(cx);
    // The room for the dot belongs to what is pressed.
    let more = symbol("keyboard_arrow_down")
        .size(px(16.))
        .text_color(paint.on_surface_variant)
        .ms(px(31.))
        .me(px(9.))
        .my(px((HIGH - 16.) / 2.));
    let picker = ColorPicker::new(state)
        .small()
        .icon(more)
        .accessibility_label(label)
        .featured_colors(COLORS.iter().map(|hex| color(hex)).collect());
    let dot = div()
        .absolute()
        .starts_at(px(9.))
        .top(px((HIGH - 18.) / 2.))
        .size(px(18.))
        .rounded_full()
        .bg(now);
    div()
        .relative()
        .flex_none()
        .w(px(56.))
        .h(px(HIGH))
        .overflow_hidden()
        .rounded(px(4.))
        .bg(paint.surface_container)
        .hover(|field| field.bg(hover))
        .child(picker)
        .child(dot)
        .named(id)
}

/// What can be added or opened here, in words alone.
pub fn act(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    bare(button(id), cx).px(px(IN)).label(label)
}

/// For hours that scroll within a form that does too: the wheel moves the inner one until it is at its end.
pub fn inner_first(
    scroll: &ScrollHandle,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    let scroll = scroll.clone();
    move |_, _, cx| {
        let (at, most) = (scroll.offset().y, scroll.max_offset().y);
        if at < px(0.) && at > -most {
            cx.stop_propagation();
        }
    }
}
