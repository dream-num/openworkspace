//! How a language writes its dates, times and numbers. The page has `Intl` for it; here are the same forms as patterns,
//! which `scripts/desktop-formats.ts` takes out of `Intl` into `formats.json`.

use crate::texts::Language;
use jiff::civil::{Date, Time, Weekday};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{LazyLock, RwLock},
};

/// A form of a date, by what it shows. In English:
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// `Dec 23, 2026`
    Dated,
    /// `Dec 23`
    Day,
    /// `December 23, 2026`
    LongDated,
    /// `December 23`
    LongDay,
    /// `Wednesday, December 23, 2026`
    WholeDated,
    /// `Wednesday, December 23`
    WholeDay,
    /// `Wed, Dec 23, 2026`
    WeekdayDated,
    /// `Wed, Dec 23`
    WeekdayDay,
    /// `December 2026`
    MonthOfYear,
    /// `Dec 2026`
    ShortMonthOfYear,
    /// `December`
    Month,
    /// `Dec`
    ShortMonth,
    /// `12/23/2026`
    Numbers,
    /// `12/23`
    DayNumbers,
}
impl Form {
    fn name(self) -> &'static str {
        match self {
            Self::Dated => "yMMMd",
            Self::Day => "MMMd",
            Self::LongDated => "yMMMMd",
            Self::LongDay => "MMMMd",
            Self::WholeDated => "yMMMMEEEEd",
            Self::WholeDay => "MMMMEEEEd",
            Self::WeekdayDated => "yMMMEd",
            Self::WeekdayDay => "MMMEd",
            Self::MonthOfYear => "yMMMM",
            Self::ShortMonthOfYear => "yMMM",
            Self::Month => "MMMM",
            Self::ShortMonth => "MMM",
            Self::Numbers => "yMd",
            Self::DayNumbers => "Md",
        }
    }
}

/// How wide the name of a day of the week is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wide {
    /// `Wednesday`
    Whole,
    /// `Wed`
    Short,
    /// `W`
    Letter,
}

/// How one language, or a region somebody chose, writes.
#[derive(Debug, Deserialize)]
pub struct Format {
    pub tag: String,
    calendar: String,
    digits: String,
    group: String,
    point: String,
    minus: String,
    /// How many figures a number has before its thousands stand apart: five in Spanish, where 1234 is written so.
    apart: usize,
    /// Whether the day has twice twelve hours.
    pub twelve: bool,
    /// The day the week begins with, from 1 for Monday.
    pub first: i8,
    beside: String,
    colon: String,
    /// An amount and one that is owed by its currency, and under no name for one written by its code.
    money: HashMap<String, [String; 2]>,
    percent: String,
    list: Between,
    names: HashMap<String, Vec<String>>,
    dates: HashMap<String, String>,
    times: HashMap<String, String>,
}

/// What stands between things that are named one after the other.
#[derive(Debug, Deserialize)]
struct Between {
    between: String,
    /// Between the last two of more than two.
    last: String,
    /// Between two alone.
    pair: String,
}

static ALL: LazyLock<HashMap<String, Format>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../formats.json")).expect("formats"));

/// The format of a language, or of English for one the client does not have.
pub fn of(tag: &str) -> &'static Format {
    ALL.get(tag).unwrap_or_else(|| &ALL["en-US"])
}
/// The format of any region a person can name: `de-AT` writes as German does, as far as the client knows.
pub fn nearest(tag: &str) -> &'static Format {
    ALL.get(tag).unwrap_or_else(|| {
        let language = tag.split('-').next().unwrap_or_default();
        match language {
            // Everybody but those who write as in the United States.
            "en" => &ALL["en-GB"],
            _ => Language::known(tag).map_or_else(|| of(tag), |language| of(language.tag())),
        }
    })
}

/// How the person who is here reads numbers. A number stands in texts and drawings that know nothing of a person.
static NUMBERS: RwLock<Option<&'static Format>> = RwLock::new(None);
/// Numbers are written so from here on.
pub fn count_in(format: &'static Format) {
    *NUMBERS.write().unwrap() = Some(format);
}
pub fn numbers() -> &'static Format {
    NUMBERS.read().unwrap().unwrap_or_else(|| of("en-US"))
}

impl Format {
    pub fn date(&self, date: Date, form: Form) -> String {
        self.fill(&self.dates[form.name()], date, Time::midnight())
    }
    /// The day alone, in the language's own calendar and figures.
    pub fn day(&self, date: Date) -> String {
        self.fill("{d}", date, Time::midnight())
    }
    /// `9:46 PM` or `21:46`, as the person counts the hours. An hour of one figure has it alone.
    pub fn time(&self, time: Time, twelve: bool) -> String {
        if twelve {
            self.fill(&self.times["hm"], Date::ZERO, time)
        } else {
            self.figures(&format!(
                "{}{}{:02}",
                time.hour(),
                self.colon,
                time.minute()
            ))
        }
    }
    /// The same with two figures for each hour of a day of 24, as a span of time and an exact time have it.
    pub fn even_time(&self, time: Time, twelve: bool) -> String {
        if twelve {
            return self.time(time, true);
        }
        self.figures(&format!(
            "{:02}{}{:02}",
            time.hour(),
            self.colon,
            time.minute()
        ))
    }
    /// `9:46:05 PM`, `21:46:05`.
    pub fn exact_time(&self, time: Time, twelve: bool) -> String {
        if twelve {
            return self.fill(&self.times["hms"], Date::ZERO, time);
        }
        let seconds = format!("{}{:02}", self.colon, time.second());
        self.even_time(time, false) + &self.figures(&seconds)
    }
    /// An hour beside a day's grid: `9 AM`, `09:00`.
    pub fn hour(&self, hour: i8, twelve: bool) -> String {
        let time = Time::constant(hour, 0, 0, 0);
        match twelve {
            true => self.fill(&self.times["h"], Date::ZERO, time),
            false => self.even_time(time, false),
        }
    }
    /// The half of the day in this language, by which two times of the same half are told apart from others.
    pub fn half(&self, time: Time) -> &str {
        &self.names["a"][usize::from(time.hour() >= 12)]
    }
    /// A date with its time: `Dec 23, 2026, 9:46 PM`. Vietnamese says the time first.
    pub fn beside(&self, date: &str, time: &str) -> String {
        self.beside.replace("{date}", date).replace("{time}", time)
    }
    /// Two times of the same half of the day say it once: `9:30 \u{2013} 10:30 AM`.
    pub fn times(&self, start: Time, end: Time, twelve: bool) -> String {
        let (from, to) = (self.even_time(start, twelve), self.even_time(end, twelve));
        let half = self.half(start);
        if !twelve || half != self.half(end) {
            return format!("{from} \u{2013} {to}");
        }
        // Where the half stands before the hour, as in Japanese, the first time has it.
        let alone = |time: &str| time.replacen(half, "", 1).trim().to_owned();
        if from.starts_with(half) {
            format!("{from} \u{2013} {}", alone(&to))
        } else {
            format!("{} \u{2013} {to}", alone(&from))
        }
    }
    pub fn weekday(&self, day: Weekday, wide: Wide) -> &str {
        let form = match wide {
            Wide::Whole => "cccc",
            Wide::Short => "ccc",
            Wide::Letter => "ccccc",
        };
        &self.names[form][day.to_monday_zero_offset() as usize]
    }

    fn fill(&self, pattern: &str, date: Date, time: Time) -> String {
        let (year, month, day) = match self.calendar.as_str() {
            "persian" => persian(date),
            _ => (date.year().into(), date.month().into(), date.day().into()),
        };
        let hour = i32::from(time.hour() + 11) % 12 + 1;
        let mut out = String::with_capacity(pattern.len());
        let mut rest = pattern;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, next) = after.split_once('}').expect("a pattern closes its braces");
            out.push_str(before);
            rest = next;
            let number = |value: i32| self.figures(&format!("{value:0width$}", width = name.len()));
            match name {
                "y" => out.push_str(&self.figures(&year.to_string())),
                "M" | "MM" => out.push_str(&number(month)),
                "d" | "dd" => out.push_str(&number(day)),
                "h" => out.push_str(&number(hour)),
                "mm" => out.push_str(&number(time.minute().into())),
                "ss" => out.push_str(&number(time.second().into())),
                "a" => out.push_str(self.half(time)),
                _ if name.starts_with('E') => {
                    let day = date.weekday().to_monday_zero_offset();
                    out.push_str(&self.names[name][day as usize]);
                }
                _ => out.push_str(&self.names[name][month as usize - 1]),
            }
        }
        out + rest
    }

    /// The same number in the language's own figures.
    fn figures(&self, text: &str) -> String {
        if self.digits.starts_with('0') {
            return text.to_owned();
        }
        let own: Vec<char> = self.digits.chars().collect();
        let figure = |letter: char| letter.to_digit(10).map_or(letter, |at| own[at as usize]);
        text.chars().map(figure).collect()
    }

    /// A number written as `-1234567.50`, with its thousands apart and the language's point.
    pub fn number(&self, plain: &str) -> String {
        let digits = plain.strip_prefix('-');
        let (whole, rest) = digits
            .unwrap_or(plain)
            .split_once('.')
            .unwrap_or((digits.unwrap_or(plain), ""));
        let mut out = String::from(digits.map_or("", |_| &self.minus));
        for (at, digit) in whole.chars().enumerate() {
            if at > 0 && whole.len() >= self.apart && (whole.len() - at).is_multiple_of(3) {
                out.push_str(&self.group);
            }
            out.push(digit);
        }
        if !rest.is_empty() {
            out.push_str(&self.point);
            out.push_str(rest);
        }
        self.figures(&out)
    }
    /// An amount written as `-1234.50` in a currency by its code.
    pub fn money(&self, plain: &str, code: &str) -> String {
        let (amount, is_owed) = plain.strip_prefix('-').map_or((plain, 0), |rest| (rest, 1));
        let pattern = self.money.get(code).unwrap_or_else(|| &self.money[""]);
        let number = self.number(amount);
        pattern[is_owed]
            .replace("{code}", code)
            .replace("{n}", &number)
    }
    /// Things one after the other: `Drive, Chat, and Mail`.
    pub fn list(&self, names: &[impl AsRef<str>]) -> String {
        let mut out = String::new();
        for (at, name) in names.iter().enumerate() {
            out.push_str(match names.len() - at {
                _ if at == 0 => "",
                1 if names.len() == 2 => &self.list.pair,
                1 => &self.list.last,
                _ => &self.list.between,
            });
            out.push_str(name.as_ref());
        }
        out
    }
    /// A date for a field in which one is chosen, as `strftime` takes one. A field knows the names of the months in
    /// English alone: another language that names them has its date in numbers there.
    pub fn field(&self, form: Form) -> String {
        let pattern = |form: Form| self.dates[form.name()].as_str();
        let is_named = |pattern: &str| {
            let month = pattern
                .split(['{', '}'])
                .find(|part| part.starts_with(['M', 'L']));
            let names = month.and_then(|month| self.names.get(month));
            names.is_some_and(|names| names[0].parse::<u8>().is_err())
        };
        let chosen = pattern(form);
        let chosen = if is_named(chosen) && !self.tag.starts_with("en") {
            pattern(match form {
                Form::Day | Form::LongDay => Form::DayNumbers,
                _ => Form::Numbers,
            })
        } else {
            chosen
        };
        let has_names = is_named(chosen);
        // A calendar and figures of its own have no such pattern.
        if self.calendar != "gregory" || !self.digits.starts_with('0') {
            return "%Y/%-m/%-d".into();
        }
        let mut out = String::new();
        for (at, part) in chosen.split(['{', '}']).enumerate() {
            out.push_str(match part {
                part if at % 2 == 0 => part,
                "y" => "%Y",
                "dd" => "%d",
                "d" => "%-d",
                "MM" => "%m",
                "MMMM" | "LLLL" if has_names => "%B",
                "MMM" | "LLL" if has_names => "%b",
                _ => "%-m",
            });
        }
        out
    }
    /// A part of a hundred: `50%`, `50 %`.
    pub fn percent(&self, plain: &str) -> String {
        self.percent.replace("{n}", &self.number(plain))
    }
}

/// The year, month and day of the Persian calendar, whose leap years come by a circle of 33. It begins on 19 March 622
/// of the Julian calendar.
fn persian(date: Date) -> (i32, i32, i32) {
    /// The days from the first of that calendar to 1 January 1970.
    const BEFORE_1970: i64 = 492_268;
    let since = date - Date::constant(1970, 1, 1);
    let days = i64::from(since.get_days()) + BEFORE_1970;
    let year = 1 + (33 * days + 3).div_euclid(12_053);
    let new_year = 365 * (year - 1) + (8 * year + 21).div_euclid(33);
    let day = (days - new_year) as i32;
    // Six months of 31 days, and then of 30.
    let month = if day < 216 { day / 31 } else { (day - 6) / 30 };
    let before = month * 30 + month.min(6);
    (year as i32, month + 1, day - before + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const FORMS: [Form; 14] = [
        Form::Dated,
        Form::Day,
        Form::LongDated,
        Form::LongDay,
        Form::WholeDated,
        Form::WholeDay,
        Form::WeekdayDated,
        Form::WeekdayDay,
        Form::MonthOfYear,
        Form::ShortMonthOfYear,
        Form::Month,
        Form::ShortMonth,
        Form::Numbers,
        Form::DayNumbers,
    ];

    /// The examples are what `Intl` itself says for the same days, times and numbers.
    #[test]
    fn every_language_writes_as_the_page_does() {
        let examples: Value = serde_json::from_str(include_str!("../tests/formats.json")).unwrap();
        let examples = examples.as_object().unwrap();
        assert_eq!(examples.len(), 20);
        let said = |all: &Value| -> Vec<String> {
            let all = all.as_array().unwrap().iter();
            all.map(|one| one.as_str().unwrap().to_owned()).collect()
        };
        let days = [(2026, 3, 1), (2025, 12, 23), (2028, 8, 9)];
        let days = days.map(|(year, month, day)| Date::constant(year, month, day));
        let times = [Time::constant(9, 5, 7, 0), Time::constant(21, 46, 0, 0)];
        for (tag, example) in examples {
            let format = of(tag);
            for form in FORMS {
                let own = days.map(|day| format.date(day, form)).to_vec();
                assert_eq!(own, said(&example["dates"][form.name()]), "{tag} {form:?}");
            }
            let own = times.map(|time| format.time(time, true)).to_vec();
            assert_eq!(own, said(&example["times"]["hm"]), "{tag}");
            let own = times.map(|time| format.exact_time(time, true)).to_vec();
            assert_eq!(own, said(&example["times"]["hms"]), "{tag}");
            let numbers = ["1234", "-1234567.5", "0.25"].map(|number| format.number(number));
            assert_eq!(numbers.to_vec(), said(&example["numbers"]), "{tag}");
            let sums = [
                ("4200.00", "USD"),
                ("-1234567.50", "EUR"),
                ("980", "JPY"),
                ("12.00", "SEK"),
            ];
            let sums = sums.map(|(amount, code)| format.money(amount, code));
            assert_eq!(sums.to_vec(), said(&example["sums"]), "{tag}");
        }
    }

    #[test]
    fn a_date_that_is_chosen_is_one_the_field_can_write() {
        for (tag, dated, day) in [
            ("en-US", "%b %-d, %Y", "%b %-d"),
            ("en-GB", "%-d %b %Y", "%-d %b"),
            (
                "zh-CN",
                "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
                "%-m\u{6708}%-d\u{65e5}",
            ),
            ("de-DE", "%-d.%-m.%Y", "%-d.%-m."),
            ("fr-FR", "%d/%m/%Y", "%d/%m"),
            ("fa-IR", "%Y/%-m/%-d", "%Y/%-m/%-d"),
        ] {
            let format = of(tag);
            let own = [format.field(Form::Dated), format.field(Form::Day)];
            assert_eq!(own, [dated, day], "{tag}");
        }
    }

    #[test]
    fn things_one_after_the_other() {
        let names = ["A", "B", "C"];
        let english = of("en-US");
        assert_eq!(english.list(&names), "A, B, and C");
        assert_eq!(english.list(&names[..2]), "A and B");
        assert_eq!(english.list(&names[..1]), "A");
        assert_eq!(of("de-DE").list(&names), "A, B und C");
        assert_eq!(of("zh-CN").list(&names), "A\u{3001}B\u{548c}C");
    }

    #[test]
    fn a_day_alone_has_the_calendar_and_the_figures_of_its_language() {
        let day = Date::constant(2026, 12, 29);
        assert_eq!(of("de-DE").day(day), "29");
        assert_eq!(of("ar-SA").day(day), "\u{662}\u{669}");
        assert_eq!(of("fa-IR").day(day), "\u{6f8}");
    }

    #[test]
    fn a_day_of_24_hours() {
        let time = Time::constant(9, 5, 7, 0);
        let german = of("de-DE");
        assert_eq!(german.time(time, false), "9:05");
        assert_eq!(german.even_time(time, false), "09:05");
        assert_eq!(german.exact_time(time, false), "09:05:07");
        assert_eq!(german.hour(9, false), "09:00");
        assert_eq!(of("id-ID").time(time, false), "9.05");
        assert_eq!(of("vi-VN").beside("23", "9:05"), "9:05 23");
        assert_eq!(of("fa-IR").time(time, false), "\u{6f9}:\u{6f0}\u{6f5}");
        assert_eq!(of("nobody").time(time, true), "9:05 AM");
        let tags = ["de-AT", "en-AU", "zh-MO", "nl-NL"].map(|tag| nearest(tag).tag.as_str());
        assert_eq!(tags, ["de-DE", "en-GB", "zh-HK", "en-US"]);
    }
}
