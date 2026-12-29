//! The way through a form and what an answer has to be: `platform/core/src/forms.ts` of the page, rule for rule. The
//! server checks the same again. What it says of an answer it says in the words of `form-validation.ts`, which are
//! `forms.valid.…` here.

mod pattern;

use crate::model::{Answers, Asked, Column, Question, Section, Sort, Target};
use gpui::{App, SharedString};
use ows_ui::{Language, Words, texts::Given};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashSet, sync::LazyLock};

pub use pattern::read as pattern;

/// The longest text an expression is asked of.
const LONGEST_TESTED: usize = 1024;
/// The longest answer that is none of the choices.
const LONGEST_OTHER: usize = 200;
/// The most files of a question that names no number.
pub const FILES: u32 = 5;
/// The currency of a question that names none.
pub const CURRENCY: &str = "USD";

// ------------------------------------------------------------------------------------------------ JavaScript's ways

/// What JavaScript's `trim` takes away.
fn is_space(letter: char) -> bool {
    matches!(letter, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
        | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_space)
}
/// How long the page takes a text for.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}
/// A text as the number JavaScript's `Number` makes of it, which may be none.
pub fn number_of(text: &str) -> f64 {
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$")
            .expect("it is an expression")
    });
    let text = trimmed(text);
    let radix = |digits: &str, radix| {
        u64::from_str_radix(digits, radix).map_or(f64::NAN, |number| number as f64)
    };
    match text.get(..2) {
        Some("0x" | "0X") => return radix(&text[2..], 16),
        Some("0o" | "0O") => return radix(&text[2..], 8),
        Some("0b" | "0B") => return radix(&text[2..], 2),
        _ => {}
    }
    match text {
        "" => 0.,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        text if PLAIN.is_match(text) => text.parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}
/// A number in the words the page puts into a text.
pub fn said(number: f64) -> String {
    let size = number.abs();
    if size == 0. {
        return "0".into();
    }
    if (1e-6..1e21).contains(&size) {
        return format!("{number}");
    }
    if !number.is_finite() {
        return if number.is_nan() {
            "NaN"
        } else if number > 0. {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into();
    }
    let text = format!("{number:e}");
    match text.split_once('e') {
        Some((digits, power)) if !power.starts_with('-') => format!("{digits}e+{power}"),
        _ => text,
    }
}
/// A number as JSON has it: without a point where there is nothing behind it.
pub fn number(value: f64) -> Value {
    if value.fract() == 0. && value.abs() < 9e15 {
        return (value as i64).into();
    }
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}
/// Any value as a text.
fn words(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => said(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => value.clone(),
        Value::Array(all) => {
            let all = all.iter().map(|one| {
                if one.is_null() {
                    String::new()
                } else {
                    words(one)
                }
            });
            all.collect::<Vec<_>>().join(",")
        }
        Value::Object(_) => "[object Object]".into(),
    }
}
fn read_number(value: &Value) -> f64 {
    match value {
        Value::Number(value) => value.as_f64().unwrap_or(f64::NAN),
        other => number_of(&words(other)),
    }
}
fn is_whole(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.
}
fn round(value: f64) -> f64 {
    let least = value.floor();
    if value - least >= 0.5 {
        least + 1.
    } else {
        least
    }
}
/// Two places behind the point, as amounts have them.
pub fn cents(value: f64) -> f64 {
    round(value * 100.) / 100.
}

// ------------------------------------------------------------------------------------------------ the way

pub fn in_order(sections: &[Section]) -> Vec<&Section> {
    let mut ordered: Vec<_> = sections.iter().collect();
    ordered.sort_by(|a, b| a.order.total_cmp(&b.order));
    ordered
}
/// The questions of a section in their order.
pub fn questions_of<'a>(section: &str, questions: &'a [Question]) -> Vec<&'a Question> {
    let of = questions
        .iter()
        .filter(|question| question.section_id == section);
    let mut of: Vec<_> = of.collect();
    of.sort_by(|a, b| a.order.total_cmp(&b.order));
    of
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The place of the section that comes next.
    To(usize),
    Submit,
}

/// Where a respondent goes from a section with what is answered. The last answered question whose choice leads
/// somewhere decides, and the section where none does.
pub fn after(ordered: &[&Section], at: usize, questions: &[&Question], answers: &Answers) -> Step {
    let mut sorted = questions.to_vec();
    sorted.sort_by(|a, b| a.order.total_cmp(&b.order));
    let mut chosen: Option<&Target> = None;
    for question in sorted {
        if !matches!(question.sort, Sort::MultipleChoice | Sort::Dropdown) {
            continue;
        }
        let said = answers
            .get(&question.id)
            .and_then(Value::as_str)
            .map(trimmed);
        let Some(said) = said.filter(|said| !said.is_empty()) else {
            continue;
        };
        let options = question.options.iter().flatten();
        let mut found = options.filter(|option| option.label == said || option.id == said);
        if let Some(branch) = found.next().and_then(|option| option.branch.as_ref()) {
            chosen = Some(branch);
        }
    }
    let target = chosen.or_else(|| ordered.get(at).map(|section| &section.next_action));
    match target.map(|target| (target.kind.as_str(), target.section_id.as_deref())) {
        Some(("submit", _)) => Step::Submit,
        Some(("goto", to)) => {
            let to = ordered
                .iter()
                .position(|section| Some(section.id.as_str()) == to);
            to.map_or(Step::Submit, Step::To)
        }
        _ if at + 1 >= ordered.len() => Step::Submit,
        _ => Step::To(at + 1),
    }
}

/// The whole way from the first section on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    /// The ids of its sections.
    pub sections: Vec<String>,
    /// The ids of the questions somebody is asked who goes it.
    pub questions: HashSet<String>,
    /// It leads round and round.
    pub circles: bool,
}
pub fn way(sections: &[Section], questions: &[Question], answers: &Answers) -> Way {
    let ordered = in_order(sections);
    let mut way = Way::default();
    let mut at = 0;
    while let Some(section) = ordered.get(at) {
        if way.sections.contains(&section.id) {
            way.circles = true;
            break;
        }
        way.sections.push(section.id.clone());
        let of = questions_of(&section.id, questions);
        way.questions
            .extend(of.iter().map(|question| question.id.clone()));
        match after(&ordered, at, &of, answers) {
            Step::To(next) => at = next,
            Step::Submit => break,
        }
    }
    way
}

// ------------------------------------------------------------------------------------------------ the check

/// Something that is wrong with an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// The id of the question, or of what is no question of the form.
    pub question: String,
    /// The end of the text's id, and none where the owner of the form wrote the text.
    kind: Option<&'static str>,
    given: Vec<(&'static str, String)>,
}
impl Issue {
    /// What the server wrote.
    pub fn written(question: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            question: question.into(),
            kind: None,
            given: vec![("", text.into())],
        }
    }
    /// Half of a day and a time was given. The page's field gives nothing then, and cannot say why.
    pub fn half(question: &Question) -> Self {
        Self {
            question: question.id.clone(),
            kind: Some("moment"),
            given: vec![("field", question.title.clone())],
        }
    }
    pub fn text(&self, cx: &App) -> SharedString {
        self.text_in(cx.language())
    }
    pub fn text_in(&self, language: Language) -> SharedString {
        let Some(kind) = self.kind else {
            return self
                .given
                .first()
                .map(|(_, text)| text.clone())
                .unwrap_or_default()
                .into();
        };
        let given: Vec<_> = self
            .given
            .iter()
            .map(|(name, text)| (*name, Given::from(text)))
            .collect();
        language.text_with(&format!("forms.valid.{kind}"), &given)
    }
}

/// Whether nothing was answered.
pub fn is_empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => trimmed(text).is_empty(),
        Some(Value::Array(all)) => all.is_empty(),
        Some(Value::Object(object)) => {
            if let Some(Value::Array(rows)) = object.get("rows") {
                return rows.is_empty();
            }
            match object.get("amount") {
                Some(amount) => !amount.is_number(),
                None => object.is_empty(),
            }
        }
        Some(_) => false,
    }
}

/// Whether a text is an address of mail. So is every one the page takes for one.
pub fn is_email(text: &str) -> bool {
    let fits = |text: &str| {
        !text.is_empty() && !text.chars().any(|letter| is_space(letter) || letter == '@')
    };
    text.split_once('@').is_some_and(|(name, place)| {
        let mut dots = place.match_indices('.');
        fits(name) && fits(place) && dots.any(|(at, _)| at > 0 && length(&place[at + 1..]) >= 2)
    })
}
fn is_phone(text: &str) -> bool {
    let rest = text.strip_prefix('+').unwrap_or(text);
    let fits =
        |letter: char| letter.is_ascii_digit() || is_space(letter) || "().-".contains(letter);
    (6..=24).contains(&length(rest)) && rest.chars().all(fits)
}
/// `YYYY-MM-DD`, and a time behind it.
fn is_date(text: &str) -> bool {
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}(?:[T ][0-9]{2}:[0-9]{2}(?::[0-9]{2})?)?$")
            .expect("it is an expression")
    });
    DATE.is_match(text)
}
/// `HH:MM`, and seconds behind it.
pub fn is_time(text: &str) -> bool {
    static TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([01][0-9]|2[0-3]):([0-5][0-9])(?::([0-5][0-9]))?$")
            .expect("it is an expression")
    });
    TIME.is_match(text)
}

/// What is found while one answer is checked.
struct Found<'a> {
    question: &'a Question,
    issues: Vec<Issue>,
}
impl Found<'_> {
    /// `given` is what the text takes besides the question's title.
    fn say(&mut self, kind: &'static str, given: &[(&'static str, String)]) {
        let mut all = vec![("field", self.question.title.clone())];
        all.extend(given.iter().cloned());
        self.issues.push(Issue {
            question: self.question.id.clone(),
            kind: Some(kind),
            given: all,
        });
    }
    /// Whether a text is as the owner of the form wants it.
    fn fits(&mut self, text: &str) {
        let Some(rules) = &self.question.validation else {
            return;
        };
        let Some(wanted) = rules
            .pattern
            .as_deref()
            .filter(|pattern| !pattern.is_empty())
        else {
            return;
        };
        let wrong = match pattern(wanted) {
            Ok(wanted) => length(text) > LONGEST_TESTED || !wanted.is_match(text),
            // An expression that the server does not read either cannot be kept in a form. One that only this program
            // does not read is left to the server.
            Err(_) => false,
        };
        if !wrong {
            return;
        }
        match rules
            .pattern_message
            .as_ref()
            .filter(|text| !text.is_empty())
        {
            Some(text) => self
                .issues
                .push(Issue::written(self.question.id.clone(), text.clone())),
            None => self.say("pattern", &[]),
        }
    }
}

/// The columns of a question about rows, where its owner named none.
pub fn columns() -> Vec<Column> {
    let column = |id: &str, label: &str, sort: &str, required| Column {
        id: id.into(),
        label: label.into(),
        sort: sort.into(),
        required: Some(required),
        ..Column::default()
    };
    vec![
        column("description", "Description", "text", true),
        column("quantity", "Quantity", "number", true),
        column("unitPrice", "Unit price", "currency", true),
        column("amount", "Amount", "currency", false),
    ]
}
/// The columns that are multiplied, and the one of what comes out.
pub fn sums(question: &Question) -> (&str, &str, &str) {
    (
        question
            .line_item_quantity_column
            .as_deref()
            .unwrap_or("quantity"),
        question
            .line_item_unit_price_column
            .as_deref()
            .unwrap_or("unitPrice"),
        question
            .line_item_amount_column
            .as_deref()
            .unwrap_or("amount"),
    )
}

/// Checks the answer to one question, and says what is kept of it.
pub fn check(question: &Question, raw: Option<&Value>) -> (Value, Vec<Issue>) {
    let mut found = Found {
        question,
        issues: vec![],
    };
    let value = match raw {
        Some(raw) if !is_empty(Some(raw)) => checked(&mut found, raw),
        _ => {
            if question.required {
                found.say("required", &[]);
            }
            Value::Null
        }
    };
    (value, found.issues)
}

fn checked(found: &mut Found, raw: &Value) -> Value {
    let question = found.question;
    let none = Default::default();
    let rules = question.validation.as_ref().unwrap_or(&none);
    let options = question.options.as_deref().unwrap_or_default();
    let option = |text: &str| {
        options
            .iter()
            .find(|one| one.label == text || one.id == text)
    };
    let others = question.allow_other == Some(true);
    let text = raw.as_str().map(trimmed);
    match &question.sort {
        Sort::ShortAnswer | Sort::Paragraph => {
            let Some(text) = text else {
                found.say("text", &[]);
                return Value::Null;
            };
            let usual = if question.sort == Sort::ShortAnswer {
                1000
            } else {
                20_000
            };
            let most = rules.max_length.unwrap_or(usual);
            if let Some(least) = rules
                .min_length
                .filter(|least| length(text) < *least as usize)
            {
                found.say("minLength", &[("minLength", least.to_string())]);
            }
            if length(text) > most as usize {
                found.say("maxLength", &[("maxLen", most.to_string())]);
            }
            match rules.format.as_deref() {
                Some("email") if !is_email(text) => found.say("email", &[]),
                Some("url") if !crate::said::safe(text) => found.say("url", &[]),
                _ => {}
            }
            found.fits(text);
            text.into()
        }
        Sort::MultipleChoice | Sort::Dropdown => {
            let Some(text) = text else {
                found.say("single", &[]);
                return Value::Null;
            };
            let matched = option(text);
            if !options.is_empty() && matched.is_none() && !others {
                let allowed: Vec<_> = options.iter().map(|one| one.label.as_str()).collect();
                found.say(
                    "invalidChoice",
                    &[("text", text.into()), ("allowed", allowed.join(", "))],
                );
            } else if matched.is_none() && length(text) > LONGEST_OTHER {
                found.say("other", &[("maxLength", LONGEST_OTHER.to_string())]);
            }
            matched.map_or(text, |one| &one.label).into()
        }
        Sort::Checkboxes => {
            let one = [raw.clone()];
            let list = raw.as_array().map_or(one.as_slice(), Vec::as_slice);
            let Some(list) = list.iter().map(Value::as_str).collect::<Option<Vec<_>>>() else {
                found.say("multiple", &[]);
                return Value::Null;
            };
            let mut kept: Vec<String> = vec![];
            for text in list
                .into_iter()
                .map(trimmed)
                .filter(|text| !text.is_empty())
            {
                let matched = option(text);
                if !options.is_empty() && matched.is_none() && !others {
                    found.say("invalidOption", &[("text", text.into())]);
                    continue;
                }
                if matched.is_none() && length(text) > LONGEST_OTHER {
                    found.say("other", &[("maxLength", LONGEST_OTHER.to_string())]);
                    continue;
                }
                let label = matched.map_or(text, |one| &one.label);
                if !kept.iter().any(|one| one == label) {
                    kept.push(label.to_owned());
                }
            }
            if question.required && kept.is_empty() {
                found.say("required", &[]);
            }
            if let Some(least) = rules
                .min_selected
                .filter(|least| kept.len() < *least as usize)
            {
                found.say("minSelected", &[("minSelected", least.to_string())]);
            }
            if let Some(most) = rules
                .max_selected
                .filter(|most| kept.len() > *most as usize)
            {
                found.say("maxSelected", &[("maxSelected", most.to_string())]);
            }
            kept.into()
        }
        Sort::LinearScale => {
            let value = read_number(raw);
            let (least, most) = scale(question);
            if !is_whole(value) || value < least || value > most {
                found.say("range", &[("min", said(least)), ("max", said(most))]);
            }
            number(value)
        }
        Sort::Rating => {
            let value = read_number(raw);
            let most = stars(question);
            if !is_whole(value) || value < 1. || value > most {
                found.say("rating", &[("max", said(most))]);
            }
            number(value)
        }
        Sort::Number => {
            let value = read_number(raw);
            if !value.is_finite() {
                found.say("number", &[]);
                return Value::Null;
            }
            if rules.integer_only == Some(true) && !is_whole(value) {
                found.say("integer", &[]);
            }
            if let Some(least) = rules.min.filter(|least| value < *least) {
                found.say("min", &[("min", said(least))]);
            }
            if let Some(most) = rules.max.filter(|most| value > *most) {
                found.say("max", &[("max", said(most))]);
            }
            number(value)
        }
        Sort::Currency => {
            let mut currency = question
                .currency_code
                .clone()
                .unwrap_or_else(|| CURRENCY.into());
            let amount = match raw.get("amount") {
                Some(amount) => {
                    let named = raw["currency"]
                        .as_str()
                        .map(trimmed)
                        .filter(|code| !code.is_empty());
                    if let Some(named) = named {
                        currency = named.to_uppercase();
                    }
                    read_number(amount)
                }
                None => read_number(raw),
            };
            if !amount.is_finite() {
                found.say("money", &[]);
                return Value::Null;
            }
            if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
                found.say("currency", &[]);
            }
            let wanted = question
                .currency_code
                .as_ref()
                .filter(|code| !code.is_empty());
            if let Some(wanted) = wanted
                .map(|code| code.to_uppercase())
                .filter(|code| *code != currency)
            {
                found.say("currencyCode", &[("currency", wanted)]);
            }
            if let Some(least) = rules.min.filter(|least| amount < *least) {
                let kind = if amount < 0. && least == 0. {
                    "negative"
                } else {
                    "amountMin"
                };
                found.say(kind, &[("min", said(least))]);
            }
            if let Some(most) = rules.max.filter(|most| amount > *most) {
                found.say("amountMax", &[("max", said(most))]);
            }
            json!({ "amount": number(cents(amount)), "currency": currency })
        }
        Sort::Email => {
            let Some(text) = text.filter(|text| is_email(text)) else {
                found.say("email", &[]);
                return Value::Null;
            };
            let text = text.to_lowercase();
            found.fits(&text);
            text.into()
        }
        Sort::Phone => {
            let Some(text) = text.filter(|text| is_phone(text)) else {
                found.say("phone", &[]);
                return Value::Null;
            };
            found.fits(text);
            text.into()
        }
        Sort::Date => match text.filter(|text| is_date(text)) {
            Some(text) => text.into(),
            None => {
                found.say("date", &[]);
                Value::Null
            }
        },
        Sort::Time => match text.filter(|text| is_time(text)) {
            Some(text) => text.into(),
            None => {
                found.say("time", &[]);
                Value::Null
            }
        },
        Sort::MultipleChoiceGrid | Sort::CheckboxGrid => grid(found, raw),
        Sort::FileUpload => files(found, raw),
        Sort::Person | Sort::Department => match text {
            Some(text) if !text.is_empty() => text.into(),
            _ => {
                found.say("reference", &[("type", question.sort.word().to_owned())]);
                Value::Null
            }
        },
        Sort::LineItems => lines(found, raw),
        Sort::Other(_) => raw.clone(),
    }
}

/// The least and the most of a scale.
pub fn scale(question: &Question) -> (f64, f64) {
    let rules = question.validation.as_ref();
    let least = question
        .scale_min
        .map(f64::from)
        .or(rules.and_then(|rules| rules.min));
    let most = question
        .scale_max
        .map(f64::from)
        .or(rules.and_then(|rules| rules.max));
    (least.unwrap_or(1.), most.unwrap_or(5.))
}
/// How many stars a rating has.
pub fn stars(question: &Question) -> f64 {
    let rules = question.validation.as_ref();
    let most = question
        .rating_max
        .map(f64::from)
        .or(rules.and_then(|rules| rules.max));
    most.unwrap_or(5.)
}

fn grid(found: &mut Found, raw: &Value) -> Value {
    let question = found.question;
    let one = question.sort == Sort::MultipleChoiceGrid;
    let Some(answers) = raw.as_object() else {
        found.say(if one { "singleGrid" } else { "multiGrid" }, &[]);
        return Value::Null;
    };
    let rows = question.grid_rows.as_deref().unwrap_or_default();
    let columns = question.grid_columns.as_deref().unwrap_or_default();
    let mut out = Map::new();
    for (key, said) in answers {
        let Some(row) = rows.iter().find(|row| row.id == *key || row.label == *key) else {
            found.say("unknownRow", &[("rowKey", key.clone())]);
            continue;
        };
        let column = |found: &mut Found, name: &str| {
            let column = columns
                .iter()
                .find(|column| column.id == name || column.label == name);
            if column.is_none() {
                found.say(
                    "unknownColumn",
                    &[("row", row.label.clone()), ("column", name.to_owned())],
                );
            }
            column.map(|column| column.label.clone())
        };
        if one {
            let Some(name) = said.as_str() else {
                found.say("oneColumn", &[("row", row.label.clone())]);
                continue;
            };
            if let Some(label) = column(found, name) {
                out.insert(row.label.clone(), label.into());
            }
            continue;
        }
        let single = [said.clone()];
        let names = said.as_array().map_or(single.as_slice(), Vec::as_slice);
        let mut chosen: Vec<String> = vec![];
        for name in names.iter().filter_map(Value::as_str) {
            if let Some(label) = column(found, name).filter(|label| !chosen.contains(label)) {
                chosen.push(label);
            }
        }
        if !chosen.is_empty() {
            out.insert(row.label.clone(), chosen.into());
        }
    }
    let each = question
        .validation
        .as_ref()
        .and_then(|rules| rules.require_one_per_row)
        == Some(true);
    if (each || question.required) && rows.iter().any(|row| !out.contains_key(&row.label)) {
        found.say(
            if one {
                "rowRequired"
            } else {
                "selectionRequired"
            },
            &[],
        );
    }
    out.into()
}

/// The end of a file's name, in small letters, as the kinds of files are told apart. All of a name without a point.
pub fn ending(name: &str) -> String {
    name.rsplit('.').next().unwrap_or_default().to_lowercase()
}
fn files(found: &mut Found, raw: &Value) -> Value {
    let Some(files) = raw.as_array() else {
        found.say("files", &[]);
        return Value::Null;
    };
    let rules = found.question.validation.clone().unwrap_or_default();
    let most = rules.max_files.unwrap_or(FILES);
    if files.len() > most as usize {
        found.say("maxFiles", &[("maxFiles", most.to_string())]);
    }
    let allowed: Vec<_> = rules.allowed_extensions.unwrap_or_default();
    let allowed: Vec<_> = allowed
        .iter()
        .map(|one| {
            let one = one.to_lowercase();
            one.strip_prefix('.').map_or(one.clone(), str::to_owned)
        })
        .collect();
    let mut kept = vec![];
    for file in files {
        let (Some(name), true) = (file["fileName"].as_str(), file["driveFileId"].is_string())
        else {
            found.say("fileReference", &[]);
            continue;
        };
        let ending = ending(name);
        if !allowed.is_empty() && !allowed.contains(&ending) {
            found.say("extension", &[("ext", ending)]);
            continue;
        }
        let size = file["sizeBytes"].as_f64().unwrap_or_default();
        if let Some(most) = rules
            .max_file_size_mb
            .filter(|most| size > most * 1024. * 1024.)
        {
            let given = vec![("file", name.to_owned()), ("maxFileSizeMb", said(most))];
            found.issues.push(Issue {
                question: found.question.id.clone(),
                kind: Some("size"),
                given,
            });
            continue;
        }
        kept.push(file.clone());
    }
    kept.into()
}

fn lines(found: &mut Found, raw: &Value) -> Value {
    let question = found.question;
    let Some(rows) = raw.as_array().or_else(|| raw["rows"].as_array()) else {
        found.say("rows", &[]);
        return Value::Null;
    };
    let rules = question.validation.clone().unwrap_or_default();
    let least = rules.min_rows.unwrap_or(u32::from(question.required));
    let most = rules.max_rows.unwrap_or(100);
    if rows.len() < least as usize {
        found.say("minRows", &[("minRows", least.to_string())]);
    }
    if rows.len() > most as usize {
        found.say("maxRows", &[("maxRows", most.to_string())]);
    }
    let own = question
        .line_item_columns
        .clone()
        .filter(|columns| !columns.is_empty());
    let columns = own.unwrap_or_else(columns);
    let (quantity, price, amount) = sums(question);
    let has = |id: &str| columns.iter().any(|column| column.id == id);
    let multiplies = has(quantity) && has(price);
    let mut kept = vec![];
    let mut total = 0.;
    for (at, row) in rows.iter().enumerate() {
        let line = ("index", (at + 1).to_string());
        let Some(row) = row.as_object() else {
            found.issues.push(Issue {
                question: question.id.clone(),
                kind: Some("row"),
                given: vec![line],
            });
            continue;
        };
        let mut out = Map::new();
        for column in &columns {
            // What is multiplied here is not taken from whoever answers.
            if column.id == amount && multiplies {
                continue;
            }
            let mut say = |kind: &'static str, more: Option<(&'static str, f64)>| {
                let mut given = vec![line.clone(), ("column", column.label.clone())];
                given.extend(more.map(|(name, number)| (name, said(number))));
                found.issues.push(Issue {
                    question: question.id.clone(),
                    kind: Some(kind),
                    given,
                });
            };
            let cell = row
                .get(&column.id)
                .filter(|cell| !cell.is_null() && cell.as_str() != Some(""));
            let Some(cell) = cell else {
                if column.required == Some(true) {
                    say("cellRequired", None);
                }
                continue;
            };
            if !matches!(column.sort.as_str(), "number" | "currency") {
                let text: Vec<u16> = trimmed(&words(cell)).encode_utf16().take(500).collect();
                out.insert(column.id.clone(), String::from_utf16_lossy(&text).into());
                continue;
            }
            let value = read_number(cell);
            if !value.is_finite() {
                say("cellNumber", None);
            } else if value < 0. && column.min.is_none_or(|least| least >= 0.) {
                say("cellNegative", None);
            } else if let Some(least) = column.min.filter(|least| value < *least) {
                say("cellMin", Some(("min", least)));
            } else if let Some(most) = column.max.filter(|most| value > *most) {
                say("cellMax", Some(("max", most)));
            } else {
                out.insert(column.id.clone(), number(cents(value)));
            }
        }
        let value = |id: &str| out.get(id).and_then(Value::as_f64);
        let mut sum = 0.;
        if let (true, Some(count), Some(each)) = (multiplies, value(quantity), value(price)) {
            sum = cents(count * each);
            out.insert(amount.to_owned(), number(sum));
        } else if let Some(own) = value(amount) {
            sum = own;
        }
        total = cents(total + sum);
        kept.push(Value::Object(out));
    }
    if let Some(least) = rules.min.filter(|least| total < *least) {
        found.say("totalMin", &[("min", said(least))]);
    }
    if let Some(most) = rules.max.filter(|most| total > *most) {
        found.say("totalMax", &[("max", said(most))]);
    }
    let mut out = json!({ "rows": kept, "total": number(total) });
    if let Some(currency) = question
        .line_item_currency
        .as_ref()
        .filter(|code| !code.is_empty())
    {
        out["currency"] = currency.clone().into();
    }
    out
}

/// Rows with what each comes to and the total, while they are written: an amount that cannot be read counts nothing.
pub fn added_up(question: &Question, rows: Vec<Map<String, Value>>) -> Value {
    let (quantity, price, amount) = sums(question);
    let mut total = 0.;
    let rows: Vec<_> = rows
        .into_iter()
        .map(|mut row| {
            let value = |id: &str| row.get(id).map_or(0., read_number);
            let sum = cents(value(quantity) * value(price));
            let sum = if sum.is_finite() { sum } else { 0. };
            total = cents(total + sum);
            row.insert(amount.to_owned(), number(sum));
            row
        })
        .collect();
    let mut out = json!({ "rows": rows, "total": number(total) });
    if let Some(currency) = question
        .line_item_currency
        .as_ref()
        .filter(|code| !code.is_empty())
    {
        out["currency"] = currency.clone().into();
    }
    out
}

/// Checks everything that is answered on the way through a form, and says what is kept. Answers to questions that the
/// way leaves out are an issue too, as the server refuses them: see [`on_the_way`].
pub fn check_all(
    questions: &[Question],
    asked: &HashSet<String>,
    answers: &Answers,
) -> (Answers, Vec<Issue>) {
    let mut issues = vec![];
    for (id, value) in answers {
        let Some(question) = questions.iter().find(|question| question.id == *id) else {
            let given = vec![("key", id.clone())];
            issues.push(Issue {
                question: id.clone(),
                kind: Some("unknown"),
                given,
            });
            continue;
        };
        if !asked.contains(id) && !is_empty(Some(value)) {
            let given = vec![("field", question.title.clone())];
            issues.push(Issue {
                question: id.clone(),
                kind: Some("skipped"),
                given,
            });
        }
    }
    let mut kept = Answers::new();
    for question in questions
        .iter()
        .filter(|question| asked.contains(&question.id))
    {
        let (value, found) = check(question, answers.get(&question.id));
        issues.extend(found);
        if !is_empty(Some(&value)) {
            kept.insert(question.id.clone(), value);
        }
    }
    (kept, issues)
}
/// The answers that count: those to questions somebody is asked who goes this way. What was answered in a section that
/// is passed over now stays with the person, for when they change their mind.
pub fn on_the_way(asked: &HashSet<String>, answers: &Answers) -> Answers {
    let answers = answers
        .iter()
        .filter(|(id, value)| asked.contains(*id) && !is_empty(Some(value)));
    answers
        .map(|(id, value)| (id.clone(), value.clone()))
        .collect()
}

// ------------------------------------------------------------------------------------------------ prefill

/// What no link fills in, whatever questions a form has.
const FORBIDDEN: [&str; 13] = [
    "respondentUserId",
    "dedupHash",
    "role",
    "permissions",
    "audience",
    "score",
    "scoreEarned",
    "scorePossible",
    "gradeStatus",
    "total",
    "baseFileId",
    "baseRecordId",
    "status",
];

/// The questions a link may answer: those its owner named, and all but files and rows where they named none.
pub fn prefillable<'a>(
    questions: &'a [Question],
    named: Option<&'a [String]>,
) -> impl Iterator<Item = &'a Question> {
    questions.iter().filter(move |question| {
        !matches!(question.sort, Sort::FileUpload | Sort::LineItems)
            && named.is_none_or(|named| named.contains(&question.id))
            && !FORBIDDEN.contains(&question.id.as_str())
    })
}
/// The answers a link carries, `q.<question>=…`. Whatever else stands in it is passed over.
pub fn filled_in(
    questions: &[Question],
    named: Option<&[String]>,
    query: &[(String, String)],
) -> Answers {
    let mut answers = Answers::new();
    for question in prefillable(questions, named) {
        let named = query.iter().filter(|(name, _)| {
            !FORBIDDEN.contains(&name.as_str())
                && name.strip_prefix("q.").unwrap_or(name) == question.id
        });
        let values: Vec<_> = named.map(|(_, value)| value.as_str()).collect();
        let Some(first) = values.first() else {
            continue;
        };
        let answer = match question.sort {
            Sort::Checkboxes => {
                let all = values
                    .iter()
                    .map(|value| trimmed(value))
                    .filter(|value| !value.is_empty());
                Some(all.collect::<Vec<_>>().into())
            }
            Sort::Number | Sort::LinearScale | Sort::Rating | Sort::Currency => {
                Some(number_of(first))
                    .filter(|value| value.is_finite())
                    .map(|value| {
                        if question.sort != Sort::Currency {
                            return number(value);
                        }
                        let currency = question.currency_code.as_deref().unwrap_or(CURRENCY);
                        json!({ "amount": number(value), "currency": currency })
                    })
            }
            _ => Some(trimmed(first))
                .filter(|value| !value.is_empty())
                .map(Value::from),
        };
        if let Some(answer) = answer {
            answers.insert(question.id.clone(), answer);
        }
    }
    answers
}

// ------------------------------------------------------------------------------------------------ shuffled

/// Puts things in another order, the same for the same key, as the page does: a page and a client that show the same
/// person the same form show the same order.
pub fn shuffled<T: Clone>(items: &[T], key: &str) -> Vec<T> {
    let mut out = items.to_vec();
    let mut hash: u32 = 2_166_136_261;
    for unit in key.encode_utf16() {
        hash = (hash ^ u32::from(unit)).wrapping_mul(16_777_619);
    }
    let mut state = if hash == 0 { 1 } else { hash };
    let mut next = || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut x = state;
        x = (x ^ (x >> 15)).wrapping_mul(x | 1);
        x ^= x.wrapping_add((x ^ (x >> 7)).wrapping_mul(x | 61));
        f64::from(x ^ (x >> 14)) / 4_294_967_296.
    };
    for at in (1..out.len()).rev() {
        out.swap(at, (next() * (at + 1) as f64) as usize);
    }
    out
}
/// The questions of a section as this respondent sees them.
pub fn shown<'a>(form: &'a Asked, section: &Section, seed: u32) -> Vec<&'a Question> {
    let ordered = questions_of(&section.id, &form.questions);
    if !form.shuffle_questions {
        return ordered;
    }
    shuffled(&ordered, &format!("{}:{}:{seed}", form.id, section.id))
}
/// The choices of a question as this respondent sees them.
pub fn choices<'a>(form: &str, question: &'a Question, seed: u32) -> Vec<&'a crate::model::Choice> {
    let options: Vec<_> = question.options.iter().flatten().collect();
    if question.shuffle_options != Some(true) {
        return options;
    }
    shuffled(&options, &format!("{form}:{}:opts:{seed}", question.id))
}

// ------------------------------------------------------------------------------------------------ files

/// The kinds of files a question may allow, each with its endings. The texts are `forms.builder.uploadType.…`.
pub const KINDS: [(&str, &[&str]); 8] = [
    ("document", &["doc", "docx", "odt", "rtf", "txt", "md"]),
    ("presentation", &["ppt", "pptx", "odp", "key"]),
    ("spreadsheet", &["xls", "xlsx", "ods", "csv", "tsv"]),
    ("drawing", &["svg", "drawio", "ai", "eps", "psd"]),
    ("pdf", &["pdf"]),
    (
        "image",
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "tif", "tiff",
        ],
    ),
    ("video", &["mp4", "mov", "webm", "avi", "mkv", "m4v"]),
    ("audio", &["mp3", "wav", "m4a", "ogg", "flac", "aac"]),
];
/// Endings without their points, in small letters, each once.
pub fn endings(allowed: Option<&[String]>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for one in allowed.unwrap_or_default() {
        let one = trimmed(one).to_lowercase();
        let one = one.strip_prefix('.').unwrap_or(&one).to_owned();
        if !one.is_empty() && !out.contains(&one) {
            out.push(one);
        }
    }
    out
}
/// The kinds that some of these endings belong to.
pub fn kinds(allowed: Option<&[String]>) -> Vec<&'static str> {
    let allowed = endings(allowed);
    let kinds = KINDS.iter().filter(|(_, endings)| {
        endings
            .iter()
            .any(|one| allowed.iter().any(|allowed| allowed == one))
    });
    kinds.map(|(id, _)| *id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// What the page's own code answered: `tests/engine.mjs` writes it.
    #[derive(Deserialize)]
    struct Vectors {
        /// The questions that a link fills in.
        asked: Vec<Question>,
        patterns: Vec<PatternCase>,
        numbers: Vec<(String, Option<f64>)>,
        said: Vec<(f64, String)>,
        checks: Vec<CheckCase>,
        ways: Vec<WayCase>,
        forms: Vec<FormCase>,
        prefills: Vec<PrefillCase>,
        shuffles: Vec<(usize, String, Vec<usize>)>,
        endings: Vec<(Vec<String>, Vec<String>, Vec<String>)>,
    }
    #[derive(Deserialize)]
    struct PatternCase {
        pattern: String,
        accepted: bool,
        tries: Vec<(String, bool)>,
    }
    #[derive(Deserialize)]
    struct CheckCase {
        question: Question,
        answer: Option<Value>,
        value: Value,
        english: Vec<String>,
        chinese: Vec<String>,
    }
    #[derive(Deserialize)]
    struct WayCase {
        form: usize,
        answers: Answers,
        visited: Vec<String>,
        reachable: Vec<String>,
        circles: bool,
    }
    #[derive(Deserialize)]
    struct FormCase {
        sections: Vec<Section>,
        questions: Vec<Question>,
        checked: Vec<(Answers, Answers, Vec<String>)>,
    }
    #[derive(Deserialize)]
    struct PrefillCase {
        named: Option<Vec<String>>,
        query: Vec<(String, String)>,
        answers: Answers,
    }
    fn vectors() -> Vectors {
        let all = serde_json::from_str(include_str!("../tests/engine.json")).unwrap();
        serde_json::from_value(whole(all)).expect("the page wrote it")
    }
    /// A letter that a text repeats many times stands there once, with how many times it is.
    fn whole(value: Value) -> Value {
        match value {
            Value::String(text) => match text
                .strip_prefix('\u{1}')
                .and_then(|text| text.split_once(' '))
            {
                Some((times, letter)) => letter.repeat(times.parse().unwrap()).into(),
                None => text.into(),
            },
            Value::Array(all) => all.into_iter().map(whole).collect(),
            Value::Object(all) => Value::Object(
                all.into_iter()
                    .map(|(key, one)| (key, whole(one)))
                    .collect(),
            ),
            other => other,
        }
    }
    fn texts() {
        ows_ui::texts::add(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
        );
    }
    /// Numbers of JSON that say the same, whether or not one is written with a point.
    fn same(one: &Value, two: &Value) -> bool {
        match (one, two) {
            (Value::Number(one), Value::Number(two)) => one.as_f64() == two.as_f64(),
            (Value::Array(one), Value::Array(two)) => {
                one.len() == two.len() && one.iter().zip(two).all(|(one, two)| same(one, two))
            }
            (Value::Object(one), Value::Object(two)) => {
                one.len() == two.len()
                    && one
                        .iter()
                        .all(|(key, one)| two.get(key).is_some_and(|two| same(one, two)))
            }
            _ => one == two,
        }
    }
    fn sorted(mut texts: Vec<String>) -> Vec<String> {
        texts.sort();
        texts
    }

    #[test]
    fn answers_are_checked_as_the_page_checks_them() {
        texts();
        let mut seen = HashSet::new();
        for case in vectors().checks {
            let (value, issues) = check(&case.question, case.answer.as_ref());
            let about = format!("{:?} {:?}", case.question.sort, case.answer);
            seen.insert(case.question.sort.word().to_owned());
            assert!(
                same(&value, &case.value),
                "{about}: {value} for {}",
                case.value
            );
            for (language, wanted) in [
                (Language::English, case.english),
                (Language::Chinese, case.chinese),
            ] {
                let texts = issues
                    .iter()
                    .map(|issue| issue.text_in(language).to_string())
                    .collect();
                assert_eq!(sorted(texts), sorted(wanted), "{about}");
            }
        }
        assert_eq!(
            seen.len(),
            Sort::ALL.len(),
            "every kind of question is among them"
        );
    }
    #[test]
    fn a_form_is_walked_and_checked_as_on_the_page() {
        texts();
        let all = vectors();
        for case in &all.ways {
            let form = &all.forms[case.form];
            let way = way(&form.sections, &form.questions, &case.answers);
            assert_eq!(way.sections, case.visited, "{:?}", case.answers);
            assert_eq!(way.questions, case.reachable.iter().cloned().collect());
            assert_eq!(way.circles, case.circles);
        }
        for form in &all.forms {
            for (answers, kept, texts) in &form.checked {
                let way = way(&form.sections, &form.questions, answers);
                let (found, issues) = check_all(&form.questions, &way.questions, answers);
                assert!(same(&found.into(), &kept.clone().into()), "{answers:?}");
                let said = issues
                    .iter()
                    .map(|issue| issue.text_in(Language::English).to_string());
                assert_eq!(sorted(said.collect()), sorted(texts.clone()), "{answers:?}");
            }
        }
    }
    #[test]
    fn expressions_are_refused_as_on_the_page() {
        for case in vectors().patterns {
            let read = pattern(&case.pattern);
            match (&read, case.accepted) {
                (Err(pattern::Wrong::Unknown), _) => continue,
                (read, accepted) => {
                    assert_eq!(read.is_ok(), accepted, "{}: {read:?}", case.pattern)
                }
            }
            for (text, fits) in case.tries {
                assert_eq!(
                    read.as_ref().unwrap().is_match(&text),
                    fits,
                    "{} on {text:?}",
                    case.pattern
                );
            }
        }
    }
    #[test]
    fn numbers_are_read_and_written_as_on_the_page() {
        let all = vectors();
        for (text, value) in all.numbers {
            let read = number_of(&text);
            assert_eq!(read.is_finite().then_some(read), value, "{text:?}");
        }
        for (value, text) in all.said {
            assert_eq!(said(value), text);
        }
    }
    #[test]
    fn a_link_fills_in_what_it_may() {
        let all = vectors();
        for case in all.prefills {
            let answers = filled_in(&all.asked, case.named.as_deref(), &case.query);
            assert!(
                same(&answers.clone().into(), &case.answers.clone().into()),
                "{:?}: {answers:?}",
                case.query
            );
        }
    }
    #[test]
    fn the_order_is_the_page_s_and_files_are_told_apart_as_there() {
        let all = vectors();
        for (count, key, order) in all.shuffles {
            assert_eq!(
                shuffled(&(0..count).collect::<Vec<_>>(), &key),
                order,
                "{key}"
            );
        }
        for (allowed, clean, of) in all.endings {
            assert_eq!(endings(Some(&allowed)), clean);
            assert_eq!(kinds(Some(&allowed)), of);
        }
    }
}
