//! The control a value is given in, whatever kind the field is: in a cell, in a filter, for many tasks at once and as
//! what a field begins with.

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState, TextareaState},
};
use jiff::civil::Date;
use ows_ui::{
    Named, Paints, Words,
    checkbox::Checkbox,
    cut::cut,
    parts::{area, column, input, quiet, row},
    pick::{Day, choice_line, date_field},
};

use super::{
    model::{self, Choice, Field},
    tone::dot,
};

/// Another value stands in it, or Enter was pressed.
#[derive(Clone, Copy, PartialEq)]
pub enum Said {
    Changed,
    Entered,
}

enum Holds {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
    Day(Entity<DatePickerState>),
    Days(Entity<DatePickerState>, Entity<DatePickerState>),
    /// Yes or no, one of some, or several of them.
    Tick,
    One,
    Many,
}

pub struct Value {
    /// What tours and readers find it by, and what it is called.
    name: SharedString,
    label: SharedString,
    field: Option<Field>,
    options: Vec<Choice>,
    values: Vec<String>,
    wanted: String,
    holds: Holds,
    focus: FocusHandle,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Said> for Value {}
impl Focusable for Value {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.holds {
            Holds::Line(line) => line.focus_handle(cx),
            Holds::Lines(lines) => lines.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

fn day(state: &Entity<DatePickerState>, cx: &App) -> String {
    match state.read(cx).date() {
        Picked::Single(Some(date)) => Date::to_string(&date),
        _ => String::new(),
    }
}

impl Value {
    /// `options` are what may be chosen, where the kind offers any.
    pub fn new(
        name: impl Into<SharedString>,
        label: SharedString,
        field: Option<Field>,
        options: Option<Vec<Choice>>,
        values: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let kind = field.as_ref().map(|field| field.kind.as_str());
        let first = values.first().cloned().unwrap_or_default();
        let mut heard = vec![];
        let changed = |this: &mut Self, cx: &mut Context<Self>| {
            this.values = this.read(cx);
            cx.emit(Said::Changed);
            cx.notify();
        };
        let mut hear_day = |state: &Entity<DatePickerState>, cx: &mut Context<Self>| {
            heard.push(
                cx.subscribe(state, move |this, _, _: &DatePickerEvent, cx| {
                    changed(this, cx);
                }),
            );
        };
        let holds = match (kind, &options) {
            (Some("checkbox"), _) => Holds::Tick,
            (Some(kind), Some(_)) if model::is_many(kind) => Holds::Many,
            (_, Some(_)) => Holds::One,
            (Some("range"), _) => {
                let last = values.get(1).and_then(|day| day.parse().ok());
                let first = date_field(first.parse().ok(), window, cx);
                let last = date_field(last, window, cx);
                hear_day(&first, cx);
                hear_day(&last, cx);
                Holds::Days(first, last)
            }
            (Some("date"), _) => {
                let one = date_field(first.parse().ok(), window, cx);
                hear_day(&one, cx);
                Holds::Day(one)
            }
            (Some("longText"), _) => {
                let lines =
                    cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(first));
                heard.push(cx.observe(&lines, move |this, _, cx| {
                    if this.read(cx) != this.values {
                        changed(this, cx);
                    }
                }));
                Holds::Lines(lines)
            }
            _ => {
                let hint = match kind {
                    Some("percent") => "0\u{2013}100",
                    Some("url") => "https://",
                    _ => "",
                };
                let line = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(hint)
                        .default_value(first)
                });
                heard.push(cx.subscribe(&line, move |this, _, event, cx| match event {
                    InputEvent::Change => changed(this, cx),
                    InputEvent::PressEnter { .. } => cx.emit(Said::Entered),
                    _ => {}
                }));
                Holds::Line(line)
            }
        };
        Self {
            name: name.into(),
            label,
            field,
            options: options.unwrap_or_default(),
            values,
            wanted: String::new(),
            holds,
            focus: cx.focus_handle(),
            _heard: heard,
        }
    }
    /// What it holds, as it is kept of a cell.
    pub fn read(&self, cx: &App) -> Vec<String> {
        let one = |value: String| Some(value).filter(|value| !value.is_empty());
        match &self.holds {
            Holds::Line(line) => one(line.read(cx).value().to_string()).into_iter().collect(),
            Holds::Lines(lines) => one(lines.read(cx).value().to_string())
                .into_iter()
                .collect(),
            Holds::Day(state) => one(day(state, cx)).into_iter().collect(),
            Holds::Days(first, last) => {
                let days = [day(first, cx), day(last, cx)];
                match days.iter().all(String::is_empty) {
                    true => vec![],
                    false => days.into(),
                }
            }
            _ => self.values.clone(),
        }
    }
    fn set(&mut self, values: Vec<String>, cx: &mut Context<Self>) {
        self.values = values;
        cx.emit(Said::Changed);
        cx.notify();
    }
    /// Leaves only the options that have these letters.
    pub fn narrow(&mut self, wanted: &str, cx: &mut Context<Self>) {
        self.wanted = wanted.trim().to_lowercase();
        cx.notify();
    }
    fn draw_many(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        if self.options.is_empty() {
            let is_file = self
                .field
                .as_ref()
                .is_some_and(|field| field.kind == "file");
            let words = cx.text(match is_file {
                true => "projects.work.noOptions",
                false => "projects.plan.noResults",
            });
            return quiet(words, cx)
                .text_size(px(13.))
                .px(px(9.))
                .py(px(7.))
                .into_any_element();
        }
        let fitting = self
            .options
            .iter()
            .filter(|option| option.name.to_lowercase().contains(&self.wanted));
        let lines = fitting.map(|option| {
            let is_on = self.values.contains(&option.id);
            let id = option.id.clone();
            let turn = cx.listener(move |this, on: &bool, _, cx| {
                let mut values = this.values.clone();
                values.retain(|value| *value != id);
                if *on {
                    values.push(id.clone());
                }
                this.set(values, cx);
            });
            let line = row()
                .relative()
                .gap(px(8.))
                .px(px(9.))
                .py(px(7.))
                .rounded(px(7.))
                .text_size(px(13.))
                .when(is_on, |line| {
                    line.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                })
                .when(!is_on, |line| line.hover(|line| line.bg(paint.state_hover)));
            line.child(
                Checkbox::new(SharedString::from(format!("{} {}", self.name, option.id)))
                    .accessibility_label(option.name.clone())
                    .checked(is_on)
                    .on_change(turn),
            )
            .child(dot(&option.color, cx))
            .child(div().min_w_0().child(cut(option.name.clone())))
            .named(format!("tick {}", option.name))
        });
        let lines = lines.collect::<Vec<_>>();
        column().gap(px(2.)).children(lines).into_any_element()
    }
}
impl Render for Value {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let first = self.values.first().cloned().unwrap_or_default();
        let this = cx.entity();
        let body = match &self.holds {
            Holds::Many => self.draw_many(cx),
            Holds::Tick | Holds::One => {
                let choices = if matches!(self.holds, Holds::Tick) {
                    [
                        ("", "projects.work.notSet"),
                        ("1", "projects.work.checked"),
                        ("0", "projects.work.unchecked"),
                    ]
                    .map(|(value, id)| (value.to_owned(), cx.text(id), false))
                    .to_vec()
                } else {
                    let none = (String::new(), cx.text("projects.work.none"), false);
                    let choices = self.options.iter().map(|option| {
                        let name = SharedString::from(option.name.clone());
                        (option.id.clone(), name, false)
                    });
                    std::iter::once(none).chain(choices).collect()
                };
                choice_line(
                    format!("{} choice", self.name),
                    self.label.clone(),
                    &first,
                    choices,
                    false,
                    move |value: String, _, cx| {
                        this.update(cx, |this, cx| {
                            let value = Some(value).filter(|value| !value.is_empty());
                            this.set(value.into_iter().collect(), cx);
                        });
                    },
                )
                .into_any_element()
            }
            Holds::Day(one) => Day::new(one)
                .cleanable(true)
                .accessibility_label(self.label.clone())
                .into_any_element(),
            Holds::Days(first, last) => {
                let one = |id: &str, state: &Entity<DatePickerState>, cx: &App| {
                    let label = cx.text(id);
                    column()
                        .gap(px(6.))
                        .child(quiet(label.clone(), cx).text_size(px(13.)))
                        .child(Day::new(state).cleanable(true).accessibility_label(label))
                };
                column()
                    .gap(px(8.))
                    .child(one("projects.plan.startDate", first, cx))
                    .child(one("projects.work.end", last, cx))
                    .into_any_element()
            }
            Holds::Line(line) => input(line, cx)
                .aria_label(self.label.clone())
                .into_any_element(),
            Holds::Lines(lines) => area(lines, cx)
                .aria_label(self.label.clone())
                .into_any_element(),
        };
        div()
            .relative()
            .min_w_0()
            .w_full()
            .child(body)
            .named(format!("{} value", self.name))
    }
}
