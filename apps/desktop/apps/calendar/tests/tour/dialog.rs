//! The dialog of an event: made in it, with a time that is looked for alone and with a guest, and changed in it.

use crate::{DARK, LIGHT, ask, drop_event, found, open, own};
use gpui::{point, px};
use ows_api::calendar::{EventGet, EventGetInput, event_get::Event};
use ows_ui::{Language, When, Workspace, tour::Tour};
use serde_json::json;
use std::time::Duration;

fn read(tour: &mut Tour, title: &str) -> Event {
    let made = found(tour, title);
    assert_eq!(made.len(), 1, "one event is called {title}");
    let input = EventGetInput {
        event: made[0].event.clone(),
    };
    ask::<EventGet>(tour, &input)
}

#[test]
#[ignore = "needs a workspace that runs"]
fn switching_tasks_keeps_an_event_form_and_closes_a_task_form() {
    use ows_shell::testing::{Says, tour_at};
    use ows_ui::workspace::ServicesChanged;

    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let says = Says::to(&address, &cookie);
    says.answer("todos.item.create", json!({}));
    let mut tour = tour_at(
        &says.address,
        &cookie,
        "calendar-services",
        LIGHT.0,
        LIGHT.1,
        (1280., 820.),
        vec![ows_calendar::entry()],
    );
    let switch = |tour: &mut Tour, on: bool| {
        let mut modules = says.ask("workspace.module.list");
        let entries = modules.as_array_mut().unwrap();
        let tasks = entries
            .iter_mut()
            .find(|entry| entry["id"] == "todos")
            .unwrap();
        tasks["on"] = json!(on);
        says.answer("workspace.module.list", modules);
        tour.update(|_, cx| {
            Workspace::hub(cx).update(cx, |_, cx| cx.emit(ServicesChanged));
        });
    };
    let spot = crate::at(&mut tour, 2, 2.);
    tour.click_at(spot);
    tour.wait("kind task");
    tour.write("Keep this event");
    switch(&mut tour, false);
    tour.wait_gone("kind task");
    assert!(tour.sees("event-title"));
    switch(&mut tour, true);
    tour.wait("kind task");
    tour.click("kind task");
    tour.wait("form");
    switch(&mut tour, false);
    tour.wait_gone("form");
    switch(&mut tour, true);
    tour.until("Tasks to return", |cx| {
        Workspace::of(cx).has("todos").then_some(())
    });
    tour.click("create");
    tour.click("create-task");
    tour.wait("form");
    tour.write("An unfinished task");
    switch(&mut tour, false);
    tour.wait_gone("form");
    assert!(says.heard("todos.item.create").is_empty());
}

/// Somebody else who can be invited: the people of the demo have no address.
fn invited(tour: &mut Tour) -> String {
    let (api, me) = tour.update(|_, cx| {
        let here = Workspace::of(cx);
        (here.api.clone(), here.me.user.name.clone())
    });
    let members = api.call_value("organization.member.list", &json!({}));
    let members = members.expect("the members");
    let mut members = members.as_array().expect("a list").iter();
    let other = members.find(|one| {
        one["email"].is_string() && one["state"] == "active" && one["name"] != me.as_str()
    });
    let name = other.expect("somebody with an address")["name"].as_str();
    name.expect("a name").to_owned()
}

fn dialog(how: (&str, Language), hour: f32) {
    let Some(mut tour) = open("calendar-dialog", how) else {
        return;
    };
    let tour = &mut tour;
    let title = own("dialog");
    // The key opens it for the morning of the shown day, and what is typed goes into the title at once.
    tour.keys("c");
    tour.wait("tab-details");
    tour.pass(Duration::from_millis(400));
    tour.write(&title);
    tour.shot("new");
    assert!(!tour.sees("more-options"), "it is no card");
    tour.click("kind focus");
    tour.wait("decline-note");
    tour.shot("focus");
    tour.click("kind out");
    tour.shot("out");
    tour.click("kind event");
    tour.wait_gone("decline-note");
    tour.click("repeat");
    tour.shot("repeat");
    tour.keys("escape");
    tour.wait("form");

    // The person's own hours: a press puts it there, and the title stays.
    tour.click("tab-find");
    let today = tour.update(|_, cx| cx.clock().now().date());
    tour.wait(&format!("free {today}"));
    // It scrolls to the morning first.
    tour.pass(Duration::from_millis(300));
    tour.shot("free");
    let nine = tour.wait("free-time");
    let down = px(48. * (hour - 9.) + 2.);
    tour.click_at(point(nine.center().x, nine.top() + down));
    tour.shot("chosen");
    tour.click("free-week");
    tour.shot("free-week");
    tour.click("free-day");

    // With a guest everyone has a lane.
    tour.click("guests");
    let guest = invited(tour);
    tour.write(&guest);
    tour.wait(&format!("found {guest}"));
    tour.click(&format!("found {guest}"));
    tour.wait(&format!("chosen {guest}"));
    tour.wait(&format!("lane {guest}"));
    tour.shot("lanes");
    tour.click("tab-details");
    tour.wait("availability");
    // Somebody else was added: the meeting that calendars have by default came with them.
    if tour.sees("add-meet") {
        tour.click("add-meet");
    }
    tour.wait("no-meet");
    tour.shot("details");
    if tour.sees("assistant") {
        tour.click("assistant");
        tour.wait("wish");
        tour.shot("assistant");
        tour.click("assistant");
    }

    // What was written is not lost to a key.
    tour.keys("escape");
    tour.wait("cancel");
    tour.pass(Duration::from_millis(400));
    tour.click("cancel");
    tour.wait_gone("cancel");
    tour.wait(&format!("chosen {guest}"));
    tour.click("save");
    tour.wait_gone("form");
    let event = read(tour, &title);
    let begins = event.time.start.clone();
    let clock = tour.update(|_, cx| cx.clock().clone());
    let begins = match begins.parse::<jiff::Timestamp>() {
        Ok(at) => clock.zone.to_datetime(at),
        Err(_) => begins.parse().expect("the time it begins"),
    };
    assert_eq!(begins, today.at(hour as i8, 0, 0, 0));
    assert_eq!(event.attendees.len(), 1);
    assert_eq!(event.attachments.len(), 1, "it has its meeting");

    // The pencil opens the same with what the event has. Nothing changed: it closes without a question.
    tour.click(&format!("event {title}"));
    tour.wait("edit");
    tour.click("history-more");
    tour.shot("history");
    tour.click("edit");
    tour.wait("tab-details");
    tour.wait("no-meet");
    tour.pass(Duration::from_millis(600));
    tour.shot("edit");
    tour.keys("escape");
    tour.wait_gone("form");
    drop_event(tour, &event.id);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dialog_light_in_chinese() {
    dialog(LIGHT, 10.);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn dialog_dark_in_english() {
    dialog(DARK, 11.);
}

/// A window with less room has the guests under the rest, and a way to them from the hours.
#[test]
#[ignore = "needs a workspace that runs"]
fn dialog_in_a_narrow_window() {
    let Some(mut tour) = open("calendar-dialog-narrow", LIGHT) else {
        return;
    };
    tour.resize(860., 800.);
    tour.keys("c");
    tour.wait("tab-details");
    tour.pass(Duration::from_millis(400));
    tour.shot("new");
    tour.click("tab-find");
    tour.wait("free");
    tour.shot("free");
    // The wheel over the hours moves them alone, and over the rest the form.
    let (tab, nine) = (tour.wait("tab-find").top(), tour.wait("free-time").top());
    tour.scroll("free-time", -40.);
    tour.pass(Duration::from_millis(200));
    assert_eq!(tour.wait("tab-find").top(), tab);
    assert_eq!(tour.wait("free-time").top(), nine + px(40.));
    tour.scroll("all-day", 60.);
    tour.pass(Duration::from_millis(200));
    assert!(tour.wait("tab-find").top() < tab - px(40.), "it is longer");
    tour.click("to-guests");
    let guest = invited(&mut tour);
    tour.write(&guest);
    tour.wait(&format!("found {guest}"));
    tour.shot("guests");
    tour.keys("escape");
}
