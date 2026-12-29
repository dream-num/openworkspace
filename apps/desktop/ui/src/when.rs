//! Times as the person reads them: in their time zone, language and clock. Everything the server sends is milliseconds
//! since 1970, and a plain date where a day is meant.

pub use crate::formats::Form;
use crate::{
    Workspace,
    flow::led,
    formats::{self, Format, Wide},
    texts::Language,
};
use gpui::{App, SharedString};
use jiff::{
    Timestamp, ZonedDateTime,
    civil::{Date, Time, Weekday},
    tz::TimeZone,
};

/// How the person reads times. The workspace keeps it, from their settings.
#[derive(Clone, Debug)]
pub struct Clock {
    pub zone: TimeZone,
    pub language: Language,
    /// The format region that somebody chose. Without one, dates and numbers follow the language, as on the page.
    pub region: Option<&'static Format>,
    pub twelve_hours: bool,
    /// The day their week begins with.
    pub first_day: Weekday,
    /// For the tests: what "now" is.
    pub fixed: Option<Timestamp>,
}

impl Clock {
    pub fn new(language: Language) -> Self {
        Self {
            zone: TimeZone::system(),
            language,
            region: None,
            twelve_hours: formats::of(language.tag()).twelve,
            first_day: Weekday::Sunday,
            fixed: None,
        }
    }

    /// Takes a time zone by its name. One that is not known leaves the system's.
    pub fn place(&mut self, zone: &str) {
        if let Ok(zone) = TimeZone::get(zone) {
            self.zone = zone;
        }
    }

    /// Takes the first day of the week as the server counts them: 1 is Monday, 7 is Sunday.
    pub fn begin_week(&mut self, day: i64) {
        let day = i8::try_from(day).ok();
        if let Some(day) = day.and_then(|day| Weekday::from_monday_one_offset(day).ok()) {
            self.first_day = day;
        }
    }

    pub fn now(&self) -> ZonedDateTime {
        self.fixed
            .unwrap_or_else(Timestamp::now)
            .to_zoned_datetime(self.zone.clone())
    }
    pub fn at(&self, ms: i64) -> ZonedDateTime {
        Timestamp::from_millisecond(ms)
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned_datetime(self.zone.clone())
    }

    /// How dates and numbers are written for the person.
    pub fn format(&self) -> &'static Format {
        self.region
            .unwrap_or_else(|| formats::of(self.language.tag()))
    }
    /// A date in one of the forms there are.
    pub fn say(&self, date: Date, form: Form) -> String {
        led(self.format().date(date, form))
    }
    /// A form of a date, or the other one where its year is not this one.
    fn say_with_year(&self, date: Date, form: Form, with_year: Form) -> String {
        let is_now = date.year() == self.now().year();
        self.say(date, if is_now { form } else { with_year })
    }

    /// `9:46 PM`, or `21:46`.
    pub fn time(&self, ms: i64) -> String {
        self.time_of(&self.at(ms))
    }
    pub fn time_of(&self, time: &ZonedDateTime) -> String {
        self.time_as(time.time())
    }

    /// The time as the language has it alone, whatever hours the person counts: `9:46 AM`, `09:46`. The page tells the
    /// time at another's place so.
    pub fn told(&self, time: &ZonedDateTime) -> String {
        let format = self.format();
        led(format.even_time(time.time(), format.twelve))
    }

    /// `Dec 23, 2026`, with its year whichever it is.
    pub fn dated(&self, date: Date) -> String {
        self.say(date, Form::Dated)
    }
    /// `Dec 23`, with the year where it is another.
    pub fn date(&self, ms: i64) -> String {
        self.date_of(self.at(ms).date())
    }
    pub fn date_of(&self, date: Date) -> String {
        self.say_with_year(date, Form::Day, Form::Dated)
    }

    /// `Wednesday, December 23`.
    pub fn day_of(&self, date: Date) -> String {
        self.say_with_year(date, Form::WholeDay, Form::WholeDated)
    }

    /// The day a message was written on: today, yesterday, or its date.
    pub fn day(&self, ms: i64) -> String {
        let date = self.at(ms).date();
        match self.days_ago(date) {
            0 => self.language.text("ui.today").into(),
            1 => self.language.text("ui.yesterday").into(),
            _ => self.day_of(date),
        }
    }

    /// `Mon`, or the word for Monday; `narrow` is its one letter, for a column a letter wide.
    pub fn weekday(&self, day: Weekday, narrow: bool) -> String {
        let wide = if narrow { Wide::Letter } else { Wide::Short };
        self.format().weekday(day, wide).to_owned()
    }
    /// `Monday`, whole, where a day of the week is chosen.
    pub fn weekday_name(&self, day: Weekday) -> String {
        self.format().weekday(day, Wide::Whole).to_owned()
    }
    /// `December 2026`, or `December` alone where the year is said already.
    pub fn month_of(&self, date: Date, with_year: bool) -> String {
        let form = if with_year {
            Form::MonthOfYear
        } else {
            Form::Month
        };
        self.say(date, form)
    }

    /// `December 27, 2026`.
    pub fn dated_in_full(&self, date: Date) -> String {
        self.say(date, Form::LongDated)
    }
    /// The months some days are of: `December 2026 \u{2013} January 2027`.
    pub fn months(&self, first: Date, last: Date) -> String {
        let tag = self.format().tag.as_str();
        let (from, to) = if tag.starts_with("zh") {
            let short = |date: Date| date.strftime("%Y/%-m").to_string();
            (short(first), short(last))
        } else {
            let is_said = tag.starts_with("en") && first.year() == last.year();
            (self.month_of(first, !is_said), self.month_of(last, true))
        };
        format!("{from} \u{2013} {to}")
    }

    /// The days from one date to another: `Dec 20 – 26`, `Dec 28 – Jan 3`.
    pub fn dates(&self, first: Date, last: Date) -> String {
        let year = self.now().year();
        let same_month = (first.year(), first.month()) == (last.year(), last.month());
        if first == last {
            self.date_of(first)
        } else if self.format().tag == "en-US" && same_month {
            let end = if last.year() == year {
                String::new()
            } else {
                format!(", {}", last.year())
            };
            format!(
                "{} \u{2013} {}{end}",
                self.say(first, Form::Day),
                last.day()
            )
        } else {
            format!("{} \u{2013} {}", self.date_of(first), self.date_of(last))
        }
    }

    /// A time of the day where no date is meant: `9:30 AM`, or `9:30`.
    pub fn time_as(&self, time: Time) -> String {
        led(self.format().time(time, self.twelve_hours))
    }
    /// The same with two figures for every hour of a day of 24.
    pub fn even_time(&self, time: Time) -> String {
        led(self.format().even_time(time, self.twelve_hours))
    }
    /// `9:30 – 10:30 AM`, `09:30 – 10:30`. The page's format writes both hours of a day of 24 with two figures in a
    /// span, and an hour alone as it is said.
    pub fn times(&self, start: Time, end: Time) -> String {
        led(self.format().times(start, end, self.twelve_hours))
    }
    /// An hour beside a day's grid: `9 AM`, `09:00`.
    pub fn hour(&self, hour: i8) -> String {
        led(self.format().hour(hour, self.twelve_hours))
    }
    /// A date and a time that are written already, beside each other: `Dec 23, 9:46 PM`.
    pub fn beside(&self, date: &str, time: &str) -> String {
        led(self.format().beside(date, time))
    }

    /// When something is, in one line: its day and its times, or both days where it ends on another.
    pub fn span(&self, start: i64, end: i64) -> String {
        let (from, to) = (self.at(start), self.at(end));
        if from.date() == to.date() {
            format!(
                "{} \u{b7} {}",
                self.day_of(from.date()),
                self.times(from.time(), to.time())
            )
        } else {
            format!("{} \u{2013} {}", self.long(start), self.long(end))
        }
    }

    fn days_ago(&self, date: Date) -> i32 {
        (self.now().date() - date).get_days()
    }

    /// What a list shows beside an entry: the time today, then the day, then the date.
    pub fn short(&self, ms: i64) -> String {
        let date = self.at(ms).date();
        match self.days_ago(date) {
            0 => self.time(ms),
            1 => self.language.text("ui.yesterday").into(),
            _ => self.date(ms),
        }
    }

    /// `Dec 23, 9:46 PM`.
    pub fn long(&self, ms: i64) -> String {
        self.beside(&self.date(ms), &self.time(ms))
    }

    /// `Dec 23, 2026, 9:46:05 PM`, or with two figures for each hour of a day of 24: the page's `displayDateTime`.
    pub fn exact(&self, ms: i64) -> String {
        let time = self.at(ms);
        let said = self.format().exact_time(time.time(), self.twelve_hours);
        self.beside(&self.dated(time.date()), &led(said))
    }
}

/// [`Clock::short`] and its kin, wherever there is an `App`.
pub trait When {
    fn clock(&self) -> &Clock;
    fn short(&self, ms: i64) -> SharedString {
        self.clock().short(ms).into()
    }
    fn long(&self, ms: i64) -> SharedString {
        self.clock().long(ms).into()
    }
}
impl When for App {
    fn clock(&self) -> &Clock {
        &Workspace::of(self).clock
    }
}

/// How far a time zone is from Greenwich at a moment: `GMT+08`, `GMT+0530`.
pub fn offset(zone: &TimeZone, at: Timestamp) -> String {
    let minutes = zone.to_offset(at).seconds() / 60;
    if minutes == 0 {
        return "GMT".into();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let (hours, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    if rest == 0 {
        format!("GMT{sign}{hours:02}")
    } else {
        format!("GMT{sign}{hours:02}{rest:02}")
    }
}

/// A length as `3:07`, or `1:02:33`.
pub fn length(seconds: i64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A file's size, in the units every language uses.
pub fn size(bytes: i64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut size, mut unit) = (bytes.max(0) as f64, 0);
    while size >= 1000. && unit < units.len() - 1 {
        size /= 1024.;
        unit += 1;
    }
    let places = usize::from(unit > 0 && size < 10.);
    let size = formats::numbers().number(&format!("{size:.places$}"));
    format!("{size} {}", units[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_as_they_are_read() {
        let clock = |language| Clock {
            zone: TimeZone::get("Asia/Shanghai").unwrap(),
            fixed: Some("2026-12-23T13:46:00Z".parse().unwrap()),
            ..Clock::new(language)
        };
        let ms = |text: &str| text.parse::<Timestamp>().unwrap().as_millisecond();
        let (english, chinese) = (clock(Language::English), clock(Language::Chinese));
        let today = ms("2026-12-23T01:05:00Z");
        assert_eq!(
            (english.short(today), chinese.short(today)),
            ("9:05 AM".into(), "9:05".into())
        );
        let late = ms("2026-12-22T15:59:00Z");
        assert_eq!(
            (english.short(late), chinese.day(late)),
            ("Yesterday".into(), "\u{6628}\u{5929}".into())
        );
        let before = ms("2025-03-01T04:00:00Z");
        assert_eq!(english.long(before), "Mar 1, 2025, 12:00 PM");
        assert_eq!(english.exact(before), "Mar 1, 2025, 12:00:00 PM");
        assert_eq!(
            chinese.exact(today),
            "2026\u{5e74}12\u{6708}23\u{65e5} 09:05:00"
        );
        assert_eq!(
            chinese.day(before),
            "2025\u{5e74}3\u{6708}1\u{65e5}\u{661f}\u{671f}\u{516d}"
        );
        assert_eq!(
            (size(999), size(1_500_000), size(20 << 20)),
            ("999 B".into(), "1.4 MB".into(), "20 MB".into())
        );
        assert_eq!(
            (length(187), length(3753)),
            ("3:07".into(), "1:02:33".into())
        );
    }

    #[test]
    fn days_and_hours_of_a_calendar() {
        let clock = |language| Clock {
            zone: TimeZone::get("Asia/Shanghai").unwrap(),
            fixed: Some("2026-12-23T13:46:00Z".parse().unwrap()),
            twelve_hours: language == Language::English,
            ..Clock::new(language)
        };
        let day = |text: &str| text.parse::<Date>().unwrap();
        let time = |hour, minute| Time::constant(hour, minute, 0, 0);
        let (english, chinese) = (clock(Language::English), clock(Language::Chinese));
        for (first, last, said) in [
            ("2026-12-20", "2026-12-26", "Dec 20 \u{2013} 26"),
            ("2026-12-27", "2027-01-02", "Dec 27 \u{2013} Jan 2, 2027"),
            ("2027-03-01", "2027-03-02", "Mar 1 \u{2013} 2, 2027"),
            ("2026-12-20", "2026-12-20", "Dec 20"),
        ] {
            assert_eq!(english.dates(day(first), day(last)), said);
        }
        assert_eq!(english.weekday_name(Weekday::Friday), "Friday");
        assert_eq!(
            chinese.weekday_name(Weekday::Sunday),
            "\u{661f}\u{671f}\u{65e5}"
        );
        assert_eq!(
            chinese.dates(day("2026-12-20"), day("2026-12-26")),
            "12\u{6708}20\u{65e5} \u{2013} 12\u{6708}26\u{65e5}"
        );
        assert_eq!(
            (
                english.month_of(day("2026-12-20"), true),
                chinese.month_of(day("2026-12-20"), true)
            ),
            ("December 2026".into(), "2026\u{5e74}12\u{6708}".into())
        );
        assert_eq!(
            (
                english.weekday(Weekday::Tuesday, true),
                english.weekday(Weekday::Tuesday, false),
                chinese.weekday(Weekday::Sunday, false)
            ),
            ("T".into(), "Tue".into(), "\u{5468}\u{65e5}".into())
        );
        assert_eq!(
            english.times(time(9, 30), time(10, 0)),
            "9:30 \u{2013} 10:00 AM"
        );
        assert_eq!(
            english.times(time(11, 30), time(12, 0)),
            "11:30 AM \u{2013} 12:00 PM"
        );
        assert_eq!(
            chinese.times(time(9, 30), time(10, 0)),
            "09:30 \u{2013} 10:00"
        );
        assert_eq!(
            (english.hour(13), chinese.hour(9)),
            ("1 PM".into(), "09:00".into())
        );
        let ms = |text: &str| text.parse::<Timestamp>().unwrap().as_millisecond();
        assert_eq!(
            english.span(ms("2026-12-23T01:00:00Z"), ms("2026-12-23T02:00:00Z")),
            "Wednesday, December 23 \u{b7} 9:00 \u{2013} 10:00 AM"
        );
        assert_eq!(
            english.span(ms("2026-12-23T15:00:00Z"), ms("2026-12-23T17:00:00Z")),
            "Dec 23, 11:00 PM \u{2013} Dec 24, 1:00 AM"
        );
        let at = "2026-12-23T13:46:00Z".parse().unwrap();
        for (zone, said) in [
            ("UTC", "GMT"),
            ("Asia/Kolkata", "GMT+0530"),
            ("America/New_York", "GMT-05"),
        ] {
            assert_eq!(offset(&TimeZone::get(zone).unwrap(), at), said);
        }
    }
}
