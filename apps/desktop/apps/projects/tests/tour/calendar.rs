//! The project's calendar inside the project: what is drawn into it, moved, opened and given a row on the timeline,
//! and what somebody finds there who may only look.

use gpui::{Pixels, Point, point, px};
use jiff::{ToSpan, civil::Date};
use ows_shell::testing::{tour, tour_at};
use ows_ui::{Language, Route, When, tour::Tour};
use serde_json::{Value, json};

use crate::{common::*, own::Own};

/// The program with both apps: a project shows a month of its own where there is no Calendar.
fn both(name: &str, look: &str, language: Language, size: (f32, f32)) -> Option<Tour> {
    let entries = vec![ows_projects::entry(), ows_calendar::entry()];
    let mut tour = tour(name, look, language, size, entries)?;
    tour.wait("app all");
    Some(tour)
}
fn show(tour: &mut Tour, own: &Own) {
    let to = Route::of(["projects", "p", &own.id]).with("section", "progress");
    go(tour, to);
    tour.wait("open-view");
    settle(tour);
    tour.click("open-view");
    settle(tour);
    tour.click("layout calendar");
    tour.wait("whole-calendar");
    settle(tour);
}
/// A day of the week that is shown, so many days from today where the week has it and as many before where not.
fn near(tour: &mut Tour, by: i64) -> Date {
    let today = tour.update(|_, cx| When::clock(cx).now().date());
    let on = today.saturating_add(by.days());
    if tour.sees(&format!("day {on}")) {
        on
    } else {
        today.saturating_sub(by.days())
    }
}
/// A place on a day, hours below the top of what is seen of it.
fn at(tour: &mut Tour, day: Date, hours: f32) -> Point<Pixels> {
    let seen = tour.wait("days");
    let column = tour.wait(&format!("day {day}"));
    point(column.center().x, seen.top() + px(150. + 48. * hours))
}
/// The events of the project's own calendar around now.
fn events(own: &Own) -> Vec<Value> {
    let now = jiff::Timestamp::now();
    let edge = |days: i64| (now + jiff::SignedDuration::from_hours(24 * days)).to_string();
    let all = own.call(
        "calendar.event.list",
        &json!({ "from": edge(-10), "to": edge(20) }),
    );
    let list = own.read()["scheduleId"].clone();
    let all = all["occurrences"].as_array().cloned().unwrap_or_default();
    all.into_iter()
        .filter(|one| one["calendar"] == list)
        .collect()
}
fn grace(own: &Own, role: &str) -> Value {
    let people = call("organization.member.list", &json!({}));
    let people = people.as_array().expect("people");
    let grace = people.iter().find(|one| one["name"] == "Grace Hopper");
    let grace = grace.expect("Grace")["userId"].clone();
    let people = json!([{ "userId": grace, "role": role }]);
    let input = json!({ "projectId": own.id, "participants": people });
    call("projects.project.participants.set", &input);
    grace
}

#[test]
#[ignore = "needs a workspace that runs"]
fn plans_in_the_project() {
    for (look, language) in LOOKS {
        let Some(mut tour) = both("projects-days", look, language, (1360., 900.)) else {
            return;
        };
        let own = Own::new("Harvest fair");
        let grace = grace(&own, "contributor");
        let task = own.task("Order the tents", json!({}));
        show(&mut tour, &own);
        tour.shot("empty");

        // Something new is drawn among the hours, and everybody of the project is asked with one press.
        let day = near(&mut tour, 1);
        let (from, to) = (at(&mut tour, day, 2.), at(&mut tour, day, 3.5));
        tour.drag_between(from, to, |tour| tour.shot("drawing"));
        tour.wait("event-title");
        tour.write("Walk over the meadow");
        settle(&mut tour);
        for other in ["kind-outOfOffice", "kind-focusTime", "kind-schedule"] {
            assert!(!tour.sees(other), "{other} is offered in a project");
        }
        tour.click("add-members");
        tour.wait("members-in");
        settle(&mut tour);
        tour.shot("form");
        tour.click("save");
        tour.wait("event Walk over the meadow");
        settle(&mut tour);
        tour.shot("made");
        let made = events(&own);
        assert_eq!(made.len(), 1);
        let id = made[0]["event"].as_str().expect("an id").to_owned();
        let asked = own.call("calendar.event.get", &json!({ "event": id }))["attendees"].clone();
        assert!(asked.to_string().contains(grace.as_str().expect("an id")));

        // It is moved to another day by hand.
        let there = near(&mut tour, 2);
        let bar = tour.wait("event Walk over the meadow");
        let across = tour.wait(&format!("day {there}")).center().x - bar.center().x;
        let from = point(bar.left() + px(12.), bar.top() + px(12.));
        tour.drag_between(from, point(from.x + across, from.y), |_| {});
        tour.until("it is on the other day", |_| {
            let on = events(&own)[0]["time"]["start"].clone();
            on.as_str()
                .is_some_and(|on| on.starts_with(&there.to_string()))
                .then_some(())
        });
        settle(&mut tour);

        tour.click("event Walk over the meadow");
        tour.wait("details-title");
        settle(&mut tour);
        tour.shot("details");
        // It can have a row of its own on the timeline, and the card says that it has one now.
        tour.click("featured");
        tour.until("it has a row of its own", |_| {
            let featured = own.read()["plan"]["featuredEvents"].clone();
            (featured == json!([id])).then_some(())
        });
        settle(&mut tour);
        tour.shot("featured");
        tour.keys("escape");
        tour.wait_gone("details-title");

        // What the person has elsewhere stands beside it while that is asked for.
        tour.click("own-calendar");
        settle(&mut tour);
        tour.shot("beside-mine");
        tour.click("own-calendar");
        settle(&mut tour);

        // The menu makes one for the day that is looked at, without the days themselves.
        tour.click("after");
        settle(&mut tour);
        tour.click("create");
        tour.click("create-event");
        tour.wait("event-title");
        settle(&mut tour);
        tour.shot("menu-form");
        tour.write("Tents arrive");
        tour.click("save");
        tour.wait("event Tents arrive");
        settle(&mut tour);
        assert_eq!(events(&own).len(), 2);

        // A task is talked about in a meeting that is planned from it.
        let to = Route::of(["projects", "p", &own.id]).with("section", "progress");
        go(&mut tour, to.with("task", &task));
        tour.wait("task-actions");
        settle(&mut tour);
        tour.click("task-actions");
        tour.wait("task-schedule-meeting");
        settle(&mut tour);
        tour.click("task-schedule-meeting");
        tour.wait("event-title");
        settle(&mut tour);
        tour.shot("task-meeting");
        tour.click("save");
        tour.until("the plan says where the task is talked about", |_| {
            let talks = own.read()["plan"]["discussions"].clone();
            (talks[0]["taskId"] == json!(task)).then_some(())
        });
        settle(&mut tour);
    }
}

/// Somebody who may only look sees the days, and is offered nothing that changes them.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_reader_sees_the_days() {
    let (Some((address, _)), Ok(other)) = (Tour::at(), std::env::var("OWS_TOUR_OTHER")) else {
        return;
    };
    let other = std::fs::read_to_string(other).expect("OWS_TOUR_OTHER names a file");
    let own = Own::new("Harvest reader");
    grace(&own, "observer");
    let zone = jiff::tz::TimeZone::get("Asia/Shanghai").expect("a zone");
    let today = jiff::Timestamp::now().to_zoned_datetime(zone).date();
    let list = own.read()["scheduleId"].clone();
    let time = json!({
        "kind": "zoned", "timeZone": "Asia/Shanghai",
        "start": format!("{today}T10:00"), "end": format!("{today}T11:00"),
    });
    let made = json!({ "title": "Look at the barn", "calendar": list, "time": time });
    own.call("calendar.event.create", &made);
    for (look, language) in LOOKS {
        let entries = vec![ows_projects::entry(), ows_calendar::entry()];
        let name = format!("days-reader-{}", language.tag());
        let mut tour = tour_at(
            &address,
            other.trim(),
            &name,
            look,
            language,
            (1360., 900.),
            entries,
        );
        tour.wait("app all");
        show(&mut tour, &own);
        tour.wait("event Look at the barn");
        tour.wait("view-only");
        tour.shot("days");
        assert!(!tour.sees("create"));
        let day = near(&mut tour, 1);
        let (from, to) = (at(&mut tour, day, 2.), at(&mut tour, day, 3.));
        tour.drag_between(from, to, |_| {});
        settle(&mut tour);
        assert!(!tour.sees("event-title"));
        tour.click("event Look at the barn");
        tour.wait("details-title");
        settle(&mut tour);
        tour.shot("details");
        for change in ["edit", "delete", "featured"] {
            assert!(!tour.sees(change), "{change} is offered to a reader");
        }
    }
}

/// An event of the project opens over whatever is looked at, and a link to one leads to its day.
#[test]
#[ignore = "needs a workspace that runs"]
fn opens_an_event_in_place() {
    for (look, language) in LOOKS {
        let Some(mut tour) = both("projects-event", look, language, (760., 900.)) else {
            return;
        };
        let own = Own::new("Harvest visit");
        let today = tour.update(|_, cx| When::clock(cx).now().date());
        let times = (format!("{today}T15:00"), format!("{today}T16:00"));
        let id = own.event("Taste the cider", (&times.0, &times.1), None);
        let to = Route::of(["projects", "p", &own.id]).with("on", today.to_string());
        go(&mut tour, to.with("event", &id));
        tour.wait("details-title");
        settle(&mut tour);
        tour.shot("arrived");
        tour.wait("featured");
        tour.click("featured");
        tour.wait_gone("details-title");
        tour.until("it has a row of its own", |_| {
            let featured = own.read()["plan"]["featuredEvents"].clone();
            (featured == json!([id])).then_some(())
        });
        settle(&mut tour);
        tour.click("open-view");
        settle(&mut tour);
        tour.click("layout gantt");
        tour.wait("bar Taste the cider");
        settle(&mut tour);
        tour.shot("row");
        tour.click("bar Taste the cider");
        tour.wait("details-title");
        settle(&mut tour);
        tour.shot("over");
        // What is changed there is read again here.
        tour.click("edit");
        tour.wait("event-title");
        settle(&mut tour);
        tour.shot("edit");
        tour.keys("escape");
        tour.wait_gone("event-title");
    }
}
