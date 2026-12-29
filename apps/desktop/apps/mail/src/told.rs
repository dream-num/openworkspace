//! What is told of addresses, times and files in more than one place.

use jiff::{
    Timestamp,
    civil::{Date, DateTime, Time},
    tz::TimeZone,
};
use ows_ui::{
    when::{Clock, Form},
    who::Card,
};

/// `Ada Example <ada@example.com>` as the name and the address. Without a name, the address stands for it.
pub fn who(written: &str) -> (String, String) {
    let written = written.trim();
    let Some((name, address)) = written.rsplit_once('<') else {
        return (written.to_owned(), written.to_owned());
    };
    let address = address.trim_end_matches('>').trim().to_owned();
    let name = name.trim().trim_matches('"').trim();
    let name = if name.is_empty() { &address } else { name };
    (name.to_owned(), address)
}
/// Their card. Whoever writes is known by their address alone.
pub fn card(written: &str) -> Card {
    let (name, address) = who(written);
    Card::person("", name).email(Some(address).filter(|address| address.contains('@')))
}
pub fn address(written: &str) -> String {
    who(written).1.to_lowercase()
}
/// The names of a list, for a line that has room for no more.
pub fn names(all: &[String]) -> String {
    let names: Vec<_> = all.iter().map(|one| who(one).0).collect();
    names.join(", ")
}
/// Whether something can be written to. The mail server has the last word.
pub fn is_address(written: &str) -> bool {
    let Some((name, domain)) = written.rsplit_once('@') else {
        return false;
    };
    let plain = |part: &str| {
        !part.is_empty()
            && !part.contains(|letter: char| letter.is_whitespace() || "<>(),;\"".contains(letter))
    };
    plain(name)
        && !name.contains('@')
        && plain(domain)
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Several addresses written or pasted into one field.
pub fn split(written: &str) -> Vec<String> {
    let parts = written.split([',', ';', '\n', '\u{ff0c}', '\u{ff1b}']);
    let parts = parts.map(str::trim).filter(|part| !part.is_empty());
    parts.map(str::to_owned).collect()
}

/// How a list dates a message: the time today, the day this year, and the full date before.
pub fn list_time(at: i64, clock: &Clock) -> String {
    let (time, now) = (clock.at(at), clock.now());
    if time.date() == now.date() {
        clock.time_of(&time)
    } else if time.year() == now.year() {
        clock.date_of(time.date())
    } else {
        clock.say(time.date(), Form::Numbers)
    }
}

/// A date with its year, and the time: `Dec 27, 2026, 9:09 AM`.
pub fn full_time(at: i64, clock: &Clock) -> String {
    let time = clock.at(at);
    clock.beside(&clock.dated(time.date()), &clock.time_of(&time))
}

/// The sender's own clock, where it reads another time than the reader's: `9:00 AM UTC+08:00`.
pub fn sender_time(at: i64, offset: Option<&str>, clock: &Clock) -> Option<String> {
    let offset = offset?;
    let (sign, rest) = offset.split_at_checked(1)?;
    let (hours, minutes) = rest.split_once(':')?;
    let east = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
    let east = if sign == "-" { -east } else { east };
    let here = clock.at(at);
    if i64::from(here.offset().seconds()) == east * 60 {
        return None;
    }
    let theirs = Timestamp::from_millisecond(at + east * 60_000).ok()?;
    let time = clock.time_of(&theirs.to_zoned_datetime(TimeZone::UTC));
    Some(format!("{time} UTC{offset}"))
}

/// From when to when an invitation is. A day is said once.
pub fn calendar_span(start: &str, end: Option<&str>, clock: &Clock) -> String {
    let from = calendar_time(start, clock);
    let Some(end) = end.filter(|end| calendar_time(end, clock) != from) else {
        return from;
    };
    let to = match (moment(start, clock), moment(end, clock)) {
        (Some((first, Some(_))), Some((last, Some(time)))) if first == last => clock.time_as(time),
        _ => calendar_time(end, clock),
    };
    format!("{from} \u{2013} {to}")
}

/// A time of an invitation, `20260105T090000Z` or `20260105`, as the reader's clock and calendar have it.
pub fn calendar_time(written: &str, clock: &Clock) -> String {
    match moment(written, clock) {
        Some((day, Some(time))) => clock.beside(&clock.date_of(day), &clock.time_as(time)),
        Some((day, None)) => clock.date_of(day),
        None => written.to_owned(),
    }
}
/// The day it is on, and the time where it has one.
fn moment(written: &str, clock: &Clock) -> Option<(Date, Option<Time>)> {
    let digits: String = written.chars().filter(char::is_ascii_digit).collect();
    let part = |from: usize, to: usize| digits.get(from..to)?.parse::<i16>().ok();
    let day = Date::new(part(0, 4)?, part(4, 6)? as i8, part(6, 8)? as i8).ok()?;
    let Some(hour) = part(8, 10) else {
        return Some((day, None));
    };
    let time = Time::new(hour as i8, part(10, 12).unwrap_or(0) as i8, 0, 0).ok()?;
    let zone = if written.ends_with('Z') {
        TimeZone::UTC
    } else {
        clock.zone.clone()
    };
    let at = zone.to_timestamp(DateTime::from_parts(day, time)).ok()?;
    let here = clock.at(at.as_millisecond());
    Some((here.date(), Some(here.time())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_ui::Language;

    #[test]
    fn a_sender_has_a_name_and_an_address() {
        assert_eq!(who("\"Example, Ada\" <Ada@example.com>").0, "Example, Ada");
        assert_eq!(who("<ada@example.com>").0, "ada@example.com");
        assert_eq!(address("Ada <Ada@Example.com>"), "ada@example.com");
        assert_eq!(names(&["Ada <a@b.c>".into(), "g@b.c".into()]), "Ada, g@b.c");
    }

    #[test]
    fn addresses_are_told_from_words() {
        assert!(is_address("ada+news@example.com"));
        for no in [
            "ada",
            "ada@",
            "@example.com",
            "a b@example.com",
            "a@b@c",
            "a@.b",
        ] {
            assert!(!is_address(no), "{no}");
        }
        assert_eq!(split("a@b.c; d@e.f,\n g@h.i").len(), 3);
    }

    #[test]
    fn a_list_says_the_time_the_day_or_the_date() {
        let mut clock = Clock::new(Language::English);
        clock.place("Asia/Tokyo");
        // Noon of 27 December 2026 there.
        let now = 1_798_340_400_000;
        clock.fixed = Timestamp::from_millisecond(now).ok();
        let hour = 3_600_000;
        assert_eq!(list_time(now - hour, &clock), "11:00 AM");
        assert_eq!(list_time(now - 24 * hour, &clock), "Dec 26");
        assert_eq!(list_time(now - 366 * 24 * hour, &clock), "12/26/2025");
        assert_eq!(full_time(now, &clock), "Dec 27, 2026, 12:00 PM");
        clock.language = Language::Chinese;
        assert_eq!(list_time(now - 366 * 24 * hour, &clock), "2025/12/26");
    }

    #[test]
    fn times_are_the_readers() {
        let mut clock = Clock::new(Language::English);
        clock.place("Asia/Tokyo");
        assert!(calendar_time("20260105T000000Z", &clock).contains("9:00"));
        assert!(!calendar_time("20260105", &clock).contains(':'));
        assert_eq!(calendar_time("soon", &clock), "soon");
        let span = calendar_span("20260105T000000Z", Some("20260105T010000Z"), &clock);
        assert_eq!(span.matches("Jan").count(), 1, "{span}");
        let span = calendar_span("20260105", Some("20260106"), &clock);
        assert_eq!(span.matches("Jan").count(), 2, "{span}");
        let at = 1_767_571_200_000;
        assert_eq!(sender_time(at, Some("+09:00"), &clock), None);
        assert!(
            sender_time(at, Some("-05:00"), &clock)
                .unwrap()
                .ends_with("UTC-05:00")
        );
    }
}
