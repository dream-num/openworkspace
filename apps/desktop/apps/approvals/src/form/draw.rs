//! The answer to each kind of field, as it is asked for.

use super::{Control, Form, files_of};
use crate::{
    departments::{self, Asks},
    lines::draw_grid,
    model::Field,
    starters,
};
use gpui::{AnyElement, App, Context, Div, SharedString, div, prelude::*, px};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
};
use ows_api::Value;
use ows_ui::{
    Named, Off, Paints, Sides, Words,
    checkbox::Checkbox,
    cut::cut,
    money::number,
    parts::{button, column, glyph, input, pointed, quiet, row, tiny_icon_button},
    pick::{Day, choice_field},
    radio::Radio,
};

/// A field that shows what cannot be written in it: a sum, or a choice of a form that is being sent.
fn still(words: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .w_full()
        .h(px(36.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container)
        .text_color(paint.on_surface_variant)
        .child(cut(words.into()))
}
/// One of the values of a scale: filled once it is chosen.
fn step(id: SharedString, chosen: bool) -> Button {
    let button = button(id).min_w(px(40.));
    if chosen { button.primary() } else { button }
}
/// One of the choices of a question, with the room to press it.
fn choice(mark: impl IntoElement) -> Div {
    row().min_h(px(40.)).child(mark)
}

impl Form {
    fn draw_answer(&self, field: &Field, cx: &mut Context<Self>) -> AnyElement {
        let off = self.disabled || field.read_only;
        let value = self.answers.get(&field.id).unwrap_or(&Value::Null).clone();
        let name = format!("field {}", field.label);
        match (field.r#type.as_str(), self.controls.get(&field.id)) {
            ("multiple_choice", _) => self.draw_choices(field, &value, off, cx),
            ("dropdown" | "single_select", _) => self.draw_list(field, &value, off, cx),
            ("checkboxes" | "multi_select", _) => self.draw_boxes(field, &value, off, cx),
            ("linear_scale", _) => self.draw_scale(field, &value, off, cx),
            ("rating", _) => self.draw_rating(field, &value, off, cx),
            ("multiple_choice_grid" | "checkbox_grid", _) => {
                let this = cx.entity();
                let id = field.id.clone();
                draw_grid(
                    field,
                    &value,
                    off,
                    move |value, cx| this.update(cx, |this, cx| this.set(&id, value, cx)),
                    cx,
                )
            }
            ("department", _) => self.draw_departments(field, &value, off, cx),
            ("file" | "file_upload", _) => self.draw_files(field, off, cx),
            ("checkbox", _) => {
                let id = field.id.clone();
                let tick = Checkbox::new(SharedString::from(name.clone()))
                    .checked(value.as_bool().unwrap_or_default())
                    .disabled(off)
                    .label(field.label.clone())
                    .on_click(
                        cx.listener(move |this, on: &bool, _, cx| this.set(&id, (*on).into(), cx)),
                    );
                choice(pointed(tick, name)).into_any_element()
            }
            (_, Some(Control::Line(state))) => {
                // What is added up out of rows is no answer of its own.
                if self.is_sum(field) {
                    let sum = self.computed.get(&field.id).and_then(Value::as_f64);
                    let sum = number(sum.unwrap_or_default(), 2);
                    // It looks as the fields around it, as on the page: it is what one came to write.
                    let paint = cx.paint();
                    let shown = still(sum, cx)
                        .border_color(paint.outline)
                        .bg(paint.surface)
                        .text_color(paint.on_surface);
                    let shown = shown.relative().named(name);
                    return shown.into_any_element();
                }
                let input = input(state, cx).off(off, cx);
                div().relative().child(input).named(name).into_any_element()
            }
            (_, Some(Control::Text(writing))) => writing.clone().into_any_element(),
            (_, Some(Control::Day(state))) => row()
                .relative()
                .w_full()
                .child(
                    Day::new(state)
                        .cleanable(!field.required)
                        .disabled(off)
                        .placeholder(cx.text("approvals.form.pickDate")),
                )
                .named(name)
                .into_any_element(),
            (_, Some(Control::Who(people))) => div()
                .relative()
                .child(people.clone())
                .named(name)
                .into_any_element(),
            (_, Some(Control::Lines(lines))) => lines.clone().into_any_element(),
            (kind, None) => quiet(
                cx.text_with("approvals.form.unknown", &[("type", kind.into())]),
                cx,
            )
            .into_any_element(),
        }
    }
}

impl Form {
    /// The field for words of one's own, beside the choice that opens it.
    fn draw_other(&self, field: &Field, off: bool, cx: &App) -> Option<Div> {
        let Some(Control::Line(state)) = self.controls.get(&field.id) else {
            return None;
        };
        Some(
            div()
                .relative()
                .flex_1()
                .min_w(px(140.))
                .child(input(state, cx).off(off, cx))
                .named(format!("other {}", field.label)),
        )
    }
    fn draw_choices(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said = value.as_str().unwrap_or_default();
        let choices = field.options.iter().map(|one| {
            let (id, label) = (field.id.clone(), one.label.clone());
            let name = format!("{}: {}", field.label, one.label);
            let radio = Radio::new(SharedString::from(name.clone()))
                .label(self.say(field, one, cx))
                .checked(said == one.label)
                .disabled(off)
                .on_click(cx.listener(move |this, _: &bool, _, cx| {
                    this.set(&id, label.clone().into(), cx)
                }));
            choice(pointed(radio, name)).into_any_element()
        });
        let choices: Vec<_> = choices.collect();
        let other = field.allow_other.then(|| {
            let chosen = field.clone();
            let radio = Radio::new(SharedString::from(format!("{} other", field.id)))
                .label(cx.text("approvals.form.otherOption"))
                .checked(self.other(field).is_some())
                .disabled(off)
                .on_click(
                    cx.listener(move |this, _: &bool, _, cx| this.choose_other(&chosen, true, cx)),
                );
            row()
                .min_h(px(40.))
                .gap(px(8.))
                .child(radio)
                .children(self.draw_other(field, off, cx))
        });
        column()
            .gap(px(6.))
            .children(choices)
            .children(other)
            .into_any_element()
    }
    fn draw_boxes(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said: Vec<String> = value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| Some(one.as_str()?.to_owned()))
            .collect();
        let boxes = field.options.iter().map(|one| {
            let (id, label, said) = (field.id.clone(), one.label.clone(), said.clone());
            let name = format!("{}: {}", field.label, one.label);
            let tick = Checkbox::new(SharedString::from(name.clone()))
                .label(self.say(field, one, cx))
                .checked(said.contains(&one.label))
                .disabled(off)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let mut next: Vec<_> =
                        said.iter().filter(|one| **one != label).cloned().collect();
                    if *on {
                        next.push(label.clone());
                    }
                    this.set(&id, next.into(), cx);
                }));
            choice(pointed(tick, name)).into_any_element()
        });
        let boxes: Vec<_> = boxes.collect();
        let other = field.allow_other.then(|| {
            let chosen = field.clone();
            let tick = Checkbox::new(SharedString::from(format!("{} other", field.id)))
                .label(cx.text("approvals.form.otherOption"))
                .checked(self.other(field).is_some())
                .disabled(off)
                .on_click(
                    cx.listener(move |this, on: &bool, _, cx| this.choose_other(&chosen, *on, cx)),
                );
            row()
                .min_h(px(40.))
                .flex_1()
                .min_w(px(220.))
                .gap(px(8.))
                .child(tick)
                .children(self.draw_other(field, off, cx))
        });
        row()
            .flex_wrap()
            .gap(px(10.))
            .children(boxes)
            .children(other)
            .into_any_element()
    }
    fn draw_list(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said = value.as_str().unwrap_or_default().to_owned();
        let own = self.other(field).is_some();
        if off {
            return still(starters::choice(&self.slug, &field.id, &said, cx), cx)
                .into_any_element();
        }
        // What is chosen: none, one of the choices, or words of one's own.
        let mut choices: Vec<(Option<String>, SharedString)> = vec![];
        if !field.required || field.r#type == "dropdown" {
            choices.push((Some(String::new()), cx.text("approvals.form.selectOption")));
        }
        choices.extend(
            field
                .options
                .iter()
                .map(|choice| (Some(choice.label.clone()), self.say(field, choice, cx))),
        );
        if field.allow_other {
            choices.push((None, cx.text("approvals.form.otherOption")));
        }
        let chosen = (!own).then_some(said);
        let (this, of) = (cx.entity(), field.clone());
        let list = choice_field(
            format!("field {}", field.label),
            &chosen,
            choices,
            move |chosen, _, cx| {
                this.update(cx, |this, cx| {
                    this.left.insert(of.id.clone());
                    match chosen {
                        Some(label) => this.set(&of.id, label.into(), cx),
                        None => this.choose_other(&of, true, cx),
                    }
                });
            },
        );
        column()
            .gap(px(8.))
            .child(list)
            .children(own.then(|| self.draw_other(field, off, cx)).flatten())
            .into_any_element()
    }
    fn draw_departments(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said = value.as_str().filter(|id| !id.is_empty());
        let chosen: Vec<_> = said.map(str::to_owned).into_iter().collect();
        let none = field.placeholder.clone().filter(|hint| !hint.is_empty());
        let asks = Asks {
            name: format!("field {}", field.label).into(),
            label: field.label.clone().into(),
            empty: Some(none.map_or_else(
                || cx.text("approvals.form.selectDepartment"),
                SharedString::from,
            )),
            off,
            ..Default::default()
        };
        let (this, id) = (cx.entity(), field.id.clone());
        let took = move |ids: Vec<String>, _: &mut gpui::Window, cx: &mut App| {
            let chosen = ids.into_iter().next().unwrap_or_default();
            this.update(cx, |this, cx| {
                this.left.insert(id.clone());
                this.set(&id, chosen.into(), cx);
            });
        };
        departments::draw(asks, &self.about.read(cx).departments, &chosen, took, cx)
            .into_any_element()
    }
    fn draw_scale(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let least = field
            .scale_min
            .or(field.validation.min.map(|least| least as i64))
            .unwrap_or(1);
        let most = field
            .scale_max
            .or(field.validation.max.map(|most| most as i64))
            .unwrap_or(5);
        let said = value.as_f64();
        let steps = (least..=most.max(least)).map(|value| {
            let id = field.id.clone();
            let name = format!("{}: {value}", field.label);
            step(name.clone().into(), said == Some(value as f64))
                .label(value.to_string())
                .disabled(off)
                .on_click(cx.listener(move |this, _, _, cx| this.set(&id, value.into(), cx)))
                .named(name)
        });
        let steps: Vec<_> = steps.collect();
        row()
            .flex_wrap()
            .gap(px(6.))
            .children(field.scale_min_label.clone().map(|label| quiet(label, cx)))
            .children(steps)
            .children(field.scale_max_label.clone().map(|label| quiet(label, cx)))
            .into_any_element()
    }
    fn draw_rating(
        &self,
        field: &Field,
        value: &Value,
        off: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let most = field
            .rating_max
            .or(field.validation.max.map(|most| most as i64))
            .unwrap_or(5);
        let said = value.as_f64().unwrap_or_default();
        let stars = (1..=most.max(1)).map(|value| {
            let (id, on) = (field.id.clone(), said >= value as f64);
            let name = format!("{}: {value}", field.label);
            let label = cx.text_with(
                "approvals.form.rateValue",
                &[("value", value.to_string().as_str().into())],
            );
            step(name.clone().into(), on)
                .icon(glyph(if on { "star-fill" } else { "star" }).size(px(16.)))
                .accessibility_label(label)
                .disabled(off)
                .on_click(cx.listener(move |this, _, _, cx| this.set(&id, value.into(), cx)))
                .named(name)
        });
        let stars: Vec<_> = stars.collect();
        row()
            .flex_wrap()
            .gap(px(6.))
            .children(stars)
            .into_any_element()
    }
    fn draw_files(&self, field: &Field, off: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let files = files_of(self.answers.get(&field.id));
        let most = field.validation.max_files.unwrap_or(5);
        let full = files.len() >= most;
        let lines = files.iter().enumerate().map(|(at, file)| {
            let name = file["fileName"].as_str().unwrap_or_default().to_owned();
            let (id, files) = (field.id.clone(), files.clone());
            let label = cx.text_with(
                "approvals.materials.remove",
                &[("name", name.as_str().into())],
            );
            row()
                .gap(px(8.))
                .min_h(px(40.))
                .ps(px(12.))
                .pe(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(name)),
                )
                .child(
                    tiny_icon_button(("take-file", at), "close", label)
                        .disabled(off)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut files = files.clone();
                            files.remove(at);
                            this.set(&id, files.into(), cx);
                        })),
                )
        });
        let lines: Vec<_> = lines.collect();
        let of = field.clone();
        let add = button(SharedString::from(format!("attach {}", field.id)))
            .w_full()
            .icon(glyph("attach_file"))
            .label(cx.text("approvals.materials.attach"))
            .disabled(off || full)
            .on_click(cx.listener(move |this, _, window, cx| this.attach(&of, window, cx)))
            .named(format!("field {}", field.label));
        column()
            .gap(px(6.))
            .children(lines)
            .child(add)
            .into_any_element()
    }

    pub(super) fn draw_field(&self, field: &Field, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let shown = self.strict || self.left.contains(&field.id);
        let errors = self
            .errors
            .iter()
            .filter(|error| shown && error.field_id == field.id);
        let errors: Vec<_> = errors
            .map(|error| {
                div()
                    .id(SharedString::from(format!("wrong {}", field.id)))
                    .role(gpui::Role::Alert)
                    .py(px(4.))
                    .text_color(paint.error)
                    .says(error.message.clone())
            })
            .collect();
        // A box says what it is beside itself, and rows have their button in the same line.
        let label = (!matches!(field.r#type.as_str(), "checkbox" | "line_items"))
            .then(|| quiet(self.label(field), cx));
        column()
            .min_w_0()
            .gap(px(4.))
            .children(label)
            .child(self.draw_answer(field, cx))
            .children(field.description.clone().map(|text| quiet(text, cx)))
            .children(errors)
    }
}
