//! What Calendar shows on the Workbench's desk: the person's own events and the ones they are invited to, and what is
//! reckoned of a day. The page's side is `modules/calendar/client/agenda.ts`. Times are milliseconds since 1970.

use crate::{
    layout::{add_days, is_weekend},
    model,
};
use gpui::{Hsla, SharedString};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ows_api::calendar::{calendar_list::Calendar, event_list::Occurrence};
use ows_ui::Route;
use std::collections::HashSet;

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;

#[derive(Clone, Debug, PartialEq)]
pub struct AgendaEvent {
    pub id: String,
    pub event: String,
    pub title: SharedString,
    pub route: Route,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub color: Hsla,
    pub location: Option<SharedString>,
    /// A meeting held elsewhere. One of the workspace's own is `meeting`, and its room is asked for when it is near.
    pub join: Option<String>,
    pub meeting: bool,
    /// The start its rule gave this occurrence, by which one of several is named.
    pub occurrence: String,
    pub recurring: bool,
    /// Its time may be changed by this person.
    pub editable: bool,
    /// An invitation, with what was answered.
    pub invited: bool,
    pub response: Option<String>,
    /// Time kept for oneself.
    pub focus: bool,
}
impl AgendaEvent {
    /// Names the one occurrence a widget shows: the scope and the occurrence of a change. Without them Calendar takes a
    /// change to be for the whole series.
    pub fn only_this(&self) -> (Option<String>, Option<String>) {
        if self.recurring {
            (Some("this".into()), Some(self.occurrence.clone()))
        } else {
            (None, None)
        }
    }
}

pub fn agenda_events(
    occurrences: &[Occurrence],
    calendars: &[Calendar],
    me: &str,
    untitled: &SharedString,
) -> Vec<AgendaEvent> {
    let own = |id: &str| {
        let mut calendars = calendars.iter();
        calendars.any(|one| one.id == id && one.owner.id == me)
    };
    let mut seen = HashSet::new();
    let shown = occurrences.iter().filter(|one| {
        one.hidden != Some(true)
            && !one.event.is_empty()
            && one.response.as_deref() != Some("declined")
            && (own(&one.calendar) || one.invited == Some(true))
            && seen.insert((&one.event, &one.recurrence_id))
    });
    let mut events: Vec<_> = shown.filter_map(|one| event_of(one, untitled)).collect();
    events.sort_by_key(|one| (!one.all_day, one.start, one.end));
    events
}
fn event_of(one: &Occurrence, untitled: &SharedString) -> Option<AgendaEvent> {
    let at = |text: &str| Some(text.parse::<Timestamp>().ok()?.as_millisecond());
    let all_day = one.time.kind == "allDay";
    let invited = one.invited == Some(true);
    let away = one.conference_url.as_ref().filter(|url| !url.is_empty());
    let route = Route::of(["calendar"])
        .with("calendar", &one.calendar)
        .with("event", &one.event)
        .with("anchor", "1")
        .with("occurrence", &one.recurrence_id);
    Some(AgendaEvent {
        id: one.id.clone(),
        event: one.event.clone(),
        title: if one.title.is_empty() {
            untitled.clone()
        } else {
            one.title.clone().into()
        },
        route,
        start: at(&one.start)?,
        end: at(&one.end)?,
        all_day,
        color: model::color(&one.color),
        location: (one.location.clone())
            .filter(|place| !place.is_empty())
            .map(Into::into),
        join: away.filter(|url| is_safe(url)).cloned(),
        meeting: one.meeting == Some(true) && away.is_none(),
        occurrence: one.recurrence_id.clone(),
        recurring: one.recurring,
        editable: one.can_edit && !invited && !all_day,
        invited,
        response: one.response.clone(),
        focus: one.event_kind.as_deref() == Some("focusTime"),
    })
}
fn is_safe(url: &str) -> bool {
    (url.get(..8)).is_some_and(|start| start.eq_ignore_ascii_case("https://"))
}

/// Another day by the clock on the wall, as in Calendar, since a day on which the clocks change has no 24 hours, and
/// minutes as they pass. An event within one day keeps its length, also where the hour it moves to is skipped or comes
/// twice.
pub fn moved_by(start: i64, end: i64, days: i32, minutes: i64, zone: &TimeZone) -> (i64, i64) {
    let shift = |at: i64| {
        if days == 0 {
            return at;
        }
        let wall = zone.to_datetime(instant(at));
        let there = add_days(wall.date(), days).to_datetime(wall.time());
        model::instant(there, zone).as_millisecond()
    };
    let date = |at: i64| zone.to_datetime(instant(at)).date();
    let from = shift(start);
    let to = if date(start) == date(end - 1) {
        from + end - start
    } else {
        shift(end)
    };
    (from + minutes * MINUTE, to + minutes * MINUTE)
}
pub fn instant(at: i64) -> Timestamp {
    Timestamp::from_millisecond(at).unwrap_or(Timestamp::UNIX_EPOCH)
}
/// When a day begins.
pub fn start_of(date: Date, zone: &TimeZone) -> i64 {
    model::instant(date.at(0, 0, 0, 0), zone).as_millisecond()
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgendaDay {
    pub date: Date,
    pub start: i64,
    pub end: i64,
    pub events: Vec<AgendaEvent>,
}

/// One day with its events.
pub fn day_on(events: &[AgendaEvent], date: Date, zone: &TimeZone) -> AgendaDay {
    let (start, end) = (start_of(date, zone), start_of(add_days(date, 1), zone));
    let on = |one: &&AgendaEvent| one.start < end && one.end > start;
    let events = events.iter().filter(on).cloned().collect();
    AgendaDay {
        date,
        start,
        end,
        events,
    }
}
/// The next days with their events, today first. An event over several days is on each of them.
pub fn agenda_days(
    events: &[AgendaEvent],
    zone: &TimeZone,
    today: Date,
    count: i32,
) -> Vec<AgendaDay> {
    let days = (0..count).map(|day| day_on(events, add_days(today, day), zone));
    days.collect()
}

/// The one to be ready for: under way or next. An event of the whole day waits for nothing.
pub fn next_of(events: &[AgendaEvent], now: i64) -> Option<&AgendaEvent> {
    let waiting = events.iter().filter(|one| !one.all_day && one.end > now);
    waiting.min_by_key(|one| one.start)
}

/// The days worth a column: today, and after it the working days and the others that have something.
pub fn days_ahead(days: Vec<AgendaDay>, count: usize) -> Vec<AgendaDay> {
    let today = days.first().map(|day| day.date);
    let (mut shown, rest): (Vec<_>, Vec<_>) = days.into_iter().partition(|day| {
        Some(day.date) == today || !is_weekend(day.date) || !day.events.is_empty()
    });
    shown.extend(rest);
    shown.truncate(count);
    shown.sort_by_key(|day| day.start);
    shown
}

/// The hours a gap or an uninterrupted stretch is looked for in, and the shortest that is worth naming.
pub const WORKDAY: (i64, i64) = (9, 18);
const WORTH: i64 = 30 * MINUTE;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gap {
    pub start: i64,
    pub end: i64,
}
impl Gap {
    pub fn length(self) -> i64 {
        self.end - self.start
    }
}

/// What is still free of a day's working hours, from the next five minutes on.
pub fn gaps<'a>(
    start: i64,
    events: impl IntoIterator<Item = &'a AgendaEvent>,
    now: i64,
) -> Vec<Gap> {
    let mut free = vec![];
    let last = start + WORKDAY.1 * HOUR;
    let mut at = start + WORKDAY.0 * HOUR;
    if now > start {
        at = at.max(ceil(now, 5 * MINUTE));
    }
    let mut timed: Vec<_> = events.into_iter().filter(|one| !one.all_day).collect();
    timed.sort_by_key(|one| one.start);
    for event in timed {
        let end = event.start.min(last);
        if end - at >= WORTH {
            free.push(Gap { start: at, end });
        }
        at = at.max(event.end);
    }
    if last - at >= WORTH {
        free.push(Gap {
            start: at,
            end: last,
        });
    }
    free
}
/// The next whole one of a length of time.
pub fn ceil(at: i64, length: i64) -> i64 {
    -(-at).div_euclid(length) * length
}
/// Where an event is offered first in a day that has no gap: at the next half hour of it.
pub fn first_gap(day: &AgendaDay, now: i64) -> Gap {
    let gaps = gaps(day.start, &day.events, now);
    gaps.first().copied().unwrap_or(Gap {
        start: (day.start + WORKDAY.0 * HOUR).max(ceil(now, WORTH)),
        end: day.end,
    })
}

/// What someone writes to put an event in: its title, after a time when they name one.
pub fn named(text: &str) -> (Option<i64>, &str) {
    let text = text.trim();
    timed(text).map_or((None, text), |(minutes, title)| (Some(minutes), title))
}
fn timed(text: &str) -> Option<(i64, &str)> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let (hour, rest) = text.split_at(digits(text).min(2));
    let rest = rest.strip_prefix([':', '\u{ff1a}', '.'])?;
    if digits(rest) < 2 {
        return None;
    }
    let (minute, rest) = rest.split_at(2);
    let (hour, minute) = (hour.parse::<i64>().ok()?, minute.parse::<i64>().ok()?);
    let rest = rest.trim();
    let after = rest.strip_prefix(['-', '\u{2013}', ',', '\u{ff0c}']);
    let title = after.map(str::trim).filter(|title| !title.is_empty());
    let title = title.unwrap_or(rest);
    // "14:00" alone is a title.
    (hour < 24 && minute < 60 && !title.is_empty()).then_some((hour * 60 + minute, title))
}

/// Where one of a day's timed events stands beside those it overlaps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lane {
    pub event: usize,
    pub lane: usize,
    pub of: usize,
}
/// Where a day's timed events stand side by side when they overlap: the lane of each and how many there are beside it.
/// `times` are their beginnings and ends.
pub fn lanes(times: &[(i64, i64)]) -> Vec<Lane> {
    let mut order: Vec<usize> = (0..times.len()).collect();
    order.sort_by_key(|at| (times[*at].0, -times[*at].1));
    let mut placed: Vec<Lane> = vec![];
    // Where the group begins of which the last one placed is.
    let mut group = 0;
    let mut until = i64::MIN;
    let close = |group: &mut [Lane]| {
        let of = group.iter().map(|one| one.lane + 1).max().unwrap_or(1);
        for one in group {
            one.of = of;
        }
    };
    for event in order {
        let (start, end) = times[event];
        if start >= until {
            close(&mut placed[group..]);
            group = placed.len();
        }
        let taken = |lane: usize| {
            let mut group = placed[group..].iter();
            group.any(|one| one.lane == lane && times[one.event].1 > start)
        };
        let lane = (0..).find(|lane| !taken(*lane)).unwrap_or(0);
        placed.push(Lane { event, lane, of: 1 });
        until = until.max(end);
    }
    close(&mut placed[group..]);
    placed
}

/// A day over its working hours, longer when something is earlier or later.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub from: i64,
    pub to: i64,
    /// Where the time is now, as a share of its length.
    pub now: Option<f32>,
    pub blocks: Vec<Part>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    pub color: Hsla,
    pub past: bool,
    /// Shares of its length.
    pub start: f32,
    pub length: f32,
}
pub fn ribbon(day: &AgendaDay, now: i64) -> Ribbon {
    let start = day.start;
    let timed = || day.events.iter().filter(|one| !one.all_day);
    let floor = |at: i64| start + (at - start).div_euclid(HOUR) * HOUR;
    let first = timed().map(|one| floor(one.start)).min();
    let last = timed().map(|one| start + ceil(one.end - start, HOUR)).max();
    let from = (start + WORKDAY.0 * HOUR).min(first.unwrap_or(i64::MAX));
    let to = (start + WORKDAY.1 * HOUR).max(last.unwrap_or(i64::MIN));
    let (from, to) = (from.max(start), to.min(day.end));
    let share = |at: i64| ((at - from) as f32 / (to - from) as f32).clamp(0., 1.);
    let blocks = timed().map(|one| Part {
        id: one.id.clone(),
        color: one.color,
        past: one.end <= now,
        start: share(one.start),
        length: share(one.end) - share(one.start),
    });
    Ribbon {
        from,
        to,
        now: (now > from && now < to).then(|| share(now)),
        blocks: blocks.collect(),
    }
}

/// The hours that are named under a ribbon. A name such as `\u{4e0a}\u{5348}1\u{6642}` is as wide as two others: every
/// second one stands there then.
pub fn hour_marks(first: i64, last: i64, name: impl Fn(i64) -> String) -> Vec<(i64, String)> {
    let step = match last - first {
        15.. => 4,
        9.. => 3,
        _ => 2,
    };
    let mut marks: Vec<_> = (first..=last)
        .step_by(step)
        .map(|hour| (hour, name(hour)))
        .collect();
    let wide = |letter: char| if letter > '\u{2e7f}' { 2 } else { 1 };
    if (marks.iter()).any(|(_, name)| name.chars().map(wide).sum::<i32>() > 6) {
        marks = marks.into_iter().step_by(2).collect();
    }
    marks
}

#[cfg(test)]
#[path = "agenda_tests.rs"]
mod tests;
