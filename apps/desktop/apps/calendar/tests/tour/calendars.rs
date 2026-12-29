//! Calendars as a whole: made, named, shared, written to a file and deleted, and what stands beside the days.

use crate::{DARK, LIGHT, ask, beside, go, open, own};
use ows_api::calendar::{
    AccessList, AccessListInput, CalendarList, CalendarListInput, WorklocationList,
    WorklocationListInput, calendar_list::Calendar,
};
use ows_api::organization::{GroupCreate, GroupCreateInput, GroupDelete, GroupDeleteInput};
use ows_ui::{Language, When, tour::Tour};
use std::time::Duration;

fn calendars(tour: &mut Tour) -> Vec<Calendar> {
    ask::<CalendarList>(tour, &CalendarListInput {})
}

/// A calendar from its making to its end.
fn calendar(how: (&str, Language)) {
    let Some(mut tour) = open("calendar-sharing", how) else {
        return;
    };
    let name = own("plan");
    beside(&mut tour, "new-calendar");
    tour.click("new-calendar");
    tour.wait("calendar-name");
    tour.write(&name);
    tour.shot("new");
    tour.click("confirm");
    tour.wait_gone("confirm");
    beside(&mut tour, &format!("calendar {name}"));
    let mut all = calendars(&mut tour).into_iter();
    let made = all.find(|one| one.name == name).expect("it is made");

    tour.hover(&format!("calendar {name}"));
    tour.click(&format!("options {name}"));
    tour.wait("sharing");
    tour.shot("settings");
    let renamed = format!("{name} b");
    tour.click("calendar-name");
    tour.keys("secondary-a");
    tour.write(&renamed);
    tour.click("rename");
    let mut other = false;
    for _ in 0..100 {
        other = calendars(&mut tour).iter().any(|one| one.name == renamed);
        if other {
            break;
        }
        tour.pass(Duration::from_millis(100));
    }
    assert!(other, "it has the other name");
    tour.click("color #8e24aa");
    // Several are chosen first, and then all of them see it at one level.
    let input = GroupCreateInput {
        name: own("team"),
        ..Default::default()
    };
    let team = ask::<GroupCreate>(&mut tour, &input);
    let choose = |tour: &mut Tour, name: &str| {
        tour.click("share-with");
        tour.write(name);
        tour.wait(&format!("found {name}"));
        tour.shot("found");
        tour.click(&format!("found {name}"));
        tour.wait(&format!("picked {name}"));
    };
    choose(&mut tour, "Grace Hopper");
    assert!(!tour.sees("done") && !tour.sees("organization"));
    choose(&mut tour, &team.name);
    tour.shot("choosing");
    // Share waits for what is typed, and whoever was chosen by mistake is let go.
    tour.click(&format!("without {}", team.name));
    tour.wait_gone(&format!("picked {}", team.name));
    tour.click("share-with");
    tour.write("zzz");
    tour.click("share");
    tour.pass(Duration::from_millis(300));
    assert!(tour.sees("picked Grace Hopper"), "nothing is shared yet");
    tour.keys("secondary-a backspace");
    tour.click("forget");
    tour.wait("done");
    choose(&mut tour, &team.name);
    choose(&mut tour, "Grace Hopper");
    tour.click("level");
    tour.shot("levels");
    let reads = match how.1 {
        Language::Chinese => {
            "\u{67e5}\u{770b}\u{6240}\u{6709}\u{6d3b}\u{52a8}\u{8be6}\u{7ec6}\u{4fe1}\u{606f}"
        }
        Language::English => "See all event details",
    };
    tour.click(&format!("choose {reads}"));
    tour.click("share");
    tour.wait("shared Grace Hopper");
    tour.wait(&format!("shared {}", team.name));
    tour.wait("done");
    tour.shot("shared");
    let input = AccessListInput {
        calendar: made.id.clone(),
    };
    let access = ask::<AccessList>(&mut tour, &input);
    assert!(access.entries.iter().all(|one| one.level == "read"));
    let mut subjects = access.entries.iter().map(|one| &one.subject);
    assert!(subjects.any(|one| one["kind"] == "user" && one["id"] != "local-user"));

    let folder = std::env::temp_dir().join(&name);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("events.ics");
    std::fs::write(&file, ICS.replace("NAME", &name)).unwrap();
    tour.answer([file.clone()]);
    tour.click("import");
    tour.wait("calendar-note");
    tour.shot("imported");
    let back = folder.join("back.ics");
    tour.answer([back.clone()]);
    tour.click("export");
    tour.until("the file is written", |_| back.exists().then_some(()));
    let text = std::fs::read_to_string(&back).unwrap();
    assert!(text.contains("BEGIN:VCALENDAR") && text.contains(&name));
    tour.shot("exported");
    std::fs::remove_dir_all(&folder).unwrap();

    tour.click("stop Grace Hopper");
    tour.wait_gone("shared Grace Hopper");
    tour.click("delete-calendar");
    tour.wait("confirm");
    tour.shot("deleting");
    tour.click("confirm");
    tour.wait_gone(&format!("calendar {renamed}"));
    tour.shot("deleted");
    assert!(!calendars(&mut tour).iter().any(|one| one.id == made.id));
    let team = GroupDeleteInput {
        id: team.id,
        only_if_starter_inbox: None,
    };
    ask::<GroupDelete>(&mut tour, &team);
}
const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Tour//EN\r\nBEGIN:VEVENT\r\nUID:NAME@tour.test\r\n\
DTSTAMP:20261224T000000Z\r\nDTSTART:20261225T010000Z\r\nDTEND:20261225T020000Z\r\nSUMMARY:NAME\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

#[test]
#[ignore = "needs a workspace that runs"]
fn calendar_light_in_chinese() {
    calendar(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn calendar_dark_in_english() {
    calendar(DARK);
}

/// How the choice of another place is called.
fn elsewhere((_, language): (&str, Language)) -> &'static str {
    match language {
        Language::Chinese => "\u{5176}\u{4ed6}\u{5730}\u{70b9}",
        Language::English => "Somewhere else",
    }
}

/// Where the person works, what others offer to see, and how their time was spent.
fn day(how: (&str, Language), days: i32) {
    let Some(mut tour) = open("calendar-beside", how) else {
        return;
    };
    let date = tour.update(|_, cx| cx.clock().now().date());
    let date = date.saturating_add(jiff::Span::new().days(days));
    go(&mut tour, &format!("#/calendar/week/{date}"));
    tour.shot("week");
    tour.click("create");
    tour.shot("create");
    tour.click("create-place");
    tour.wait("place-kind");
    tour.shot("place");
    tour.click("place-kind");
    tour.shot("place-kinds");
    tour.click(&format!("place-kind {}", elsewhere(how)));
    tour.wait("place-label");
    tour.click("place-label");
    tour.write("Library");
    tour.click("confirm");
    tour.wait_gone("place-kind");
    tour.shot("placed");
    let input = WorklocationListInput {
        from: date.to_string(),
        to: date.to_string(),
        people: None,
    };
    let list = ask::<WorklocationList>(&mut tour, &input);
    let labels = list.people.iter().flat_map(|one| &one.locations);
    let labels: Vec<_> = labels.map(|one| one.label.clone()).collect();
    assert_eq!(labels, [Some("Library".to_owned())]);
    tour.click(&format!("place {date}"));
    tour.wait("clear-place");
    tour.shot("place-again");
    tour.click("clear-place");
    tour.wait_gone("place-kind");
    let list = ask::<WorklocationList>(&mut tour, &input);
    assert!(list.people.iter().all(|one| one.locations.is_empty()));

    // What was said last stands over the end of the side for a while.
    tour.pass(Duration::from_secs(6));
    beside(&mut tour, "discover");
    tour.click("discover");
    tour.wait("discover-search");
    tour.shot("discover");
    tour.click("done");
    tour.wait_gone("discover-search");
    beside(&mut tour, "insights");
    tour.click("insights");
    tour.wait("insights-found");
    tour.shot("insights");
    tour.click("done");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn beside_light_in_chinese() {
    day(LIGHT, 7);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn beside_dark_in_english() {
    day(DARK, 8);
}
