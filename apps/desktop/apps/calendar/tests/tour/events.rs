//! The views, and events from their making to their end.

use crate::{DARK, LIGHT, ask, at, found, open, own};
use gpui::{point, px};
use ows_api::calendar::{EventGet, EventGetInput};
use ows_ui::{Language, tour::Tour};

/// Every view, and the way from one to the next.
fn views(how: (&str, Language)) {
    let Some(mut tour) = open("calendar-views", how) else {
        return;
    };
    tour.shot("week");
    let starting = |tour: &Tour, begin: &str| {
        let names = tour.names();
        names.iter().filter(|name| name.starts_with(begin)).count()
    };
    assert_eq!(starting(&tour, "head "), 7);
    for (view, key, begin, count) in [
        ("day", "d", "head ", 1),
        ("fourDays", "x", "head ", 4),
        ("month", "m", "cell ", 35),
        ("year", "y", "head ", 0),
        ("schedule", "a", "cell ", 0),
    ] {
        tour.keys(key);
        tour.shot(view);
        assert_eq!(starting(&tour, begin), count, "{view}");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn views_light_in_chinese() {
    views(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn views_dark_in_english() {
    views(DARK);
}

/// A description with every mark: what is typed looks as it will be read, and is kept so.
fn described(how: (&str, Language), day: i32) {
    let Some(mut tour) = open("calendar-described", how) else {
        return;
    };
    let title = own("words");
    let spot = at(&mut tour, day, 5.);
    tour.click_at(spot);
    tour.wait("event-title");
    // As it was offered it goes on a press beside it. What was written stays.
    tour.click_at(spot);
    tour.wait_gone("event-title");
    tour.click_at(spot);
    tour.wait("event-title");
    tour.write(&title);
    tour.click_at(spot);
    tour.pass(std::time::Duration::from_millis(400));
    assert!(tour.sees("event-title"), "what was written is still there");
    tour.click("more-options");
    tour.wait("tab-find");
    tour.click("guests");
    tour.write("Grace");
    tour.wait("found Grace Hopper");
    tour.click("found Grace Hopper");
    tour.bring("description");
    tour.click("description");
    tour.write("Bring ");
    tour.keys("secondary-b");
    tour.write("the plan");
    tour.keys("secondary-b");
    tour.write(", ask @gra");
    tour.wait("mention Grace Hopper");
    tour.shot("mentions");
    tour.keys("enter");
    tour.write("and see ");
    tour.click("link");
    tour.wait("link-address");
    tour.write("our notes");
    tour.click("link-address");
    tour.write("https://example.com/notes");
    tour.shot("link");
    tour.keys("enter");
    tour.wait_gone("link-address");
    tour.keys("enter");
    tour.click("numbers");
    tour.write("Numbers");
    tour.keys("enter");
    tour.write("Dates");
    tour.shot("words");
    tour.click("save");
    tour.wait_gone("form");
    let made = found(&mut tour, &title);
    let input = EventGetInput {
        event: made[0].event.clone(),
    };
    let event = ask::<EventGet>(&mut tour, &input);
    let lines = event.description_lines.unwrap_or_default();
    let words = |line: usize| -> Vec<_> {
        let runs = lines[line].runs.iter();
        runs.map(|run| run.text.trim()).collect()
    };
    assert_eq!(
        words(0),
        [
            "Bring",
            "the plan",
            ", ask",
            "@Grace Hopper",
            "and see",
            "our notes"
        ]
    );
    assert_eq!(lines[0].runs[1].bold, Some(true));
    assert!(lines[0].runs[3].person.is_some());
    let address = lines[0].runs[5].href.as_deref();
    assert_eq!(address, Some("https://example.com/notes"));
    assert_eq!((words(1), words(2)), (vec!["Numbers"], vec!["Dates"]));
    assert_eq!(lines[2].list.as_deref(), Some("ordered"));
    tour.click(&format!("event {title}"));
    tour.wait("details-words");
    tour.shot("read");
    tour.click("delete");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait_gone(&format!("event {title}"));
}

#[test]
#[ignore = "needs a workspace that runs"]
fn described_light_in_chinese() {
    described(LIGHT, 3);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn described_dark_in_english() {
    described(DARK, 4);
}

/// An event from an empty place of the week to its end: made with the small form, moved, changed in full, deleted.
fn event(how: (&str, Language), hour: f32) {
    let Some(mut tour) = open("calendar-event", how) else {
        return;
    };
    let title = own("review");
    let (from, to) = (at(&mut tour, 1, hour), at(&mut tour, 1, hour + 1.5));
    tour.drag_between(from, to, |tour| tour.shot("drawing"));
    tour.wait("event-title");
    tour.write(&title);
    tour.shot("small");
    // The card goes where its head is drawn to, and keeps what was typed.
    let head = tour.wait("card-head");
    // Early in the week it stands at the left edge already.
    let by = px(if head.left() > px(120.) { -90. } else { 90. });
    let from = head.center();
    let to = from + point(by, px(-30.));
    tour.drag_between(from, to, |_| {});
    let there = tour.wait("card-head");
    assert!((there.left() - head.left() - by).abs() < px(2.));
    tour.click("times");
    tour.click("options");
    tour.shot("small-open");
    tour.click("save");
    tour.wait_gone("form");
    tour.wait(&format!("event {title}"));
    tour.shot("made");
    let made = found(&mut tour, &title);
    assert_eq!(made.len(), 1);

    // Its edge, which makes it longer, opens it as well where it is only pressed.
    let made_at = tour.wait(&format!("event {title}"));
    tour.click_at(point(made_at.center().x, made_at.bottom() - px(3.)));
    tour.wait("details-title");
    tour.wait("edit");
    tour.shot("details");
    tour.click("edit");
    tour.wait("tab-find");
    tour.shot("full");
    tour.click("location");
    tour.write("Room 4");
    tour.bring("description");
    tour.click("description");
    tour.write("Bring the plan");
    tour.click("save");
    tour.wait_gone("form");
    let input = EventGetInput {
        event: made[0].event.clone(),
    };
    let event = ask::<EventGet>(&mut tour, &input);
    assert_eq!(event.location.as_deref(), Some("Room 4"));
    assert_eq!(event.description.as_deref(), Some("Bring the plan"));

    tour.click(&format!("event {title}"));
    tour.wait("details-place");
    tour.shot("details-more");
    tour.click("delete");
    tour.wait("confirm");
    tour.shot("deleting");
    tour.click("confirm");
    tour.shot("deleted");
    tour.wait_gone(&format!("event {title}"));
    assert!(found(&mut tour, &title).is_empty());
}

#[test]
#[ignore = "needs a workspace that runs"]
fn event_light_in_chinese() {
    event(LIGHT, 2.);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn event_dark_in_english() {
    event(DARK, 2.);
}
