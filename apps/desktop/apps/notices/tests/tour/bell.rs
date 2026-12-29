//! What opens under the bell: the newest, whichever app is open, and what is done with them at once.

use super::{inbox::urgent, *};
use gpui::px;

fn news(title: &str) -> Value {
    json!({
        "kind": "notifications.digest", "title": title, "level": "P3", "decision": false,
        "body": "Five documents changed since yesterday.",
    })
}

fn bell(how: How) {
    let Some(mut tour) = open("notices-bell", how) else {
        return;
    };
    let tour = &mut tour;
    let (ada, mut made) = (api(tour), Made::default());
    nothing_waits(tour, &ada, &mut made);
    let mut ids: Vec<_> = (0..12)
        .map(|at| tell(&ada, &mut made, news(&own(&format!("news {at}")))))
        .collect();
    let decision = tell(&ada, &mut made, urgent(&own("export"), "P1"));
    put_away(tour);
    ids.reverse();
    let row = |at: usize| format!("notice {}", ids[at]);
    let act = |what: &str, at: usize| format!("{what} {}", ids[at]);
    let is_read = |at: usize| item(&ada, &ids[at])["readAt"].is_number();
    let state = |at: usize| text(&item(&ada, &ids[at]), "state");

    tour.click("bell");
    tour.wait(&format!("notice {decision}"));
    tour.wait(&row(2));
    tour.pass(Duration::from_millis(400));
    tour.shot("open");

    // What can be done with one stands at the foot of its row, under the title.
    tour.hover(&row(0));
    let (line, button) = (tour.wait(&row(0)), tour.wait(&act("read", 0)));
    tour.shot("hovered");
    assert!(button.top() >= line.top() + px(30.), "{line:?} {button:?}");
    assert!(button.bottom() <= line.bottom(), "{line:?} {button:?}");
    tour.click(&act("read", 0));
    settle(tour, "read", || is_read(0));
    tour.wait(&act("unread", 0));
    tour.click(&act("unread", 0));
    settle(tour, "unread", || !is_read(0));

    // Put aside, and taken back at once.
    tour.hover(&row(1));
    tour.wait(&act("dismiss", 1));
    tour.click(&act("dismiss", 1));
    settle(tour, "dismissed", || state(1) == "dismissed");
    tour.wait("toast-action");
    tour.shot("dismissed");
    tour.click("toast-action");
    settle(tour, "restored", || state(1) != "dismissed");
    if !tour.sees("notices") {
        tour.click("bell");
    }
    tour.wait(&row(1));

    // The states, of which the last brings back.
    tour.hover(&row(1));
    tour.click(&act("dismiss", 1));
    settle(tour, "dismissed again", || state(1) == "dismissed");
    tour.click("bell dismissed");
    tour.wait(&act("restore", 1));
    assert!(!tour.sees("read-all"));
    tour.pass(Duration::from_millis(400));
    tour.shot("list-dismissed");
    tour.click(&act("restore", 1));
    settle(tour, "restored", || state(1) != "dismissed");
    tour.click("bell todo");
    tour.wait(&format!("notice {decision}"));
    tour.pass(Duration::from_millis(400));
    tour.shot("list-todo");
    tour.click("bell unread");
    tour.wait(&row(0));

    // One kind of them alone. The choice opens over the list and leaves it open.
    let kind = |tour: &mut Tour, name: &str| {
        let label = how.1.text(name);
        tour.click("bell-kind");
        tour.wait(&format!("choose {label}"));
        tour.pass(Duration::from_millis(300));
        tour.shot("kinds");
        tour.click(&format!("choose {label}"));
    };
    kind(tour, "notices.attention.kind.learningProposals");
    tour.wait("bell-nothing");
    tour.wait("notices");
    tour.pass(Duration::from_millis(400));
    tour.shot("nothing");
    kind(tour, "notices.attention.kind.digest");
    tour.wait(&row(0));
    assert!(!tour.sees(&format!("notice {decision}")));

    // More of them: asked for once, and then by scrolling.
    tour.click("bell all");
    kind(tour, "notices.attention.allKinds");
    tour.wait("bell-more");
    assert!(!tour.sees(&row(11)));
    tour.click("bell-more");
    tour.wait_gone("bell-more");
    let input = json!({ "status": "all", "limit": 40 });
    let all = ask(&ada, "notifications.attention.list", input);
    let far = all["items"].as_array().and_then(|items| items.get(25));
    let far = format!("notice {}", text(far.expect("so many"), "id"));
    for _ in 0..30 {
        if tour.sees(&far) {
            break;
        }
        tour.scroll("bell-items", 240.);
        tour.pass(Duration::from_millis(150));
    }
    tour.wait(&far);
    tour.pass(Duration::from_millis(400));
    tour.shot("more");

    // By the keys: past what is to be decided to the third of the news, and into what it leads to.
    tour.keys("escape");
    tour.wait_gone("notices");
    tour.click("bell");
    tour.wait(&row(0));
    for _ in 0..4 {
        tour.keys("down");
    }
    tour.wait(&act("read", 2));
    tour.shot("keyboard");
    tour.keys("enter");
    tour.wait_gone("notices");
    tour.wait("list decider");
    settle(tour, "read by opening it", || is_read(2));

    // What is to be decided opens over whichever place the person is at.
    tour.update(|window, cx| ows_ui::open(Route::of(["settings", "personal"]), window, cx));
    tour.wait("settings personal");
    tour.click("bell");
    let export = format!("notice {decision}");
    tour.wait(&export);
    tour.click(&export);
    tour.wait("action confirm");
    tour.wait_gone("notices");
    tour.wait("settings personal");
    tour.pass(Duration::from_millis(400));
    tour.shot("details");
    tour.click("close-details");
    tour.wait_gone("details");

    // Do not disturb, the settings, and the page of all, at the same part of it.
    tour.click("bell");
    tour.click("bell-quiet");
    tour.wait("quiet");
    tour.wait_gone("notices");
    tour.keys("escape");
    tour.wait_gone("quiet");
    tour.update(|_, cx| ows_notices::settings().add(cx));
    tour.click("bell");
    tour.click("bell-settings");
    tour.wait_gone("notices");
    tour.wait("attention-settings");
    tour.click("bell");
    tour.click("bell todo");
    tour.wait(&export);
    tour.click("notices-page");
    tour.wait_gone("notices");
    tour.wait("list decider");
    tour.wait(&export);
    assert!(!tour.sees(&row(0)));
    // All of them at once, which leaves the list open. What was unread before the walk is so again after it.
    let input = json!({ "status": "unread", "limit": 100 });
    let unread = ask(&ada, "notifications.attention.list", input);
    let unread = unread["items"].as_array().into_iter().flatten();
    let unread: Vec<_> = unread.map(|item| text(item, "id")).collect();
    let again = json!({ "ids": unread, "read": false });
    made.then(&ada, "notifications.notification.read", again);
    tour.click("bell");
    tour.wait("read-all");
    tour.click("read-all");
    settle(tour, "all read", || {
        ask(&ada, "notifications.notification.count", json!({}))["unread"] == 0
    });
    tour.wait("notices");
    tour.click("bell all");
    tour.wait(&row(0));
    tour.pass(Duration::from_millis(400));
    tour.shot("read");
}
#[test]
#[ignore = "needs a workspace that runs"]
fn bell_light_in_chinese() {
    bell(LIGHT);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn bell_dark_in_english() {
    bell(DARK);
}
