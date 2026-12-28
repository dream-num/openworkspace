//! When a flow that runs every week would run for the first time, by the rules of the workspace's scheduler. The page's
//! is `modules/models/client/weekly-preview.ts`.

use jiff::{
    Timestamp, ToSpan, ZonedDateTime,
    civil::{Time, Weekday},
    tz::{AmbiguousOffset, TimeZone},
};
use serde_json::Value;

/// The day as the workspace writes it.
pub fn day(name: &str) -> Option<Weekday> {
    Some(match name {
        "Monday" => Weekday::Monday,
        "Tuesday" => Weekday::Tuesday,
        "Wednesday" => Weekday::Wednesday,
        "Thursday" => Weekday::Thursday,
        "Friday" => Weekday::Friday,
        "Saturday" => Weekday::Saturday,
        "Sunday" => Weekday::Sunday,
        _ => return None,
    })
}

/// `09:05`, and nothing else.
fn time(hour: &str) -> Option<Time> {
    let two = |part: &str| {
        let is_number = part.len() == 2 && part.bytes().all(|digit| digit.is_ascii_digit());
        is_number.then(|| part.parse::<i8>().ok()).flatten()
    };
    let (hours, minutes) = hour.split_once(':')?;
    Time::new(two(hours)?, two(minutes)?, 0, 0).ok()
}

/// The hour a suggestion has: the owner's own, the one that was seen, or the one of drafts from before there was any.
pub fn hour(draft: &Value) -> String {
    ["selectedLocalTime", "suggestedLocalTime"]
        .iter()
        .filter_map(|name| draft[name].as_str())
        .find(|hour| time(hour).is_some())
        .unwrap_or("09:00")
        .to_owned()
}

/// Today may be over already, and an hour that the clocks skip has no run. One that they repeat runs at the first.
pub fn next(day: Weekday, hour: &str, zone: &TimeZone, now: Timestamp) -> Option<ZonedDateTime> {
    let time = time(hour)?;
    let today = now.to_zoned_datetime(zone.clone()).date();
    let first = today.checked_add(i64::from(today.weekday().until(day)).days());
    let first = first.ok()?;
    [0, 7, 14].into_iter().find_map(|days| {
        let at = first.checked_add(days.days()).ok()?.to_datetime(time);
        let at = zone.to_ambiguous_zoned_datetime(at);
        if matches!(at.offset(), AmbiguousOffset::Gap { .. }) {
            return None;
        }
        at.earlier().ok().filter(|at| at.timestamp() > now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn runs(day: Weekday, hour: &str, zone: &str, now: &str) -> Option<String> {
        let zone = TimeZone::get(zone).unwrap();
        let next = next(day, hour, &zone, now.parse().unwrap());
        next.map(|next| next.timestamp().to_string())
    }

    #[test]
    fn the_first_run_is_the_next_time_of_that_day() {
        // A Tuesday.
        let now = "2026-12-29T08:00:00Z";
        let monday = runs(Weekday::Monday, "14:30", "UTC", now);
        assert_eq!(monday.as_deref(), Some("2027-01-04T14:30:00Z"));
        let today = runs(Weekday::Tuesday, "14:30", "UTC", now);
        assert_eq!(today.as_deref(), Some("2026-12-29T14:30:00Z"));
        let over = runs(Weekday::Tuesday, "07:30", "UTC", now);
        assert_eq!(over.as_deref(), Some("2027-01-05T07:30:00Z"));
        // It is Tuesday evening there already.
        let elsewhere = runs(Weekday::Tuesday, "15:30", "Asia/Shanghai", now);
        assert_eq!(elsewhere.as_deref(), Some("2027-01-05T07:30:00Z"));
    }

    #[test]
    fn an_hour_that_is_skipped_waits_a_week_and_a_repeated_one_runs_once() {
        let zone = "Europe/Berlin";
        let skipped = runs(Weekday::Sunday, "02:30", zone, "2026-03-28T12:00:00Z");
        assert_eq!(skipped.as_deref(), Some("2026-04-05T00:30:00Z"));
        let repeated = runs(Weekday::Sunday, "02:30", zone, "2026-10-24T12:00:00Z");
        assert_eq!(repeated.as_deref(), Some("2026-10-25T00:30:00Z"));
    }

    #[test]
    fn the_owners_hour_goes_before_the_one_that_was_seen() {
        assert_eq!(hour(&json!({ "suggestedLocalTime": "14:30" })), "14:30");
        let both = json!({ "selectedLocalTime": "08:15", "suggestedLocalTime": "14:30" });
        assert_eq!(hour(&both), "08:15");
        for wrong in ["24:00", "8:15", "+8:15", ""] {
            assert_eq!(hour(&json!({ "selectedLocalTime": wrong })), "09:00");
        }
    }
}
