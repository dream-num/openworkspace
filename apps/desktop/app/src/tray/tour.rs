//! Drive the same actions the operating system sends without installing a second icon on the test computer.
use super::*;
use ows_client::{Address, Api, Client};
use ows_shell::testing::{Says, tour, tour_at};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

#[test]
fn the_tray_follows_the_active_brand_and_recovers_a_missing_image() {
    // Answer the rest of the shell immediately, including on Windows where a closed port takes seconds.
    let missing = ows_client::testing::answer("404 Not Found", "", "");
    let (address, _requests) = ows_client::testing::workspace(vec![missing; 32]);
    let says = Says::to(&address.unencrypted().to_string(), "session=tray");
    says.say(
        "/workspace-api/session",
        Some(json!({"principal":{"user":{"id":"person"}}})),
    );
    says.answer("localization.preferences.get", json!({}));
    says.answer(
        "workspace.module.list",
        json!([{"id":"chat","state":"running"}]),
    );
    let light = "/workspace-api/brand/images/light.png";
    let dark = "/workspace-api/brand/images/dark.png";
    let image = include_bytes!("../../icons/48.png");
    says.answer(
        "admin.brand.get",
        json!({"mark":{"url":light}, "markDark":{"url":dark}}),
    );
    // Exercise a response above the upload limit without checking in a large fixture.
    let mut large = image.to_vec();
    large.resize(2 * 1024 * 1024 + 1, 0);
    says.shows(light, large);
    says.shows(dark, b"broken".to_vec());
    let mut tour = tour_at(
        &says.address,
        "session=tray",
        "tray-brand",
        "google:light",
        Language::English,
        (1040., 760.),
        vec![ows_chat::entry()],
    );
    tour.update(|_, cx| {
        listen(false, cx);
        assert!(mark(cx).is_none());
    });
    let first = tour.until("the light mark", mark);
    assert!(Some(first) == Mark::from_bytes(image));
    tour.update(|_, cx| {
        Look::parse("slack:dark").unwrap().apply(cx);
        assert!(mark(cx).is_none());
    });
    tour.until("the built-in mark after a failed read", |cx| {
        let (logo, _) = cx.global::<Held>().logo.as_ref()?;
        logo.read(cx).retry.as_ref().map(|_| ())
    });
    let other = include_bytes!("../../icons/mark.png");
    says.shows(dark, other.to_vec());
    tour.update(|_, cx| {
        Workspace::hub(cx).update(cx, |_, cx| cx.emit(News::Online(true)));
    });
    let second = tour.until("the dark mark after reconnecting", mark);
    assert!(Some(second) == Mark::from_bytes(other));
    says.answer("admin.brand.get", json!({}));
    tour.update(|_, cx| {
        Workspace::hub(cx).update(cx, |_, cx| cx.emit(News::Reread));
    });
    tour.until("the product mark after removing the override", |cx| {
        mark(cx).is_none().then_some(())
    });
}

#[test]
#[ignore = "needs a workspace and a second person"]
fn a_glance_leaves_the_conversation_unread_until_it_is_opened() {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    crate::texts();
    let other = std::env::var("OWS_TOUR_OTHER").expect("another person");
    let other = std::fs::read_to_string(other).expect("the second session");
    let api = |cookie: &str| {
        let address = Address::parse(&address).expect("an address").unencrypted();
        Api::with_cookie(&Client::default(), address, cookie.trim(), "en-US")
    };
    let (me, writer) = (api(&cookie), api(&other));
    let own = me.call_value("chat.conversation.self", &json!({})).unwrap();
    let room = writer
        .call_value(
            "chat.conversation.create",
            &json!({
                "kind":"space", "name":"Release planning", "people":[own["people"][0]["id"]]
            }),
        )
        .unwrap();
    let id = room["id"].as_str().unwrap();
    let unread = || {
        let room = me
            .call_value("chat.conversation.get", &json!({"conversation":id}))
            .unwrap();
        room["unread"].as_i64().unwrap_or_default() > 0
    };
    for (first_run, language) in [(true, Language::Chinese), (false, Language::English)] {
        writer
            .call_value(
                "chat.message.send",
                &json!({"conversation":id,"text":"Review the plan"}),
            )
            .unwrap();
        let mut tour = if first_run {
            crate::home::tour::new_computer(&address, &cookie, language)
        } else {
            tour(
                "tray",
                "slack.plum:dark",
                language,
                (1040., 760.),
                vec![ows_chat::entry()],
            )
            .unwrap()
        };
        tour.wait(if first_run { "setup skip" } else { "app chat" });
        tour.update(|_, cx| {
            listen(false, cx);
            assert!(chat(cx));
            Workspace::of(cx).store.choose(announce::WORDS, &false);
            does("hover", cx);
            assert!(cx.global::<Held>().panel.is_none());
            Workspace::of(cx).store.choose(announce::WORDS, &true);
            assert!(with_chat(None, false, false, cx).is_none());
            let menu = with_chat(None, true, true, cx).unwrap();
            assert_eq!(menu.sign, Sign::Chat);
            assert!(
                !menu
                    .lines
                    .iter()
                    .any(|line| matches!(line, Line::Does("folder", _)))
            );
            does("hover", cx);
            does("leave", cx);
            does("hover", cx);
        });
        tour.turn_to(1);
        let row = format!("unread {id}");
        tour.wait(&row);
        tour.hover(&row);
        tour.pass(Duration::from_millis(450));
        tour.shot("unread");
        assert!(unread());
        tour.update(|_, cx| does("menu", cx));
        tour.turn_to(0);
        tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
        assert!(unread());
        tour.update(|_, cx| does("unread", cx));
        tour.turn_to(1);
        tour.wait(&row);
        tour.keys("escape");
        tour.turn_to(0);
        tour.until("one window", |cx| (cx.windows().len() == 1).then_some(()));
        assert!(unread());
        tour.update(|_, cx| does("unread", cx));
        tour.turn_to(1);
        tour.click(&row);
        tour.turn_to(0);
        if first_run {
            tour.wait("setup skip");
            tour.pass(Duration::from_millis(1200));
            assert!(unread(), "no message can be seen behind setup");
            tour.click("setup skip");
        }
        tour.wait("room-title");
        tour.pass(Duration::from_millis(1200));
        assert!(!unread());
    }
    writer
        .call_value("chat.conversation.delete", &json!({"conversation":id}))
        .unwrap();
}
