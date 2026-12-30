//! What an answer is written with, where that has a state of its own: a line, a text, a day, somebody, rows. What is
//! chosen with a click has none, and stands in `kinds.rs`.

use super::{CHALLENGE, Fill};
use crate::{
    engine::{self, Issue},
    model::{Column, Question, Sort},
};
use gpui::{AppContext, Context, Entity, SharedString, Window};
use gpui_component::{
    calendar::Date as Picked,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState, TextareaState},
};
use jiff::civil::Date;
use ows_ui::{
    Words,
    pick::{Chosen, People, date_field},
};
use serde_json::{Map, Value, json};

pub enum Control {
    /// A line, and for a question with choices the words of one's own.
    Line(Entity<InputState>),
    Text(Entity<TextareaState>),
    /// A day, and the time of it where the question asks for one.
    Day(Entity<DatePickerState>, Option<Entity<InputState>>),
    Who(Entity<People>),
    Rows(Vec<Row>),
}
/// A line of a question about rows, with the fields of its columns.
pub struct Row {
    /// It stays the same when another row goes.
    pub id: usize,
    pub cells: Vec<Entity<InputState>>,
}

/// The columns that are written in. What is multiplied is not.
pub fn columns(question: &Question) -> Vec<Column> {
    let own = question.line_item_columns.clone();
    let columns = own.filter(|columns| !columns.is_empty());
    let (_, _, amount) = engine::sums(question);
    let columns = columns.unwrap_or_else(engine::columns).into_iter();
    columns.filter(|column| column.id != amount).collect()
}

/// A time as people write one: `9:05`, `0905`, `9：05`, `9:05 pm`.
pub fn read_time(text: &str) -> Option<String> {
    let text = engine::trimmed(text)
        .to_lowercase()
        .replace(['\u{ff1a}', '.'], ":");
    let (text, later) = match (text.strip_suffix("pm"), text.strip_suffix("am")) {
        (Some(rest), _) => (engine::trimmed(rest), Some(12)),
        (_, Some(rest)) => (engine::trimmed(rest), Some(0)),
        _ => (text.as_str(), None),
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (hour, minute) = match text.split_once(':') {
        Some((hour, minute)) => (hour, minute.get(..2)?),
        None if text.len() == 4 && digits(text) => text.split_at(2),
        None if later.is_some() => (text, "00"),
        None => return None,
    };
    if !digits(hour) || !digits(minute) {
        return None;
    }
    let (mut hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    if let Some(later) = later {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + later;
    }
    (hour < 24 && minute < 60).then(|| format!("{hour:02}:{minute:02}"))
}
/// What a line answers. What is no number and no time stays as it was typed, and the check says so.
fn answer_of(question: &Question, text: &str) -> Value {
    if text.is_empty() {
        return Value::Null;
    }
    let number = || {
        let value = engine::number_of(text);
        (!engine::trimmed(text).is_empty() && value.is_finite()).then_some(value)
    };
    match question.sort {
        Sort::Number => number().map_or_else(|| text.into(), engine::number),
        Sort::Currency => {
            let named = question.currency_code.as_deref();
            let code = named.filter(|code| !code.is_empty());
            let code = code.unwrap_or(engine::CURRENCY).to_uppercase();
            number().map_or_else(
                || text.into(),
                |amount| json!({ "amount": engine::number(amount), "currency": code }),
            )
        }
        Sort::Time => read_time(text).map_or_else(|| text.into(), Value::from),
        _ => text.into(),
    }
}
/// What a line shows of an answer.
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => engine::said(number.as_f64().unwrap_or_default()),
        Some(Value::Object(amount)) => text_of(amount.get("amount")),
        _ => String::new(),
    }
}
/// A day and a time as one answer. With half of it the answer is none yet, and the check says so.
fn moment(day: Option<Date>, time: Option<&str>) -> Value {
    let day = day.map(|day| day.to_string()).unwrap_or_default();
    match time.map(engine::trimmed) {
        None => day.into(),
        Some("") if day.is_empty() => Value::Null,
        Some(time) => {
            let time = read_time(time).unwrap_or_else(|| time.to_owned());
            format!("{day}T{time}").into()
        }
    }
}

/// Whether an answer to a question about a day and a time has only one of the two.
pub fn is_half(question: &Question, answer: Option<&Value>) -> bool {
    let moment = answer.and_then(Value::as_str);
    let moment = moment.and_then(|moment| moment.split_once('T'));
    let asked = question.sort == Sort::Date && question.include_time == Some(true);
    asked && moment.is_some_and(|(day, time)| day.is_empty() || time.is_empty())
}
/// What is wrong with an answer.
pub fn check(question: &Question, answer: Option<&Value>) -> Vec<Issue> {
    if is_half(question, answer) {
        return vec![Issue::half(question)];
    }
    engine::check(question, answer).1
}

impl Fill {
    /// Makes the fields that are not there, and all of them `anew`, with what is answered already in them.
    pub(super) fn make_controls(
        &mut self,
        anew: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if anew {
            self.controls.clear();
            self.heard.clear();
            self.others.clear();
            self.issues.clear();
            self.problem = None;
        }
        let Some(form) = self.form.ready().cloned() else {
            return;
        };
        let more = [self.email(&form, cx), self.riddle(cx)];
        for question in form.questions.iter().chain(more.iter().flatten()) {
            if self.controls.contains_key(&question.id) {
                continue;
            }
            if let Some(control) = self.make_control(question, window, cx) {
                self.controls.insert(question.id.clone(), control);
            }
        }
    }
    /// The server asks for something else now, or for the first time.
    pub(super) fn make_riddle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.answers.remove(CHALLENGE);
        self.issues.retain(|issue| issue.question != CHALLENGE);
        let riddle = self.riddle(cx);
        if let Some(control) = riddle.and_then(|riddle| self.make_control(&riddle, window, cx)) {
            self.controls.insert(CHALLENGE.into(), control);
        }
    }

    fn line(
        &mut self,
        text: String,
        hint: SharedString,
        then: impl Fn(&mut Self, String, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let state = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(text)
        });
        let heard = cx.subscribe(&state, move |this, state, event, cx| {
            if let InputEvent::Change = event {
                then(this, state.read(cx).value().to_string(), cx);
            }
        });
        self.heard.push(heard);
        state
    }

    fn make_control(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Control> {
        let id = question.id.clone();
        let value = self.answers.get(&id).cloned();
        let public = self.token.is_some();
        Some(match question.sort {
            Sort::Paragraph => {
                let text = text_of(value.as_ref());
                let state = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(4, 16)
                        .default_value(text)
                });
                let heard = cx.subscribe(&state, move |this, state, event, cx| {
                    if let InputEvent::Change = event {
                        let text = state.read(cx).value().to_string();
                        this.set(&id, text.into(), cx);
                    }
                });
                self.heard.push(heard);
                Control::Text(state)
            }
            Sort::Date => self.make_day(question, value.as_ref(), window, cx),
            Sort::Person if !public => {
                let hint = cx.text("forms.runner.pickPersonPlaceholder");
                let people = cx.new(|cx| People::new(hint, window, cx).one());
                let known = value.as_ref().and_then(Value::as_str);
                if let Some(known) = known.map(str::to_owned) {
                    people.update(cx, |people, cx| people.set_ids("person", vec![known], cx));
                }
                let heard = cx.subscribe(&people, move |this, people, _: &Chosen, cx| {
                    let chosen = people.read(cx).ids().pop();
                    this.set(&id, chosen.map_or(Value::Null, Value::from), cx);
                });
                self.heard.push(heard);
                Control::Who(people)
            }
            Sort::LineItems => {
                let known = value.as_ref().and_then(|value| value["rows"].as_array());
                let rows = known.into_iter().flatten().enumerate();
                let rows = rows.map(|(at, row)| self.make_row(question, at, row, window, cx));
                Control::Rows(rows.collect())
            }
            Sort::MultipleChoice | Sort::Dropdown | Sort::Checkboxes => {
                if question.allow_other != Some(true) {
                    return None;
                }
                let text = self.own_words(question).unwrap_or_default();
                let hint = cx.text("forms.runner.otherPlaceholder");
                let of = question.clone();
                let write = move |this: &mut Self, text: String, cx: &mut Context<Self>| {
                    this.others.insert(of.id.clone());
                    this.write_other(&of, &text, cx);
                };
                Control::Line(self.line(text, hint, write, window, cx))
            }
            Sort::ShortAnswer
            | Sort::Email
            | Sort::Phone
            | Sort::Number
            | Sort::Currency
            | Sort::Time
            | Sort::Person
            | Sort::Department => {
                let hint = match question.sort {
                    Sort::Time => "09:30".into(),
                    _ => SharedString::default(),
                };
                let of = question.clone();
                let write = move |this: &mut Self, text: String, cx: &mut Context<Self>| {
                    this.set(&of.id, answer_of(&of, &text), cx);
                };
                let state = self.line(text_of(value.as_ref()), hint, write, window, cx);
                if question.sort == Sort::Time {
                    self.tidies(&state, window, cx);
                }
                Control::Line(state)
            }
            _ => return None,
        })
    }
    /// A time that was typed somehow stands there as times do, once the field is left.
    fn tidies(&mut self, state: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        let tidy = cx.subscribe_in(state, window, |_, state, event, window, cx| {
            if let InputEvent::Blur = event {
                state.update(cx, |state, cx| {
                    let typed = state.value();
                    if let Some(time) = read_time(&typed).filter(|time| *time != *typed) {
                        state.set_value(time, window, cx);
                    }
                });
            }
        });
        self.heard.push(tidy);
    }

    fn make_day(
        &mut self,
        question: &Question,
        value: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Control {
        let text = value.and_then(Value::as_str).unwrap_or_default();
        let (day, time) = text.split_once(['T', ' ']).unwrap_or((text, ""));
        let state = date_field(day.parse().ok(), window, cx);
        let of = question.id.clone();
        self.heard.push(
            cx.subscribe(&state, move |this, _, _: &DatePickerEvent, cx| {
                this.write_day(&of, cx);
            }),
        );
        let time = (question.include_time == Some(true)).then(|| {
            let time = time.get(..5).unwrap_or(time).to_owned();
            let of = question.id.clone();
            let write =
                move |this: &mut Self, _: String, cx: &mut Context<Self>| this.write_day(&of, cx);
            let time = self.line(time, "09:30".into(), write, window, cx);
            self.tidies(&time, window, cx);
            time
        });
        Control::Day(state, time)
    }
    fn write_day(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(Control::Day(day, time)) = self.controls.get(id) else {
            return;
        };
        let day = match day.read(cx).date() {
            Picked::Single(day) => day,
            Picked::Range(day, _) => day,
        };
        let time = time.as_ref().map(|time| time.read(cx).value());
        let value = moment(day, time.as_ref().map(|time| time.as_ref()));
        self.set(id, value, cx);
    }

    // -------------------------------------------------------------------------------------------- rows

    fn make_row(
        &mut self,
        question: &Question,
        id: usize,
        known: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Row {
        let columns = columns(question);
        let cells = columns.iter().map(|column| {
            let of = question.id.clone();
            let write =
                move |this: &mut Self, _: String, cx: &mut Context<Self>| this.write_rows(&of, cx);
            let text = text_of(known.get(&column.id));
            self.line(text, SharedString::default(), write, window, cx)
        });
        Row {
            id,
            cells: cells.collect(),
        }
    }
    pub(super) fn add_row(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.question(id, cx) else {
            return;
        };
        let (quantity, price, _) = engine::sums(&question);
        let (quantity, price) = (quantity.to_owned(), price.to_owned());
        let Some(Control::Rows(rows)) = self.controls.get(id) else {
            return;
        };
        let next = rows.iter().map(|row| row.id + 1).max().unwrap_or_default();
        let known = json!({ quantity: 1, price: 0 });
        let row = self.make_row(&question, next, &known, window, cx);
        // Whoever adds a line writes in it next.
        if let Some(first) = row.cells.first() {
            first.update(cx, |first, cx| first.focus(window, cx));
        }
        if let Some(Control::Rows(rows)) = self.controls.get_mut(id) {
            rows.push(row);
        }
        self.write_rows(id, cx);
    }
    pub(super) fn remove_row(&mut self, id: &str, row: usize, cx: &mut Context<Self>) {
        if let Some(Control::Rows(rows)) = self.controls.get_mut(id) {
            rows.retain(|one| one.id != row);
        }
        self.write_rows(id, cx);
    }
    fn write_rows(&mut self, id: &str, cx: &mut Context<Self>) {
        let (Some(question), Some(Control::Rows(rows))) =
            (self.question(id, cx), self.controls.get(id))
        else {
            return;
        };
        let columns = columns(&question);
        let rows = rows.iter().map(|row| {
            let cells = columns.iter().zip(&row.cells);
            let cells = cells.filter_map(|(column, cell)| {
                let text = cell.read(cx).value().to_string();
                let number = || {
                    let value = engine::number_of(&text);
                    value.is_finite().then(|| engine::number(value))
                };
                let value = match column.sort.as_str() {
                    _ if engine::trimmed(&text).is_empty() => return None,
                    "number" | "currency" => number().unwrap_or_else(|| text.clone().into()),
                    _ => text.into(),
                };
                Some((column.id.clone(), value))
            });
            cells.collect::<Map<_, _>>()
        });
        let value = engine::added_up(&question, rows.collect());
        self.set(id, value, cx);
        cx.notify();
    }

    // -------------------------------------------------------------------------------------------- words of one's own

    fn is_offered(question: &Question, text: &str) -> bool {
        question
            .options
            .iter()
            .flatten()
            .any(|one| one.label == text)
    }
    /// What is answered and is none of the choices.
    pub(super) fn own_words(&self, question: &Question) -> Option<String> {
        let own = |value: &Value| {
            let text = value.as_str()?;
            (!text.is_empty() && !Self::is_offered(question, text)).then(|| text.to_owned())
        };
        match self.answers.get(&question.id)? {
            Value::Array(all) => all.iter().find_map(own),
            one => own(one),
        }
    }
    pub(super) fn takes_other(&self, question: &Question) -> bool {
        self.others.contains(&question.id) || self.own_words(question).is_some()
    }
    fn write_other(&mut self, question: &Question, text: &str, cx: &mut Context<Self>) {
        let value = match question.sort {
            Sort::Checkboxes => {
                let mut kept = self.ticked(question);
                kept.retain(|one| Self::is_offered(question, one));
                let text = engine::trimmed(text);
                if !text.is_empty() {
                    kept.push(text.to_owned());
                }
                kept.into()
            }
            _ => text.into(),
        };
        self.set(&question.id, value, cx);
        cx.notify();
    }
    /// Chooses the words of one's own, or gives them up.
    pub(super) fn choose_other(
        &mut self,
        question: &Question,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Control::Line(state)) = self.controls.get(&question.id) else {
            return;
        };
        let state = state.clone();
        if on {
            self.others.insert(question.id.clone());
            let text = state.read(cx).value().to_string();
            self.write_other(question, &text, cx);
            state.update(cx, |state, cx| state.focus(window, cx));
        } else {
            self.others.remove(&question.id);
            state.update(cx, |state, cx| state.set_value("", window, cx));
            self.write_other(question, "", cx);
        }
    }

    // -------------------------------------------------------------------------------------------- choices

    pub(super) fn ticked(&self, question: &Question) -> Vec<String> {
        let all = self.answers.get(&question.id).and_then(Value::as_array);
        let all = all.into_iter().flatten().filter_map(Value::as_str);
        all.map(str::to_owned).collect()
    }
    pub(super) fn choose(&mut self, id: &str, label: &str, cx: &mut Context<Self>) {
        self.others.remove(id);
        self.set(id, label.into(), cx);
        cx.notify();
    }
    pub(super) fn tick(&mut self, question: &Question, label: &str, cx: &mut Context<Self>) {
        let mut all = self.ticked(question);
        match all.iter().position(|one| one == label) {
            Some(at) => {
                all.remove(at);
            }
            None => all.push(label.to_owned()),
        }
        self.set(&question.id, all.into(), cx);
    }
    /// Chooses a column in a row of a grid: the one there is, or one more, or one less.
    pub(super) fn cross(
        &mut self,
        question: &Question,
        row: &str,
        column: &str,
        cx: &mut Context<Self>,
    ) {
        let known = self.answers.get(&question.id).and_then(Value::as_object);
        let mut all = known.cloned().unwrap_or_default();
        if question.sort == Sort::MultipleChoiceGrid {
            all.insert(row.to_owned(), column.into());
        } else {
            let chosen = all.get(row).and_then(Value::as_array).cloned();
            let mut chosen = chosen.unwrap_or_default();
            match chosen.iter().position(|one| one == column) {
                Some(at) => {
                    chosen.remove(at);
                }
                None => chosen.push(column.into()),
            }
            if chosen.is_empty() {
                all.remove(row);
            } else {
                all.insert(row.to_owned(), chosen.into());
            }
        }
        self.set(&question.id, all.into(), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_as_people_write_it() {
        let cases = [
            ("9:05", Some("09:05")),
            ("0905", Some("09:05")),
            ("21\u{ff1a}30", Some("21:30")),
            ("9.05", Some("09:05")),
            ("9:05 pm", Some("21:05")),
            ("12 am", Some("00:00")),
            ("12:30pm", Some("12:30")),
            ("23:59:10", Some("23:59")),
            ("24:00", None),
            ("9", None),
            ("9:6", None),
            ("13 pm", None),
            ("noon", None),
            ("", None),
        ];
        for (typed, read) in cases {
            assert_eq!(read_time(typed).as_deref(), read, "{typed}");
        }
    }

    #[test]
    fn what_is_typed_is_an_answer_or_said_to_be_none() {
        let of = |sort: &str| Question {
            sort: Sort::from(sort),
            required: true,
            currency_code: Some("eur".into()),
            ..Question::default()
        };
        assert_eq!(answer_of(&of("number"), "12.50"), json!(12.5));
        assert_eq!(answer_of(&of("number"), ""), Value::Null);
        let money = json!({ "amount": 3, "currency": "EUR" });
        assert_eq!(answer_of(&of("currency"), "3"), money);
        assert_eq!(answer_of(&of("time"), "7:15"), json!("07:15"));
        assert_eq!(answer_of(&of("short_answer"), " a "), json!(" a "));
        for (sort, typed) in [("number", "many"), ("currency", "a lot"), ("time", "late")] {
            let question = of(sort);
            let (_, issues) = engine::check(&question, Some(&answer_of(&question, typed)));
            assert_eq!(issues.len(), 1, "{sort}");
            // It says more than that nothing was answered.
            assert_ne!(issues, engine::check(&question, None).1, "{sort}");
        }
    }

    #[test]
    fn half_a_moment_is_none() {
        let day: Date = "2026-12-27".parse().unwrap();
        assert_eq!(moment(Some(day), None), json!("2026-12-27"));
        assert_eq!(moment(Some(day), Some("9:05")), json!("2026-12-27T09:05"));
        assert_eq!(moment(None, Some("")), Value::Null);
        let question = Question {
            sort: Sort::Date,
            include_time: Some(true),
            ..Question::default()
        };
        for half in [moment(Some(day), Some("")), moment(None, Some("9:05"))] {
            assert_eq!(check(&question, Some(&half)), [Issue::half(&question)]);
        }
        let whole = moment(Some(day), Some("9:05"));
        assert_eq!(check(&question, Some(&whole)), []);
        // A time that is none is said to be so.
        let late = moment(Some(day), Some("late"));
        assert_eq!(check(&question, Some(&late)).len(), 1);
    }
}
