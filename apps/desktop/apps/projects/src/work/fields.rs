//! The fields of a project: which of them a view shows, how wide and in what order, and what each of them is.

mod form;
mod settings;
pub use settings::settings;

use std::collections::HashMap;

use gpui::{
    App, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_ui::{
    Named, Paints,
    checkbox::Checkbox,
    cut::cut,
    fields::problem,
    parts::{Ask, Worded, button, column, glyph, held, icon_button, row, small_input, symbol},
};

use super::{
    Work, label,
    model::{self, Column, Field},
    tone::icon_of,
};
use form::FieldForm;

/// How many characters the name of a field or an option has at most.
pub const LONG: usize = 100;

/// Opens the stages, a field by its id, a new field where the id is empty, or the list of all fields.
pub fn open(
    work: &Entity<Work>,
    stages: bool,
    initial: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    work.update(cx, |work, cx| work.fail(None, cx));
    let state = work.read(cx);
    if stages {
        let field = Field {
            id: "stage".into(),
            name: label("stage", cx).into(),
            kind: "single".into(),
            options: state.table.stages.clone(),
            ..Field::default()
        };
        return form::open(work, field, window, cx);
    }
    let field = match initial.as_deref() {
        None => None,
        Some("") => Some(FieldForm::fresh(cx)),
        Some(id) => state.model.field(id).cloned(),
    };
    match field {
        Some(field) => form::open(work, field, window, cx),
        None => list(work, window, cx),
    }
}
fn list(work: &Entity<Work>, window: &mut Window, cx: &mut App) {
    let shown = cx.new(|cx| {
        let heard = cx.observe_in(work, window, |this: &mut Fields, _, window, cx| {
            this.measure(window, cx);
            cx.notify();
        });
        let mut fields = Fields {
            work: work.clone(),
            widths: HashMap::new(),
            _heard: heard,
        };
        fields.measure(window, cx);
        fields
    });
    let work = work.clone();
    Ask::new(label("fields", cx), label("apply", cx))
        .width(560.)
        .closes()
        .aside(move |_, cx| add(&work, cx))
        .open(
            move |_, _| shown.clone().into_any_element(),
            |_, _| true,
            window,
            cx,
        );
}

/// Makes a new field, in place of the list.
fn add(work: &Entity<Work>, cx: &App) -> gpui::AnyElement {
    if !work.read(cx).can_edit() {
        return div().into_any_element();
    }
    let work = work.clone();
    button("new-field")
        .ghost()
        .text_color(cx.paint().primary)
        .icon(glyph("add"))
        .worded(label("addField", cx))
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            let work = work.clone();
            window.defer(cx, move |window, cx| {
                open(&work, false, Some(String::new()), window, cx);
            });
        })
        .named("new-field")
        .into_any_element()
}

struct Fields {
    work: Entity<Work>,
    widths: HashMap<String, (Entity<InputState>, Subscription)>,
    _heard: Subscription,
}
impl Fields {
    fn columns(&self, cx: &App) -> Vec<Column> {
        let work = self.work.read(cx);
        model::columns_of(&work.view, &work.model.fields)
    }
    fn update(&self, columns: Vec<Column>, cx: &mut App) {
        self.work.update(cx, |work, cx| {
            work.update(|view| view.columns = columns, cx);
        });
    }
    /// Makes the field of each column's width, and keeps what it says true.
    fn measure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.work.read(cx).model.clone();
        for column in self.columns(cx) {
            let width = model::width_of(&column, model.field(&column.field));
            let width = width.round().to_string();
            if let Some((state, _)) = self.widths.get(&column.field) {
                let is_same = state.read(cx).value() == width;
                let has_focus =
                    gpui::Focusable::focus_handle(state.read(cx), cx).is_focused(window);
                if !is_same && !has_focus {
                    state.update(cx, |state, cx| state.set_value(width, window, cx));
                }
                continue;
            }
            let state = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(width)
                    .validate(|text, _| {
                        text.len() <= 3 && text.chars().all(|one| one.is_ascii_digit())
                    })
            });
            let id = column.field.clone();
            let heard = cx.subscribe(&state, move |this, state, event, cx| {
                if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    return;
                }
                let Ok(width) = state.read(cx).value().parse::<i64>() else {
                    return;
                };
                let mut columns = this.columns(cx);
                let one = columns.iter_mut().find(|one| one.field == id);
                if let Some(one) = one {
                    one.width = Some(width.clamp(96, 480));
                    this.update(columns, cx);
                }
            });
            self.widths.insert(column.field, (state, heard));
        }
    }
    fn draw_line(
        &self,
        id: &str,
        at: Option<usize>,
        visible: &[Column],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let name = work.model.name(id);
        let is_list = work.view.layout == "list";
        let column = at.map(|at| &visible[at]);
        let is_pinned = |at: usize| visible.get(at).is_some_and(|one| one.pinned == Some(true));
        let is_edge = at.is_some_and(|at| is_pinned(at) && !is_pinned(at + 1));
        let called = |what: SharedString| format!("{what} \u{b7} {name}");
        let tick = {
            let (field, columns) = (id.to_owned(), visible.to_vec());
            Checkbox::new(SharedString::from(format!("show {id}")))
                .checked(column.is_some())
                .accessibility_label(name.clone())
                .disabled(column.is_some() && visible.len() == 1)
                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                    let mut columns = columns.clone();
                    match *on {
                        true => columns.push(model::column(&field)),
                        false => columns.retain(|one| one.field != field),
                    }
                    this.update(columns, cx);
                }))
                .named(format!("show {id}"))
        };
        let kind = work.model.kind(id).to_owned();
        let named = row()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(tick)
            .child(
                symbol(icon_of(&kind))
                    .size(px(16.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .child(div().min_w_0().truncate().child(cut(name.clone())));
        let to = |columns: Vec<Column>| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
                this.update(columns.clone(), cx);
            })
        };
        let place = at.filter(|_| is_list).map(|at| {
            let words = label(if is_edge { "unpinColumn" } else { "pin" }, cx);
            let count = if is_edge { 0 } else { at + 1 };
            let width = self
                .widths
                .get(id)
                .map(|(state, _)| small_input(state, cx).aria_label(called(label("width", cx))));
            let freeze = icon_button(
                SharedString::from(format!("pin {id}")),
                "view_column_2",
                called(words),
            )
            .on_click(to(model::freeze(visible, count)));
            row()
                .flex_none()
                .gap(px(4.))
                .child(div().w(px(74.)).children(width))
                .child(held(freeze, is_pinned(at), cx).named(format!("pin {id}")))
        });
        let moves = at.map(|at| {
            let step = |id: String, icon: &'static str, words: &str, next: Option<usize>| {
                let button = icon_button(SharedString::from(id.clone()), icon, label(words, cx));
                match next {
                    Some(next) => button.on_click(to(model::move_column(visible, at, next))),
                    None => button.disabled(true),
                }
                .named(id)
            };
            let next = Some(at + 1).filter(|next| *next < visible.len());
            row()
                .flex_none()
                .gap(px(4.))
                .child(step(
                    format!("up {id}"),
                    "arrow_upward",
                    "up",
                    at.checked_sub(1),
                ))
                .child(step(format!("down {id}"), "arrow_downward", "down", next))
        });
        let settings = (is_list && at.is_some()).then(|| {
            let (state, field) = (self.work.clone(), id.to_owned());
            icon_button(
                SharedString::from(format!("settings {id}")),
                "tune",
                called(label("columnSettings", cx)),
            )
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                let (state, field) = (state.clone(), field.clone());
                window.defer(cx, move |window, cx| settings(&state, &field, window, cx));
            })
            .named(format!("settings {id}"))
        });
        let own = work.model.field(id).filter(|_| work.can_edit()).cloned();
        let own = own.map(|field| {
            let opens = |field: Field| {
                let work = self.work.clone();
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    window.close_dialog(cx);
                    let (work, field) = (work.clone(), field.clone());
                    window.defer(cx, move |window, cx| form::open(&work, field, window, cx));
                }
            };
            let copy = Field {
                id: crate::bits::new_id(),
                name: format!("{} {}", field.name, label("copy", cx)),
                ..field.clone()
            };
            row()
                .flex_none()
                .gap(px(4.))
                .child(
                    icon_button(
                        SharedString::from(format!("edit {id}")),
                        "edit",
                        called(label("edit", cx)),
                    )
                    .on_click(opens(field))
                    .named(format!("edit-field {name}")),
                )
                .child(
                    icon_button(
                        SharedString::from(format!("copy {id}")),
                        "content_copy",
                        called(label("copy", cx)),
                    )
                    .on_click(opens(copy))
                    .named(format!("copy-field {name}")),
                )
        });
        // Without its own buttons a line ends where the others do.
        let rest = own.is_none().then(|| div().flex_none().w(px(60.)));
        row()
            .min_h(px(42.))
            .px(px(6.))
            .gap(px(4.))
            .border_b_1()
            .border_color(match is_edge {
                true => paint.outline,
                false => paint.outline_variant,
            })
            .hover(|line| line.bg(paint.state_hover))
            .child(named)
            .children(place)
            .children(moves)
            .children(settings)
            .children(own)
            .children(rest)
            .into_any_element()
    }
}
impl Render for Fields {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let work = self.work.read(cx);
        let visible = self.columns(cx);
        let there = |id: &str| visible.iter().any(|one| one.field == id);
        let names = work.model.names.iter().map(|(id, _)| id.clone());
        let others = names.filter(|id| id != "title" && !there(id));
        let all = visible
            .iter()
            .enumerate()
            .map(|(at, one)| (one.field.clone(), Some(at)));
        let all = all.chain(others.map(|id| (id, None)));
        let lines = all.map(|(id, at)| self.draw_line(&id, at, &visible, cx));
        let lines = lines.collect::<Vec<_>>();
        let failed = work.problem(cx).map(|words| problem(words, cx));
        let most = ows_ui::frame::inner(window).size.height * 0.58;
        column()
            .gap(px(10.))
            .text_size(px(13.))
            .child(column().max_h(most).overflow_y_scrollbar().children(lines))
            .children(failed)
            .named("fields-list")
    }
}
/// The two arrows that move an option among the others.
fn steps(
    at: usize,
    count: usize,
    cx: &App,
    moves: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
) -> [gpui::AnyElement; 2] {
    let step = |name: &str, icon: &'static str, next: Option<usize>| {
        let id = format!("{name} {at}");
        let moves = moves.clone();
        let button: Button = icon_button(SharedString::from(id.clone()), icon, label(name, cx));
        button
            .disabled(next.is_none())
            .on_click(move |_, window, cx| {
                if let Some(next) = next {
                    moves(next, window, cx);
                }
            })
            .named(id)
            .into_any_element()
    };
    let next = Some(at + 1).filter(|next| *next < count);
    [
        step("up", "arrow_upward", at.checked_sub(1)),
        step("down", "arrow_downward", next),
    ]
}
