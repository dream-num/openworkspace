//! Answers that are tables: rows of items that add up, and grids of choices.

use crate::{
    answers::{first_columns, rows},
    form::Changed,
    model::{Column, Field},
    way::takes_total,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
};
use ows_api::Value;
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    money::{money, number},
    parts::{Worded, column, field, glyph, icon_button, input, quiet, row, small_button},
    pick::Day,
    radio::Radio,
};
use serde_json::{Map, json};

/// How wide a cell of a row is at least.
const CELL: f32 = 144.;

enum Cell {
    Line(Entity<InputState>),
    Day(Entity<DatePickerState>),
}

/// The rows of a field, and a field for each of their cells.
pub struct Lines {
    field: Field,
    columns: Vec<Column>,
    rows: Vec<Vec<(Cell, Subscription)>>,
    /// Whether the answer carries its total.
    whole: bool,
    total: Option<f64>,
    currency: Option<String>,
}
impl EventEmitter<Changed> for Lines {}

fn is_number(column: &Column) -> bool {
    matches!(column.r#type.as_str(), "number" | "currency")
}

impl Lines {
    pub fn new(field: Field, value: Value, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let columns = match field.columns() {
            [] => first_columns(cx),
            columns => columns.to_vec(),
        };
        let whole = value.is_object() || takes_total(&field);
        let mut this = Self {
            field,
            columns,
            rows: vec![],
            whole,
            total: None,
            currency: None,
        };
        for row in rows(&value) {
            this.add(row, window, cx);
        }
        this
    }

    fn add(&mut self, values: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let cells = self.columns.clone().into_iter().map(|column| {
            let value = &values[&column.id];
            if column.r#type == "date" {
                let day = ows_ui::pick::date_field(None, window, cx);
                if let Some(date) = value.as_str().and_then(|date| date.parse().ok()) {
                    day.update(cx, |day, cx| {
                        day.set_date(Picked::Single(Some(date)), window, cx)
                    });
                }
                let heard = cx.subscribe(&day, |_, _, _: &DatePickerEvent, cx| cx.emit(Changed));
                return (Cell::Day(day), heard);
            }
            let text = match value {
                Value::String(text) => text.clone(),
                // An empty row begins with noughts nobody wants to delete first.
                Value::Number(given) if given.as_f64() != Some(0.) => {
                    number(given.as_f64().unwrap_or_default(), 6).replace(',', "")
                }
                _ => String::new(),
            };
            let hint = if is_number(&column) { "0" } else { "" };
            let line = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(text)
            });
            let heard = cx.subscribe(&line, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.emit(Changed);
                }
            });
            (Cell::Line(line), heard)
        });
        let cells = cells.collect();
        self.rows.push(cells);
        cx.notify();
    }

    pub fn answer(&self, cx: &App) -> Value {
        let read = |(cell, column): (&(Cell, Subscription), &Column)| {
            let value = match &cell.0 {
                Cell::Day(day) => day
                    .read(cx)
                    .date()
                    .start()
                    .map(|day| day.to_string())
                    .unwrap_or_default()
                    .into(),
                Cell::Line(line) => {
                    let text = line.read(cx).value().trim().to_owned();
                    match (is_number(column), text.replace(',', "").parse::<f64>()) {
                        (true, Ok(value)) => json!(value),
                        (true, Err(_)) if text.is_empty() => 0.into(),
                        _ => text.into(),
                    }
                }
            };
            (column.id.clone(), value)
        };
        let rows = self
            .rows
            .iter()
            .map(|cells| Value::Object(cells.iter().zip(&self.columns).map(read).collect()));
        let rows: Vec<_> = rows.collect();
        if !self.whole {
            return rows.into();
        }
        let mut answer = json!({ "rows": rows, "total": 0 });
        if let Some(currency) = &self.field.line_item_currency {
            answer["currency"] = currency.clone().into();
        }
        answer
    }

    /// Shows what the server added up.
    pub fn add_up(&mut self, total: Option<f64>, currency: Option<String>, cx: &mut Context<Self>) {
        (self.total, self.currency) = (total, currency);
        cx.notify();
    }
}

impl Render for Lines {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let rows = self.rows.iter().enumerate().map(|(at, cells)| {
            let cells = cells.iter().zip(&self.columns).map(|((cell, _), column)| {
                let name = format!("cell {} {}", column.label, at + 1);
                let shown = match cell {
                    Cell::Line(line) => input(line, cx).into_any_element(),
                    Cell::Day(day) => Day::new(day).into_any_element(),
                };
                let shown = div().relative().child(shown).named(name);
                field(column.label.clone(), shown, cx)
                    .flex_1()
                    .min_w(px(CELL))
            });
            let remove = icon_button(
                ("remove-row", at),
                "delete",
                cx.text("approvals.form.removeLineItem"),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.rows.remove(at);
                cx.emit(Changed);
                cx.notify();
            }))
            .named(format!("remove-row {}", at + 1));
            row()
                .flex_wrap()
                .items_end()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .children(cells)
                // It takes the place of a cell, and a line of its own where the cells fill theirs.
                .child(
                    row()
                        .flex_1()
                        .min_w(px(CELL))
                        .min_h(px(36.))
                        .justify_to_end()
                        .child(remove),
                )
        });
        let rows: Vec<_> = rows.collect();
        let none = rows
            .is_empty()
            .then(|| quiet(cx.text("approvals.form.noLineItems"), cx).py(px(8.)));
        let total = self.total.map(|total| {
            let sum = money(total, self.currency.as_deref());
            let words = cx.text_with(
                "approvals.preview.total",
                &[("amount", sum.as_ref().into())],
            );
            quiet(words, cx)
        });
        let add = small_button("add-row")
            .icon(glyph("add"))
            .worded(cx.text("approvals.form.addLineItem"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.add(&Value::Null, window, cx);
                cx.emit(Changed);
            }))
            .named(format!("add-row {}", self.field.label));
        let star = if self.field.required { " *" } else { "" };
        let label = quiet(format!("{}{star}", self.field.label), cx);
        column()
            .gap(px(5.))
            .child(
                row()
                    .justify_between()
                    .gap(px(10.))
                    .child(label.min_w_0())
                    .child(add),
            )
            .children(rows)
            .children(none)
            .children(total)
    }
}

/// A grid of choices: one in each line, or any number of them.
pub fn draw_grid(
    field: &Field,
    value: &Value,
    off: bool,
    change: impl Fn(Value, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let several = field.r#type == "checkbox_grid";
    let known = value.as_object().cloned().unwrap_or_default();
    let head = field.grid_columns.iter().map(|one| {
        div()
            .flex_1()
            .min_w(px(56.))
            .flex()
            .justify_center()
            .says(one.label.clone())
    });
    // The words over the columns and before the lines name them.
    let named = |line: Div| {
        line.text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(paint.on_surface_variant)
    };
    let line = || {
        row()
            .gap(px(6.))
            .px(px(10.))
            .py(px(8.))
            .border_b_1()
            .border_color(paint.outline_variant)
    };
    let head = named(line())
        .child(div().flex_1().min_w(px(76.)))
        .children(head);
    let lines = field.grid_rows.iter().map(|of| {
        let cells = field.grid_columns.iter().map(|choice| {
            let said = known.get(&of.label);
            let there: Vec<Value> = said.and_then(Value::as_array).cloned().unwrap_or_default();
            let on = if several {
                there.iter().any(|one| *one == choice.label)
            } else {
                said == Some(&Value::from(choice.label.clone()))
            };
            let name = format!("{}: {} {}", field.label, of.label, choice.label);
            let label = format!("{} \u{b7} {}", of.label, choice.label);
            let (known, change) = (known.clone(), change.clone());
            let (key, word) = (of.label.clone(), choice.label.clone());
            let act = move |on: &bool, _: &mut Window, cx: &mut App| {
                let mut next: Map<String, Value> = known.clone();
                let value = if several {
                    let mut there: Vec<_> =
                        there.iter().filter(|one| **one != word).cloned().collect();
                    if *on {
                        there.push(word.clone().into());
                    }
                    there.into()
                } else {
                    word.clone().into()
                };
                next.insert(key.clone(), value);
                change(next.into(), cx);
            };
            let id = SharedString::from(name.clone());
            let mark = if several {
                Checkbox::new(id)
                    .accessibility_label(label)
                    .checked(on)
                    .disabled(off)
                    .on_click(act)
                    .into_any_element()
            } else {
                Radio::new(id)
                    .accessibility_label(label)
                    .checked(on)
                    .disabled(off)
                    .on_click(act)
                    .into_any_element()
            };
            div()
                .relative()
                .flex_1()
                .min_w(px(56.))
                .flex()
                .justify_center()
                .child(mark)
                .named(name)
        });
        line()
            .child(named(div().flex_1().min_w(px(76.))).says(of.label.clone()))
            .children(cells)
    });
    column().children([head]).children(lines).into_any_element()
}
