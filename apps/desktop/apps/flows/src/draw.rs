//! Small parts several of the app's screens share.

use crate::{chart::state_colors, words};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, Hsla, IntoElement, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Disableable, Icon,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::InputState,
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
};
use ows_ui::{
    CallError, Named, Paints, Route, Sides, Words,
    cut::cut,
    kind,
    look::over,
    parts::{
        Worded, base_button, column, empty, failed, glyph, heading, main_head, menu_choice, row,
        small_button, small_input, symbol,
    },
    pieces::{app_color, filter, ground, page, soft_tile, tab, tabs},
    written,
};
use serde_json::Value;
use std::rc::Rc;

/// How high a field of the editor's panel is, how round its corners are, and how far its words stand in, as on the page.
pub const FIELD: f32 = 48.;
pub const ROUND: f32 = 8.;
pub const INSET: f32 = 12.;
/// How high what narrows a list is, as on the page.
pub const NARROW: f32 = 40.;

/// What could not be read. That something is not there, or not for this person, is said in the client's own words: the
/// server has them in English alone.
pub fn unread(
    error: &CallError,
    gone: &str,
    again: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    if error.code() != "not_found" {
        return failed(error, again, cx);
    }
    empty("error", cx.text(gone), None, cx).child(
        small_button("retry")
            .icon(glyph("refresh"))
            .worded(cx.text("ui.retry"))
            .on_click(again)
            .named("retry"),
    )
}

/// A field to type in, with a name for the tour.
pub fn typed(name: &str, input: &Entity<InputState>, cx: &App) -> Div {
    div()
        .relative()
        .w_full()
        .child(ows_ui::parts::input(input, cx))
        .named(name)
}
/// The same in the editor's panel and where a flow asks for values, as high as the other fields there.
pub fn entered(name: &str, state: &Entity<InputState>, cx: &App) -> Div {
    let field = Styled::h(ows_ui::parts::input(state, cx), px(FIELD)).rounded(px(ROUND));
    div().relative().w_full().child(field).named(name)
}

/// A field that holds one of several values: its line, its height and where its words begin are those of the fields
/// that are typed in, and it is as wide as its room. It opens a menu.
pub fn holds(name: impl Into<SharedString>, value: SharedString, cx: &App) -> Button {
    held_in(name, value, symbol("arrow_drop_down").size(px(16.)), cx)
}
/// The same while there is nothing to choose from, or for somebody who may only read. What it holds is as dark as what
/// is typed, and the arrow alone is pale.
pub fn rests(name: impl Into<SharedString>, value: SharedString, cx: &App) -> Button {
    let paint = cx.paint();
    let arrow = symbol("arrow_drop_down").size(px(16.));
    let arrow = arrow.text_color(paint.on_surface_disabled);
    let words = div().text_color(paint.on_surface).child(cut(value.clone()));
    held_of(name, value, words, arrow, cx).disabled(true)
}
/// A choice over a form that cannot be made, on a ground of its own.
pub fn off(field: Button, cx: &App) -> Button {
    let paint = cx.paint();
    field
        .border_color(paint.outline_variant)
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface_disabled)
        .disabled(true)
}
/// The same where what it opens is searched, which another arrow says.
pub fn seeks(name: impl Into<SharedString>, value: SharedString, cx: &App) -> Button {
    let arrow = symbol("keyboard_arrow_down").size(px(18.)).me(px(-3.));
    held_in(name, value, arrow, cx)
}
/// How a field looks that holds a choice: under the pointer its line gets darker and its ground a trace of blue, as the
/// page's `select`, where a button gets a grey ground.
pub fn chooses(field: Button, cx: &App) -> Button {
    let paint = cx.paint();
    let pointed = cx.theme().muted;
    let looks = ButtonCustomVariant::new(cx)
        .color(paint.on_surface_variant)
        .foreground(paint.on_surface)
        .hover(pointed)
        .active(pointed);
    let field = field.custom(looks).bg(paint.surface);
    field.border_1().border_color(paint.line())
}
fn held_in(name: impl Into<SharedString>, value: SharedString, arrow: Icon, cx: &App) -> Button {
    held_of(name, value.clone(), div().child(cut(value)), arrow, cx)
}
fn held_of(
    name: impl Into<SharedString>,
    value: SharedString,
    words: Div,
    arrow: Icon,
    cx: &App,
) -> Button {
    chooses(base_button(name.into()), cx)
        .h(px(FIELD))
        .px(px(INSET))
        .rounded(px(ROUND))
        .accessibility_label(value)
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .child(words.flex_auto().min_w_0().truncate())
                .child(arrow.flex_none()),
        )
}
/// The same with the values in a menu, and the one that holds marked there.
pub fn offered(
    name: impl Into<SharedString>,
    value: SharedString,
    offers: Vec<(bool, SharedString)>,
    cx: &App,
    chosen: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let name = name.into();
    let offers = offers
        .into_iter()
        .map(|(holds, label)| (Some(holds), label));
    offered_in(
        name.clone(),
        holds(name, value, cx),
        offers.collect(),
        chosen,
    )
}
/// The small triangle before what folds, as a browser draws it for letters of a size: it points to the words, and down
/// once it is open.
pub fn marker(open: bool, letters: f32) -> Icon {
    let turned = if open { 0.25 } else { 0. };
    symbol("play_arrow-fill")
        .size(px(letters * 1.1))
        .rotate(gpui::percentage(turned))
        .flex_none()
}
/// Among the values of a choice: no value, but what stands over those after it.
pub const OVER: &str = "\u{0}over";
/// The same under a field that is drawn already. What holds neither yes nor no stands over those after it.
pub fn offered_in(
    name: SharedString,
    field: Button,
    offers: Vec<(Option<bool>, SharedString)>,
    chosen: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let chosen = Rc::new(chosen);
    let field = field.dropdown_menu(move |menu, _, _| {
        let menu = menu.scrollable(true).max_h(px(320.));
        let offers = offers.iter().enumerate();
        offers.fold(menu, |menu, (at, (holds, label))| {
            let Some(holds) = holds else {
                return menu.item(PopupMenuItem::label(label.clone()));
            };
            let chosen = chosen.clone();
            menu.item(
                menu_choice(format!("choose {label}"), label.clone(), *holds)
                    .on_click(move |_, window, cx| chosen(at, window, cx)),
            )
        })
    });
    div().relative().min_w_0().child(field).named(name)
}
/// The choices over a list of Studio, in one line and each as high as the field that looks through it.
pub fn narrows<T: Clone + PartialEq + 'static>(
    name: &str,
    value: &T,
    choices: Vec<(T, SharedString)>,
    cx: &App,
    chosen: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Div {
    let field = chooses(narrow(name, value, &choices), cx);
    let field = field.w_full().h(px(NARROW)).px(px(12.));
    let field = field.dropdown_menu(one_of(value, choices, chosen));
    let whole = div().relative().flex_1().min_w(px(100.));
    whole.child(field).named(name)
}
/// The one that stands beside a word of its own: on a tint and without a line, as wide as what it holds.
pub fn soft<T: Clone + PartialEq + 'static>(
    name: &str,
    value: &T,
    choices: Vec<(T, SharedString)>,
    cx: &App,
    chosen: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Div {
    let paint = cx.paint();
    let field = narrow(name, value, &choices)
        .border_color(gpui::transparent_black())
        .bg(paint.surface_tonal)
        .text_color(paint.on_surface_variant)
        .h(px(32.))
        .min_w(px(144.))
        .px(px(16.));
    let field = field.dropdown_menu(one_of(value, choices, chosen));
    div().relative().child(field).named(name)
}
fn narrow<T: PartialEq>(name: &str, value: &T, choices: &[(T, SharedString)]) -> Button {
    let held = choices.iter().find(|(one, _)| one == value);
    let held = held.map(|(_, label)| label.clone()).unwrap_or_default();
    base_button(SharedString::from(format!("{name} field")))
        .accessibility_label(held.clone())
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .child(div().flex_auto().min_w_0().truncate().child(cut(held)))
                .child(symbol("arrow_drop_down").size(px(16.)).flex_none()),
        )
}
fn one_of<T: Clone + PartialEq + 'static>(
    value: &T,
    choices: Vec<(T, SharedString)>,
    chosen: impl Fn(T, &mut Window, &mut App) + 'static,
) -> impl Fn(PopupMenu, &mut Window, &mut gpui::Context<PopupMenu>) -> PopupMenu + 'static {
    let (value, chosen) = (value.clone(), Rc::new(chosen));
    move |menu, _, _| {
        let menu = menu.scrollable(true).max_h(px(320.));
        choices.iter().fold(menu, |menu, (one, label)| {
            let (chosen, this) = (chosen.clone(), one.clone());
            let line = menu_choice(format!("choose {label}"), label.clone(), *one == value);
            menu.item(line.on_click(move |_, window, cx| chosen(this.clone(), window, cx)))
        })
    }
}
/// The field that looks through a list of Studio, over what narrows it: as wide as the list, on a tint.
pub fn finds(name: &str, input: &Entity<InputState>, cx: &App) -> Div {
    let paint = cx.paint();
    let icon = symbol("search").size(px(20.)).me(px(12.));
    let field = Styled::h(
        ows_ui::parts::input(written::seeks(input, cx), cx),
        px(NARROW),
    )
    .bg(paint.surface_tonal)
    .border_color(paint.surface_tonal)
    .prefix(icon)
    .cleanable(true);
    div().relative().w_full().child(field).named(name)
}
/// The same as wide as the panel or the dialog it stands in.
pub fn sought(name: &str, input: &Entity<InputState>, cx: &App) -> Div {
    let icon = symbol("search").size(px(16.));
    let field = small_input(written::seeks(input, cx), cx)
        .prefix(icon)
        .cleanable(true);
    div().relative().w_full().child(field).named(name)
}
/// One of the choices that narrow what is shown.
pub fn pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on: bool,
    cx: &App,
) -> Stateful<Div> {
    let id = id.into();
    filter(id.clone(), label, on, cx).named(id)
}

/// How a run or a step stands, in its color.
pub fn state(kind: &str, cx: &App) -> Div {
    state_of(kind, cx.text(&format!("flows.state.{kind}")), cx)
}
/// The same with more words, such as when it was.
pub fn state_of(kind: &str, words: impl Into<SharedString>, cx: &App) -> Div {
    let (ground, ink) = state_colors(kind, &cx.paint());
    div()
        .flex_none()
        .px(px(8.))
        .rounded_full()
        .text_size(px(12.))
        .line_height(px(20.))
        .bg(ground)
        .font_weight(ows_ui::MEDIUM)
        .text_color(ink)
        .says(words.into())
}

/// The color of the app a step is of, by its icon. What a flow does by itself has the color of flows.
pub fn color_of(icon: &str, cx: &App) -> Hsla {
    match icon {
        "app-sheets" => kind::look("sheet", cx).1,
        "app-tables" => kind::look("base", cx).1,
        "app-slides" => kind::look("slide", cx).1,
        "app-whiteboard" => kind::look("board", cx).1,
        "app-smartdoc" => kind::look("smartdoc", cx).1,
        "description-fill" => kind::look("doc", cx).1,
        _ => app_color(icon.strip_prefix("app-").unwrap_or("flows")),
    }
}
/// An icon of a step or of an app, on a tint of its color.
pub fn mark(icon: &str, size: f32, cx: &App) -> Div {
    soft_tile(icon, color_of(icon, cx), size, cx)
}

/// The icons of what starts a flow and of its first steps, each on a small ground.
pub fn marks(definition: &Value, most: usize, size: f32, cx: &App) -> Div {
    let paint = cx.paint();
    let marks = words::marks(definition);
    let more = marks.len().saturating_sub(most);
    let shown = marks.into_iter().take(most).map(|icon| {
        row()
            .flex_none()
            .justify_center()
            .size(px(size))
            .rounded(px(8.))
            .bg(paint.surface)
            .text_color(paint.on_surface_variant)
            .child(bare_mark(icon, 20., cx))
    });
    row()
        .gap(px(6.))
        .flex_none()
        .children(shown)
        .when(more > 0, |marks| {
            marks.child(
                div()
                    .text_size(px(12.))
                    .text_color(paint.on_surface_variant)
                    .child(SharedString::from(format!("+{more}"))),
            )
        })
}

/// Text as it was written, such as JSON or an address.
pub fn code(text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .w_full()
        .min_w_0()
        .p(px(8.))
        .rounded(px(8.))
        .bg(paint.surface_tonal)
        .font_family("Menlo")
        .text_size(px(12.))
        .line_height(px(16.))
        .says(text.into())
}

/// The head of a screen: what it is, and at the right what can be done there.
pub fn head(title: impl Into<SharedString>, actions: Vec<AnyElement>, cx: &App) -> Div {
    main_head(cx)
        .child(heading(title).flex_1())
        .children(actions)
}
/// The tabs of the flows, which are one place on the page as well: the flows, what they did, and the traces.
pub const TABS: [(&str, &str); 3] = [
    ("mine", "flows.nav.label"),
    ("activity", "flows.nav.activity"),
    ("traces", "flows.nav.traces"),
];
pub fn flow_tabs(open: &str, cx: &App) -> Stateful<Div> {
    tabs(cx).children(TABS.map(|(place, label)| {
        let to = Route::of(["flows", place]);
        tab(place, cx.text(label), place == open, cx)
            .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx))
            .named(format!("tab {place}"))
    }))
}
/// How wide what a place of Studio shows is, as on the page, with the room at its sides.
const WIDE: f32 = 992.;
/// A place of Studio: its name in the head, its tabs under it, and what it shows in one column.
pub fn place(
    title: impl Into<SharedString>,
    tabs: Option<impl IntoElement>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    column()
        .size_full()
        .child(head(title, vec![], cx))
        .children(tabs)
        .child(
            div()
                .id("page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(page(WIDE).child(body)),
        )
}
/// The names over the columns of a list in such a place.
pub fn column_names(cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .flex_none()
        .h(px(36.))
        .ps(px(8.))
        .pe(px(12.))
        .gap(px(12.))
        .border_b_1()
        .border_color(paint.outline_variant)
        .font_weight(ows_ui::MEDIUM)
        .text_color(paint.on_surface_variant)
}
/// A line of such a list, which opens something. `said` is what a screen reader says of it.
pub fn column_line(
    id: impl Into<ElementId>,
    said: impl Into<SharedString>,
    high: f32,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    let hover = over(paint.state_hover, 1., paint.surface_tonal);
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(said)
        .relative()
        .flex_none()
        .min_h(px(high))
        .ps(px(16.))
        .pe(px(12.))
        .gap(px(12.))
        .rounded(px(12.))
        .bg(paint.surface_tonal)
        .cursor_pointer()
        .hover(move |line| line.bg(hover))
}
/// Where a list of Studio has nothing yet: what is missing, what it would be, and the buttons that make it.
pub fn nothing(title: SharedString, lead: SharedString, acts: Option<Div>, cx: &App) -> Div {
    column()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .py(px(48.))
        .text_center()
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(ows_ui::MEDIUM)
                .says(title),
        )
        .when(!lead.is_empty(), |nothing| {
            let lead = div().text_size(px(16.)).line_height(px(24.)).says(lead);
            nothing.child(lead.text_color(cx.paint().on_surface_variant))
        })
        .children(acts.map(|acts| acts.pt(px(8.))))
}
/// One line on a tint where a part has nothing, as the connections have it.
pub fn none_yet(words: SharedString, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .gap(px(12.))
        .px(px(16.))
        .py(px(14.))
        .rounded(px(12.))
        .bg(paint.surface_tonal)
        .text_color(paint.on_surface_variant)
        .child(symbol("link").size(px(20.)).text_color(paint.primary))
        .child(div().min_w_0().says(words))
}
/// The first four of what a flow is made of, two by two on a small ground, as the page has them before its name.
pub fn quilt(definition: &Value, cx: &App) -> Div {
    let paint = cx.paint();
    let icons = words::marks(definition).into_iter().take(4);
    row()
        .flex_none()
        .flex_wrap()
        .justify_center()
        .content_center()
        .gap(px(4.))
        .size(px(48.))
        .p(px(4.))
        .rounded(px(8.))
        .bg(paint.surface)
        .text_color(paint.on_surface_variant)
        .children(icons.map(|icon| bare_mark(icon, 16., cx)))
}
/// An icon of a step or of an app by itself: an app's in its color, and any other in that of the words around it.
pub fn bare_mark(icon: &'static str, size: f32, cx: &App) -> AnyElement {
    if icon.starts_with("app-") || icon.ends_with("-fill") {
        return ows_ui::marks::mark(icon, color_of(icon, cx), size, cx);
    }
    symbol(icon).size(px(size)).into_any_element()
}
/// Cards under their head, on the ground and in the middle of it.
pub fn cards(head: Div, width: f32, content: impl IntoElement, cx: &App) -> Div {
    column().size_full().child(head).child(
        ground(cx).child(
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .child(page(width).child(content)),
        ),
    )
}
