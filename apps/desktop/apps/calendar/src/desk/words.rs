//! Times as the widgets write them, which is as a browser does on the page: no year, and a few forms the rest of the
//! client has no use for.

use super::agenda::{AgendaEvent, HOUR, MINUTE, instant};
use gpui::{App, SharedString};
use jiff::{
    civil::{Date, Weekday},
    tz::TimeZone,
};
use ows_ui::{When, Words, money::number, texts::grouped, when::Form};

/// `9:30 AM`.
pub fn clock(at: i64, cx: &App) -> String {
    cx.clock().time(at)
}
pub fn range(start: i64, end: i64, cx: &App) -> SharedString {
    let (from, to) = (clock(start, cx), clock(end, cx));
    cx.text_with(
        "calendar.desk.range",
        &[("from", from.into()), ("to", to.into())],
    )
}
/// `Tue 9:30 AM`, for what was moved or added.
pub fn when(at: i64, cx: &App) -> String {
    let date = cx.clock().zone.to_datetime(instant(at)).date();
    let (day, time) = (short(date, cx), cx.clock().time(at));
    let between = cx.language().between_sentences();
    format!("{day}{between}{time}")
}
/// `29`, for a day that stands large.
pub fn number_of(date: Date, cx: &App) -> String {
    cx.clock().format().day(date)
}
/// `Tue`.
pub fn short(date: Date, cx: &App) -> String {
    cx.clock().weekday(date.weekday(), false)
}
pub fn letter(day: Weekday, cx: &App) -> String {
    cx.clock().weekday(day, true)
}
/// `Tuesday`.
pub fn weekday(date: Date, cx: &App) -> String {
    cx.clock().weekday_name(date.weekday())
}
/// `Tuesday, December 29`.
pub fn day(date: Date, cx: &App) -> String {
    cx.clock().say(date, Form::WholeDay)
}
/// An hour of the day as an axis names it: `14` where a day has 24 hours, `2 PM` where it has twice 12.
pub fn hour(hour: i64, cx: &App) -> String {
    let clock = cx.clock();
    if clock.twelve_hours {
        clock.hour((hour % 24) as i8)
    } else {
        grouped(hour)
    }
}
/// Hours as a figure: `6.5`.
pub fn hours(length: i64) -> String {
    let halves = length.div_euclid(30 * MINUTE);
    number(halves as f64 / 2., 1)
}
/// `2 hours 30 min`.
pub fn span(length: i64, cx: &App) -> SharedString {
    let minutes = (length.rem_euclid(HOUR) + MINUTE / 2) / MINUTE;
    cx.text_with(
        "calendar.desk.span",
        &[
            ("hours", length.div_euclid(HOUR).into()),
            ("minutes", minutes.into()),
        ],
    )
}

/// How far off something is, as people say it: in 25 min, tomorrow, on Tuesday.
pub fn until(event: &AgendaEvent, now: i64, zone: &TimeZone, cx: &App) -> SharedString {
    let whole = |length: i64| super::agenda::ceil(length, MINUTE) / MINUTE;
    if event.start <= now {
        let left = whole(event.end - now).max(1);
        return cx.text_with("calendar.desk.underWay", &[("left", left.into())]);
    }
    let minutes = whole(event.start - now);
    if minutes < 60 {
        return cx.text_with("calendar.desk.inMinutes", &[("minutes", minutes.into())]);
    }
    let date = |at: i64| zone.to_datetime(instant(at)).date();
    let (today, on) = (date(now), date(event.start));
    match crate::layout::days_between(today, on) {
        0 => {
            let hours = (minutes + 30) / 60;
            cx.text_with("calendar.desk.inHours", &[("hours", hours.into())])
        }
        1 => cx.text("calendar.desk.tomorrow"),
        _ => weekday(on, cx).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_ui::Language;

    #[test]
    fn hours_are_whole_or_halves() {
        for (minutes, expected) in [(0, "0"), (29, "0"), (30, "0.5"), (119, "1.5"), (540, "9")] {
            assert_eq!(hours(minutes * MINUTE), expected);
        }
    }
    #[test]
    fn a_span_names_only_what_there_is() {
        crate::entry();
        let say = |language: Language, hours: i64, minutes: i64| {
            let given = [("hours", hours.into()), ("minutes", minutes.into())];
            language.text_with("calendar.desk.span", &given).to_string()
        };
        assert_eq!(say(Language::English, 9, 0), "9 hours");
        assert_eq!(say(Language::English, 1, 30), "1 hour 30 min");
        assert_eq!(say(Language::English, 0, 45), " 45 min");
        assert_eq!(
            say(Language::Chinese, 2, 5),
            "2 \u{5c0f}\u{65f6} 5 \u{5206}\u{949f}"
        );
    }
}
