//! What an answer is, out of what the server keeps of it: `FormattedAnswer` in the page's `ResponsesTab.tsx`, without
//! the drawing.

use crate::model::{Cell, Definition, Question, Response, Share, Sort};
use jiff::civil::{Date, DateTime, Time};
use serde_json::{Map, Value};
use std::collections::HashSet;

/// A file somebody sent with their answers.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    pub size: Option<i64>,
    /// The file in Drive, once it is there.
    pub at: Option<String>,
}

/// Rows of what was bought or spent, with their sums.
#[derive(Clone, Debug, PartialEq)]
pub struct Items {
    /// The columns but the amount's: their names, or the text that names them.
    pub columns: Vec<Named>,
    pub rows: Vec<(Vec<Shown>, f64)>,
    pub total: f64,
    pub currency: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Named {
    Said(String),
    Text(&'static str),
}

/// What an answer is shown as.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Nothing,
    /// One word or several of those that were offered.
    Words(Vec<String>),
    Rating {
        value: f64,
        most: u32,
        icon: Icon,
    },
    /// A step of a scale, and its last.
    Step(f64, i32),
    Money(f64, String),
    Number(f64),
    Date(Date),
    Moment(DateTime),
    Time(Time),
    Files(Vec<File>),
    /// What was chosen in each row of a grid.
    Grid(Vec<(String, Vec<String>)>),
    Items(Items),
    /// The ids of somebody of the organization, and of a department.
    Person(String),
    Department(String),
    Text(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Icon {
    #[default]
    Star,
    Heart,
    Thumb,
}
impl Icon {
    fn of(question: &Question) -> Self {
        match question.rating_icon.as_deref() {
            Some("heart") => Self::Heart,
            Some("thumb") => Self::Thumb,
            _ => Self::Star,
        }
    }
    pub fn symbol(self, filled: bool) -> &'static str {
        match (self, filled) {
            (Self::Star, true) => "star-fill",
            (Self::Star, false) => "star",
            (Self::Heart, true) => "favorite-fill",
            (Self::Heart, false) => "favorite",
            (Self::Thumb, true) => "thumb_up-fill",
            (Self::Thumb, false) => "thumb_up",
        }
    }
}

/// A value as a word, the way the page writes one it knows nothing more of.
fn word(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().map_or_else(|| number.to_string(), plain),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}
/// A number as short as it can be, without thousands apart.
pub fn plain(value: f64) -> String {
    format!("{value}")
}
/// How many figures stand after the point of a number as short as it can be.
pub fn places(value: f64) -> usize {
    plain(value)
        .split_once('.')
        .map_or(0, |(_, after)| after.len())
}
fn words(values: &[Value]) -> Vec<String> {
    let all = values.iter().map(word);
    all.filter(|word| !word.is_empty()).collect()
}
fn date(text: &str) -> Option<Date> {
    (text.len() == 10).then(|| text.parse().ok())?
}
fn moment(text: &str) -> Option<DateTime> {
    (text.len() >= 16 && text.contains('T') && !text.ends_with('Z')).then(|| text.parse().ok())?
}
fn time(text: &str) -> Option<Time> {
    let parts = text.split(':').count();
    (text.len() >= 5 && (2..=3).contains(&parts)).then(|| text.parse().ok())?
}
/// A date or a time as it stands on the wall, in no zone. What is no such thing stays as it was entered.
fn temporal(kind: &str, text: &str) -> Option<Shown> {
    match kind {
        "date" => date(text)
            .map(Shown::Date)
            .or_else(|| moment(text).map(Shown::Moment)),
        "time" => time(text).map(Shown::Time),
        _ => None,
    }
}

/// The files of an answer. The latest answers of a summary have them as a text.
pub fn files(value: &Value) -> Vec<File> {
    let read;
    let all = match value {
        Value::Array(all) => all,
        Value::String(text) if text.trim_start().starts_with('[') => {
            read = serde_json::from_str::<Vec<Value>>(text).unwrap_or_default();
            &read
        }
        _ => return vec![],
    };
    let file = |item: &Value| {
        let text = |name: &str| item[name].as_str().map(str::to_owned);
        Some(File {
            name: text("fileName")?,
            size: item["sizeBytes"].as_f64().map(|size| size as i64),
            at: text("driveFileId").filter(|id| !id.is_empty()),
        })
    };
    all.iter().filter_map(file).collect()
}

/// The names in the order of the form, and after them those that it has no more.
pub fn ordered(known: impl Iterator<Item = String>, there: Vec<String>) -> Vec<String> {
    let there: Vec<_> = {
        let mut seen = HashSet::new();
        let new = there.into_iter().filter(|name| seen.insert(name.clone()));
        new.collect()
    };
    let known: Vec<_> = known.filter(|name| there.contains(name)).collect();
    let rest = there.into_iter().filter(|name| !known.contains(name));
    let rest: Vec<_> = rest.collect();
    known.into_iter().chain(rest).collect()
}
pub fn labels(cells: Option<&Vec<Cell>>) -> impl Iterator<Item = String> {
    cells.into_iter().flatten().map(|cell| cell.label.clone())
}
fn grid(question: &Question, chosen: &Map<String, Value>) -> Shown {
    let rows = ordered(
        labels(question.grid_rows.as_ref()),
        chosen.keys().cloned().collect(),
    );
    let rows: Vec<_> = rows
        .into_iter()
        .filter_map(|row| {
            let of = match &chosen[&row] {
                Value::Array(all) => ordered(labels(question.grid_columns.as_ref()), words(all)),
                one => vec![word(one)],
            };
            let of: Vec<_> = of.into_iter().filter(|word| !word.is_empty()).collect();
            (!of.is_empty()).then_some((row, of))
        })
        .collect();
    match rows.is_empty() {
        true => Shown::Nothing,
        false => Shown::Grid(rows),
    }
}
fn items(question: &Question, value: &Value) -> Items {
    let currency = value["currency"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| question.line_item_currency.clone());
    let amount = question
        .line_item_amount_column
        .as_deref()
        .unwrap_or("amount");
    let own = question.line_item_columns.as_ref();
    let own = own.filter(|columns| !columns.is_empty());
    let columns: Vec<(String, Named, String)> = match own {
        Some(columns) => columns
            .iter()
            .map(|one| {
                (
                    one.id.clone(),
                    Named::Said(one.label.clone()),
                    one.sort.clone(),
                )
            })
            .collect(),
        None => [
            ("description", "forms.lineItems.description", "text"),
            ("quantity", "forms.lineItems.quantity", "number"),
            ("unitPrice", "forms.lineItems.unitPrice", "currency"),
        ]
        .map(|(id, name, sort)| (id.to_owned(), Named::Text(name), sort.to_owned()))
        .into(),
    };
    let columns: Vec<_> = columns
        .into_iter()
        .filter(|(id, _, _)| id != amount)
        .collect();
    let cell = |value: &Value, sort: &str| match value {
        Value::Null => Shown::Nothing,
        Value::Number(number) => {
            let number = number.as_f64().unwrap_or(0.);
            match (sort, &currency) {
                ("currency", Some(currency)) => Shown::Money(number, currency.clone()),
                _ => Shown::Number(number),
            }
        }
        other => {
            let text = word(other);
            if text.is_empty() {
                return Shown::Nothing;
            }
            temporal(sort, &text).unwrap_or(Shown::Text(text))
        }
    };
    let rows = value["rows"].as_array().into_iter().flatten();
    let rows = rows.map(|row| {
        let cells = columns.iter().map(|(id, _, sort)| cell(&row[id], sort));
        (cells.collect(), row[amount].as_f64().unwrap_or(0.))
    });
    Items {
        rows: rows.collect(),
        total: value["total"].as_f64().unwrap_or(0.),
        columns: columns.into_iter().map(|(_, name, _)| name).collect(),
        currency,
    }
}

/// How the answer to a question is shown.
pub fn shown(question: &Question, value: Option<&Value>) -> Shown {
    let Some(value) = value.filter(|value| !value.is_null() && **value != "") else {
        return Shown::Nothing;
    };
    match (&question.sort, value) {
        (Sort::Checkboxes, Value::Array(all)) => match words(all) {
            all if all.is_empty() => Shown::Nothing,
            all => Shown::Words(all),
        },
        (Sort::MultipleChoice | Sort::Dropdown, one) => Shown::Words(vec![word(one)]),
        (Sort::Rating, Value::Number(number)) => Shown::Rating {
            value: number.as_f64().unwrap_or(0.),
            most: question.rating_max.unwrap_or(5),
            icon: Icon::of(question),
        },
        (Sort::LinearScale, Value::Number(number)) => Shown::Step(
            number.as_f64().unwrap_or(0.),
            question.scale_max.unwrap_or(5),
        ),
        (Sort::Currency, Value::Object(money)) if money.contains_key("amount") => {
            let currency = money.get("currency").and_then(Value::as_str);
            let currency = currency.filter(|code| !code.is_empty()).unwrap_or("USD");
            Shown::Money(
                money["amount"].as_f64().unwrap_or(0.),
                currency.trim().to_uppercase(),
            )
        }
        (_, Value::Number(number)) => Shown::Number(number.as_f64().unwrap_or(0.)),
        (Sort::FileUpload, value) => match files(value) {
            files if files.is_empty() => Shown::Nothing,
            files => Shown::Files(files),
        },
        (Sort::MultipleChoiceGrid | Sort::CheckboxGrid, Value::Object(chosen)) => {
            grid(question, chosen)
        }
        (Sort::LineItems, Value::Object(kept)) if kept.contains_key("rows") => {
            Shown::Items(items(question, value))
        }
        (Sort::Person, Value::String(id)) => Shown::Person(id.clone()),
        (Sort::Department, Value::String(id)) => Shown::Department(id.clone()),
        (sort, value) => {
            let text = word(value);
            temporal(sort.word(), &text).unwrap_or(Shown::Text(text))
        }
    }
}

/// Who answered, as far as the form tells it.
pub fn respondent(response: &Response) -> Option<String> {
    let said = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let (name, email) = (
        said(&response.respondent_name),
        said(&response.respondent_email),
    );
    match (name, email) {
        (Some(name), Some(email)) => Some(format!("{name} ({email})")),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => {
            said(&response.respondent_input_email).or_else(|| said(&response.respondent_user_id))
        }
    }
}

/// Whether somebody wrote something that a model could sum up.
pub fn has_words(form: &Definition, responses: &[Response]) -> bool {
    let mut written = form
        .questions
        .iter()
        .filter(|one| matches!(one.sort, Sort::ShortAnswer | Sort::Paragraph));
    written.any(|question| {
        responses.iter().any(|response| {
            let answer = response.answers.get(&question.id).and_then(Value::as_str);
            answer.is_some_and(|text| !text.trim().is_empty())
        })
    })
}

/// The ids of the people and the departments that were chosen, for their names.
pub fn chosen(form: &Definition, sort: &Sort, responses: &[Response]) -> Vec<String> {
    let questions = form.questions.iter().filter(|one| one.sort == *sort);
    let mut ids: Vec<_> = questions
        .flat_map(|question| {
            let of = responses
                .iter()
                .filter_map(|response| response.answers.get(&question.id)?.as_str());
            of.filter(|id| !id.is_empty()).map(str::to_owned)
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// The most points the answer to a question can get. The server takes none for a question without points.
pub fn points(question: &Question) -> f64 {
    question.quiz.as_ref().map_or(0., |quiz| quiz.points)
}
/// Whether an answer to a question is graded by hand here.
pub fn graded(form: &Definition, question: &Question) -> bool {
    let written = matches!(question.sort, Sort::ShortAnswer | Sort::Paragraph);
    form.quiz_config.enabled && (written || points(question) > 0.)
}
/// The points and the words an answer has so far.
pub fn grade_of(response: &Response, question: &str) -> (f64, String) {
    let manual = response
        .manual_grades
        .as_ref()
        .and_then(|grades| grades.get(question));
    let reckoned = response
        .question_grades
        .iter()
        .flatten()
        .find(|grade| grade.question_id == question);
    let points = manual
        .map(|grade| grade.points)
        .or(reckoned.map(|grade| grade.points_earned));
    let words = manual
        .and_then(|grade| grade.feedback.clone())
        .or_else(|| reckoned.and_then(|grade| grade.feedback.clone()));
    (points.unwrap_or(0.), words.unwrap_or_default())
}
/// What `forms.quiz.grade` takes for one answer.
pub fn grade(points: &str, words: &str) -> Value {
    let mut grade = Map::new();
    let points: f64 = points.trim().parse().unwrap_or(0.);
    grade.insert("points".into(), points.into());
    let words = words.trim();
    if !words.is_empty() {
        grade.insert("feedback".into(), words.into());
    }
    grade.into()
}

/// A piece of the pie: which value it is, where it begins and how much it takes, both as shares of the whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub at: usize,
    pub from: f32,
    pub share: f32,
}
pub fn slices(shares: &[Share]) -> Vec<Slice> {
    let total: f64 = shares.iter().map(|one| one.count).sum();
    let mut from = 0.;
    let some = shares.iter().enumerate().filter(|(_, one)| one.count > 0.);
    some.map(|(at, one)| {
        let share = (one.count / total) as f32;
        let slice = Slice { at, from, share };
        from += share;
        slice
    })
    .collect()
}
/// The slice at a place within the pie, whose middle is at nothing and whose edge is at one.
pub fn slice_at(slices: &[Slice], x: f32, y: f32) -> Option<usize> {
    if x.hypot(y) > 1. {
        return None;
    }
    // From the top, the way a clock goes.
    let turn = (x.atan2(-y) / std::f32::consts::TAU).rem_euclid(1.);
    let of = slices
        .iter()
        .find(|slice| turn < slice.from + slice.share)
        .or(slices.last());
    of.map(|slice| slice.at)
}

/// How often each column was chosen in each row: the columns, and the rows with a number for each of them.
pub type Counted = (Vec<String>, Vec<(String, Vec<f64>)>);
pub fn counted(question: Option<&Question>, grid: &Map<String, Value>) -> Counted {
    let columns = grid
        .values()
        .filter_map(Value::as_object)
        .flat_map(|row| row.keys().cloned())
        .collect();
    let known = |cells: fn(&Question) -> Option<&Vec<Cell>>| {
        labels(question.and_then(cells)).collect::<Vec<_>>()
    };
    let columns = ordered(known(|one| one.grid_columns.as_ref()).into_iter(), columns);
    let rows = ordered(
        known(|one| one.grid_rows.as_ref()).into_iter(),
        grid.keys().cloned().collect(),
    );
    let rows = rows.into_iter().map(|row| {
        let counts = columns
            .iter()
            .map(|column| grid[&row][column].as_f64().unwrap_or(0.));
        let counts = counts.collect();
        (row, counts)
    });
    let rows = rows.collect();
    (columns, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn question(value: Value) -> Question {
        serde_json::from_value(value).unwrap()
    }
    fn of(kind: &str, value: Value) -> Shown {
        shown(&question(json!({ "id": "q", "type": kind })), Some(&value))
    }

    #[test]
    fn an_answer_is_shown_by_its_kind() {
        assert_eq!(of("short_answer", json!("")), Shown::Nothing);
        assert_eq!(
            of("paragraph", json!("One\nTwo")),
            Shown::Text("One\nTwo".into())
        );
        assert_eq!(of("checkboxes", json!([])), Shown::Nothing);
        assert_eq!(
            of("checkboxes", json!(["Tea", "", "Milk"])),
            Shown::Words(vec!["Tea".into(), "Milk".into()])
        );
        assert_eq!(
            of("dropdown", json!("Tea")),
            Shown::Words(vec!["Tea".into()])
        );
        assert_eq!(of("linear_scale", json!(3)), Shown::Step(3., 5));
        assert_eq!(of("number", json!(12.5)), Shown::Number(12.5));
        assert_eq!(
            of("currency", json!({ "amount": 9.5, "currency": "eur" })),
            Shown::Money(9.5, "EUR".into())
        );
        assert_eq!(
            of("currency", json!({ "amount": 9 })),
            Shown::Money(9., "USD".into())
        );
        assert_eq!(
            of("person", json!("user-1")),
            Shown::Person("user-1".into())
        );
        let rating = question(json!({ "type": "rating", "ratingMax": 7, "ratingIcon": "heart" }));
        let icon = Icon::Heart;
        let most = 7;
        assert_eq!(
            shown(&rating, Some(&json!(4))),
            Shown::Rating {
                value: 4.,
                most,
                icon
            }
        );
        assert_eq!(shown(&rating, None), Shown::Nothing);
    }

    #[test]
    fn a_day_is_a_day_and_what_is_none_stays() {
        assert_eq!(
            of("date", json!("2026-12-27")),
            Shown::Date(Date::constant(2026, 12, 27))
        );
        assert_eq!(
            of("date", json!("2026-12-27T09:30")),
            Shown::Moment(Date::constant(2026, 12, 27).at(9, 30, 0, 0))
        );
        assert_eq!(of("date", json!("12-27")), Shown::Text("12-27".into()));
        assert_eq!(
            of("time", json!("18:05")),
            Shown::Time(Time::constant(18, 5, 0, 0))
        );
        assert_eq!(of("time", json!("evening")), Shown::Text("evening".into()));
        // A text that looks like a day is a text.
        assert_eq!(
            of("short_answer", json!("2026-12-27")),
            Shown::Text("2026-12-27".into())
        );
    }

    #[test]
    fn files_are_read_from_a_list_and_from_its_text() {
        let list = json!([{ "fileName": "a.pdf", "sizeBytes": 2048, "driveFileId": "f" }, { "id": "no name" }]);
        let one = File {
            name: "a.pdf".into(),
            size: Some(2048),
            at: Some("f".into()),
        };
        assert_eq!(files(&list), std::slice::from_ref(&one));
        assert_eq!(files(&json!(list.to_string())), [one]);
        assert_eq!(files(&json!("[broken")), []);
        assert_eq!(of("file_upload", json!([])), Shown::Nothing);
    }

    #[test]
    fn a_grid_has_the_order_of_the_form() {
        let grid = question(json!({
            "type": "checkbox_grid",
            "gridRows": [{ "id": "2", "label": "Second" }, { "id": "1", "label": "First" }],
            "gridColumns": [{ "id": "y", "label": "Yes" }, { "id": "n", "label": "No" }],
        }));
        let answer =
            json!({ "First": ["No", "Yes"], "Second": ["No"], "Gone": ["Yes"], "Empty": [] });
        let word = |words: &[&str]| {
            words
                .iter()
                .map(|word| word.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(&grid, Some(&answer)),
            Shown::Grid(vec![
                ("Second".into(), word(&["No"])),
                ("First".into(), word(&["Yes", "No"])),
                ("Gone".into(), word(&["Yes"])),
            ])
        );
        let summed = json!({ "First": { "No": 2, "Yes": 1 }, "Second": { "No": 3 } });
        let (columns, rows) = counted(Some(&grid), summed.as_object().unwrap());
        assert_eq!(columns, ["Yes", "No"]);
        assert_eq!(
            rows,
            [
                ("Second".to_owned(), vec![0., 3.]),
                ("First".to_owned(), vec![1., 2.])
            ]
        );
    }

    #[test]
    fn items_have_their_amounts_at_the_end() {
        let asked = question(json!({ "type": "line_items", "lineItemCurrency": "EUR" }));
        let answer = json!({
            "rows": [{ "description": "Taxi", "quantity": 2, "unitPrice": 15, "amount": 30 }],
            "total": 30,
        });
        let Shown::Items(items) = shown(&asked, Some(&answer)) else {
            panic!("no items");
        };
        assert_eq!(items.columns.len(), 3);
        assert_eq!(items.currency.as_deref(), Some("EUR"));
        let cells = vec![
            Shown::Text("Taxi".into()),
            Shown::Number(2.),
            Shown::Money(15., "EUR".into()),
        ];
        assert_eq!(items.rows, [(cells, 30.)]);
        assert_eq!(items.total, 30.);
    }

    #[test]
    fn who_answered() {
        let by = |value: Value| respondent(&serde_json::from_value(value).unwrap());
        assert_eq!(
            by(json!({ "respondentName": "Grace", "respondentEmail": "g@example.com" })).unwrap(),
            "Grace (g@example.com)"
        );
        assert_eq!(by(json!({ "respondentName": "Grace" })).unwrap(), "Grace");
        assert_eq!(
            by(json!({ "respondentInputEmail": "g@example.com", "respondentUserId": "u" }))
                .unwrap(),
            "g@example.com"
        );
        assert_eq!(by(json!({ "respondentName": "" })), None);
    }

    #[test]
    fn grades_begin_with_what_is_known() {
        let response: Response = serde_json::from_value(json!({
            "questionGrades": [
                { "questionId": "a", "pointsEarned": 2, "pointsPossible": 5, "feedback": "Right" },
                { "questionId": "b", "pointsEarned": 1, "pointsPossible": 5 },
            ],
            "manualGrades": { "b": { "points": 4, "feedback": "Better" } },
        }))
        .unwrap();
        assert_eq!(grade_of(&response, "a"), (2., "Right".into()));
        assert_eq!(grade_of(&response, "b"), (4., "Better".into()));
        assert_eq!(grade_of(&response, "c"), (0., String::new()));
        assert_eq!(
            grade(" 2.5 ", " Good "),
            json!({ "points": 2.5, "feedback": "Good" })
        );
        assert_eq!(grade("", " "), json!({ "points": 0.0 }));

        let form = |enabled: bool| -> Definition {
            serde_json::from_value(json!({ "quizConfig": { "enabled": enabled } })).unwrap()
        };
        let written = question(json!({ "type": "paragraph" }));
        let choice = question(json!({ "type": "dropdown", "quiz": { "points": 2 } }));
        let free = question(json!({ "type": "dropdown" }));
        assert!(graded(&form(true), &written) && graded(&form(true), &choice));
        assert!(!graded(&form(true), &free) && !graded(&form(false), &written));
    }

    #[test]
    fn the_pie_begins_at_the_top() {
        let share = |count: f64| Share {
            count,
            ..Default::default()
        };
        let all = slices(&[share(1.), share(0.), share(3.)]);
        assert_eq!(
            all,
            [
                Slice {
                    at: 0,
                    from: 0.,
                    share: 0.25
                },
                Slice {
                    at: 2,
                    from: 0.25,
                    share: 0.75
                },
            ]
        );
        assert_eq!(slice_at(&all, 0.3, -0.3), Some(0), "at the upper right");
        assert_eq!(slice_at(&all, 0.3, 0.3), Some(2));
        assert_eq!(slice_at(&all, -0.3, -0.3), Some(2));
        assert_eq!(slice_at(&all, 0.9, 0.9), None, "outside");
        assert_eq!(slices(&[share(0.)]), []);
    }

    #[test]
    fn numbers_keep_what_was_entered() {
        assert_eq!((places(3.), places(0.1), places(12.345)), (0, 1, 3));
        assert_eq!(plain(33.3), "33.3");
        assert_eq!(plain(4.), "4");
    }
}
