//! One task as its project shows it: its name and fields, what the next stage asks for, what is said of it, its times
//! with what waits for them, and the way to the next one.

use ows_ui::{Language, tour::Tour};
use serde_json::json;

use crate::{
    common::*,
    own::{Own, work},
};

/// Opens a task out of the list of its project.
pub fn task(tour: &mut Tour, title: &str) {
    press(tour, "project progress", &format!("open {title}"));
    opens(tour, "details");
}
fn down(tour: &mut Tour, name: &str) {
    reach(tour, "details", name);
}
fn at_end(tour: &mut Tour) {
    tour.scroll("details", 4000.);
    settle(tour);
}

/// Three tasks of which each waits for the one before, with a rule, a milestone, a room and fields.
fn launch(words: &str) -> Own {
    let mut own = Own::new(words);
    own.room(&format!("{words} room"));
    let today = jiff::ZonedDateTime::now().date();
    let zone = jiff::tz::TimeZone::system();
    let zone = zone.iana_name().unwrap_or("Etc/UTC");
    let day = |days: i64| today.saturating_add(jiff::ToSpan::days(days)).to_string();
    let planned = json!({
        "due": day(3),
        "planned": {
            "start": format!("{}T10:00", day(1)), "end": format!("{}T13:00", day(1)), "timeZone": zone,
        },
    });
    let first = own.task("Write the announcement", planned);
    let second = own.task("Translate the announcement", json!({ "due": day(5) }));
    let third = own.task("Send the announcement", json!({ "due": day(6) }));
    own.plan(|plan| {
        plan["work"] = work();
        plan["work"]["gates"] = json!([
            { "stage": "ready", "dependencies": true },
            { "stage": "active", "required": ["points"] },
        ]);
        plan["work"]["rows"] = json!([
            { "taskId": first, "stage": "planned", "values": [{ "fieldId": "area", "values": ["web"] }] },
        ]);
        plan["dependencies"] = json!([
            { "before": first, "after": second }, { "before": second, "after": third },
        ]);
        plan["milestones"] = json!([
            { "id": "m1", "title": "Announced", "date": day(8), "done": false, "taskIds": [third] },
        ]);
    });
    own
}

#[test]
#[ignore = "needs a workspace that runs"]
fn opens_a_task_and_changes_it() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-details", look, language) else {
            return;
        };
        let own = launch("Press day");
        project(&mut tour, &own.title);
        section(&mut tour, "progress");
        task(&mut tour, "Write the announcement");
        tour.wait("handoff");
        settle(&mut tour);
        tour.shot("head");
        down(&mut tour, "task-rooms");
        tour.shot("middle");
        at_end(&mut tour);
        tour.shot("end");

        // Its name and its day.
        tour.scroll("details", -9000.);
        settle(&mut tour);
        tour.click("task-edit");
        settle(&mut tour);
        tour.shot("writing");
        assert!(!tour.sees("timing-save"));
        // Escape leaves the name and not the task.
        tour.keys("escape");
        tour.wait("task-edit");
        tour.click("task-edit");
        settle(&mut tour);
        tour.click("task-title");
        tour.keys("cmd-a");
        tour.write("Write the press release");
        tour.click("task-edit-save");
        tour.wait("task-edit");
        settle(&mut tour);
        tour.shot("written");

        // What the next stage asks for: a number is missing, and once it is there the task can go on.
        down(&mut tour, "handoff-again");
        tour.shot("asks");
        tour.scroll("details", -9000.);
        settle(&mut tour);
        down(&mut tour, "cell points Write the press release");
        tour.click("cell points Write the press release");
        settle(&mut tour);
        tour.write("5");
        tour.shot("points");
        tour.keys("enter");
        settle(&mut tour);
        let rows = own.read()["plan"]["work"]["rows"].to_string();
        assert!(rows.contains(r#""points","values":["5"]"#), "{rows}");
        tour.shot("entered");
        tour.wait("task-move");
        down(&mut tour, "task-move");
        tour.shot("ready");
        tour.click("task-move");
        settle(&mut tour);
        // Nothing comes before it, so that the stage after this one is open to it as well.
        tour.wait("task-move");
        let rows = own.read()["plan"]["work"]["rows"].to_string();
        assert!(rows.contains(r#""stage":"active""#), "{rows}");
        tour.shot("went");

        // The next task, and back.
        tour.click("task-next");
        settle(&mut tour);
        tour.wait("details");
        tour.shot("next");
        tour.click("task-previous");
        settle(&mut tour);
        tour.keys("escape");
        tour.wait_gone("details");
        drop(own);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn plans_a_task_and_sees_what_moves() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-details-plan", look, language) else {
            return;
        };
        let own = launch("Press plan");
        project(&mut tour, &own.title);
        section(&mut tour, "progress");
        task(&mut tour, "Write the announcement");
        down(&mut tour, "task-impact");
        tour.click("task-impact");
        tour.wait("moves Translate the announcement");
        settle(&mut tour);
        tour.shot("impact");
        tour.click("task start time");
        settle(&mut tour);
        tour.shot("times");
        tour.click("time 11:30");
        tour.wait("timing-save");
        // Another task would throw away what was chosen.
        tour.click("task-next");
        settle(&mut tour);
        tour.wait("moves Translate the announcement");
        tour.shot("moved");
        tour.click("timing-save");
        tour.wait_gone("details");
        settle(&mut tour);

        task(&mut tour, "Translate the announcement");
        down(&mut tour, "extra-before");
        tour.shot("folded");
        for part in ["extra-plan", "extra-before", "extra-marks"] {
            down(&mut tour, part);
            tour.click(part);
            settle(&mut tour);
        }
        at_end(&mut tour);
        tour.shot("extras");
        down(&mut tour, "mark Announced");
        tour.click("mark Announced");
        settle(&mut tour);
        tour.shot("mark");
        tour.click("timing-save");
        tour.wait_gone("details");
        settle(&mut tour);

        task(&mut tour, "Write the announcement");
        down(&mut tour, "task-history");
        tour.click("task-history");
        settle(&mut tour);
        at_end(&mut tour);
        tour.wait("task-changes");
        tour.shot("history");
        tour.keys("escape");
        tour.wait_gone("details");
        let read = own.read();
        assert_eq!(
            read["plan"]["milestones"][0]["taskIds"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
        drop(own);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn talks_about_a_task() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-details-talk", look, language) else {
            return;
        };
        let own = launch("Press talk");
        project(&mut tour, &own.title);
        section(&mut tour, "progress");
        task(&mut tour, "Write the announcement");
        down(&mut tour, "task-rooms");
        tour.shot("rooms");
        tour.click("task-rooms");
        settle(&mut tour);
        let room = own.read()["bindings"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| one["resource"]["type"] == "chat.conversation")
            .and_then(|one| one["resource"]["id"].as_str().map(str::to_owned));
        tour.click(&format!("choose {}", room.expect("a room")));
        tour.wait("task-words");
        settle(&mut tour);
        down(&mut tour, "task-send");
        tour.click("task-words");
        tour.write("Can we name the partners in it?");
        settle(&mut tour);
        tour.shot("words");
        tour.keys("cmd-enter");
        tour.wait("said Can we name the partners in it?");
        settle(&mut tour);
        down(&mut tour, "task-send");
        tour.shot("said");
        // The task goes into the next progress, and is followed.
        down(&mut tour, "task-submit");
        tour.click("task-submit");
        settle(&mut tour);
        tour.click("follow task");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("submitted");
        tour.click("follow task");
        settle(&mut tour);
        tour.click("task-submit");
        settle(&mut tour);

        // What can be done with it.
        down(&mut tour, "task-actions");
        tour.click("task-actions");
        settle(&mut tour);
        down(&mut tour, "task-link");
        tour.click("task-link");
        settle(&mut tour);
        tour.shot("actions");
        tour.keys("escape");
        tour.wait_gone("details");
        drop(own);
    }
}

/// The project the page is compared with, only looked at: `OWS_LOOK` is a look and `OWS_ROOM` a width.
#[test]
#[ignore = "needs a workspace that runs"]
fn looks_at_a_task_beside_the_page() {
    let look = std::env::var("OWS_LOOK").unwrap_or_else(|_| "clear:light".into());
    let language = match std::env::var("OWS_TONGUE").as_deref() {
        Ok("zh") => Language::Chinese,
        _ => Language::English,
    };
    let Some(mut tour) = begin("projects-details-look", &look, language) else {
        return;
    };
    let wide = std::env::var("OWS_ROOM").ok();
    let wide = wide.and_then(|wide| wide.parse().ok()).unwrap_or(1440.);
    if std::env::var("OWS_HARBOR").is_err() {
        return;
    }
    project(&mut tour, "Harbor mobile app 3.0");
    section(&mut tour, "progress");
    tour.resize(wide, 1000.);
    settle(&mut tour);
    task(&mut tour, "Cache the next seven days of trips");
    settle(&mut tour);
    settle(&mut tour);
    tour.shot("top");
    down(&mut tour, "task-timing");
    settle(&mut tour);
    at_end(&mut tour);
    tour.shot("end");
}
