//! Calendar's widgets of the Workbench's desk, in every size, on a real workspace: `OWS_TOUR_OTHER` holds the session of
//! someone else there, who invites. See `apps/desktop/AGENTS.md`.

use gpui::point;
use jiff::{Timestamp, ToSpan, civil::Date};
use ows_client::{Address, Api, Client};
use ows_shell::testing::desk;
use ows_ui::{Language, When, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

const AGENDA: &str = "calendar.agenda";
const FOCUS: &str = "calendar.focus";
const SIZES: [(&str, Size); 7] = [
    (AGENDA, Size::Icon),
    (AGENDA, Size::Small),
    (AGENDA, Size::Medium),
    (AGENDA, Size::Large),
    (AGENDA, Size::Xlarge),
    (FOCUS, Size::Small),
    (FOCUS, Size::Medium),
];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];

/// Every size on a desk of six columns, of four, and of the small square places.
#[test]
#[ignore = "needs a workspace that runs"]
fn every_size() {
    for (name, look, language) in LOOKS {
        for (width, columns) in [(1160., "wide"), (800., "four"), (366., "small")] {
            let title = format!("{name}-{columns}");
            let apps = vec![ows_calendar::entry()];
            let Some(mut tour) = desk(&title, look, language, width, apps, &SIZES) else {
                return;
            };
            tour.wait("plan");
            tour.wait("focus-now");
            tour.pass(Duration::from_millis(900));
            tour.shot("sizes");
        }
    }
}

/// One walk at a time: they share the calendar of one person.
static ALONE: Mutex<()> = Mutex::new(());

/// What a walk makes, which is gone when the walk is over, however that ends.
struct Own {
    _alone: MutexGuard<'static, ()>,
    ada: Api,
    grace: Api,
    /// The events, and by whom they were made.
    made: RefCell<Vec<(bool, String)>>,
}
impl Own {
    fn new() -> Option<Self> {
        let (address, cookie) = Tour::at()?;
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let other = std::env::var("OWS_TOUR_OTHER").expect("OWS_TOUR_OTHER names a file");
        let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER can be read");
        let api = |cookie: &str| {
            let address = Address::parse(&address).expect("an address").unencrypted();
            Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
        };
        Some(Self {
            _alone: alone,
            ada: api(&cookie),
            grace: api(&other),
            made: RefCell::default(),
        })
    }
    fn make(&self, by_other: bool, event: &Value) -> String {
        let who = if by_other { &self.grace } else { &self.ada };
        let made = call(who, "calendar.event.create", event);
        let id = made["id"].as_str().expect("an event").to_owned();
        self.made.borrow_mut().push((by_other, id.clone()));
        id
    }
    /// The coming occurrences of what is named so, as the workspace has them.
    fn found(&self, title: &str) -> Vec<Value> {
        let (from, to) = (
            Timestamp::now() - 48.hours(),
            Timestamp::now() + 720.hours(),
        );
        let input = json!({ "from": from.to_string(), "to": to.to_string() });
        let list = call(&self.ada, "calendar.event.list", &input);
        let all = list["occurrences"].as_array().cloned().unwrap_or_default();
        let found: Vec<_> = all
            .into_iter()
            .filter(|one| one["title"] == title)
            .collect();
        // What was made on the desk goes with the walk too.
        for one in found.iter().filter(|one| one["canEdit"] == true) {
            let id = one["event"].as_str().expect("an event").to_owned();
            let mut made = self.made.borrow_mut();
            if made.iter().all(|(_, known)| *known != id) {
                made.push((false, id));
            }
        }
        found
    }
    fn starts(&self, title: &str) -> Vec<Timestamp> {
        let found = self.found(title).into_iter();
        let start = |one: Value| one["start"].as_str().and_then(|start| start.parse().ok());
        found.filter_map(start).collect()
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        for (by_other, event) in self.made.take() {
            let who = if by_other { &self.grace } else { &self.ada };
            // Some are gone already: that is what the walk was about.
            let _ = who.call_value("calendar.event.delete", &json!({ "event": event }));
        }
    }
}
fn call(who: &Api, id: &str, input: &Value) -> Value {
    who.call_value(id, input).expect(id)
}
fn becomes(tour: &mut Tour, what: &str, is: impl Fn() -> bool) {
    for _ in 0..40 {
        if is() {
            return;
        }
        tour.pass(Duration::from_millis(150));
    }
    tour.picture("lost");
    panic!("{what} did not come");
}
fn named(what: &str) -> String {
    format!("Desk {what} {}", Timestamp::now().as_millisecond())
}
fn one(name: &str, widget: &str, size: Size) -> Option<Tour> {
    let apps = vec![ows_calendar::entry()];
    let size = [(widget, size)];
    desk(name, "clear:light", Language::English, 1160., apps, &size)
}
fn today(tour: &mut Tour) -> Date {
    tour.update(|_, cx| cx.clock().now().date())
}
fn at(tour: &mut Tour, date: Date, hour: i8) -> Timestamp {
    let zone = tour.update(|_, cx| cx.clock().zone.clone());
    let time = date.at(hour, 0, 0, 0).to_zoned_datetime(zone);
    time.expect("a time").timestamp()
}
fn hours(start: Timestamp, minutes: i64) -> Value {
    json!({ "kind": "instant", "start": start.to_string(), "end": (start + minutes.minutes()).to_string() })
}
/// The toast leaves room for the next one.
fn undo(tour: &mut Tour) {
    tour.click("toast-action");
    tour.pass(Duration::from_millis(400));
}

#[test]
#[ignore = "needs a workspace that runs"]
fn a_meeting_about_to_begin() {
    let Some(mine) = Own::new() else { return };
    let title = named("review");
    let made = call(&mine.ada, "meet.meeting.create", &json!({ "title": title }));
    let room = &made["meeting"];
    let start = Timestamp::from_second((Timestamp::now().as_second() / 60 + 6) * 60);
    let start = start.expect("a time");
    let id = mine.make(
        false,
        &json!({ "title": title, "time": hours(start, 30), "attachments": [{ "type": "meet.meeting", "id": room["id"] }] }),
    );
    let Some(mut tour) = one("soon", AGENDA, Size::Small) else {
        return;
    };
    tour.wait("join");
    tour.pass(Duration::from_millis(500));
    tour.shot("soon");
    tour.click(&format!("time {title}"));
    tour.wait("later-15");
    tour.pass(Duration::from_millis(300));
    tour.shot("menu");
    tour.click("later-15");
    becomes(&mut tour, "a quarter later", || {
        mine.starts(&title) == [start + 15.minutes()]
    });
    tour.wait("toast-action");
    tour.pass(Duration::from_millis(400));
    tour.shot("later");
    undo(&mut tour);
    becomes(&mut tour, "the old time", || mine.starts(&title) == [start]);
    tour.click(&format!("time {title}"));
    tour.click("next-day");
    becomes(&mut tour, "the next day", || {
        mine.starts(&title) == [start + 24.hours()]
    });
    undo(&mut tour);
    becomes(&mut tour, "the old day", || mine.starts(&title) == [start]);
    // Another name, given elsewhere, is followed.
    let better = format!("{title} moved");
    let known = call(&mine.ada, "calendar.event.get", &json!({ "event": id }));
    let event = json!({ "event": id, "expectedVersion": known["version"], "title": better });
    call(&mine.ada, "calendar.event.update", &event);
    tour.wait(&format!("time {better}"));
    // There is no Meet beside this one, so its room goes to the browser.
    tour.wait("join");
    tour.click("join");
    tour.pass(Duration::from_millis(300));
    let code = room["code"].as_str().expect("a code");
    let opened = tour.opened();
    assert!(
        opened
            .iter()
            .any(|link| link.ends_with(&format!("/meet/{code}"))),
        "{opened:?}"
    );
    tour.click("next");
    tour.wait("title");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn an_invitation_is_answered() {
    let Some(mine) = Own::new() else { return };
    let title = named("invitation");
    let people = call(&mine.ada, "chat.conversation.self", &json!({}));
    let ada = people["people"][0]["id"].clone();
    let start = Timestamp::from_second((Timestamp::now().as_second() / 60 + 4) * 60);
    mine.make(
        true,
        &json!({ "title": title, "time": hours(start.expect("a time"), 30), "attendees": [ada] }),
    );
    // In the small tile of a narrow window the two share the width.
    for (look, language) in [
        ("clear:light", Language::Chinese),
        ("clear:dark", Language::English),
    ] {
        for (name, width) in [("small", 366.), ("smallest", 300.)] {
            let apps = vec![ows_calendar::entry()];
            let shown = [(AGENDA, Size::Small)];
            let name = format!("invited-{name}");
            let Some(mut tour) = desk(&name, look, language, width, apps, &shown) else {
                return;
            };
            let (yes, no) = (tour.wait("going"), tour.wait("not-going"));
            if yes.top() == no.top() {
                assert!(yes.right() < no.left(), "{yes:?} {no:?}");
            } else {
                assert!(yes.bottom() < no.top(), "{yes:?} {no:?}");
                assert_eq!(yes.left(), no.left());
            }
            assert!(tour.wait("next").bottom() <= yes.top());
            tour.pass(Duration::from_millis(500));
            tour.shot("asked");
        }
    }
    let Some(mut tour) = one("invited", AGENDA, Size::Small) else {
        return;
    };
    tour.wait("going");
    tour.pass(Duration::from_millis(500));
    tour.shot("asked");
    let answer = || {
        mine.found(&title)
            .first()
            .map(|one| one["response"].clone())
    };
    tour.click("going");
    becomes(&mut tour, "yes", || answer() == Some(json!("accepted")));
    // It stays, and there is nothing left to answer.
    tour.wait_gone("going");
    tour.wait("next");

    let other = named("second invitation");
    let start =
        Timestamp::from_second((Timestamp::now().as_second() / 60 + 1) * 60).expect("a time");
    let event = json!({ "title": other, "time": hours(start, 30), "attendees": [ada] });
    mine.make(true, &event);
    // The workspace tells of a new event only whoever reads its calendar. It is seen with the next change in one's own.
    let later = start + 72.hours();
    mine.make(
        false,
        &json!({ "title": named("later"), "time": hours(later, 30) }),
    );
    tour.wait("not-going");
    let answer = || {
        mine.found(&other)
            .first()
            .map(|one| one["response"].clone())
    };
    tour.pass(Duration::from_millis(400));
    tour.click("not-going");
    becomes(&mut tour, "no", || {
        let said = answer();
        said.is_none() || said == Some(json!("declined"))
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("declined");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn the_days_ahead() {
    let Some(mine) = Own::new() else { return };
    let Some(mut tour) = one("ahead", AGENDA, Size::Medium) else {
        return;
    };
    let date = today(&mut tour).saturating_add(2.days());
    let add = format!("add {date}");
    tour.wait(&add);
    tour.pass(Duration::from_millis(500));
    tour.hover(&format!("day {date}"));
    tour.pass(Duration::from_millis(200));
    tour.shot("hover");
    tour.click(&add);
    tour.wait("write");
    tour.shot("adding");
    tour.keys("escape");
    tour.wait_gone("write");
    tour.hover(&format!("day {date}"));
    tour.click(&add);
    tour.wait("write");
    let title = named("lunch");
    // A time written before the title says when it is.
    tour.write(&format!("11:30 {title}"));
    tour.shot("written");
    tour.keys("enter");
    let start = at(&mut tour, date, 11) + 30.minutes();
    becomes(&mut tour, "the lunch", || mine.starts(&title) == [start]);
    tour.wait_gone("write");
    tour.wait(&format!("event {title}"));
    tour.pass(Duration::from_millis(400));
    tour.shot("added");
    undo(&mut tour);
    becomes(&mut tour, "no lunch", || mine.starts(&title).is_empty());
    tour.wait_gone(&format!("event {title}"));

    let today = today(&mut tour);
    tour.hover(&format!("day {today}"));
    tour.click(&format!("add {today}"));
    tour.wait("write");
    tour.pass(Duration::from_millis(200));
    tour.shot("today");
    tour.keys("escape");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn the_month_and_a_day() {
    let Some(mine) = Own::new() else { return };
    let Some(mut tour) = one("month", AGENDA, Size::Large) else {
        return;
    };
    let date = today(&mut tour).saturating_add(3.days());
    let title = named("budget");
    let start = at(&mut tour, date, 10);
    mine.make(false, &json!({ "title": title, "time": hours(start, 60) }));
    tour.click("month-after");
    tour.pass(Duration::from_millis(600));
    tour.shot("after");
    tour.click("month-before");
    tour.click(&format!("cell {date}"));
    tour.wait(&format!("block {title}"));
    tour.pass(Duration::from_millis(400));
    let gap = tour.first("gap ").expect("a gap");
    tour.hover(&gap);
    tour.pass(Duration::from_millis(200));
    tour.shot("day");
    tour.click(&gap);
    tour.wait("write");
    let more = named("notes");
    tour.write(&more);
    tour.shot("adding");
    tour.keys("enter");
    becomes(&mut tour, "the notes", || mine.starts(&more).len() == 1);
    tour.wait(&format!("block {more}"));
    tour.pass(Duration::from_millis(400));
    tour.shot("added");
    undo(&mut tour);
    becomes(&mut tour, "no notes", || mine.starts(&more).is_empty());
    tour.click(&format!("time {title}"));
    tour.click("later-30");
    becomes(&mut tour, "half an hour later", || {
        mine.starts(&title) == [start + 30.minutes()]
    });
    undo(&mut tour);
    becomes(&mut tour, "the old time", || mine.starts(&title) == [start]);
    tour.click("month");
    tour.wait("title");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn the_days_as_a_timetable() {
    let Some(mine) = Own::new() else { return };
    let Some(mut tour) = one("week", AGENDA, Size::Xlarge) else {
        return;
    };
    let date = today(&mut tour).saturating_add(2.days());
    let title = named("plans");
    let start = at(&mut tour, date, 10);
    mine.make(false, &json!({ "title": title, "time": hours(start, 60) }));
    // How high an hour is depends on what else the days hold.
    let below = named("after it");
    let four = start + 4.hours();
    mine.make(false, &json!({ "title": below, "time": hours(four, 60) }));
    let block = format!("event {title}");
    let below = tour.wait(&format!("event {below}"));
    let place = tour.wait(&block);
    tour.pass(Duration::from_millis(600));
    tour.shot("days");
    let hour = f32::from(below.top() - place.top()) / 4.;
    let column = f32::from(tour.wait(&format!("column {date}")).size.width) + 8.;

    // An hour down and a day on, by hand; letting go of it does not open it.
    tour.take_up(&block);
    tour.carry_by(20., hour / 2.);
    tour.carry_by(column - 20., hour / 2. - 4.);
    tour.shot("dragged");
    tour.let_go();
    becomes(&mut tour, "an hour and a day later", || {
        mine.starts(&title) == [start + 25.hours()]
    });
    tour.pass(Duration::from_millis(400));
    tour.shot("moved");
    undo(&mut tour);
    becomes(&mut tour, "the old time", || mine.starts(&title) == [start]);
    // Escape gives up what is held.
    tour.pass(Duration::from_millis(300));
    tour.take_up(&block);
    tour.carry_by(0., hour * 2.);
    tour.keys("escape");
    tour.let_go();
    tour.pass(Duration::from_millis(500));
    assert_eq!(mine.starts(&title), [start]);

    // A press on an empty place adds there.
    let column = tour.wait(&format!("column {date}"));
    let at = point(column.center().x, place.center().y + gpui::px(hour * 2.));
    tour.click_at(at);
    tour.wait("write");
    tour.pass(Duration::from_millis(200));
    tour.shot("adding");
    let more = named("call");
    tour.write(&more);
    tour.keys("enter");
    becomes(&mut tour, "the call", || {
        let starts = mine.starts(&more);
        starts.len() == 1 && (90..=180).contains(&(starts[0] - start).as_mins())
    });
    undo(&mut tour);
    becomes(&mut tour, "no call", || mine.starts(&more).is_empty());
    tour.click(&block);
    tour.wait("title");
}

fn kept(own: &Own) -> usize {
    let (from, to) = (
        Timestamp::now() - 24.hours(),
        Timestamp::now() + 240.hours(),
    );
    let input = json!({ "from": from.to_string(), "to": to.to_string() });
    let list = call(&own.ada, "calendar.event.list", &input);
    let all = list["occurrences"].as_array().cloned().unwrap_or_default();
    let kept: Vec<_> = (all.iter())
        .filter(|one| one["eventKind"] == "focusTime")
        .collect();
    kept.len()
}
#[test]
#[ignore = "needs a workspace that runs"]
fn an_hour_is_kept_with_one_press() {
    let Some(mine) = Own::new() else { return };
    assert_eq!(kept(&mine), 0, "someone else keeps time here");
    let Some(mut tour) = one("focus", FOCUS, Size::Medium) else {
        return;
    };
    let mut date = today(&mut tour).saturating_add(1.day());
    while date.weekday().to_monday_zero_offset() > 4 {
        date = date.saturating_add(1.day());
    }
    let day = format!("focus {date}");
    tour.hover(&day);
    tour.pass(Duration::from_millis(700));
    tour.shot("days");
    tour.click(&day);
    becomes(&mut tour, "kept", || kept(&mine) == 1);
    tour.pass(Duration::from_millis(600));
    tour.shot("kept");
    // A second press gives it back, and that can be undone too.
    tour.click(&day);
    becomes(&mut tour, "given back", || kept(&mine) == 0);
    tour.pass(Duration::from_millis(600));
    undo(&mut tour);
    becomes(&mut tour, "kept again", || kept(&mine) == 1);
    tour.pass(Duration::from_millis(600));
    tour.click(&day);
    becomes(&mut tour, "given back", || kept(&mine) == 0);

    // Today, by the button.
    let keep = if tour.sees("keep") {
        "keep"
    } else {
        "keep-ahead"
    };
    tour.pass(Duration::from_millis(600));
    tour.click(keep);
    becomes(&mut tour, "kept", || kept(&mine) == 1);
    tour.pass(Duration::from_millis(600));
    tour.shot("today");
    undo(&mut tour);
    becomes(&mut tour, "given back", || kept(&mine) == 0);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn focus_time_that_repeats_is_given_back_for_its_day() {
    let Some(mine) = Own::new() else { return };
    let Some(mut tour) = one("series", FOCUS, Size::Medium) else {
        return;
    };
    let mut date = today(&mut tour).saturating_add(1.day());
    while date.weekday().to_monday_zero_offset() > 4 {
        date = date.saturating_add(1.day());
    }
    let title = named("quiet");
    let zone = tour.update(|_, cx| cx.clock().zone.iana_name().map(str::to_owned));
    let series = mine.make(
        false,
        &json!({
            "title": title, "eventKind": "focusTime", "busy": true, "recurrence": "FREQ=WEEKLY",
            "time": { "kind": "zoned", "start": format!("{date}T14:00:00"), "end": format!("{date}T16:00:00"), "timeZone": zone },
        }),
    );
    let all = mine.starts(&title);
    assert!(all.len() > 2);
    let day = format!("focus {date}");
    tour.wait(&day);
    tour.pass(Duration::from_millis(900));
    tour.click(&day);
    becomes(&mut tour, "one less", || mine.starts(&title) == all[1..]);
    undo(&mut tour);
    becomes(&mut tour, "all again", || {
        mine.starts(&title).len() == all.len()
    });
    // The day is kept by an event of its own now, and the series goes on without it.
    let events: Vec<_> = mine.found(&title);
    let of_series = events.iter().filter(|one| one["event"] == *series).count();
    assert_eq!(of_series, all.len() - 1);
}
