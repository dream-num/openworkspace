//! The cases of the page's `modules/calendar/client/agenda.test.ts`, so that both sides reckon alike.

use super::*;
use ows_api::calendar::event_list::Time;

const NOW: &str = "2026-12-25T10:20:00Z";

fn ms(at: &str) -> i64 {
    at.parse::<Timestamp>().unwrap().as_millisecond()
}
fn zone() -> TimeZone {
    TimeZone::get("Europe/Berlin").unwrap()
}
fn today() -> Date {
    jiff::civil::date(2026, 12, 25)
}
fn item(event: &str, start: &str, end: &str) -> Occurrence {
    Occurrence {
        id: format!("{event}{start}"),
        event: event.into(),
        calendar: "mine".into(),
        recurrence_id: start.into(),
        time: Time {
            kind: "instant".into(),
            ..Default::default()
        },
        start: start.into(),
        end: end.into(),
        title: event.into(),
        color: "#1967d2".into(),
        ..Default::default()
    }
}
fn read(items: &[Occurrence]) -> Vec<AgendaEvent> {
    let calendar = |id: &str, owner: &str| {
        let mut one = Calendar {
            id: id.into(),
            ..Default::default()
        };
        one.owner.id = owner.into();
        one
    };
    let calendars = [calendar("mine", "ada"), calendar("team", "grace")];
    agenda_events(items, &calendars, "ada", &"Untitled".into())
}
fn titles(events: &[AgendaEvent]) -> Vec<&str> {
    events.iter().map(|one| one.title.as_ref()).collect()
}

#[test]
fn the_agenda_is_the_persons_own_events_and_their_invitations_each_once() {
    let team = || "team".to_owned();
    let review = item("review", "2026-12-25T13:00:00Z", "2026-12-25T14:00:00Z");
    let events = read(&[
        Occurrence {
            conference_url: Some("https://meet.example.com/a".into()),
            ..review.clone()
        },
        Occurrence {
            calendar: team(),
            invited: Some(true),
            ..review
        },
        Occurrence {
            calendar: team(),
            ..item("others", "2026-12-25T11:00:00Z", "2026-12-25T12:00:00Z")
        },
        Occurrence {
            calendar: team(),
            invited: Some(true),
            title: String::new(),
            meeting: Some(true),
            ..item("invited", "2026-12-25T09:00:00Z", "2026-12-25T09:30:00Z")
        },
        Occurrence {
            response: Some("declined".into()),
            ..item("declined", "2026-12-25T15:00:00Z", "2026-12-25T16:00:00Z")
        },
        Occurrence {
            hidden: Some(true),
            ..item("hidden", "2026-12-25T15:00:00Z", "2026-12-25T16:00:00Z")
        },
        Occurrence {
            conference_url: Some("javascript:alert(1)".into()),
            ..item("unsafe", "2026-12-26T09:00:00Z", "2026-12-26T10:00:00Z")
        },
        Occurrence {
            time: Time {
                kind: "allDay".into(),
                ..Default::default()
            },
            ..item("trip", "2026-12-24T23:00:00Z", "2026-12-26T23:00:00Z")
        },
    ]);
    assert_eq!(titles(&events), ["trip", "Untitled", "review", "unsafe"]);
    assert_eq!(
        events[2].join.as_deref(),
        Some("https://meet.example.com/a")
    );
    assert_eq!(events[3].join, None);
    let meetings: Vec<_> = events.iter().map(|one| one.meeting).collect();
    assert_eq!(meetings, [false, true, false, false]);
    let next = |at: &str| next_of(&events, ms(at)).map(|one| one.title.as_ref());
    assert_eq!(next(NOW), Some("review"));
    assert_eq!(next("2026-12-25T09:10:00Z"), Some("Untitled"));
    assert_eq!(next("2026-12-27T09:10:00Z"), None);
    let days = agenda_days(&events, &zone(), today(), 3);
    let days: Vec<_> = days
        .iter()
        .map(|day| (day.date.to_string(), titles(&day.events)))
        .collect();
    assert_eq!(
        days,
        [
            ("2026-12-25".to_owned(), vec!["trip", "Untitled", "review"]),
            ("2026-12-26".to_owned(), vec!["trip", "unsafe"]),
            ("2026-12-27".to_owned(), vec![]),
        ]
    );
}

#[test]
fn the_ribbon_names_fewer_hours_where_a_language_takes_more_room_for_one() {
    let hours = |first, last, name: &dyn Fn(i64) -> String| {
        let marks = hour_marks(first, last, name).into_iter();
        marks.map(|(hour, _)| hour).collect::<Vec<_>>()
    };
    assert_eq!(hours(9, 18, &|hour| hour.to_string()), [9, 12, 15, 18]);
    let twelve = |hour| (hour + 11) % 12 + 1;
    let short = |hour| format!("{} PM", twelve(hour));
    assert_eq!(hours(1, 22, &short), [1, 5, 9, 13, 17, 21]);
    let long = |hour| format!("\u{4e0a}\u{5348}{}\u{6642}", twelve(hour));
    assert_eq!(hours(1, 22, &long), [1, 9, 17]);
}

#[test]
fn the_ribbon_covers_the_working_day_and_stretches_for_what_is_outside_it() {
    let events = read(&[
        item("a", "2026-12-25T08:00:00Z", "2026-12-25T10:00:00Z"),
        item("b", "2026-12-25T19:30:00Z", "2026-12-25T20:30:00Z"),
    ]);
    let days = agenda_days(&events, &zone(), today(), 2);
    let shown = ribbon(&days[0], ms(NOW));
    assert_eq!((shown.from - days[0].start) / HOUR, 9);
    assert_eq!((shown.to - days[0].start) / HOUR, 22);
    let hours = |share: f32| (share * 13. * 100.).round() / 100.;
    let blocks: Vec<_> = (shown.blocks.iter())
        .map(|one| (hours(one.start), hours(one.length), one.past))
        .collect();
    assert_eq!(blocks, [(0., 2., true), (11.5, 1., false)]);
    assert!(shown.now.is_some_and(|now| now > 0.15 && now < 0.2));
    assert_eq!(ribbon(&days[1], ms(NOW)).now, None);
}

#[test]
fn the_days_ahead_leave_out_an_empty_weekend_and_take_it_back_to_fill_the_row() {
    let events = read(&[item("trip", "2026-12-27T10:00:00Z", "2026-12-27T11:00:00Z")]);
    let days = agenda_days(&events, &zone(), today(), 7);
    let dates = |days: &[AgendaDay]| -> Vec<i8> { days.iter().map(|day| day.date.day()).collect() };
    assert_eq!(dates(&days_ahead(days.clone(), 4)), [25, 27, 28, 29]);
    assert_eq!(dates(&days_ahead(days.clone(), 7)), dates(&days));
}

#[test]
fn the_gaps_of_a_day_are_what_its_events_leave_of_the_working_hours_from_now_on() {
    let events = read(&[
        item("a", "2026-12-25T10:00:00Z", "2026-12-25T11:00:00Z"),
        item("b", "2026-12-25T10:30:00Z", "2026-12-25T12:00:00Z"),
        item("c", "2026-12-25T12:20:00Z", "2026-12-25T13:00:00Z"),
        item("d", "2026-12-28T08:00:00Z", "2026-12-28T09:00:00Z"),
        Occurrence {
            time: Time {
                kind: "allDay".into(),
                ..Default::default()
            },
            ..item("trip", "2026-12-24T23:00:00Z", "2026-12-25T23:00:00Z")
        },
    ]);
    let days = agenda_days(&events, &zone(), today(), 4);
    let hours = |at: usize| -> Vec<_> {
        let (day, now) = (&days[at], ms(NOW));
        let hour = |at: i64| (at - day.start) / HOUR;
        let free = gaps(day.start, &day.events, now).into_iter();
        free.map(|gap| (hour(gap.start), hour(gap.end))).collect()
    };
    assert_eq!(hours(0), [(14, 18)]);
    assert_eq!(hours(3), [(10, 18)]);
    let late = ms("2026-12-25T16:45:00Z");
    assert_eq!(gaps(days[0].start, &days[0].events, late), []);
    // Then the next half hour is offered, and on another day its working hours.
    let first =
        |at: usize| (first_gap(&days[at], late).start - days[at].start) as f32 / HOUR as f32;
    assert!((first(0) - 18.).abs() < 0.01);
    assert!((first(1) - 9.).abs() < 0.01);
}

#[test]
fn a_time_written_before_a_title_says_when_and_everything_else_is_the_title() {
    for (text, expected) in [
        (
            "15:30 Contract with legal",
            (Some(930), "Contract with legal"),
        ),
        ("9\u{ff1a}05\u{ff0c}Standup", (Some(545), "Standup")),
        ("9.05 - Standup", (Some(545), "Standup")),
        (" 24:10 is no time ", (None, "24:10 is no time")),
        ("14:00", (None, "14:00")),
        ("Ship 1.0", (None, "Ship 1.0")),
        ("1.0 ships", (None, "1.0 ships")),
        ("\u{5341}\u{70b9}", (None, "\u{5341}\u{70b9}")),
    ] {
        assert_eq!(named(text), expected, "{text}");
    }
}

#[test]
fn events_that_overlap_stand_side_by_side_and_only_they_share_the_width() {
    let placed = lanes(&[(1, 3), (2, 4), (3, 5), (6, 7)]);
    let placed: Vec<_> = placed.iter().map(|one| (one.lane, one.of)).collect();
    assert_eq!(placed, [(0, 2), (1, 2), (0, 2), (0, 1)]);
    assert_eq!(lanes(&[]), []);
}

#[test]
fn a_widget_names_the_one_occurrence_it_shows() {
    let events = read(&[
        item("a", "2026-12-25T08:00:00Z", "2026-12-25T10:00:00Z"),
        Occurrence {
            recurring: true,
            ..item("b", "2026-12-26T08:00:00Z", "2026-12-26T10:00:00Z")
        },
    ]);
    assert_eq!(events[0].only_this(), (None, None));
    let (scope, occurrence) = events[1].only_this();
    assert_eq!(scope.as_deref(), Some("this"));
    assert_eq!(occurrence.as_deref(), Some("2026-12-26T08:00:00Z"));
}

#[test]
fn an_event_keeps_its_time_by_the_clock_when_it_moves_over_a_day_the_clocks_change() {
    // Berlin goes to summer time on 2027-03-28 and back on 2027-10-31.
    for (from, days, minutes, to) in [
        (
            ("2027-03-27T09:00:00Z", "2027-03-27T10:00:00Z"),
            1,
            0,
            ("2027-03-28T08:00:00Z", "2027-03-28T09:00:00Z"),
        ),
        (
            ("2027-10-30T08:00:00Z", "2027-10-30T09:00:00Z"),
            2,
            30,
            ("2027-11-01T09:30:00Z", "2027-11-01T10:30:00Z"),
        ),
        (
            ("2026-12-25T22:45:00Z", "2026-12-25T23:15:00Z"),
            0,
            30,
            ("2026-12-25T23:15:00Z", "2026-12-25T23:45:00Z"),
        ),
        // Half past two is skipped on one of these days and comes twice on the other. The half hour stays one.
        (
            ("2027-03-27T01:30:00Z", "2027-03-27T02:00:00Z"),
            1,
            0,
            ("2027-03-28T01:30:00Z", "2027-03-28T02:00:00Z"),
        ),
        (
            ("2027-10-31T01:30:00Z", "2027-10-31T02:00:00Z"),
            0,
            15,
            ("2027-10-31T01:45:00Z", "2027-10-31T02:15:00Z"),
        ),
        // One that goes on past midnight ends at the hour it did.
        (
            ("2027-03-27T21:00:00Z", "2027-03-28T04:00:00Z"),
            1,
            0,
            ("2027-03-28T20:00:00Z", "2027-03-29T04:00:00Z"),
        ),
        (
            ("2027-10-31T08:00:00Z", "2027-10-31T09:00:00Z"),
            -1,
            0,
            ("2027-10-30T07:00:00Z", "2027-10-30T08:00:00Z"),
        ),
    ] {
        let moved = moved_by(ms(from.0), ms(from.1), days, minutes, &zone());
        assert_eq!(moved, (ms(to.0), ms(to.1)), "{from:?} {days} {minutes}");
    }
}
