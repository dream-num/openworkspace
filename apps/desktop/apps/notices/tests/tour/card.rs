//! The card that comes up by itself, whichever app is open.

use super::{
    inbox::{easy, urgent},
    *,
};
use ows_shell::testing::{
    shell,
    system::{Allowed, Done, with_system},
};

/// What is urgent stays until something is done with it.
fn urgency(how: How) {
    let Some(mut tour) = open("notices-urgent", how) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    nothing_waits(tour, &ada, &mut made);
    let id = tell(&ada, &mut made, urgent(&own("export"), "P0"));
    let corner = tour.wait("card P0").bottom_right();
    tour.shot("urgent");
    tour.click("card-later");
    tour.wait("card later 15");
    assert_eq!(tour.wait("card P0").bottom_right(), corner);
    tour.shot("urgent-later");
    tour.keys("escape");
    tour.wait_gone("card later 15");
    assert_eq!(tour.wait("card P0").bottom_right(), corner);
    // Escape does not put it away.
    tour.keys("escape");
    tour.pass(Duration::from_millis(300));
    assert!(tour.sees("card P0"));
    tour.click("card-details");
    tour.wait("action confirm");
    tour.shot("details");
    // Whoever read it knows of it: it stays in the list and comes up no more.
    tour.click("action confirm");
    tour.wait_gone("details");
    settle(tour, "decided", || item(&ada, &id)["state"] == "decided");
    assert!(!tour.sees("card P0"));

    // What can be taken back is decided on the card.
    let id = tell(&ada, &mut made, easy(&own("import"), "P0"));
    tour.wait("card P0");
    tour.wait("card-act");
    tour.shot("easy");
    tour.click("card-act");
    tour.wait_gone("card P0");
    tour.shot("done");
    settle(tour, "decided", || item(&ada, &id)["state"] == "decided");
    let now = item(&ada, &id);
    assert_eq!(now["decidedVia"], "card");
}
#[test]
#[ignore = "needs a workspace that runs"]
fn urgency_light_in_chinese() {
    urgency(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn urgency_dark_in_english() {
    urgency(DARK);
}

/// Anything else can be put off, put away, dismissed, or its kind kept quiet.
fn ordinary(how: How) {
    let Some(mut tour) = open("notices-card", how) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    nothing_waits(tour, &ada, &mut made);
    let id = tell(&ada, &mut made, urgent(&own("export"), "P1"));
    tour.wait("card P1");
    tour.click("card-later");
    tour.wait("card later 15");
    tour.shot("later");
    tour.click("card later 15");
    tour.wait_gone("card P1");
    settle(tour, "put off", || item(&ada, &id)["state"] == "snoozed");
    tour.shot("put-off");

    tour.hover("bell");
    let id = tell(&ada, &mut made, urgent(&own("import"), "P1"));
    tour.wait("card P1");
    // Escape is for what the person is at: pressed while they do something else, the card stays.
    tour.keys("escape");
    tour.pass(Duration::from_millis(300));
    assert!(tour.sees("card P1"));
    tour.hover("card P1");
    tour.keys("escape");
    tour.wait_gone("card P1");
    settle(tour, "put away", || {
        item(&ada, &id)["collapsedAt"].is_number()
    });

    let id = tell(&ada, &mut made, urgent(&own("report"), "P1"));
    tour.wait("card P1");
    tour.click("card-close");
    tour.wait("toast-action");
    tour.shot("dismissed");
    settle(tour, "dismissed", || {
        item(&ada, &id)["state"] == "dismissed"
    });

    // Its kind comes up no more, until the settings say otherwise.
    tell(&ada, &mut made, urgent(&own("backup"), "P1"));
    let wanted = ask(&ada, "notifications.attention.preferences.get", json!({}));
    let back = json!({ "mutedKinds": wanted["mutedKinds"] });
    made.then(&ada, "notifications.attention.preferences.update", back);
    tour.wait("card P1");
    tour.click("card-mute");
    tour.wait_gone("card P1");
    tour.shot("muted");
    settle(tour, "kept quiet", || {
        let now = ask(&ada, "notifications.attention.preferences.get", json!({}));
        now["mutedKinds"].to_string().contains("admin.incident")
    });
    let quiet = urgent(&own("quiet"), "P1");
    let quiet = ask(&ada, "notifications.attention.create", quiet);
    made.notice(&ada, &text(&quiet["items"][0], "id"));
    tour.pass(Duration::from_millis(1500));
    assert!(!tour.sees("card P1") && !tour.sees("card P2"));
}
#[test]
#[ignore = "needs a workspace that runs"]
fn ordinary_light_in_chinese() {
    ordinary(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn ordinary_dark_in_english() {
    ordinary(DARK);
}

/// Where the system shows the client's notifications no card comes up: the system tells it, also in front.
fn by_the_system((look, language): How) {
    let mine = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.with_borrow_mut(|held| *held = Some(mine));
    let Some(built) = shell(look, language, vec![ows_notices::entry()]) else {
        return;
    };
    let (built, system) = with_system(Allowed::Yes, built);
    let mut tour = Tour::open("notices-system", look, language, (1280., 860.), built);
    let tour = &mut tour;
    tour.wait("bell");
    let (ada, mut made) = (api(tour), Made::default());
    nothing_waits(tour, &ada, &mut made);
    let update = "notifications.attention.preferences.update";
    let wanted = ask(&ada, "notifications.attention.preferences.get", json!({}));
    let seconds = json!({ "cardCollapseSeconds": wanted["cardCollapseSeconds"] });
    made.then(&ada, update, seconds);
    ask(&ada, update, json!({ "cardCollapseSeconds": 5 }));

    let name = own("export");
    let id = tell(&ada, &mut made, urgent(&name, "P1"));
    let note = tour.until("the system's note", |_| system.note(&name));
    assert!(note.sounds && note.read.is_some() && note.reply.is_none());
    assert!(!tour.sees("card P1"));
    // It gives way to the next one, without a word that the person had passed it over, and stays where it was shown.
    settle(tour, "gave way", || {
        item(&ada, &id)["collapsedAt"].is_number()
    });
    assert!(system.note(&name).is_some());
    tour.shot("shown");
    // A click opens it, and it goes.
    system.press(&note, Done::Opened);
    tour.until("the note to go", |_| {
        system.note(&name).is_none().then_some(())
    });
    settle(tour, "read", || item(&ada, &id)["readAt"].is_number());
    tour.shot("opened");

    // What was put off comes again when its time is over.
    let name = own("import");
    let id = tell(&ada, &mut made, urgent(&name, "P1"));
    tour.until("the system's note", |_| system.note(&name));
    let until = Timestamp::now().as_millisecond() + 12_000;
    let input = json!({ "id": id, "until": until });
    ask(&ada, "notifications.attention.snooze", input);
    tour.until("the note to go", |_| {
        system.note(&name).is_none().then_some(())
    });
    for _ in 0..90 {
        if system.note(&name).is_some() {
            break;
        }
        tour.pass(Duration::from_millis(500));
    }
    assert!(system.note(&name).is_some(), "it does not come again");
}
#[test]
#[ignore = "needs a workspace that runs"]
fn by_the_system_light_in_chinese() {
    by_the_system(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn by_the_system_dark_in_english() {
    by_the_system(DARK);
}

/// Left alone, a card goes back into the list by itself; the settings say after how long.
#[test]
#[ignore = "needs a workspace that runs"]
fn a_card_left_alone_goes() {
    let Some(mut tour) = open("notices-alone", LIGHT) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    nothing_waits(tour, &ada, &mut made);
    let wanted = ask(&ada, "notifications.attention.preferences.get", json!({}));
    let set = |seconds: &Value| json!({ "cardCollapseSeconds": seconds });
    let update = "notifications.attention.preferences.update";
    made.then(&ada, update, set(&wanted["cardCollapseSeconds"]));
    ask(&ada, update, set(&json!(5)));
    let id = tell(&ada, &mut made, urgent(&own("alone"), "P1"));
    tour.wait("card P1");
    // While someone points at it, it stays.
    tour.hover("card P1");
    tour.shot("pointed-at");
    tour.pass(Duration::from_secs(7));
    assert!(tour.sees("card P1"));
    tour.hover("bell");
    tour.pass(Duration::from_secs(7));
    assert!(!tour.sees("card P1"));
    settle(tour, "put away", || {
        item(&ada, &id)["collapsedAt"].is_number()
    });
}
