//! The timeline and the month of a project: what they show, and what is moved, joined and made on them.

use jiff::{ToSpan, civil::Date};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};

use crate::{common::*, own::Own};

/// Lays the open project's work out in another way.
fn layout(tour: &mut Tour, name: &str) {
    tour.click("open-view");
    settle(tour);
    tour.click(&format!("layout {name}"));
    settle(tour);
}
fn today() -> Date {
    let zone = jiff::tz::TimeZone::get("Asia/Shanghai").expect("a zone");
    jiff::Timestamp::now().to_zoned_datetime(zone).date()
}
fn day(by: i64) -> Date {
    today().saturating_add(by.days())
}
/// Four tasks, one of them without a date, a meeting each week and a milestone.
fn fair() -> (Own, [String; 4]) {
    let own = Own::new("Paper fair");
    let due = |by: i64| json!({ "due": day(by).to_string() });
    let done = own.task("Rent the hall", due(-6));
    own.call("todos.item.complete", &json!({ "item": done }));
    let paper = own.task("Choose the paper", json!({}));
    let version = own.call("todos.item.get", &json!({ "item": paper }))["version"].clone();
    let times = json!({
        "item": paper, "expectedVersion": version, "timeZone": "Asia/Shanghai",
        "start": format!("{}T09:00", day(1)), "end": format!("{}T17:00", day(3)),
    });
    own.call("todos.item.schedule", &times);
    let print = own.task("Print the programs", due(8));
    let chairs = own.task("Order the chairs", json!({}));
    let at = |by: i64, hour: &str| format!("{}T{hour}:00", day(by));
    let weekly = own.event(
        "Stand-up of the fair",
        (&at(2, "10"), &at(2, "11")),
        Some("FREQ=WEEKLY"),
    );
    own.event("Walk through the hall", (&at(2, "14"), &at(2, "15")), None);
    own.event(
        "Dinner with the printers",
        (&at(5, "19"), &at(5, "21")),
        None,
    );
    own.plan(|plan| {
        plan["milestones"] = json!([{
            "id": "opening", "title": "Opening", "date": day(9).to_string(), "done": false,
            "taskIds": [],
        }]);
        plan["baselines"] = json!([
            { "taskId": paper, "start": day(0).to_string(), "end": day(2).to_string() },
            { "taskId": chairs, "start": day(3).to_string(), "end": day(4).to_string() },
        ]);
        plan["discussions"] = json!([{
            "taskId": paper, "type": "calendar.event", "id": weekly,
        }]);
    });
    (own, [done, paper, print, chairs])
}
fn planned(own: &Own, task: &str) -> Value {
    own.call("todos.item.get", &json!({ "item": task }))
}

#[test]
#[ignore = "needs a workspace that runs"]
fn moves_a_plan_along_the_days() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-timeline", look, language) else {
            return;
        };
        let (own, [_, paper, print, _]) = fair();
        project(&mut tour, &own.title);
        section(&mut tour, "progress");
        layout(&mut tour, "gantt");
        tour.wait("bar Choose the paper");
        settle(&mut tour);
        tour.shot("opened");
        // Days are 26 pixels wide at first, and there is nothing narrower.
        let begins = day(3).to_string();
        let bar = tour.wait("bar Choose the paper");
        assert_eq!(bar.size.width.round(), gpui::px(78.));
        tour.hover("bar Choose the paper");
        settle(&mut tour);
        tour.shot("pointed");
        let to = bar.center() + gpui::point(gpui::px(53.), gpui::px(2.));
        tour.drag_between(bar.center(), to, |tour| {
            settle(tour);
            tour.shot("moving");
        });
        tour.until("the task has moved", |_| {
            let start = planned(&own, &paper)["planned"]["startAt"].clone();
            start
                .as_str()
                .is_some_and(|at| at.starts_with(&begins))
                .then_some(())
        });
        settle(&mut tour);
        // Its end alone, a day further.
        let end = tour.wait("bar end of Choose the paper").center();
        let to = end + gpui::point(gpui::px(26.), gpui::px(0.));
        tour.drag_between(end, to, |_| {});
        let ends = day(6).to_string();
        tour.until("the task is longer", |_| {
            let end = planned(&own, &paper)["planned"]["endAt"].clone();
            end.as_str()
                .is_some_and(|at| at.starts_with(&ends))
                .then_some(())
        });
        settle(&mut tour);

        // Another task waits for it.
        tour.hover("bar Choose the paper");
        settle(&mut tour);
        let from = tour.wait("line from Choose the paper").center();
        let onto = tour.wait("bar Print the programs").center();
        tour.drag_between(from, onto, |tour| {
            settle(tour);
            tour.shot("joining");
        });
        tour.until("one waits for the other", |_| {
            let links = own.read()["plan"]["dependencies"].clone();
            let one = json!([{ "before": paper, "after": print }]);
            (links == one).then_some(())
        });
        settle(&mut tour);
        tour.shot("joined");

        // The days go along below a bar that is held at their edge.
        let edge = tour.wait("timeline").right() - gpui::px(6.);
        let far = day(30).to_string();
        tour.take_up("bar Print the programs");
        let from = tour.wait("bar Print the programs").center();
        tour.carry_by(f32::from(edge - from.x), 0.);
        tour.pass(std::time::Duration::from_millis(1200));
        tour.shot("at the edge");
        tour.let_go();
        tour.until("the task is far away", |_| {
            let due = planned(&own, &print)["due"]["date"].clone();
            due.as_str()
                .is_some_and(|due| due > far.as_str())
                .then_some(())
        });
        settle(&mut tour);
        tour.wait("seek Rent the hall");
        tour.shot("far");
        tour.click("fit");
        settle(&mut tour);
        tour.shot("all of it");
        tour.click("timeline-today");
        settle(&mut tour);
        tour.click("zoom-in");
        tour.click("zoom-in");
        settle(&mut tour);
        tour.shot("close");
        tour.click(&format!("events of {}", day(2)));
        tour.wait("that day Walk through the hall");
        settle(&mut tour);
        tour.shot("a day");
        tour.keys("escape");
        tour.wait_gone("that day Walk through the hall");
        tour.click("events-track");
        tour.wait_gone(&format!("events of {}", day(2)));
        // Without the plan beside it, what has no date has no line.
        tour.wait("timed Order the chairs");
        tour.click("compare");
        tour.wait_gone("timed Order the chairs");
        settle(&mut tour);
        tour.shot("plain");
        tour.click("events-track");
        tour.click("zoom-out");
        tour.click("zoom-out");
        settle(&mut tour);

        // Days that are dragged across become those of a new task.
        let from = tour.wait(&format!("day {}", day(7))).center();
        let to = tour.wait(&format!("day {}", day(9))).center();
        tour.drag_between(from, to, |tour| {
            settle(tour);
            tour.shot("days");
        });
        opens(&mut tour, "task-title");
        tour.shot("new task");
        tour.keys("escape");
        tour.wait_gone("task-title");
        tour.click("mark Opening");
        opens(&mut tour, "milestone-name");
        tour.keys("escape");
        tour.wait_gone("milestone-name");
        // What has no date is in the table.
        tour.click("unscheduled");
        tour.wait("open Order the chairs");
        drop(own);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn looks_over_the_month() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-month", look, language) else {
            return;
        };
        let (own, _) = fair();
        for title in ["Fold the leaflets", "Hang the lanterns"] {
            own.task(title, json!({ "due": day(2).to_string() }));
        }
        project(&mut tour, &own.title);
        section(&mut tour, "progress");
        layout(&mut tour, "calendar");
        tour.wait("month");
        settle(&mut tour);
        tour.shot("opened");
        let more = format!("more of {}", day(2));
        if !tour.sees(&more) {
            tour.click("month-after");
            tour.wait(&more);
            settle(&mut tour);
        }
        tour.click(&more);
        tour.wait("that day Hang the lanterns");
        settle(&mut tour);
        tour.shot("a day");
        tour.click("that day Hang the lanterns");
        tour.wait("details");
        settle(&mut tour);
        tour.keys("escape");
        tour.wait_gone("details");
        // What comes again is there in half a year too, long after what the project was read with.
        for _ in 0..6 {
            tour.click("month-after");
        }
        tour.wait("in the month Stand-up of the fair");
        settle(&mut tour);
        tour.shot("later");
        tour.click("month-today");
        tour.resize(700., 900.);
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("narrow");
        drop(own);
    }
}

/// Needs the project the page's pictures are of. `OWS_LOOK`, `OWS_TONGUE` and `OWS_ROOM` say how it is looked at.
#[test]
#[ignore = "needs a workspace that runs"]
fn looks_at_the_work_beside_the_page() {
    if std::env::var("OWS_HARBOR").is_err() {
        return;
    }
    let look = std::env::var("OWS_LOOK").unwrap_or_else(|_| "clear:light".into());
    let language = match std::env::var("OWS_TONGUE").as_deref() {
        Ok("zh") => Language::Chinese,
        _ => Language::English,
    };
    let Some(mut tour) = begin("projects-beside", &look, language) else {
        return;
    };
    let wide = std::env::var("OWS_ROOM").ok();
    let wide = wide.and_then(|wide| wide.parse().ok()).unwrap_or(1440.);
    project(&mut tour, "Harbor mobile app 3.0");
    section(&mut tour, "progress");
    tour.resize(wide, 1000.);
    settle(&mut tour);
    if tour.sees("plan-overview") {
        tour.click("plan-overview");
        tour.wait("planning");
        settle(&mut tour);
        tour.shot("planning");
        tour.click("plan-overview");
    }
    layout(&mut tour, "gantt");
    settle(&mut tour);
    tour.shot("gantt");
    tour.click("wide");
    settle(&mut tour);
    settle(&mut tour);
    tour.shot("wide");
    tour.click("wide");
    settle(&mut tour);
    tour.hover("bar Cache the next seven days of trips");
    settle(&mut tour);
    tour.shot("pointed");
    layout(&mut tour, "calendar");
    tour.shot("month");
    section(&mut tour, "overview");
    reach(&mut tour, "project overview", "updates");
    settle(&mut tour);
    tour.shot("overview");
}
