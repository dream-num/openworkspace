//! What the server says of events and to-dos, as the calendar draws it.

use crate::layout::{Placed, add_days, days_between, minutes_from};
use gpui::{App, Hsla, Rgba, SharedString};
use jiff::{
    Timestamp,
    civil::{self, Date, DateTime, Weekday},
    tz::TimeZone,
};
use ows_api::{
    calendar::{
        calendar_list::Calendar,
        event_list::{Occurrence, Time},
        freebusy_query::WorkingLocation,
    },
    todos::item_list::Item,
};
use ows_ui::{When, Words, texts::Language, when::Clock};

/// An occurrence with where it stands.
#[derive(Clone, Debug)]
pub struct Shown {
    pub it: Occurrence,
    pub placed: Placed,
}
impl Shown {
    pub fn of(it: Occurrence) -> Option<Self> {
        let placed = Placed {
            start: it.start.parse().ok()?,
            end: it.end.parse().ok()?,
            dates: own_dates(&it.time),
        };
        Some(Self { it, placed })
    }
}

/// The dates of what lasts all day, the last one included.
pub fn own_dates(time: &Time) -> Option<(Date, Date)> {
    if time.kind != "allDay" {
        return None;
    }
    let first: Date = time.start.get(..10)?.parse().ok()?;
    let end: Date = time.end.get(..10)?.parse().ok()?;
    Some((first, add_days(end, -1).max(first)))
}

/// The hours a to-do is planned for, as the calendar places it.
pub fn plan_of(item: &Item) -> Option<Placed> {
    let planned = item.planned.as_ref()?;
    Some(Placed {
        start: planned.start_at.parse().ok()?,
        end: planned.end_at.parse().ok()?,
        dates: None,
    })
}
/// The day a to-do is due, and the minute of it where a time is said.
pub fn due_of(item: &Item, zone: &TimeZone) -> Option<(Date, Option<i32>)> {
    let due = item.due.as_ref()?;
    match &due.at {
        None => Some((due.date.parse().ok()?, None)),
        Some(at) => {
            let local = zone.to_datetime(at.parse().ok()?);
            Some((local.date(), Some(minutes_from(local.date(), local))))
        }
    }
}

/// The colors that are offered first for a calendar and for an event.
pub const COLORS: [&str; 11] = [
    "#d50000", "#e67c73", "#f4511e", "#f6bf26", "#33b679", "#0b8043", "#039be5", "#3f51b5",
    "#7986cb", "#8e24aa", "#616161",
];

/// A color as the server names it, `#039be5`.
pub fn color(hex: &str) -> Hsla {
    Rgba::try_from(hex).unwrap_or(gpui::rgb(0x039be5)).into()
}
/// The same the other way round.
pub fn hex(color: Hsla) -> String {
    let Rgba { r, g, b, .. } = color.into();
    let part = |part: f32| (part * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(r), part(g), part(b))
}
/// Black or white, whichever is read better on a color.
pub fn ink_on(ground: Hsla) -> Hsla {
    let bright = crate::tones::bright(ground);
    if 1.05 / (bright + 0.05) >= (bright + 0.05) / 0.05 {
        gpui::white()
    } else {
        gpui::black()
    }
}

pub fn title_of(it: &Occurrence, cx: &App) -> SharedString {
    if it.hidden == Some(true) {
        cx.text("calendar.busy")
    } else if it.title.is_empty() {
        cx.text("calendar.noTitle")
    } else {
        it.title.clone().into()
    }
}

/// When something is, in one line: its dates where it lasts all day, else its day and times on the person's clock. The
/// years are said where there are two of them.
pub fn when_text(placed: &Placed, clock: &Clock) -> String {
    moment_text(placed, None, clock)
}
fn moment_text(placed: &Placed, zone: Option<&str>, clock: &Clock) -> String {
    let (from, to) = (
        clock.zone.to_datetime(placed.start),
        clock.zone.to_datetime(placed.end),
    );
    let (first, last) = placed.dates.unwrap_or((from.date(), to.date()));
    let years = first.year() != last.year();
    let english = clock.language == Language::English;
    let day = |day: Date| {
        let name = weekday_name(day, clock);
        match (english, years) {
            (true, _) => {
                let year = if years { ", %Y" } else { "" };
                format!("{name}, {}", day.strftime(&format!("%B %-d{year}")))
            }
            // A single date is written with its characters, and what has times or an end with strokes.
            (_, false) if placed.dates.is_some() && first == last => {
                format!("{}{name}", day.strftime("%-m\u{6708}%-d\u{65e5}"))
            }
            (_, false) => format!("{}{name}", day.strftime("%-m/%-d")),
            (_, true) => format!("{}{name}", day.strftime("%Y/%-m/%-d")),
        }
    };
    if placed.dates.is_some() {
        return match (first == last, english || years) {
            (true, _) => day(first),
            (_, true) => format!("{} \u{2013} {}", day(first), day(last)),
            _ => format!("{}\u{81f3}{}", day(first), day(last)),
        };
    }
    let zone = zone.unwrap_or_default();
    let said = if first == last {
        let times = clock.times(from.time(), to.time());
        if english {
            format!("{}, {times} {zone}", day(first))
        } else {
            let times = times.replace(" \u{2013} ", "\u{2013}");
            format!("{} {zone} {times}", day(first))
        }
    } else {
        let part = |at: DateTime| {
            let (day, time) = (day(at.date()), clock.times(at.time(), at.time()));
            let time = time.rsplit(" \u{2013} ").next().unwrap_or_default();
            if english {
                format!("{day} at {time} {zone}")
            } else {
                format!("{day} {zone} {time}")
            }
        };
        format!("{} \u{2013} {}", part(from).trim_end(), part(to))
    };
    // Without a zone its place is empty.
    said.replace("  ", " ").trim_end().to_owned()
}

/// One of two times to choose between, with its year and the person's time zone. `None` where it is no time.
pub fn appointment_text(start: &str, end: &str, clock: &Clock) -> Option<String> {
    if let (Ok(first), Ok(end)) = (start.parse::<Date>(), end.parse::<Date>()) {
        let placed = Placed {
            start: Timestamp::UNIX_EPOCH,
            end: Timestamp::UNIX_EPOCH,
            dates: Some((first, add_days(end, -1))),
        };
        return Some(when_text(&placed, clock));
    }
    let (start, end): (Timestamp, Timestamp) = (start.parse().ok()?, end.parse().ok()?);
    let (from, to) = (clock.zone.to_datetime(start), clock.zone.to_datetime(end));
    let english = clock.language == Language::English;
    let name = clock.zone.iana_name().unwrap_or_default();
    let zone = |at| zone_name(name, &clock.zone, at, english);
    let day = |at: DateTime| {
        let form = if english { "%b %-d, %Y" } else { "%Y/%-m/%-d" };
        at.strftime(form).to_string()
    };
    let say = |at: DateTime, times: &str, zone: String| {
        if english {
            format!("{}, {times} {zone}", day(at))
        } else {
            format!("{} {zone} {times}", day(at))
        }
    };
    if from.date() == to.date() {
        return Some(say(from, &clock.times(from.time(), to.time()), zone(start)));
    }
    let (first, last) = (clock.time_as(from.time()), clock.time_as(to.time()));
    let (first, last) = (say(from, &first, zone(start)), say(to, &last, zone(end)));
    Some(format!("{first} \u{2013} {last}"))
}

/// What a time zone is called behind a time: `UTC`, `EST` where that is known, and else `GMT+8`.
fn zone_name(name: &str, zone: &TimeZone, at: Timestamp, english: bool) -> String {
    if matches!(name, "UTC" | "Etc/UTC") {
        return "UTC".into();
    }
    const KNOWN: [&str; 12] = [
        "EST", "EDT", "CST", "CDT", "MST", "MDT", "PST", "PDT", "AKST", "AKDT", "HST", "HDT",
    ];
    let there = zone.to_offset_info(at);
    let short = there.abbreviation();
    let american = name.starts_with("America/") || name.starts_with("Pacific/Honolulu");
    if english && american && KNOWN.contains(&short) {
        return short.to_owned();
    }
    let minutes = there.offset().seconds() / 60;
    let sign = if minutes < 0 { '-' } else { '+' };
    match (minutes.abs() / 60, minutes.abs() % 60) {
        (0, 0) if english => "GMT".into(),
        (hours, 0) => format!("GMT{sign}{hours}"),
        (hours, rest) => format!("GMT{sign}{hours}:{rest:02}"),
    }
}

/// The same in the event's own time zone, where that reads otherwise than on the person's clock.
pub fn own_time_text(time: &Time, placed: &Placed, cx: &App) -> Option<SharedString> {
    let clock = cx.clock();
    let name = time.time_zone.as_ref().filter(|_| time.kind == "zoned")?;
    let zone = TimeZone::get(name).ok()?;
    if zone.to_offset(placed.start) == clock.zone.to_offset(placed.start)
        && zone.to_offset(placed.end) == clock.zone.to_offset(placed.end)
    {
        return None;
    }
    let english = clock.language == Language::English;
    let short = zone_name(name, &zone, placed.start, english);
    let there = Clock {
        zone,
        ..clock.clone()
    };
    Some(cx.text_with(
        "calendar.details.ownTime",
        &[
            ("zone", name.clone().into()),
            ("time", moment_text(placed, Some(&short), &there).into()),
        ],
    ))
}

/// Where someone works on a day, in words.
pub fn place_text(at: &WorkingLocation, cx: &App) -> SharedString {
    at.building_name.clone().or(at.label.clone()).map_or_else(
        || cx.text(&format!("calendar.workloc.kind.{}", at.kind)),
        Into::into,
    )
}

/// Whether a to-do is on the person's calendar by itself: their own is, one they follow where they asked for it, and
/// what others do in a space or a project is not.
pub fn is_mine(item: &Item, me: &str, followed: bool) -> bool {
    if item.owner.id == me {
        true
    } else if item.following == Some(true) {
        followed
    } else if item.list.starts_with("space:") || item.list.starts_with("project:") {
        false
    } else {
        followed || !item.related.iter().any(|one| one.id == me)
    }
}

pub fn may_manage(calendar: &Calendar) -> bool {
    calendar.access == "manage"
}
pub fn may_write(calendar: &Calendar) -> bool {
    matches!(calendar.access.as_str(), "write" | "manage")
}

/// Fits a pair of wall-clock times to what the server takes: `2026-12-23T09:00:00`.
pub fn local(at: DateTime) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%S").to_string()
}
/// The instant a wall-clock time is in a zone. One the clocks skip is moved past the gap, and of one that comes twice
/// the first is meant, as iCalendar has it.
pub fn instant(at: DateTime, zone: &TimeZone) -> Timestamp {
    zone.to_timestamp(at).unwrap_or(Timestamp::UNIX_EPOCH)
}
pub fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%S.%3fZ").to_string()
}

pub const RULE_DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
pub fn rule_day(day: Weekday) -> &'static str {
    RULE_DAYS[day.to_monday_zero_offset() as usize]
}

/// The choices of the repetition menu for an event that begins on `date`: the id of their text, and the rule.
pub fn repeat_choices(date: Date, timed: bool) -> Vec<(&'static str, Option<String>)> {
    let day = rule_day(date.weekday());
    let nth = match (date.day() - 1) / 7 + 1 {
        5 => -1,
        nth => nth,
    };
    let mut choices = vec![("none", None)];
    if timed {
        choices.push(("minutely", Some("FREQ=MINUTELY".into())));
        choices.push(("hourly", Some("FREQ=HOURLY".into())));
    }
    choices.extend([
        ("daily", Some("FREQ=DAILY".into())),
        ("weekly", Some(format!("FREQ=WEEKLY;BYDAY={day}"))),
        ("monthly", Some(format!("FREQ=MONTHLY;BYDAY={nth}{day}"))),
        ("monthDate", Some("FREQ=MONTHLY".into())),
        ("yearly", Some("FREQ=YEARLY".into())),
        ("weekdays", Some("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR".into())),
    ]);
    choices
}

/// A rule taken apart as far as the form changes it: how often, how many of those, on which days, and when it ends.
/// What else it says stays as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub every: String,
    pub interval: u32,
    pub days: Vec<String>,
    pub count: Option<u32>,
    pub until: Option<String>,
    pub(crate) rest: Vec<(String, String)>,
}
impl Rule {
    pub fn parse(text: &str) -> Option<Self> {
        let mut rule = Self {
            every: String::new(),
            interval: 1,
            days: vec![],
            count: None,
            until: None,
            rest: vec![],
        };
        for part in text.trim_start_matches("RRULE:").split(';') {
            let (name, value) = part.split_once('=')?;
            match name {
                "FREQ" => rule.every = value.to_owned(),
                "INTERVAL" => rule.interval = value.parse().ok()?,
                "BYDAY" => rule.days = value.split(',').map(str::to_owned).collect(),
                "COUNT" => rule.count = Some(value.parse().ok()?),
                "UNTIL" => rule.until = Some(value.to_owned()),
                _ => rule.rest.push((name.to_owned(), value.to_owned())),
            }
        }
        let known = ["MINUTELY", "HOURLY", "DAILY", "WEEKLY", "MONTHLY", "YEARLY"];
        known.contains(&rule.every.as_str()).then_some(rule)
    }
    pub fn write(&self) -> String {
        let mut parts = vec![format!("FREQ={}", self.every)];
        if self.interval > 1 {
            parts.push(format!("INTERVAL={}", self.interval));
        }
        if !self.days.is_empty() {
            parts.push(format!("BYDAY={}", self.days.join(",")));
        }
        parts.extend(
            self.rest
                .iter()
                .map(|(name, value)| format!("{name}={value}")),
        );
        if let Some(count) = self.count {
            parts.push(format!("COUNT={count}"));
        }
        if let Some(until) = &self.until {
            parts.push(format!("UNTIL={until}"));
        }
        parts.join(";")
    }
    /// The date it ends on, where it names one.
    pub fn last(&self) -> Option<Date> {
        let until = self.until.as_ref()?;
        let part = |from: usize, to: usize| until.get(from..to)?.parse::<i16>().ok();
        Date::new(part(0, 4)?, part(4, 6)? as i8, part(6, 8)? as i8).ok()
    }
}

/// The name of the day of the week in full, as a sentence has it.
pub fn weekday_name(day: Date, clock: &Clock) -> String {
    if clock.language == Language::English {
        return day.strftime("%A").to_string();
    }
    format!("\u{661f}\u{671f}{}", clock.weekday(day.weekday(), true))
}
/// `Sun, Dec 27` over the hours of a day, and with the whole name where there is room for it.
pub fn day_text(day: Date, whole: bool, clock: &Clock) -> String {
    let name = if whole {
        weekday_name(day, clock)
    } else {
        clock.weekday(day.weekday(), false)
    };
    if clock.language == Language::English {
        format!("{name}, {}", clock.date_of(day))
    } else {
        format!("{}{name}", clock.date_of(day))
    }
}
/// `9:00 AM \u{2013} 10:00 AM`, `9:00 \u{2013} 10:00`: a time that is being chosen has both of its ends as each is said
/// alone.
pub fn from_to(start: civil::Time, end: civil::Time, clock: &Clock) -> String {
    format!("{} \u{2013} {}", clock.time_as(start), clock.time_as(end))
}

/// How an event repeats, in words: `Weekly on Monday`, with how many weeks apart and when it ends.
pub fn repeat_text(rule: &str, from: Date, cx: &App) -> SharedString {
    let clock = cx.clock();
    let Some(rule) = Rule::parse(rule) else {
        return cx.text("calendar.repeats");
    };
    let days: Vec<String> = rule
        .days
        .iter()
        .filter_map(|day| {
            let at = RULE_DAYS.iter().position(|known| day.ends_with(known))?;
            let day = Weekday::from_monday_zero_offset(at as i8).ok()?;
            Some(clock.weekday(day, false))
        })
        .collect();
    let base = Rule {
        interval: 1,
        count: None,
        until: None,
        ..rule.clone()
    }
    .write();
    let choice = repeat_choices(from, true)
        .into_iter()
        .find(|(_, known)| known.as_deref() == Some(&base));
    let every = || {
        let unit = cx.text_with(
            "calendar.repeatUnit",
            &[
                ("unit", rule.every.as_str().into()),
                ("count", i64::from(rule.interval).into()),
            ],
        );
        cx.text_with(
            "calendar.everyUnits",
            &[
                ("count", i64::from(rule.interval).into()),
                ("unit", unit.as_ref().into()),
            ],
        )
    };
    let mut text = match choice {
        Some((id, _)) if rule.interval == 1 => cx.text_with(
            &format!("calendar.repeat.{id}"),
            &[("day", weekday_name(from, clock).into())],
        ),
        _ if days.is_empty() => every(),
        _ => cx.text_with(
            "calendar.onDays",
            &[
                ("every", every().as_ref().into()),
                ("days", days.join(", ").into()),
            ],
        ),
    };
    if let Some(last) = rule.last() {
        text = cx.text_with(
            "calendar.untilDate",
            &[
                ("repeat", text.as_ref().into()),
                ("date", clock.date_of(last).into()),
            ],
        );
    } else if let Some(count) = rule.count {
        text = cx.text_with(
            "calendar.timesInAll",
            &[
                ("repeat", text.as_ref().into()),
                ("count", i64::from(count).into()),
            ],
        );
    }
    text
}

/// The first days that a rule of the form comes to. What repeats within a day names that day.
pub fn next_dates(rule: &Rule, first: Date, most: usize) -> Vec<Date> {
    let most = rule.count.map_or(most, |count| most.min(count as usize));
    if matches!(rule.every.as_str(), "MINUTELY" | "HOURLY") {
        return vec![first];
    }
    let every = rule.interval.max(1) as i32;
    let monday = |day: Date| add_days(day, -i32::from(day.weekday().to_monday_zero_offset()));
    let months = |day: Date| i32::from(day.year()) * 12 + i32::from(day.month());
    let is_on = |day: &Date| {
        let (day, name) = (*day, rule_day(day.weekday()));
        let days = days_between(first, day);
        match rule.every.as_str() {
            "DAILY" => days % every == 0,
            "WEEKLY" => {
                let on = rule.days.iter().any(|known| known == name);
                let same = rule.days.is_empty() && day.weekday() == first.weekday();
                (on || same) && days_between(monday(first), monday(day)) / 7 % every == 0
            }
            "MONTHLY" => {
                let nth = (day.day() - 1) / 7 + 1;
                let is_last = add_days(day, 7).month() != day.month();
                let on = rule.days.iter().any(|known| {
                    known == name
                        || *known == format!("{nth}{name}")
                        || (is_last && *known == format!("-1{name}"))
                });
                let same = rule.days.is_empty() && day.day() == first.day();
                (on || same) && (months(day) - months(first)) % every == 0
            }
            _ => {
                let same = (day.month(), day.day()) == (first.month(), first.day());
                same && i32::from(day.year() - first.year()) % every == 0
            }
        }
    };
    let last = rule.last();
    (0..366 * 9)
        .map(|by| add_days(first, by))
        .take_while(|day| last.is_none_or(|last| *day <= last))
        .filter(is_on)
        .take(most)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn what_others_do_in_a_project_is_not_on_the_calendar() {
        let item = |list: &str, owner: &str, following: bool, related: &[&str]| -> Item {
            let related: Vec<_> = related.iter().map(|id| json!({"id": id})).collect();
            let one = json!({"list": list, "owner": {"id": owner}, "following": following, "related": related});
            serde_json::from_value(one).unwrap()
        };
        for list in ["primary:ada", "project:atlas", "space:launch", "shared"] {
            assert!(
                is_mine(&item(list, "ada", false, &[]), "ada", false),
                "{list}"
            );
            let followed = item(list, "grace", true, &["ada"]);
            assert!(!is_mine(&followed, "ada", false), "{list}");
            assert!(is_mine(&followed, "ada", true), "{list}");
        }
        for list in ["project:atlas", "space:launch"] {
            for followed in [false, true] {
                assert!(!is_mine(&item(list, "grace", false, &[]), "ada", followed));
                assert!(!is_mine(
                    &item(list, "grace", false, &["ada"]),
                    "ada",
                    followed
                ));
            }
        }
        // On a list that is shared with them, it is there unless it only names them.
        assert!(is_mine(&item("shared", "grace", false, &[]), "ada", false));
        assert!(!is_mine(
            &item("shared", "grace", false, &["ada"]),
            "ada",
            false
        ));
        assert!(is_mine(
            &item("shared", "grace", false, &["ada"]),
            "ada",
            true
        ));
    }

    #[test]
    fn the_first_days_of_a_rule_are_told() {
        let dates = |rule: &str, first: &str| -> Vec<String> {
            let dates = next_dates(&Rule::parse(rule).unwrap(), day(first), 3);
            dates.iter().map(Date::to_string).collect()
        };
        assert_eq!(
            dates("FREQ=WEEKLY;INTERVAL=2;BYDAY=WE", "2026-12-30"),
            ["2026-12-30", "2027-01-13", "2027-01-27"]
        );
        assert_eq!(
            dates("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR;COUNT=2", "2027-01-01"),
            ["2027-01-01", "2027-01-04"]
        );
        assert_eq!(
            dates("FREQ=MONTHLY;BYDAY=-1WE", "2026-12-30"),
            ["2026-12-30", "2027-01-27", "2027-02-24"]
        );
        assert_eq!(
            dates("FREQ=DAILY;UNTIL=20261231", "2026-12-30"),
            ["2026-12-30", "2026-12-31"]
        );
        assert_eq!(
            dates("FREQ=MONTHLY", "2026-12-31"),
            ["2026-12-31", "2027-01-31", "2027-03-31"]
        );
    }

    #[test]
    fn a_time_reads_as_on_the_page() {
        let clock = |language, twelve_hours| Clock {
            language,
            twelve_hours,
            zone: TimeZone::fixed(jiff::tz::Offset::constant(9)),
            first_day: Weekday::Sunday,
            fixed: None,
        };
        let english = clock(Language::English, true);
        let chinese = clock(Language::Chinese, false);
        let timed = |start: &str, end: &str| Placed {
            start: start.parse().unwrap(),
            end: end.parse().unwrap(),
            dates: None,
        };
        let morning = timed("2026-12-28T00:00:00Z", "2026-12-28T00:30:00Z");
        let night = timed("2026-12-28T13:00:00Z", "2026-12-28T17:00:00Z");
        assert_eq!(
            when_text(&morning, &english),
            "Monday, December 28, 9:00 \u{2013} 9:30 AM"
        );
        assert_eq!(
            when_text(&morning, &chinese),
            "12/28\u{661f}\u{671f}\u{4e00} 09:00\u{2013}09:30"
        );
        assert_eq!(
            moment_text(&morning, Some("GMT+9"), &english),
            "Monday, December 28, 9:00 \u{2013} 9:30 AM GMT+9"
        );
        assert_eq!(
            moment_text(&morning, Some("GMT+9"), &chinese),
            "12/28\u{661f}\u{671f}\u{4e00} GMT+9 09:00\u{2013}09:30"
        );
        assert_eq!(
            when_text(&night, &english),
            "Monday, December 28 at 10:00 PM \u{2013} Tuesday, December 29 at 2:00 AM"
        );
        assert_eq!(
            when_text(&night, &chinese),
            "12/28\u{661f}\u{671f}\u{4e00} 22:00 \u{2013} 12/29\u{661f}\u{671f}\u{4e8c} 02:00"
        );
        let whole = |first: &str, last: &str| Placed {
            dates: Some((day(first), day(last))),
            ..morning
        };
        assert_eq!(
            when_text(&whole("2026-12-28", "2026-12-28"), &chinese),
            "12\u{6708}28\u{65e5}\u{661f}\u{671f}\u{4e00}"
        );
        assert_eq!(
            when_text(&whole("2026-12-28", "2026-12-30"), &chinese),
            "12/28\u{661f}\u{671f}\u{4e00}\u{81f3}12/30\u{661f}\u{671f}\u{4e09}"
        );
        assert_eq!(
            when_text(&whole("2026-12-28", "2027-01-02"), &english),
            "Monday, December 28, 2026 \u{2013} Saturday, January 2, 2027"
        );
        let short = |name: &str, english| {
            zone_name(name, &TimeZone::get(name).unwrap(), morning.start, english)
        };
        assert_eq!(short("UTC", true), "UTC");
        assert_eq!(short("America/New_York", true), "EST");
        assert_eq!(short("America/New_York", false), "GMT-5");
        assert_eq!(short("Asia/Kolkata", true), "GMT+5:30");
        assert_eq!(short("Europe/London", true), "GMT");
    }

    #[test]
    fn what_repeats_is_offered_by_its_day() {
        let rules = |date| -> Vec<String> {
            repeat_choices(day(date), false)
                .into_iter()
                .filter_map(|(_, rule)| rule)
                .collect()
        };
        assert_eq!(
            rules("2026-11-26"),
            [
                "FREQ=DAILY",
                "FREQ=WEEKLY;BYDAY=TH",
                "FREQ=MONTHLY;BYDAY=4TH",
                "FREQ=MONTHLY",
                "FREQ=YEARLY",
                "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"
            ]
        );
        assert_eq!(rules("2026-11-30")[2], "FREQ=MONTHLY;BYDAY=-1MO");
        assert_eq!(repeat_choices(day("2026-11-26"), true).len(), 9);
    }

    #[test]
    fn a_rule_keeps_what_the_form_does_not_change() {
        let text = "FREQ=MONTHLY;INTERVAL=2;BYDAY=1MO;BYSETPOS=1;UNTIL=20270301T000000Z";
        let mut rule = Rule::parse(text).unwrap();
        assert_eq!(rule.write(), text);
        assert_eq!(rule.last(), Some(day("2027-03-01")));
        rule.interval = 1;
        rule.until = None;
        rule.count = Some(4);
        assert_eq!(rule.write(), "FREQ=MONTHLY;BYDAY=1MO;BYSETPOS=1;COUNT=4");
        assert!(Rule::parse("FREQ=SECONDLY").is_none());
    }

    #[test]
    fn an_all_day_event_ends_on_its_last_day() {
        let time = Time {
            kind: "allDay".into(),
            start: "2026-11-20".into(),
            end: "2026-11-22".into(),
            ..Default::default()
        };
        assert_eq!(
            own_dates(&time),
            Some((day("2026-11-20"), day("2026-11-21")))
        );
    }

    #[test]
    fn colors_are_read_and_written_on() {
        assert_eq!(ink_on(color("#fbd75b")), gpui::black());
        assert_eq!(ink_on(color("#0b8043")), gpui::white());
        assert_eq!(color("none"), color("#039be5"));
    }
}
