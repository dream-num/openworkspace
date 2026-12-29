//! Fields that choose something out of the workspace or the day: people, and a time.

mod people;
pub use people::{Chosen, People, Someone, group_name};

use crate::{
    cut::cut,
    formats::Form,
    look::Paints,
    parts::{Falls, Named, button, holds, long_menu, menu_choice, row, small_button},
    sides::Sides,
    when::When,
    written,
};
use gpui::{
    App, AppContext, Div, Entity, Focusable, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    calendar::Date as Picked,
    date_picker::{DatePicker, DatePickerState},
    menu::{DropdownMenu, PopupMenuItem},
};
use jiff::civil::{Date, Time};
use std::rc::Rc;

/// A field for a date, in the person's week and language.
pub fn date_field(
    date: Option<Date>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<DatePickerState> {
    let clock = cx.clock();
    let (first_day, format) = (clock.first_day, clock.format().field(Form::Dated));
    cx.new(|cx| {
        let mut state = DatePickerState::new(window, cx)
            .first_day_of_week(first_day)
            .date_format(format);
        state.set_date(Picked::Single(date), window, cx);
        state
    })
}

/// The field of [`date_field`], in the sizes of the other controls: 36 high, or 28 with `small`.
#[derive(IntoElement)]
pub struct Day {
    state: Entity<DatePickerState>,
    small: bool,
    picker: DatePicker,
    disabled: bool,
}
impl Day {
    pub fn new(state: &Entity<DatePickerState>) -> Self {
        Self {
            state: state.clone(),
            small: false,
            picker: DatePicker::new(state).appearance(false),
            disabled: false,
        }
    }
    /// For a head, a card or a line.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.picker = self.picker.cleanable(cleanable);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.picker = self.picker.disabled(disabled);
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.picker = self.picker.placeholder(text);
        self
    }
    pub fn accessibility_label(mut self, text: impl Into<SharedString>) -> Self {
        self.picker = self.picker.accessibility_label(text);
        self
    }
}
impl RenderOnce for Day {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let focused = self.state.focus_handle(cx).contains_focused(window, cx);
        let line = if focused {
            paint.focus_ring
        } else {
            paint.line()
        };
        row()
            .w_full()
            .h(px(if self.small { 28. } else { 36. }))
            .rounded(px(4.))
            .border_1()
            .border_color(line)
            .map(|field| match self.disabled {
                true => field.bg(paint.surface_container).opacity(0.6),
                false => field.bg(paint.surface),
            })
            .child(self.picker.small())
    }
}

/// A button that chooses a time of the day out of the half hours, or none where `none` names that.
pub fn time_button(
    id: &'static str,
    value: Option<Time>,
    none: Option<SharedString>,
    chosen: impl Fn(Option<Time>, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let label = value.map_or_else(
        || none.clone().unwrap_or_default(),
        |time| SharedString::from(time.strftime("%H:%M").to_string()),
    );
    div()
        .relative()
        .named(id)
        .child(button(id).label(label).dropdown_menu(move |menu, _, _| {
            let half_hours = (0..48).map(|half| Time::constant(half / 2, half % 2 * 30, 0, 0));
            let times = none
                .is_some()
                .then_some(None)
                .into_iter()
                .chain(half_hours.map(Some));
            times.fold(menu.scrollable(true).max_h(px(280.)), |menu, time| {
                let chosen = chosen.clone();
                let label = time.map_or_else(
                    || none.clone().unwrap_or_default(),
                    |time| time.strftime("%H:%M").to_string().into(),
                );
                menu.item(
                    menu_choice(format!("time {label}"), label, time == value)
                        .on_click(move |_, window, cx| chosen(time, window, cx)),
                )
            })
        }))
}

/// A button that shows which of a few things is chosen, and a menu to choose another.
pub fn choice_button<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    choices: Vec<(T, SharedString)>,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let (choices, names): (Vec<T>, Vec<_>) = choices.into_iter().unzip();
    let names = choices.iter().map(|choice| choice == value).zip(names);
    let names = names.map(Name::of).collect();
    let chosen =
        move |at: usize, window: &mut Window, cx: &mut App| chosen(choices[at].clone(), window, cx);
    choice_of(id.into(), Shape::Button, names, Rc::new(chosen))
}
/// The same as wide as its room, among the fields of a form.
pub fn choice_field<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    choices: Vec<(T, SharedString)>,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let names = choices
        .iter()
        .map(|(one, name)| Name::of((one == value, name.clone())));
    let names = names.collect();
    let chosen = move |at: usize, window: &mut Window, cx: &mut App| {
        chosen(choices[at].0.clone(), window, cx)
    };
    choice_of(id.into(), Shape::Field, names, Rc::new(chosen)).w_full()
}
/// The same in a line that has its name beside it: `label` is read aloud with what is chosen. A choice that is `off` is
/// in the menu and cannot be taken, and `closed` is a field that only shows.
pub fn choice_line<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    label: SharedString,
    value: &T,
    choices: Vec<(T, SharedString, bool)>,
    closed: bool,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let names = choices.iter().map(|(one, name, off)| Name {
        off: *off,
        ..Name::of((one == value, name.clone()))
    });
    let names = names.collect();
    let chosen = move |at: usize, window: &mut Window, cx: &mut App| {
        chosen(choices[at].0.clone(), window, cx)
    };
    let shape = Shape::Line { label, closed };
    choice_of(id.into(), shape, names, Rc::new(chosen)).w_full()
}
/// The same for a head, a card or a line.
pub fn small_choice_button<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    choices: Vec<(T, SharedString)>,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let names = choices
        .iter()
        .map(|(one, name)| Name::of((one == value, name.clone())));
    let names = names.collect();
    let chosen = move |at: usize, window: &mut Window, cx: &mut App| {
        chosen(choices[at].0.clone(), window, cx)
    };
    choice_of(id.into(), Shape::Small, names, Rc::new(chosen))
}
/// The same for many, which stand in groups under a heading each.
pub fn grouped_choice_button<T: Clone + PartialEq + 'static>(
    id: impl Into<SharedString>,
    value: &T,
    groups: Vec<(SharedString, Vec<(T, SharedString)>)>,
    chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let (mut names, mut values) = (vec![], vec![]);
    for (heading, choices) in groups {
        let mut heading = Some(heading);
        for (one, name) in choices {
            let mut name = Name::of((one == *value, name));
            name.heading = heading.take();
            names.push(name);
            values.push(one);
        }
    }
    let chosen =
        move |at: usize, window: &mut Window, cx: &mut App| chosen(values[at].clone(), window, cx);
    choice_of(id.into(), Shape::Small, names, Rc::new(chosen))
}
type Chooses = Rc<dyn Fn(usize, &mut Window, &mut App)>;
#[derive(PartialEq)]
enum Shape {
    Button,
    Small,
    Field,
    Line { label: SharedString, closed: bool },
}

struct Name {
    is_chosen: bool,
    label: SharedString,
    off: bool,
    /// What stands over it and those that follow.
    heading: Option<SharedString>,
}
impl Name {
    fn of((is_chosen, label): (bool, SharedString)) -> Self {
        Self {
            is_chosen,
            label,
            off: false,
            heading: None,
        }
    }
}

/// The same for the names alone: it is there once, and not for every kind of choice.
fn choice_of(id: SharedString, shape: Shape, names: Vec<Name>, chosen: Chooses) -> Div {
    let button = if shape == Shape::Small {
        small_button
    } else {
        button
    };
    let label = names.iter().find(|name| name.is_chosen);
    let label = label.map(|name| name.label.clone()).unwrap_or_default();
    let (said, closed) = match &shape {
        Shape::Line { label: of, closed } => (format!("{of}: {label}").into(), *closed),
        _ => (label.clone(), false),
    };
    div().relative().named(id.clone()).child(
        button(id)
            .disabled(closed)
            .map(|button| match shape {
                Shape::Field | Shape::Line { .. } => button
                    .w_full()
                    .font_weight(FontWeight::NORMAL)
                    .ps(px(12.))
                    .pe(px(10.))
                    .accessibility_label(said)
                    .child(
                        row()
                            .w_full()
                            .gap(px(8.))
                            .child(div().flex_1().min_w_0().child(cut(&label)))
                            .child(Falls),
                    ),
                _ => holds(button, label),
            })
            .dropdown_menu(move |menu, window, _| {
                // A menu begins with what is chosen. One that ends sooner than its window hides what stands before that,
                // as English from whoever opened the languages in Chinese.
                let menu = if names.len() < 25 {
                    long_menu(menu, window)
                } else {
                    menu.scrollable(true).max_h(px(320.))
                };
                let choices = names.iter().enumerate();
                choices.fold(menu, |menu, (at, name)| {
                    let (chosen, label) = (chosen.clone(), name.label.clone());
                    let menu = match &name.heading {
                        Some(heading) => menu.item(PopupMenuItem::label(heading.clone())),
                        None => menu,
                    };
                    menu.item(
                        menu_choice(format!("choose {label}"), label, name.is_chosen)
                            .disabled(name.off)
                            .on_click(move |_, window, cx| {
                                written::chose(window, cx);
                                chosen(at, window, cx)
                            }),
                    )
                })
            }),
    )
}
