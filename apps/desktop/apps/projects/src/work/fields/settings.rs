//! Column names and widths are local to a view. Clearing a name restores
//! the underlying field, including its localized name for built-in columns.

use super::*;
use gpui::Focusable;
use ows_api::projects::project_get::ColumnName;
use ows_ui::parts::{field, input, validated_input};

#[derive(Clone)]
struct Settings {
    work: Entity<Work>,
    id: String,
    original: SharedString,
    name: Entity<InputState>,
    width: Entity<InputState>,
    initial: i64,
}

impl Settings {
    fn width(&self, cx: &App) -> Option<i64> {
        self.width
            .read(cx)
            .value()
            .parse::<i64>()
            .ok()
            .filter(|v| (96..=480).contains(v))
    }
    fn name(&self, cx: &App) -> String {
        let value = self.name.read(cx).value();
        match value.trim() {
            "" => self.original.to_string(),
            name => name.to_owned(),
        }
    }
    fn duplicate(&self, cx: &App) -> bool {
        let model = &self.work.read(cx).model;
        let name = self.name(cx);
        name != self.original.as_str()
            && model.names.iter().any(|(id, _)| {
                id != &self.id && model.name(id).to_lowercase() == name.to_lowercase()
            })
    }
    fn apply(&self, cx: &mut App) -> bool {
        let Some(width) = self.width(cx) else {
            return false;
        };
        if self.duplicate(cx) {
            return false;
        }
        let name = self.name(cx);
        self.work.update(cx, |work, cx| {
            let mut columns = model::columns_of(&work.view, &work.model.fields);
            let Some(column) = columns.iter_mut().find(|column| column.field == self.id) else {
                return;
            };
            column.width = Some(width);
            let renamed = work.model.name(&self.id).as_str() != name;
            work.update(
                |view| {
                    if self.initial != width {
                        view.columns = columns;
                    }
                    if renamed {
                        let mut names = view.column_names.take().unwrap_or_default();
                        names.retain(|one| one.field != self.id);
                        if name != self.original.as_str() {
                            names.push(ColumnName {
                                field: self.id.clone(),
                                name,
                            });
                        }
                        view.column_names = (!names.is_empty()).then_some(names);
                    }
                },
                cx,
            );
        });
        true
    }
    fn draw(&self, cx: &App) -> gpui::AnyElement {
        let title = label("columnName", cx);
        let width = label("width", cx);
        column()
            .gap(px(12.))
            .child(cut(self.original.clone()))
            .child(field(
                title.clone(),
                div()
                    .relative()
                    .child(validated_input(
                        &self.name,
                        input(&self.name, cx).aria_label(title),
                        self.duplicate(cx).then(|| label("duplicate", cx)),
                        cx,
                    ))
                    .named("heading-name"),
                cx,
            ))
            .child(field(
                width.clone(),
                div()
                    .relative()
                    .child(validated_input(
                        &self.width,
                        input(&self.width, cx).aria_label(width),
                        self.width(cx).is_none().then(|| label("invalidValue", cx)),
                        cx,
                    ))
                    .named("heading-width"),
                cx,
            ))
            .named("column-settings")
            .into_any_element()
    }
}

pub fn settings(work: &Entity<Work>, id: &str, window: &mut Window, cx: &mut App) {
    let state = work.read(cx);
    let model = &state.model;
    let Some((_, original)) = model.names.iter().find(|(field, _)| field == id) else {
        return;
    };
    let columns = model::columns_of(&state.view, &model.fields);
    let Some(column) = columns.iter().find(|one| one.field == id) else {
        return;
    };
    let initial = model::width_of(column, model.field(id)).round() as i64;
    let (original, current) = (original.clone(), model.name(id));
    let name = cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(current)
            .placeholder(original.clone())
            .validate(|s, _| s.chars().count() <= LONG)
    });
    let width = cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(initial.to_string())
            .validate(|s, _| s.len() <= 3 && s.chars().all(|c| c.is_ascii_digit()))
    });
    let focus = name.focus_handle(cx);
    let form = Settings {
        work: work.clone(),
        id: id.into(),
        original,
        name,
        width,
        initial,
    };
    let (draw, ready) = (form.clone(), form.clone());
    Ask::new(label("columnSettings", cx), label("apply", cx))
        .width(396.)
        .ready(move |cx| ready.width(cx).is_some() && !ready.duplicate(cx))
        .open(
            move |_, cx| draw.draw(cx),
            move |_, cx| form.apply(cx),
            window,
            cx,
        );
    window.focus(&focus, cx);
}
