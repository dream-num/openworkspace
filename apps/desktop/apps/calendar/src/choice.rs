//! A button that shows what is chosen and offers the rest, for the calendar's forms.

use gpui::{AnyElement, App, IntoElement, SharedString, Styled, Window, div, prelude::*, px};
use gpui_component::{Disableable, StyledExt, button::Button, menu::DropdownMenu};
use ows_ui::{
    Named,
    parts::{menu_choice, small_button},
};

pub fn choice<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    options: Vec<(T, SharedString)>,
    chosen: &T,
    enabled: bool,
    choose: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let as_it_is = |button: Button, value| button.label(value).dropdown_caret(true);
    offered(
        id.into(),
        label.into(),
        options,
        chosen,
        enabled,
        choose,
        as_it_is,
    )
}
/// The same among the fields of a dialog, as high as they are.
pub fn select<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    options: Vec<(T, SharedString)>,
    chosen: &T,
    enabled: bool,
    choose: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let drawn = |button: Button, value| {
        button
            .label(value)
            .dropdown_caret(true)
            .h(px(36.))
            .px(px(12.))
            .text_size(px(14.))
            .font_normal()
    };
    offered(
        id.into(),
        label.into(),
        options,
        chosen,
        enabled,
        choose,
        drawn,
    )
}
/// The same with a button that is `drawn` around what is chosen in its own way.
pub fn offered<T: Clone + PartialEq + 'static>(
    id: SharedString,
    label: SharedString,
    options: Vec<(T, SharedString)>,
    chosen: &T,
    enabled: bool,
    choose: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
    drawn: impl FnOnce(Button, SharedString) -> Button,
) -> AnyElement {
    let shown = options
        .iter()
        .find(|(value, _)| value == chosen)
        .map_or_else(SharedString::default, |(_, text)| text.clone());
    let chosen = chosen.clone();
    div()
        .relative()
        .max_w_full()
        .named(id.clone())
        .child(
            drawn(small_button(id.clone()), shown)
                .accessibility_label(label)
                .disabled(!enabled)
                .dropdown_menu(move |menu, _, _| {
                    let menu = menu.scrollable(true).max_h(px(320.));
                    options.iter().fold(menu, |menu, (value, text)| {
                        let (choose, value) = (choose.clone(), value.clone());
                        let name = format!("{id} {text}");
                        menu.item(
                            menu_choice(name, text.clone(), value == chosen)
                                .on_click(move |_, window, cx| choose(value.clone(), window, cx)),
                        )
                    })
                }),
        )
        .into_any_element()
}
