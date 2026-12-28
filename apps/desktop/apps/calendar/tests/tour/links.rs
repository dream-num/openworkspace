//! What a link leads to, and what is found by looking for it.

use crate::{DARK, LIGHT, ask, drop_event, found, go, open, own};
use ows_api::{
    calendar::{
        EventCreate, EventCreateInput, EventDelete, EventDeleteInput, EventGet, EventGetInput,
        event_create::Time,
    },
    chat::{ConversationList, ConversationListInput, MemberList, MemberListInput},
};
use ows_ui::{Language, Route, When, Workspace, open as follow, tour::Tour};

fn links(how: (&str, Language), days: i32) {
    let Some(mut tour) = open("calendar-links", how) else {
        return;
    };
    let title = own("link");
    let date = tour.update(|_, cx| cx.clock().now().date());
    let date = date.saturating_add(jiff::Span::new().days(days));
    let input = EventCreateInput {
        calendar: Some("primary:local-user".into()),
        title: Some(title.clone()),
        location: Some("Harbour".into()),
        time: Time {
            kind: "allDay".into(),
            start: date.to_string(),
            end: date.tomorrow().unwrap().to_string(),
            ..Default::default()
        },
        ..Default::default()
    };
    let event = ask::<EventCreate>(&mut tour, &input).id;
    go(&mut tour, &format!("#/calendar?event={event}"));
    tour.wait("details-title");
    tour.shot("event");
    tour.keys("escape");
    tour.wait_gone("details-title");
    go(&mut tour, "#/calendar?event=nothing-like-this");
    tour.wait("trouble");
    tour.shot("trouble");

    tour.keys("/");
    tour.wait("find-words");
    tour.shot("search");
    tour.click("find-more");
    tour.click("find-where");
    tour.write("harbour");
    tour.shot("search-options");
    tour.click("find-now");
    let row = format!("found-event {title}");
    tour.wait(&row);
    tour.shot("found");
    tour.click(&row);
    tour.wait("details-title");
    tour.shot("found-open");
    tour.keys("escape");
    tour.wait_gone("details-title");
    tour.wait(&row);
    tour.keys("escape");
    tour.wait_gone("find-page");
    go(&mut tour, "#/calendar?search=zzz-nothing&from=2026-01-01");
    tour.wait("find-words");
    tour.shot("found-nothing");
    go(
        &mut tour,
        "#/calendar?search=a&from=2026-05-01&to=2026-04-01",
    );
    tour.wait("problem");
    tour.shot("search-range");

    go(&mut tour, "#/calendar/week?create=meeting");
    tour.wait("tab-find");
    tour.shot("create-meeting");
    tour.keys("escape");
    go(&mut tour, "#/calendar/week?invite=grace@example.com");
    tour.wait("chosen Grace Hopper");
    tour.shot("invite");
    go(&mut tour, "#/calendar/month?manage=primary:local-user");
    tour.wait("sharing");
    tour.shot("manage");
    tour.click("done");
    tour.wait_gone("sharing");
    go(&mut tour, "#/calendar/week?reconnect=1");
    tour.wait("outside");
    tour.shot("outside");
    tour.click("done");
    ask::<EventDelete>(
        &mut tour,
        &EventDeleteInput {
            event,
            ..Default::default()
        },
    );
}

#[test]
#[ignore = "needs a workspace that runs"]
fn links_light_in_chinese() {
    links(LIGHT, 9);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn links_dark_in_english() {
    links(DARK, 10);
}

/// A meeting asked for in a conversation: its name and a video meeting are there, one press invites its members, and
/// with one person it is them who are invited.
fn conversation(how: (&str, Language)) {
    let Some(mut tour) = open("calendar-conversation", how) else {
        return;
    };
    let me = tour.update(|_, cx| Workspace::of(cx).me.user.id.clone());
    let all = ask::<ConversationList>(&mut tour, &ConversationListInput::default());
    let groups = all.into_iter().filter_map(|one| one.whole());
    let mut groups = groups.filter(|one| one.member_count > Some(2));
    let (id, others) = groups
        .find_map(|one| {
            let conversation = one.id.clone();
            let members = ask::<MemberList>(&mut tour, &MemberListInput { conversation });
            let others = members
                .into_iter()
                .filter(|one| one.id != me && one.external != Some(true));
            let others: Vec<_> = others.map(|one| one.name).collect();
            (others.len() > 1).then_some((one.id, others))
        })
        .expect("a group");

    let title = own("talk");
    let asked = |tour: &mut Tour, name: &str, value: &str| {
        let route = Route::of(["calendar"]).with("create", "meeting");
        let route = route.with("title", &title).with(name, value);
        tour.update(|window, cx| follow(route, window, cx));
        tour.wait("form");
    };
    asked(&mut tour, "conversation", &id);
    tour.wait("add-members");
    tour.shot("asked");
    // Nothing was written yet: it closes without a question.
    tour.keys("escape");
    tour.wait_gone("form");
    asked(&mut tour, "conversation", &id);
    tour.click("add-members");
    for one in &others {
        tour.wait(&format!("chosen {one}"));
    }
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("members");
    tour.click(&format!("without {}", others[0]));
    tour.wait_gone(&format!("chosen {}", others[0]));
    tour.click("add-members");
    tour.wait(&format!("chosen {}", others[0]));
    tour.keys("escape");
    tour.wait("confirm");
    tour.click("confirm");
    tour.wait_gone("form");

    asked(&mut tour, "invite", "grace@example.com");
    tour.wait("chosen Grace Hopper");
    assert!(!tour.sees("add-members"));
    tour.shot("one-person");
    tour.click("save");
    tour.wait_gone("form");
    let event = found(&mut tour, &title)[0].event.clone();
    let made = ask::<EventGet>(
        &mut tour,
        &EventGetInput {
            event: event.clone(),
        },
    );
    drop_event(&mut tour, &event);
    assert_eq!(made.title, title);
    let mut attached = made.attachments.iter();
    assert!(attached.any(|one| one.r#type == "meet.meeting"));
    assert_eq!(made.attendees.len(), 1);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn conversation_light_in_chinese() {
    conversation(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn conversation_dark_in_english() {
    conversation(DARK);
}
